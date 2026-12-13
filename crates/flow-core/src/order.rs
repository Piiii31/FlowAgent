use std::collections::{HashMap, HashSet};

use crate::model::Graph;

/// The nodes that could not be ordered because they depend on each other.
#[derive(Debug, PartialEq, thiserror::Error)]
#[error("these nodes form a cycle: {}", .0.join(", "))]
pub struct Cycle(pub Vec<String>);

/// Groups nodes into steps: everything in one step can run at the same time.
/// Edges to unknown nodes are ignored here; `validate` reports them.
pub fn layers(graph: &Graph) -> Result<Vec<Vec<String>>, Cycle> {
    let mut seen = HashSet::new();
    let mut waiting: Vec<&str> = graph
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .filter(|id| seen.insert(*id))
        .collect();

    let mut blockers: HashMap<&str, usize> = waiting.iter().map(|id| (*id, 0)).collect();
    let edges: Vec<_> = graph
        .edges
        .iter()
        .filter(|e| seen.contains(e.from.as_str()) && seen.contains(e.to.as_str()))
        .collect();
    for edge in &edges {
        *blockers.entry(&edge.to).or_default() += 1;
    }

    let mut layers = Vec::new();
    while !waiting.is_empty() {
        let (ready, blocked): (Vec<&str>, Vec<&str>) =
            waiting.iter().partition(|id| blockers[**id] == 0);
        if ready.is_empty() {
            return Err(Cycle(blocked.into_iter().map(String::from).collect()));
        }
        for edge in edges.iter().filter(|e| ready.contains(&e.from.as_str())) {
            *blockers.entry(&edge.to).or_default() -= 1;
        }
        layers.push(ready.into_iter().map(String::from).collect());
        waiting = blocked;
    }
    Ok(layers)
}
