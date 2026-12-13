//! `flowagent skills`: find, check, install and remove skills.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use flow_app::project_skills;
use skill_hub::{
    install, installed, parse_source, remove, scan, Fetch, Hub, HubError, Origin, RemoteSkill,
    Snapshot, OFFICIAL,
};

use crate::printer::clean;

const FAILED: u8 = 1;
const USAGE: u8 = 2;

#[derive(Subcommand)]
pub enum SkillsCommand {
    /// Find repositories with skills on GitHub
    Search {
        #[arg(required = true)]
        query: Vec<String>,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Show the skills in a repository
    List {
        /// owner/name, owner/name@version or a GitHub link
        repo: String,
    },
    /// Install skills from a repository, or the ones a flow requires
    Install {
        /// owner/name, owner/name@version or a GitHub link
        #[arg(required_unless_present = "flow")]
        repo: Option<String>,
        /// Which skills, by name or folder, when there are several
        names: Vec<String>,
        /// Install what this flow file requires
        #[arg(long, conflicts_with_all = ["repo", "all"])]
        flow: Option<PathBuf>,
        /// Install every skill in the repository
        #[arg(long)]
        all: bool,
        /// Install for one project [default folder: the current one]
        #[arg(long, value_name = "DIR", num_args = 0..=1, default_missing_value = ".")]
        project: Option<PathBuf>,
        /// Install skills that run commands or give themselves tools
        #[arg(long)]
        allow_risky: bool,
        /// Install without asking for confirmation
        #[arg(long)]
        yes: bool,
        /// Replace skills FlowAgent installed before
        #[arg(long)]
        force: bool,
    },
    /// List installed skills
    Installed {
        /// Also list one project's skills [default folder: the current one]
        #[arg(long, value_name = "DIR", num_args = 0..=1, default_missing_value = ".")]
        project: Option<PathBuf>,
    },
    /// Remove a skill that FlowAgent installed
    Remove {
        name: String,
        /// Remove it from a project [default folder: the current one]
        #[arg(long, value_name = "DIR", num_args = 0..=1, default_missing_value = ".")]
        project: Option<PathBuf>,
    },
}

#[derive(Debug)]
pub struct Failure {
    pub code: u8,
    pub message: String,
}

impl From<HubError> for Failure {
    fn from(error: HubError) -> Self {
        let code = match error {
            HubError::BadSource(_) | HubError::BadName(_) => USAGE,
            _ => FAILED,
        };
        Failure {
            code,
            message: error.to_string(),
        }
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        HubError::from(error).into()
    }
}

fn usage(message: impl Into<String>) -> Failure {
    Failure {
        code: USAGE,
        message: message.into(),
    }
}

pub async fn execute<F: Fetch>(
    command: SkillsCommand,
    hub: &Hub<F>,
    global: &Path,
    out: &mut impl Write,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Result<(), Failure> {
    match command {
        SkillsCommand::Search { query, limit } => {
            let query = query.join(" ");
            let hits = hub.search(&query, limit).await?;
            if hits.is_empty() {
                writeln!(out, "Nothing found. Try fewer or other words.")?;
            }
            for hit in hits {
                let archived = if hit.archived { ", archived" } else { "" };
                writeln!(
                    out,
                    "{}  ★ {}  ⑂ {}  pushed {}{archived}",
                    clean(&hit.full_name),
                    hit.stars,
                    hit.forks,
                    clean(&hit.pushed)
                )?;
                if !hit.description.is_empty() {
                    writeln!(out, "    {}", clean(&hit.description).replace('\n', " "))?;
                }
            }
            // Best effort: the search itself has already worked.
            let official = hub.official(&query).await.unwrap_or_default();
            if !official.is_empty() {
                writeln!(out, "\nFrom Anthropic:")?;
                for name in official {
                    writeln!(
                        out,
                        "    flowagent skills install {OFFICIAL} {}",
                        clean(&name)
                    )?;
                }
            }
        }
        SkillsCommand::List { repo } => {
            let source = parse_source(&repo)?;
            let snapshot = hub.snapshot(&source).await?;
            writeln!(out, "{} at {}", snapshot.repo, &snapshot.sha[..7])?;
            for skill in &snapshot.skills {
                writeln!(
                    out,
                    "  {}  ({}, {} files)",
                    clean(&skill.name),
                    clean(folder(&skill.path)),
                    skill.files.len()
                )?;
            }
            if snapshot.skills.is_empty() {
                writeln!(out, "  no skills (no folder with a SKILL.md)")?;
            }
        }
        SkillsCommand::Install {
            repo,
            names,
            flow,
            all,
            project,
            allow_risky,
            yes,
            force,
        } => {
            let target = project.map_or_else(|| global.to_path_buf(), |p| project_skills(&p));
            let wanted = match (flow, repo) {
                (Some(flow), _) => required_by(hub, &flow).await?,
                (None, Some(repo)) => chosen(hub, &repo, &names, all).await?,
                (None, None) => return Err(usage("name a repository, or pass --flow")),
            };
            let flags = Flags {
                allow_risky,
                yes,
                force,
                global: target == global,
            };
            add(hub, wanted, &target, flags, out, confirm).await?;
        }
        SkillsCommand::Installed { project } => {
            let mut folders = vec![("your skills", global.to_path_buf())];
            if let Some(project) = project {
                folders.push(("this project's skills", project_skills(&project)));
            }
            for (label, folder) in folders {
                writeln!(out, "{label}: {}", folder.display())?;
                let skills = installed(&folder)?;
                if skills.is_empty() {
                    writeln!(out, "  none")?;
                }
                for skill in skills {
                    let from = match skill.origin {
                        Some(origin) => format!("{}@{}", origin.repo, short(&origin.sha)),
                        None => "not installed by FlowAgent".into(),
                    };
                    writeln!(out, "  {}  {}", clean(&skill.name), clean(&from))?;
                }
            }
        }
        SkillsCommand::Remove { name, project } => {
            let target = project.map_or_else(|| global.to_path_buf(), |p| project_skills(&p));
            remove(&target, &name)?;
            writeln!(out, "removed {}", clean(&name))?;
        }
    }
    Ok(())
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

fn folder(path: &str) -> &str {
    if path.is_empty() {
        "repository root"
    } else {
        path
    }
}

/// One skill to install, and the commit it is in.
struct Wanted {
    snapshot: Snapshot,
    skill: RemoteSkill,
}

/// The skills the command line asked for.
async fn chosen<F: Fetch>(
    hub: &Hub<F>,
    repo: &str,
    names: &[String],
    all: bool,
) -> Result<Vec<Wanted>, Failure> {
    let source = parse_source(repo)?;
    let snapshot = hub.snapshot(&source).await?;
    let skills = &snapshot.skills;
    let listed = || {
        let names: Vec<&str> = skills.iter().map(|s| s.name.as_str()).collect();
        clean(&names.join(", "))
    };
    let find = |wanted: &str| {
        let wanted = wanted.trim_matches('/');
        skills
            .iter()
            .find(|s| s.name == wanted || s.path == wanted)
            .ok_or_else(|| usage(format!("no skill `{wanted}` there; it has: {}", listed())))
    };

    let mut picked: Vec<&RemoteSkill> = Vec::new();
    if all {
        picked.extend(skills);
    } else if !names.is_empty() {
        for name in names {
            picked.push(find(name)?);
        }
    } else if let Some(path) = &source.path {
        // A link to a skill's folder, or to its SKILL.md.
        picked.push(find(path.trim_end_matches("/SKILL.md"))?);
    } else {
        match skills.as_slice() {
            [only] => picked.push(only),
            [] => return Err(usage("that repository has no skills")),
            _ => {
                return Err(usage(format!(
                    "that repository has several skills: {}\nName the ones you want, or pass --all",
                    listed()
                )))
            }
        }
    }
    Ok(picked
        .into_iter()
        .map(|skill| Wanted {
            snapshot: snapshot.clone(),
            skill: skill.clone(),
        })
        .collect())
}

/// The skills a flow file lists under `requires.skills`.
async fn required_by<F: Fetch>(hub: &Hub<F>, file: &Path) -> Result<Vec<Wanted>, Failure> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| usage(format!("cannot read {}: {e}", file.display())))?;
    let flow = flow_core::parse(&text).map_err(|e| usage(e.to_string()))?;
    let mut wanted = Vec::new();
    for required in &flow.meta.requires.skills {
        let mut source = parse_source(&required.repo)?;
        source.git_ref = Some(required.git_ref.clone());
        // Checked like any other version, because it goes into a web address.
        parse_source(&format!("{}@{}", source.repo, required.git_ref))?;
        let snapshot = hub.snapshot(&source).await?;
        let path = required.path.trim_matches('/');
        let skill = snapshot
            .skills
            .iter()
            .find(|s| s.path == path)
            .cloned()
            .ok_or_else(|| {
                usage(format!(
                    "{} has no skill in `{}` at {}",
                    source.repo,
                    clean(path),
                    clean(&required.git_ref)
                ))
            })?;
        wanted.push(Wanted { snapshot, skill });
    }
    Ok(wanted)
}

struct Flags {
    allow_risky: bool,
    yes: bool,
    force: bool,
    global: bool,
}

/// Shows what each skill can do, then installs them if that is agreed to.
async fn add<F: Fetch>(
    hub: &Hub<F>,
    wanted: Vec<Wanted>,
    target: &Path,
    flags: Flags,
    out: &mut impl Write,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Result<(), Failure> {
    let present = installed(target)?;
    let mut ready = Vec::new();
    let mut risky = false;
    let mut names = HashSet::new();
    for Wanted { snapshot, skill } in wanted {
        let origin = Origin {
            repo: snapshot.repo.clone(),
            path: skill.path.clone(),
            sha: snapshot.sha.clone(),
        };
        let name = skill.name.clone();
        if !flags.force
            && present
                .iter()
                .any(|p| p.name == name && p.origin.as_ref() == Some(&origin))
        {
            writeln!(out, "{}: already installed", clean(&name))?;
            continue;
        }
        if !names.insert(name.to_lowercase()) {
            return Err(usage(format!(
                "two of the skills are called `{}`; install them one at a time",
                clean(&name)
            )));
        }
        let files = hub.download(&snapshot, &skill).await?;
        let report = scan(&files);
        writeln!(
            out,
            "{}  ({}/{} at {}, {} files)",
            clean(&name),
            origin.repo,
            clean(folder(&skill.path)),
            short(&origin.sha),
            files.files.len()
        )?;
        for finding in &report.risky {
            writeln!(out, "  ! {}", clean(finding))?;
        }
        for note in &report.notes {
            writeln!(out, "  - {}", clean(note))?;
        }
        risky |= !report.risky.is_empty();
        ready.push((name, origin, files));
    }
    if ready.is_empty() {
        return Ok(());
    }
    if risky && !flags.allow_risky {
        return Err(usage(
            "some of these run commands or give themselves tools (marked !). \
             Read their files first, then pass --allow-risky",
        ));
    }

    writeln!(out, "\nInto: {}", target.display())?;
    if flags.global {
        writeln!(
            out,
            "Skills there are also used by your everyday Claude Code, without FlowAgent's limits."
        )?;
    }
    if !flags.yes && !confirm(&format!("Install {} skill(s)?", ready.len())) {
        return Err(usage("nothing was installed"));
    }
    for (name, origin, files) in ready {
        let at = install(&files, &name, &origin, target, flags.force)?;
        writeln!(out, "installed {}", at.display())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use skill_hub::{Fetch, Hub, HubError};

    use super::*;

    const SHA: &str = "2222222222222222222222222222222222222222";

    struct FakeWeb(HashMap<String, Vec<u8>>);

    impl Fetch for FakeWeb {
        async fn get(&self, url: &str, _max_age: Duration) -> Result<Vec<u8>, HubError> {
            self.0
                .get(url)
                .cloned()
                .ok_or_else(|| HubError::NotFound(url.to_string()))
        }
    }

    /// `o/r` at `SHA`, with one skill for each (name, SKILL.md) pair.
    fn hub(skills: &[(&str, &str)]) -> Hub<FakeWeb> {
        let api = "https://api.github.com/repos/o/r";
        let mut pages = HashMap::new();
        let mut tree = Vec::new();
        for (name, text) in skills {
            tree.push(format!(
                r#"{{"path":"s/{name}/SKILL.md","mode":"100644","type":"blob","size":{}}}"#,
                text.len()
            ));
            pages.insert(
                format!("https://raw.githubusercontent.com/o/r/{SHA}/s/{name}/SKILL.md"),
                text.as_bytes().to_vec(),
            );
        }
        let mut page = |url: String, body: String| pages.insert(url, body.into_bytes());
        page(api.into(), r#"{"default_branch":"main"}"#.into());
        page(
            format!("{api}/commits/main"),
            format!(r#"{{"sha":"{SHA}"}}"#),
        );
        page(
            format!("{api}/git/trees/{SHA}?recursive=1"),
            format!(r#"{{"tree":[{}]}}"#, tree.join(",")),
        );
        Hub::new(FakeWeb(pages))
    }

    struct Ran {
        result: Result<(), Failure>,
        out: String,
        asked: usize,
    }

    async fn ran(hub: &Hub<FakeWeb>, home: &Path, command: SkillsCommand, yes: bool) -> Ran {
        let mut out = Vec::new();
        let mut asked = 0;
        let result = execute(command, hub, home, &mut out, &mut |_| {
            asked += 1;
            yes
        })
        .await;
        Ran {
            result,
            out: String::from_utf8(out).unwrap(),
            asked,
        }
    }

    fn install(names: &[&str]) -> SkillsCommand {
        SkillsCommand::Install {
            repo: Some("o/r".into()),
            names: names.iter().map(|n| n.to_string()).collect(),
            flow: None,
            all: false,
            project: None,
            allow_risky: false,
            yes: false,
            force: false,
        }
    }

    fn installed(home: &Path, name: &str) -> bool {
        home.join(name).join("SKILL.md").is_file()
    }

    #[tokio::test]
    async fn nothing_is_installed_without_a_yes() {
        let home = tempfile::tempdir().unwrap();
        let hub = hub(&[("a", "plain")]);
        let refused = ran(&hub, home.path(), install(&[]), false).await;
        assert_eq!(refused.result.unwrap_err().code, 2);
        assert_eq!(refused.asked, 1);
        assert!(!installed(home.path(), "a"));

        let agreed = ran(&hub, home.path(), install(&[]), true).await;
        agreed.result.unwrap();
        assert!(installed(home.path(), "a"));
        assert!(
            agreed.out.contains("everyday Claude Code"),
            "{}",
            agreed.out
        );
    }

    #[tokio::test]
    async fn a_risky_skill_is_shown_and_needs_its_own_permission() {
        let home = tempfile::tempdir().unwrap();
        let hub = hub(&[("a", "---\nallowed-tools: Bash\n---\nx\u{1b}[2J")]);
        let refused = ran(&hub, home.path(), install(&[]), true).await;
        let failure = refused.result.unwrap_err();
        assert_eq!(failure.code, 2);
        assert!(
            failure.message.contains("--allow-risky"),
            "{}",
            failure.message
        );
        assert!(refused.out.contains("Bash"), "{}", refused.out);
        assert_eq!(refused.asked, 0);
        assert!(!installed(home.path(), "a"));

        let mut command = install(&[]);
        if let SkillsCommand::Install { allow_risky, .. } = &mut command {
            *allow_risky = true;
        }
        ran(&hub, home.path(), command, true).await.result.unwrap();
        assert!(installed(home.path(), "a"));
    }

    #[tokio::test]
    async fn a_repository_with_several_skills_needs_a_choice() {
        let home = tempfile::tempdir().unwrap();
        let hub = hub(&[("a", "A"), ("b", "B")]);
        let unsure = ran(&hub, home.path(), install(&[]), true).await;
        let message = unsure.result.unwrap_err().message;
        assert!(
            message.contains("a, b") && message.contains("--all"),
            "{message}"
        );

        ran(&hub, home.path(), install(&["b"]), true)
            .await
            .result
            .unwrap();
        assert!(installed(home.path(), "b") && !installed(home.path(), "a"));

        let unknown = ran(&hub, home.path(), install(&["zzz"]), true).await;
        assert!(unknown.result.unwrap_err().message.contains("zzz"));

        let mut command = install(&[]);
        if let SkillsCommand::Install { all, .. } = &mut command {
            *all = true;
        }
        let both = ran(&hub, home.path(), command, true).await;
        both.result.unwrap();
        assert!(installed(home.path(), "a"));
        // The one that is already there is left as it is.
        assert!(both.out.contains("b: already installed"), "{}", both.out);
    }

    #[tokio::test]
    async fn the_skills_a_flow_requires_can_be_installed() {
        let home = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let flow: PathBuf = work.path().join("f.md");
        fs::write(
            &flow,
            format!(
                "---\nflowagent: 1\nname: t\nrequires:\n  skills:\n    - {{repo: o/r, path: s/b, ref: '{SHA}'}}\n---\n```flow\nnodes: [{{id: a, type: agent, prompt: x, skills: [b]}}]\n```\n"
            ),
        )
        .unwrap();
        let hub = hub(&[("a", "A"), ("b", "B")]);
        let command = || SkillsCommand::Install {
            repo: None,
            names: vec![],
            flow: Some(flow.clone()),
            all: false,
            project: None,
            allow_risky: false,
            yes: true,
            force: false,
        };
        let first = ran(&hub, home.path(), command(), false).await;
        first.result.unwrap();
        assert_eq!(first.asked, 0);
        assert!(installed(home.path(), "b") && !installed(home.path(), "a"));

        let second = ran(&hub, home.path(), command(), false).await;
        second.result.unwrap();
        assert!(
            second.out.contains("b: already installed"),
            "{}",
            second.out
        );
    }

    #[tokio::test]
    async fn installed_skills_are_listed_and_can_be_removed() {
        let home = tempfile::tempdir().unwrap();
        let hub = hub(&[("a", "A")]);
        ran(&hub, home.path(), install(&[]), true)
            .await
            .result
            .unwrap();
        let listed = ran(
            &hub,
            home.path(),
            SkillsCommand::Installed { project: None },
            true,
        )
        .await;
        assert!(listed.out.contains("a  o/r@2222222"), "{}", listed.out);

        let remove = SkillsCommand::Remove {
            name: "a".into(),
            project: None,
        };
        ran(&hub, home.path(), remove, true).await.result.unwrap();
        assert!(!installed(home.path(), "a"));
    }

    #[tokio::test]
    async fn search_results_cannot_control_the_terminal() {
        let mut pages = HashMap::new();
        let body = r#"{"items":[{"full_name":"o/r","description":"nice\u001b[2J","stargazers_count":7,"forks_count":1,"pushed_at":"2999-01-01T00:00:00Z"}]}"#;
        for q in ["pdf%20topic%3Aclaude-skills", "pdf%20claude%20skill"] {
            pages.insert(
                format!("https://api.github.com/search/repositories?q={q}&sort=stars&order=desc&per_page=30"),
                body.as_bytes().to_vec(),
            );
        }
        let api = "https://api.github.com/repos/anthropics/skills";
        for (url, body) in [
            (api.to_string(), r#"{"default_branch":"main"}"#.to_string()),
            (format!("{api}/commits/main"), format!(r#"{{"sha":"{SHA}"}}"#)),
            (
                format!("{api}/git/trees/{SHA}?recursive=1"),
                r#"{"tree":[{"path":"skills/pdf/SKILL.md","mode":"100644","type":"blob","size":1}]}"#
                    .to_string(),
            ),
        ] {
            pages.insert(url, body.into_bytes());
        }
        let hub = Hub::new(FakeWeb(pages));
        let command = SkillsCommand::Search {
            query: vec!["pdf".into()],
            limit: 10,
        };
        let found = ran(&hub, Path::new("."), command, true).await;
        found.result.unwrap();
        assert!(
            found.out.contains("o/r") && found.out.contains('7'),
            "{}",
            found.out
        );
        assert!(!found.out.contains('\u{1b}'), "{:?}", found.out);
        assert!(
            found
                .out
                .contains("flowagent skills install anthropics/skills pdf"),
            "{}",
            found.out
        );
    }
}
