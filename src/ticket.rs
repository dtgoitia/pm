//! One ticket: its frontmatter, fields and status.

use std::fmt;
use std::path::{Path, PathBuf};
use yaml_rust2::{Yaml, YamlLoader};

/// The fields a ticket's frontmatter must contain, besides `type: ticket`.
pub const REQUIRED_FIELDS: [&str; 4] = ["created_at", "id", "project", "status"];

/// The fixed set of ticket statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idea,
    Clarifying,
    Ready,
    ReadyButBlocked,
    InProgress,
    Done,
    Deprecated,
}

impl Status {
    /// Parses a status as written in a frontmatter (snake_case).
    pub fn parse(value: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|s| s.as_str() == value)
    }

    pub const ALL: [Status; 7] = [
        Status::Idea,
        Status::Clarifying,
        Status::Ready,
        Status::ReadyButBlocked,
        Status::InProgress,
        Status::Done,
        Status::Deprecated,
    ];

    /// The status as written in a frontmatter.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Idea => "idea",
            Status::Clarifying => "clarifying",
            Status::Ready => "ready",
            Status::ReadyButBlocked => "ready_but_blocked",
            Status::InProgress => "in_progress",
            Status::Done => "done",
            Status::Deprecated => "deprecated",
        }
    }

    /// `done` and `deprecated` count as completed.
    pub fn is_completed(self) -> bool {
        matches!(self, Status::Done | Status::Deprecated)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A file that is a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// Relative to the root directory.
    pub path: PathBuf,
    pub id: String,
    pub title: Option<String>,
    pub project: String,
    pub created_at: String,
    /// The raw value when it isn't a known status.
    pub status: Result<Status, String>,
    pub blocks: Vec<String>,
    pub blocked_by: Vec<String>,
    pub supersedes: Vec<String>,
    pub superseded_by: Vec<String>,
    pub related_to: Vec<String>,
}

impl Ticket {
    /// False when the status is unknown.
    pub fn is_completed(&self) -> bool {
        self.status.as_ref().is_ok_and(|s| s.is_completed())
    }
}

/// A file with `type: ticket` missing some required field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partial {
    pub path: PathBuf,
    pub id: Option<String>,
    pub missing: Vec<&'static str>,
}

/// A file whose frontmatter can't be parsed but contains `type: ticket`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unparseable {
    pub path: PathBuf,
    pub error: String,
}

/// What one markdown file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Classified {
    NotATicket,
    Ticket(Ticket),
    Partial(Partial),
    Unparseable(Unparseable),
}

/// The frontmatter of a file's text.
enum Frontmatter<'a> {
    None,
    /// An opening `---` without a closing line.
    Unterminated(&'a str),
    Text(&'a str),
}

/// A frontmatter opens with a first line `---` and closes with a later line `---` or `...`.
fn frontmatter(text: &str) -> Frontmatter<'_> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(first_end) = text.find('\n') else {
        return Frontmatter::None;
    };
    if text[..first_end].trim_end() != "---" {
        return Frontmatter::None;
    }
    let body = &text[first_end + 1..];
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let trimmed = line.trim_end();
        if trimmed == "---" || trimmed == "..." {
            return Frontmatter::Text(&body[..offset]);
        }
        offset += line.len();
    }
    Frontmatter::Unterminated(body)
}

/// Whether a raw frontmatter has a line `type: ticket` (quotes tolerated).
fn mentions_type_ticket(raw: &str) -> bool {
    raw.lines().any(|line| {
        let Some(value) = line.trim().strip_prefix("type:") else {
            return false;
        };
        let value = value.trim();
        matches!(value, "ticket" | "\"ticket\"" | "'ticket'")
    })
}

/// A scalar as a string; `None` for null, empty or non-scalar values.
fn scalar(value: &Yaml) -> Option<String> {
    let s = match value {
        Yaml::String(s) | Yaml::Real(s) => s.clone(),
        Yaml::Integer(i) => i.to_string(),
        Yaml::Boolean(b) => b.to_string(),
        _ => return None,
    };
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// A relationship field: a list of IDs, or a single ID; empty when absent or null.
fn ids(value: &Yaml) -> Vec<String> {
    match value {
        Yaml::Array(items) => items.iter().filter_map(scalar).collect(),
        other => scalar(other).into_iter().collect(),
    }
}

/// Classifies a markdown file from its text; `path` is relative to the root directory.
pub fn classify(path: &Path, text: &str) -> Classified {
    let unparseable = |raw: &str, error: String| {
        if mentions_type_ticket(raw) {
            Classified::Unparseable(Unparseable {
                path: path.to_path_buf(),
                error,
            })
        } else {
            Classified::NotATicket
        }
    };
    let raw = match frontmatter(text) {
        Frontmatter::None => return Classified::NotATicket,
        Frontmatter::Unterminated(raw) => {
            return unparseable(raw, "the frontmatter has no closing `---`".to_string());
        }
        Frontmatter::Text(raw) => raw,
    };
    let doc = match YamlLoader::load_from_str(raw) {
        Ok(docs) => docs.into_iter().next().unwrap_or(Yaml::Null),
        Err(e) => return unparseable(raw, e.to_string()),
    };
    if !doc.is_hash() {
        return unparseable(raw, "the frontmatter isn't a mapping".to_string());
    }
    if scalar(&doc["type"]).as_deref() != Some("ticket") {
        return Classified::NotATicket;
    }
    let field = |name: &str| scalar(&doc[name]);
    let missing: Vec<&'static str> = REQUIRED_FIELDS
        .into_iter()
        .filter(|name| field(name).is_none())
        .collect();
    if !missing.is_empty() {
        return Classified::Partial(Partial {
            path: path.to_path_buf(),
            id: field("id"),
            missing,
        });
    }
    let status = field("status").unwrap_or_default();
    Classified::Ticket(Ticket {
        path: path.to_path_buf(),
        id: field("id").unwrap_or_default(),
        title: field("title"),
        project: field("project").unwrap_or_default(),
        created_at: field("created_at").unwrap_or_default(),
        status: Status::parse(&status).ok_or(status),
        blocks: ids(&doc["blocks"]),
        blocked_by: ids(&doc["blocked_by"]),
        supersedes: ids(&doc["supersedes"]),
        superseded_by: ids(&doc["superseded_by"]),
        related_to: ids(&doc["related_to"]),
    })
}
