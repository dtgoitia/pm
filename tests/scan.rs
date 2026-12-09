use pm::ticket::{Classified, Status, Ticket, classify};
use std::path::Path;

fn ticket(text: &str) -> Ticket {
    match classify(Path::new("t.md"), text) {
        Classified::Ticket(t) => t,
        other => panic!("not a ticket: {other:?}"),
    }
}

const FULL: &str = "---
type: ticket
id: T-1
project: pm
created_at: 2026-11-20T07:44:59+01:00
status: ready
title: First ticket
---

# Body
";

#[test]
fn f_0002_1_file_with_type_ticket_and_required_fields_is_a_ticket() {
    let t = ticket(FULL);
    assert_eq!(t.id, "T-1");
    assert_eq!(t.project, "pm");
    assert_eq!(t.created_at, "2026-11-20T07:44:59+01:00");
    assert_eq!(t.path, Path::new("t.md"));
}

#[test]
fn f_0002_1_file_without_frontmatter_is_not_a_ticket() {
    let text = "# type: ticket\n\nid: T-1\n";
    assert_eq!(classify(Path::new("t.md"), text), Classified::NotATicket);
}

#[test]
fn f_0002_1_frontmatter_without_type_ticket_is_not_a_ticket() {
    for ty in ["type: note", "type: feature", "kind: ticket"] {
        let text = FULL.replace("type: ticket", ty);
        assert_eq!(
            classify(Path::new("t.md"), &text),
            Classified::NotATicket,
            "{ty}"
        );
    }
    let text = FULL.replace("type: ticket\n", "");
    assert_eq!(classify(Path::new("t.md"), &text), Classified::NotATicket);
}

#[test]
fn f_0002_1_type_ticket_missing_a_required_field_is_not_a_ticket() {
    for field in ["id", "project", "created_at", "status"] {
        let text: String = FULL
            .lines()
            .filter(|l| !l.starts_with(&format!("{field}:")))
            .map(|l| format!("{l}\n"))
            .collect();
        match classify(Path::new("t.md"), &text) {
            Classified::Partial(p) => assert_eq!(p.missing, vec![field]),
            other => panic!("{field}: {other:?}"),
        }
    }
}

#[test]
fn f_0002_1_empty_required_field_counts_as_missing() {
    let text = FULL.replace("project: pm", "project:");
    assert!(matches!(
        classify(Path::new("t.md"), &text),
        Classified::Partial(_)
    ));
}

#[test]
fn f_0002_2_title_comes_from_frontmatter() {
    assert_eq!(ticket(FULL).title.as_deref(), Some("First ticket"));
}

#[test]
fn f_0002_2_title_is_optional() {
    let text = FULL.replace("title: First ticket\n", "");
    assert_eq!(ticket(&text).title, None);
}

#[test]
fn f_0002_9_status_comes_from_frontmatter() {
    for (raw, status) in [
        ("idea", Status::Idea),
        ("clarifying", Status::Clarifying),
        ("ready", Status::Ready),
        ("ready_but_blocked", Status::ReadyButBlocked),
        ("in_progress", Status::InProgress),
        ("done", Status::Done),
        ("deprecated", Status::Deprecated),
    ] {
        let text = FULL.replace("status: ready", &format!("status: {raw}"));
        assert_eq!(ticket(&text).status, Ok(status), "{raw}");
    }
}

#[test]
fn f_0002_9_unknown_status_is_kept_raw() {
    let text = FULL.replace("status: ready", "status: cancelled");
    assert_eq!(ticket(&text).status, Err("cancelled".to_string()));
}

#[test]
fn f_0002_10_done_and_deprecated_are_completed() {
    for raw in ["done", "deprecated"] {
        let text = FULL.replace("status: ready", &format!("status: {raw}"));
        assert!(ticket(&text).is_completed(), "{raw}");
    }
}

