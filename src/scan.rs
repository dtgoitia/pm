//! Finding and reading the tickets under the root directory.

use crate::ticket::{Classified, Partial, Ticket, Unparseable, classify};
use std::fs;
use std::io;
use std::path::Path;
use walkdir::WalkDir;

/// Everything found under the root directory, each list sorted by path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    pub tickets: Vec<Ticket>,
    pub partial: Vec<Partial>,
    pub unparseable: Vec<Unparseable>,
}

/// Walks the whole tree under `root` and classifies every markdown file. Never writes.
pub fn scan(root: &Path) -> io::Result<Scan> {
    let mut scan = Scan::default();
    for entry in WalkDir::new(root) {
        let entry = entry?;
        if !entry.file_type().is_file() || !is_markdown(entry.path()) {
            continue;
        }
        let bytes = fs::read(entry.path())?;
        let text = String::from_utf8_lossy(&bytes);
        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        match classify(rel, &text) {
            Classified::NotATicket => {}
            Classified::Ticket(t) => scan.tickets.push(t),
            Classified::Partial(p) => scan.partial.push(p),
            Classified::Unparseable(u) => scan.unparseable.push(u),
        }
    }
    scan.tickets.sort_by(|a, b| a.path.cmp(&b.path));
    scan.partial.sort_by(|a, b| a.path.cmp(&b.path));
    scan.unparseable.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(scan)
}

/// Files with extension `md` or `markdown`, in any case.
fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}
