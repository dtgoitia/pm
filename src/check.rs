//! Integrity problems in the tickets under the root directory.

use crate::graph::Graph;
use crate::scan::Scan;
use crate::ticket::Ticket;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::path::PathBuf;

/// One integrity problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The files involved, relative to the root directory.
    pub files: Vec<PathBuf>,
    /// The ticket ID, when known.
    pub id: Option<String>,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let files: Vec<String> = self.files.iter().map(|p| p.display().to_string()).collect();
        write!(f, "{}: ", files.join(", "))?;
        if let Some(id) = &self.id {
            write!(f, "{id}: ")?;
        }
        f.write_str(&self.message)
    }
}

impl Problem {
    fn new(files: Vec<PathBuf>, id: Option<&str>, message: impl Into<String>) -> Problem {
        Problem {
            files,
            id: id.map(str::to_string),
            message: message.into(),
        }
    }

    fn about(ticket: &Ticket, message: impl Into<String>) -> Problem {
        Problem::new(vec![ticket.path.clone()], Some(&ticket.id), message)
    }
}

/// Every integrity problem in `scan`, sorted by first file, then message.
pub fn check(scan: &Scan) -> Vec<Problem> {
    let mut problems = Vec::new();
    for p in &scan.partial {
        problems.push(Problem::new(
            vec![p.path.clone()],
            p.id.as_deref(),
            format!("partial ticket: missing {}", p.missing.join(", ")),
        ));
    }
    for u in &scan.unparseable {
        let error = u.error.split_whitespace().collect::<Vec<_>>().join(" ");
        problems.push(Problem::new(
            vec![u.path.clone()],
            None,
            format!("frontmatter can't be parsed: {error}"),
        ));
    }
    for t in &scan.tickets {
        if let Err(raw) = &t.status {
            problems.push(Problem::about(t, format!("unknown status '{raw}'")));
        }
    }
    let ids = by_id(&scan.tickets);
    for t in &scan.tickets {
        relationship_problems(t, &ids, &mut problems);
    }
    let graph = Graph::new(&scan.tickets);
    for (kind, edges) in [
        ("dependency", graph.dependencies()),
        ("supersession", graph.replacements()),
    ] {
        for component in cycles(edges) {
            let mut files: Vec<PathBuf> = component
                .iter()
                .flat_map(|id| ids.get(id.as_str()).into_iter().flatten())
                .map(|t| t.path.clone())
                .collect();
            files.sort();
            let path = cycle_path(&component, edges);
            problems.push(Problem::new(
                files,
                None,
                format!(
                    "{kind} cycle among {}: {}",
                    component.iter().cloned().collect::<Vec<_>>().join(", "),
                    path.join(" → ")
                ),
            ));
        }
    }
    for (id, tickets) in ids {
        if tickets.len() > 1 {
            problems.push(Problem::new(
                tickets.iter().map(|t| t.path.clone()).collect(),
                Some(id),
                format!("duplicate ID, used by {} tickets", tickets.len()),
            ));
        }
    }
    problems.sort_by(|a, b| (a.files.first(), &a.message).cmp(&(b.files.first(), &b.message)));
    problems
}

/// A ticket's relationship fields, by name.
fn fields(t: &Ticket) -> [(&'static str, &[String]); 5] {
    [
        ("blocks", &t.blocks),
        ("blocked_by", &t.blocked_by),
        ("supersedes", &t.supersedes),
        ("superseded_by", &t.superseded_by),
        ("related_to", &t.related_to),
    ]
}

/// The field on the other ticket that must mirror `field`, if any.
fn mirror(field: &str) -> Option<&'static str> {
    match field {
        "blocks" => Some("blocked_by"),
        "blocked_by" => Some("blocks"),
        "supersedes" => Some("superseded_by"),
        "superseded_by" => Some("supersedes"),
        _ => None,
    }
}

