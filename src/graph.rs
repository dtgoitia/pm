//! The relationships between tickets, by ID, across projects.

use crate::ticket::Ticket;
use std::collections::BTreeSet;

/// Every relationship the tickets' frontmatter records.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Graph {
    dependencies: BTreeSet<(String, String)>,
    replacements: BTreeSet<(String, String)>,
    links: BTreeSet<(String, String)>,
}

impl Graph {
    pub fn new(tickets: &[Ticket]) -> Graph {
        let mut graph = Graph::default();
        for t in tickets {
            let id = &t.id;
            for other in &t.blocks {
                graph.dependencies.insert((id.clone(), other.clone()));
            }
            for other in &t.blocked_by {
                graph.dependencies.insert((other.clone(), id.clone()));
            }
            for other in &t.supersedes {
                graph.replacements.insert((id.clone(), other.clone()));
            }
            for other in &t.superseded_by {
                graph.replacements.insert((other.clone(), id.clone()));
            }
            for other in &t.related_to {
                let pair = if id <= other {
                    (id.clone(), other.clone())
                } else {
                    (other.clone(), id.clone())
                };
                graph.links.insert(pair);
            }
        }
        graph
    }

    /// `(blocker, blocked)` from every `blocks` and `blocked_by` entry.
    pub fn dependencies(&self) -> &BTreeSet<(String, String)> {
        &self.dependencies
    }

    /// `(replacer, replaced)` from every `supersedes` and `superseded_by` entry.
    pub fn replacements(&self) -> &BTreeSet<(String, String)> {
        &self.replacements
    }

    /// Every `related_to` entry as an unordered pair, smaller ID first.
    pub fn links(&self) -> &BTreeSet<(String, String)> {
        &self.links
    }
}