#[test]
fn f_0002_10_other_statuses_are_not_completed() {
    for raw in [
        "idea",
        "clarifying",
        "ready",
        "ready_but_blocked",
        "in_progress",
        "cancelled",
    ] {
        let text = FULL.replace("status: ready", &format!("status: {raw}"));
        assert!(!ticket(&text).is_completed(), "{raw}");
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn with_id(id: &str) -> String {
    FULL.replace("id: T-1", &format!("id: {id}"))
}

#[test]
fn f_0002_4_tickets_are_found_in_any_subdirectory() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "top.md", &with_id("A"));
    write(dir.path(), "p1/one.md", &with_id("B"));
    write(dir.path(), "p2/deep/er/two.md", &with_id("C"));
    write(dir.path(), ".hidden/three.md", &with_id("D"));
    write(dir.path(), "p1/note.md", "# just a note\n");

    let scan = pm::scan::scan(dir.path()).unwrap();
    let found: Vec<(&str, &Path)> = scan
        .tickets
        .iter()
        .map(|t| (t.id.as_str(), t.path.as_path()))
        .collect();
    assert_eq!(
        found,
        vec![
            ("D", Path::new(".hidden/three.md")),
            ("B", Path::new("p1/one.md")),
            ("C", Path::new("p2/deep/er/two.md")),
            ("A", Path::new("top.md")),
        ]
    );
}

#[test]
fn f_0002_1_only_markdown_files_are_tickets() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &with_id("A"));
    write(dir.path(), "b.MARKDOWN", &with_id("B"));
    write(dir.path(), "c.txt", &with_id("C"));
    write(dir.path(), "d.yaml", &with_id("D"));
    write(dir.path(), "e", &with_id("E"));

    let scan = pm::scan::scan(dir.path()).unwrap();
    let ids: Vec<&str> = scan.tickets.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["A", "B"]);
}

fn pairs(list: &[(&str, &str)]) -> std::collections::BTreeSet<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn related(id: &str, project: &str, fields: &str) -> Ticket {
    let text = FULL
        .replace("id: T-1", &format!("id: {id}"))
        .replace("project: pm", &format!("project: {project}"))
        .replace("title: First ticket", fields);
    ticket(&text)
}

#[test]
fn f_0002_5_dependency_recorded_from_blocks_and_blocked_by() {
    let tickets = [
        related("A", "pm", "blocks: [B, C]"),
        related("B", "pm", ""),
        related("C", "pm", ""),
        related("D", "pm", "blocked_by: [A, B]"),
    ];
    let graph = pm::graph::Graph::new(&tickets);
    assert_eq!(
        *graph.dependencies(),
        pairs(&[("A", "B"), ("A", "C"), ("A", "D"), ("B", "D")])
    );
}

#[test]
fn f_0002_5_single_id_and_unknown_ids_are_recorded() {
    let tickets = [related("A", "pm", "blocks: B\nblocked_by:\n  - Z")];
    let graph = pm::graph::Graph::new(&tickets);
    assert_eq!(*graph.dependencies(), pairs(&[("A", "B"), ("Z", "A")]));
}

#[test]
fn f_0002_6_replacement_recorded_from_supersedes_and_superseded_by() {
    let tickets = [
        related("A", "pm", "supersedes: [B]"),
        related("B", "pm", "superseded_by: [A]"),
        related("C", "pm", "superseded_by: [D]"),
        related("D", "pm", ""),
    ];
    let graph = pm::graph::Graph::new(&tickets);
    assert_eq!(*graph.replacements(), pairs(&[("A", "B"), ("D", "C")]));
    assert!(graph.dependencies().is_empty());
}

#[test]
fn f_0002_7_link_recorded_from_related_to() {
    let tickets = [
        related("B", "pm", "related_to: [A, C]"),
        related("A", "pm", "related_to: [B]"),
        related("C", "pm", ""),
    ];
    let graph = pm::graph::Graph::new(&tickets);
    assert_eq!(*graph.links(), pairs(&[("A", "B"), ("B", "C")]));
    assert!(graph.dependencies().is_empty());
    assert!(graph.replacements().is_empty());
}

#[test]
fn f_0002_8_relationships_across_projects_are_recorded() {
    let tickets = [
        related(
            "A",
            "alpha",
            "blocks: [B]\nsupersedes: [C]\nrelated_to: [D]",
        ),
        related("B", "beta", "blocked_by: [A]"),
        related("C", "gamma", "superseded_by: [A]"),
        related("D", "delta", "related_to: [A]"),
    ];
    let graph = pm::graph::Graph::new(&tickets);
    assert_eq!(*graph.dependencies(), pairs(&[("A", "B")]));
    assert_eq!(*graph.replacements(), pairs(&[("A", "C")]));
    assert_eq!(*graph.links(), pairs(&[("A", "D")]));
}