/// Self-references, unknown IDs and mismatched pairs in one ticket's relationship fields.
fn relationship_problems(
    t: &Ticket,
    ids: &BTreeMap<&str, Vec<&Ticket>>,
    problems: &mut Vec<Problem>,
) {
    for (field, entries) in fields(t) {
        for other in entries {
            if *other == t.id {
                problems.push(Problem::about(t, format!("lists itself in {field}")));
                continue;
            }
            let Some(others) = ids.get(other.as_str()) else {
                problems.push(Problem::about(
                    t,
                    format!("{field} lists unknown ticket {other}"),
                ));
                continue;
            };
            let Some(mirror) = mirror(field) else {
                continue;
            };
            let mirrored = others.iter().any(|o| {
                fields(o)
                    .iter()
                    .any(|(name, list)| *name == mirror && list.contains(&t.id))
            });
            if !mirrored {
                let mut files = vec![t.path.clone()];
                files.extend(others.iter().map(|o| o.path.clone()));
                problems.push(Problem::new(
                    files,
                    Some(&t.id),
                    format!(
                        "{field} {other} but {other} doesn't list {} in {mirror}",
                        t.id
                    ),
                ));
            }
        }
    }
}

/// The tickets with each ID, in path order.
fn by_id(tickets: &[Ticket]) -> BTreeMap<&str, Vec<&Ticket>> {
    let mut map: BTreeMap<&str, Vec<&Ticket>> = BTreeMap::new();
    for t in tickets {
        map.entry(t.id.as_str()).or_default().push(t);
    }
    map
}

/// The strongly connected components of more than one node (Tarjan); self-loops are ignored.
fn cycles(edges: &BTreeSet<(String, String)>) -> Vec<BTreeSet<String>> {
    struct Tarjan<'a> {
        next: BTreeMap<&'a str, Vec<&'a str>>,
        index: BTreeMap<&'a str, usize>,
        low: BTreeMap<&'a str, usize>,
        stack: Vec<&'a str>,
        on_stack: BTreeSet<&'a str>,
        components: Vec<BTreeSet<String>>,
    }

    impl<'a> Tarjan<'a> {
        fn visit(&mut self, v: &'a str) {
            let i = self.index.len();
            self.index.insert(v, i);
            self.low.insert(v, i);
            self.stack.push(v);
            self.on_stack.insert(v);
            for w in self.next.get(v).cloned().unwrap_or_default() {
                if !self.index.contains_key(w) {
                    self.visit(w);
                    let low = self.low[v].min(self.low[w]);
                    self.low.insert(v, low);
                } else if self.on_stack.contains(w) {
                    let low = self.low[v].min(self.index[w]);
                    self.low.insert(v, low);
                }
            }
            if self.low[v] == self.index[v] {
                let mut component = BTreeSet::new();
                while let Some(w) = self.stack.pop() {
                    self.on_stack.remove(w);
                    component.insert(w.to_string());
                    if w == v {
                        break;
                    }
                }
                if component.len() > 1 {
                    self.components.push(component);
                }
            }
        }
    }

    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (from, to) in edges {
        if from != to {
            next.entry(from.as_str()).or_default().push(to.as_str());
        }
    }
    let nodes: Vec<&str> = next.keys().copied().collect();
    let mut tarjan = Tarjan {
        next,
        index: BTreeMap::new(),
        low: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        components: Vec::new(),
    };
    for v in nodes {
        if !tarjan.index.contains_key(v) {
            tarjan.visit(v);
        }
    }
    tarjan.components.sort();
    tarjan.components
}

/// A shortest cycle through the component's smallest ID, as `[A, B, …, A]`.
fn cycle_path(component: &BTreeSet<String>, edges: &BTreeSet<(String, String)>) -> Vec<String> {
    let start = component.first().expect("a component has nodes").clone();
    let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = VecDeque::from([start.as_str()]);
    while let Some(v) = queue.pop_front() {
        for (_, w) in edges
            .iter()
            .filter(|(from, to)| from == v && from != to && component.contains(to))
        {
            if *w == start {
                let mut middle = Vec::new();
                let mut at = v;
                while at != start {
                    middle.push(at.to_string());
                    at = parent[at];
                }
                middle.reverse();
                let mut path = vec![start.clone()];
                path.extend(middle);
                path.push(start.clone());
                return path;
            }
            if !parent.contains_key(w.as_str()) {
                parent.insert(w.as_str(), v);
                queue.push_back(w.as_str());
            }
        }
    }
    component.iter().cloned().collect()
}
