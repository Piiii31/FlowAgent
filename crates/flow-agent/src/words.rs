//! Tools asked for in words, for a model or a program that has no tool interface
//! of its own for Noon's tools: it writes a small block, Noon runs it under the
//! same rules as any other call, and says in words what came of it.

use serde_json::Value;

const OPEN: &str = "<tool_call>";
const CLOSE: &str = "</tool_call>";

/// How the list of tools starts, so that a later list can take its place.
pub(crate) const MARK: &str = "\n\n## Tools you call by writing a block";

/// The tools there are, what each takes and how one is called. `intro` says why
/// they are asked for this way.
pub(crate) fn sheet(intro: &str, definitions: &[Value]) -> String {
    let mut text = format!(
        "{MARK}\n{intro} To use one, write it on its own as\n{OPEN}{{\"name\": \"tool_name\", \"arguments\": {{\"key\": \"value\"}}}}{CLOSE}\nand then stop: what it gives comes back in the next message. Several blocks in one reply are run in order. These are the tools:"
    );
    for one in definitions {
        let tool = &one["function"];
        let Some(name) = tool["name"].as_str() else {
            continue;
        };
        text.push_str(&format!(
            "\n- {name}: {} Arguments, as a JSON schema: {}",
            tool["description"].as_str().unwrap_or_default(),
            tool["parameters"]
        ));
    }
    text
}

/// What a tool gave, as the model is told it.
pub(crate) fn result_block(name: &str, text: &str) -> String {
    format!("<tool_result name=\"{name}\">\n{text}\n</tool_result>")
}

/// The conversation for a server that has no place for tool calls or their
/// results: both are written out as words. The one kept in memory is not changed.
pub(crate) fn in_words(messages: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(messages.len());
    // Which tool each call was, to name it again beside its result.
    let mut names: Vec<(String, String)> = Vec::new();
    let mut results_open = false;
    for message in messages {
        if let Some(calls) = message["tool_calls"].as_array() {
            let mut text = message["content"].as_str().unwrap_or_default().to_string();
            for call in calls {
                let name = call["function"]["name"].as_str().unwrap_or_default();
                let arguments = call["function"]["arguments"].as_str().unwrap_or("{}");
                names.push((call["id"].as_str().unwrap_or_default().into(), name.into()));
                if !text.is_empty() {
                    text.push('\n');
                }
                let name = Value::from(name);
                text.push_str(&format!(
                    "{OPEN}{{\"name\": {name}, \"arguments\": {arguments}}}{CLOSE}"
                ));
            }
            out.push(serde_json::json!({ "role": "assistant", "content": text }));
            results_open = false;
        } else if message["role"] == "tool" {
            let id = message["tool_call_id"].as_str().unwrap_or_default();
            let name = names
                .iter()
                .rev()
                .find(|(of, _)| of == id)
                .map_or("tool", |(_, name)| name.as_str());
            let block = result_block(name, message["content"].as_str().unwrap_or_default());
            // Results that follow each other are one message: some servers want turns to alternate.
            match out.last_mut().filter(|_| results_open) {
                Some(last) => {
                    let before = last["content"].as_str().unwrap_or_default();
                    last["content"] = Value::String(format!("{before}\n{block}"));
                }
                None => out.push(serde_json::json!({ "role": "user", "content": block })),
            }
            results_open = true;
        } else {
            out.push(message.clone());
            results_open = false;
        }
    }
    out
}

/// Keeps tool call blocks out of what the person reads, as the words come in
/// pieces: the blocks are for Noon, which shows each call as a row of its own.
#[derive(Default)]
pub(crate) struct Hidden {
    held: String,
    inside: bool,
}

impl Hidden {
    /// What may be shown now that `piece` has come.
    pub(crate) fn shown(&mut self, piece: &str) -> String {
        self.held.push_str(piece);
        let mut out = String::new();
        loop {
            let tag = if self.inside { CLOSE } else { OPEN };
            let found = self.held.find(tag);
            // Without the tag, keep back what may be the start of it.
            let (until, drop) = match found {
                Some(at) => (at, at + tag.len()),
                None => {
                    let kept = (1..tag.len())
                        .rev()
                        .find(|&length| self.held.ends_with(&tag[..length]))
                        .unwrap_or(0);
                    (self.held.len() - kept, self.held.len() - kept)
                }
            };
            if !self.inside {
                out.push_str(&self.held[..until]);
            }
            self.held.drain(..drop);
            if found.is_none() {
                return out;
            }
            self.inside = !self.inside;
        }
    }

    /// The answer ended: what was held back and was not part of a block.
    pub(crate) fn rest(&mut self) -> String {
        let held = std::mem::take(&mut self.held);
        if std::mem::take(&mut self.inside) {
            String::new()
        } else {
            held
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Hidden;

    fn read(pieces: &[&str]) -> String {
        let mut hidden = Hidden::default();
        let mut out: String = pieces.iter().map(|piece| hidden.shown(piece)).collect();
        out.push_str(&hidden.rest());
        out
    }

    #[test]
    fn a_block_that_comes_in_pieces_is_not_shown() {
        let pieces = [
            "Looking. <to",
            "ol_call>{\"name\": \"x\"}</tool",
            "_call> Done.",
        ];
        assert_eq!(read(&pieces), "Looking.  Done.");
    }

    #[test]
    fn words_that_only_look_like_a_tag_are_shown() {
        assert_eq!(
            read(&["a <", "b> and <tool", "box>"]),
            "a <b> and <toolbox>"
        );
        assert_eq!(read(&["ends with <tool_"]), "ends with <tool_");
    }

    #[test]
    fn a_block_that_is_never_closed_is_not_shown() {
        assert_eq!(read(&["é <tool_call>{\"name\""]), "é ");
    }
}
