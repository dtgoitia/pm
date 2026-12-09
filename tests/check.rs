//! `pm check`, run as a binary against ticket trees on disk.

use std::path::Path;

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A complete ticket; `extra` adds frontmatter lines.
fn ticket(id: &str, extra: &str) -> String {
    format!(
        "---\ntype: ticket\nid: {id}\nproject: pm\ncreated_at: 2026-11-20T07:44:59+01:00\nstatus: ready\n{extra}\n---\n\n# {id}\n"
    )
}

struct Run {
    code: i32,
    lines: Vec<String>,
}

/// Runs `pm check` with `PM_ROOT_DIR` set to `root`.
fn run(root: &Path) -> Run {
    let output = assert_cmd::cargo_bin_cmd!("pm")
        .arg("check")
        .env("PM_ROOT_DIR", root)
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap(),
        lines: String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect(),
    }
}

/// The single line containing `needle`.
fn line_with<'a>(run: &'a Run, needle: &str) -> &'a str {
    let found: Vec<&String> = run.lines.iter().filter(|l| l.contains(needle)).collect();
    assert_eq!(found.len(), 1, "lines with {needle:?}: {:?}", run.lines);
    found[0]
}

#[test]
fn f_0002_11_checks_the_tickets_in_pm_root_dir() {
    let base = tempfile::tempdir().unwrap();
    write(
        base.path(),
        "root/p/a.md",
        &ticket("A", "").replace("status: ready", "status: nope"),
    );
    write(
        base.path(),
        "outside/b.md",
        &ticket("B", "").replace("status: ready", "status: nope"),
    );
    let run = run(&base.path().join("root"));
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    line_with(&run, "p/a.md");
}

#[test]
fn f_0002_11_checks_the_current_directory_without_pm_root_dir() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", "---\ntype: ticket\nid: A\n---\n");
    let output = assert_cmd::cargo_bin_cmd!("pm")
        .arg("check")
        .env_remove("PM_ROOT_DIR")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stdout).unwrap().contains("a.md"));
}

#[test]
fn f_0002_12_each_problem_on_its_own_line_with_files_id_and_what_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "x/a.md",
        "---\ntype: ticket\nid: A\nstatus: ready\n---\n",
    );
    write(
        dir.path(),
        "y/b.md",
        &ticket("B", "").replace("status: ready", "status: nope"),
    );
    write(dir.path(), "y/c1.md", &ticket("C", ""));
    write(dir.path(), "z/c2.md", &ticket("C", ""));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 3, "{:?}", run.lines);

    let a = line_with(&run, "x/a.md");
    assert!(a.contains("A") && a.contains("partial ticket"), "{a}");
    let b = line_with(&run, "y/b.md");
    assert!(b.contains("B") && b.contains("unknown status"), "{b}");
    let c = line_with(&run, "y/c1.md");
    assert!(
        c.contains("z/c2.md") && c.contains("C") && c.contains("duplicate"),
        "{c}"
    );
}

#[test]
fn f_0002_12_problem_without_known_id_still_names_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", "---\ntype: ticket\nproject: pm\n---\n");
    let run = run(dir.path());
    assert!(line_with(&run, "a.md").contains("partial ticket"));
}

#[test]
fn f_0002_13_exits_0_without_problems() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "blocks: [B]"));
    write(dir.path(), "b.md", &ticket("B", "blocked_by: [A]"));
    write(dir.path(), "note.md", "# not a ticket\n");
    let run = run(dir.path());
    assert_eq!((run.code, run.lines.len()), (0, 0), "{:?}", run.lines);
}

#[test]
fn f_0002_13_exits_non_zero_with_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        &ticket("A", "").replace("status: ready", "status: nope"),
    );
    assert_ne!(run(dir.path()).code, 0);
}

#[test]
fn f_0002_21_partial_ticket_is_reported() {
    for field in ["id", "created_at", "project", "status"] {
        let dir = tempfile::tempdir().unwrap();
        let text: String = ticket("A", "")
            .lines()
            .filter(|l| !l.starts_with(&format!("{field}:")))
            .map(|l| format!("{l}\n"))
            .collect();
        write(dir.path(), "a.md", &text);
        let run = run(dir.path());
        assert_eq!(run.code, 1, "{field}");
        let line = line_with(&run, "a.md");
        assert!(
            line.contains("partial ticket") && line.contains(field),
            "{line}"
        );
    }
}

#[test]
fn f_0002_22_duplicate_ids_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "p1/a.md", &ticket("A", ""));
    write(
        dir.path(),
        "p2/a.md",
        &ticket("A", "").replace("project: pm", "project: other"),
    );
    write(dir.path(), "p3/a.md", &ticket("A", ""));
    write(dir.path(), "b.md", &ticket("B", ""));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    let line = line_with(&run, "duplicate");
    for file in ["p1/a.md", "p2/a.md", "p3/a.md"] {
        assert!(line.contains(file), "{line}");
    }
    assert!(
        !line.contains("b.md:") && !line.contains(", b.md"),
        "{line}"
    );
}

#[test]
fn f_0002_23_unknown_status_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        &ticket("A", "").replace("status: ready", "status: cancelled"),
    );
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    let line = line_with(&run, "a.md");
    assert!(
        line.contains("A") && line.contains("unknown status") && line.contains("cancelled"),
        "{line}"
    );
}

#[test]
fn f_0002_23_known_statuses_are_not_reported() {
    let dir = tempfile::tempdir().unwrap();
    for s in [
        "idea",
        "clarifying",
        "ready",
        "ready_but_blocked",
        "in_progress",
        "done",
        "deprecated",
    ] {
        write(
            dir.path(),
            &format!("{s}.md"),
            &ticket(s, "").replace("status: ready\n", &format!("status: {s}\n")),
        );
    }
    let run = run(dir.path());
    assert_eq!((run.code, run.lines.len()), (0, 0), "{:?}", run.lines);
}

#[test]
fn f_0002_24_unparseable_frontmatter_with_type_ticket_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "bad.md",
        "---\ntype: ticket\nid: [A\nstatus: ready\n---\n",
    );
    write(dir.path(), "open.md", "---\ntype: ticket\nid: B\n");
    write(dir.path(), "other.md", "---\ntype: note\nid: [A\n---\n");
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 2, "{:?}", run.lines);
    assert!(line_with(&run, "bad.md").contains("can't be parsed"));
    assert!(line_with(&run, "open.md").contains("can't be parsed"));
}

#[test]
fn f_0002_15_blocks_without_blocked_by_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "blocks: [B]"));
    write(dir.path(), "b.md", &ticket("B", ""));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(
        line.contains("a.md") && line.contains("b.md") && line.contains("blocked_by"),
        "{line}"
    );
}

#[test]
fn f_0002_15_blocked_by_without_blocks_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", ""));
    write(dir.path(), "b.md", &ticket("B", "blocked_by: [A]"));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(
        line.contains("a.md") && line.contains("b.md") && line.contains("blocks"),
        "{line}"
    );
}

#[test]
fn f_0002_15_matching_pair_across_projects_is_not_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "p1/a.md", &ticket("A", "blocks: [B]"));
    write(
        dir.path(),
        "p2/b.md",
        &ticket("B", "blocked_by: [A]").replace("project: pm", "project: other"),
    );
    let run = run(dir.path());
    assert_eq!((run.code, run.lines.len()), (0, 0), "{:?}", run.lines);
}

#[test]
fn f_0002_16_supersedes_without_superseded_by_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "supersedes: [B]"));
    write(dir.path(), "b.md", &ticket("B", ""));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(
        line.contains("a.md") && line.contains("b.md") && line.contains("superseded_by"),
        "{line}"
    );
}

#[test]
fn f_0002_16_superseded_by_without_supersedes_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", ""));
    write(dir.path(), "b.md", &ticket("B", "superseded_by: [A]"));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(
        line.contains("a.md") && line.contains("b.md") && line.contains("supersedes"),
        "{line}"
    );
}

#[test]
fn f_0002_16_matching_supersession_is_not_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "supersedes: [B]"));
    write(dir.path(), "b.md", &ticket("B", "superseded_by: [A]"));
    let run = run(dir.path());
    assert_eq!((run.code, run.lines.len()), (0, 0), "{:?}", run.lines);
}

#[test]
fn f_0002_17_unknown_id_in_any_relationship_field_is_reported() {
    for field in [
        "blocks",
        "blocked_by",
        "supersedes",
        "superseded_by",
        "related_to",
    ] {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a.md",
            &ticket("A", &format!("{field}: [GHOST]")),
        );
        let run = run(dir.path());
        assert_eq!(run.code, 1, "{field}");
        assert_eq!(run.lines.len(), 1, "{field}: {:?}", run.lines);
        let line = &run.lines[0];
        assert!(
            line.contains("a.md") && line.contains("GHOST") && line.contains(field),
            "{line}"
        );
    }
}

#[test]
fn f_0002_17_related_to_a_known_ticket_is_not_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "related_to: [B]"));
    write(dir.path(), "b.md", &ticket("B", ""));
    let run = run(dir.path());
    assert_eq!((run.code, run.lines.len()), (0, 0), "{:?}", run.lines);
}

#[test]
fn f_0002_20_self_reference_in_any_relationship_field_is_reported() {
    for field in [
        "blocks",
        "blocked_by",
        "supersedes",
        "superseded_by",
        "related_to",
    ] {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.md", &ticket("A", &format!("{field}: [A]")));
        let run = run(dir.path());
        assert_eq!(run.code, 1, "{field}");
        assert_eq!(run.lines.len(), 1, "{field}: {:?}", run.lines);
        let line = &run.lines[0];
        assert!(
            line.contains("a.md") && line.contains("itself") && line.contains(field),
            "{line}"
        );
    }
}

#[test]
fn f_0002_18_dependency_cycle_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        &ticket("A", "blocks: [B]\nblocked_by: [C]"),
    );
    write(
        dir.path(),
        "b.md",
        &ticket("B", "blocks: [C]\nblocked_by: [A]"),
    );
    write(
        dir.path(),
        "c.md",
        &ticket("C", "blocks: [A]\nblocked_by: [B]"),
    );
    write(dir.path(), "d.md", &ticket("D", "blocks: [E]"));
    write(dir.path(), "e.md", &ticket("E", "blocked_by: [D]"));
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(line.contains("dependency cycle"), "{line}");
    for name in ["a.md", "b.md", "c.md", "A", "B", "C"] {
        assert!(line.contains(name), "{name}: {line}");
    }
    assert!(!line.contains("d.md") && !line.contains("E"), "{line}");
}

#[test]
fn f_0002_19_supersession_cycle_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        &ticket("A", "supersedes: [B]\nsuperseded_by: [B]"),
    );
    write(
        dir.path(),
        "b.md",
        &ticket("B", "supersedes: [A]\nsuperseded_by: [A]"),
    );
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(line.contains("supersession cycle"), "{line}");
    for name in ["a.md", "b.md", "A", "B"] {
        assert!(line.contains(name), "{name}: {line}");
    }
}

#[test]
fn f_0002_19_related_to_never_forms_a_cycle() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "related_to: [B]"));
    write(dir.path(), "b.md", &ticket("B", "related_to: [A]"));
    let run = run(dir.path());
    assert_eq!((run.code, run.lines.len()), (0, 0), "{:?}", run.lines);
}

/// Every file under `root` with its contents and modification time.
fn snapshot(root: &Path) -> Vec<(std::path::PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut files = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = std::fs::metadata(&path).unwrap();
            if meta.is_dir() {
                dirs.push(path);
            } else {
                files.push((
                    path.clone(),
                    std::fs::read(&path).unwrap(),
                    meta.modified().unwrap(),
                ));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn f_0002_14_check_never_modifies_any_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "partial.md", "---\ntype: ticket\nid: P\n---\n");
    write(root, "bad.md", "---\ntype: ticket\nid: [X\n---\n");
    write(
        root,
        "status.md",
        &ticket("S", "").replace("status: ready", "status: nope"),
    );
    write(root, "dup1.md", &ticket("D", ""));
    write(root, "dup2.md", &ticket("D", ""));
    write(root, "self.md", &ticket("SELF", "blocks: [SELF]"));
    write(root, "ghost.md", &ticket("G", "related_to: [GHOST]"));
    write(
        root,
        "mismatch.md",
        &ticket("M", "blocks: [S]\nsupersedes: [G]"),
    );
    write(
        root,
        "c1.md",
        &ticket(
            "C1",
            "blocks: [C2]\nblocked_by: [C2]\nsupersedes: [C2]\nsuperseded_by: [C2]",
        ),
    );
    write(
        root,
        "c2.md",
        &ticket(
            "C2",
            "blocks: [C1]\nblocked_by: [C1]\nsupersedes: [C1]\nsuperseded_by: [C1]",
        ),
    );
    write(root, "notes/plain.md", "# a note\n");
    write(root, "notes/data.txt", "not markdown\n");

    let before = snapshot(root);
    let run = run(root);
    assert_eq!(run.code, 1);
    assert!(run.lines.len() >= 9, "{:?}", run.lines);
    assert_eq!(snapshot(root), before);
}

#[test]
fn f_0002_18_cycle_names_every_ticket_of_its_component() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "a.md",
        &ticket("X1", "blocks: [X2, X3]\nblocked_by: [X2, X4]"),
    );
    write(
        dir.path(),
        "b.md",
        &ticket("X2", "blocks: [X1]\nblocked_by: [X1]"),
    );
    write(
        dir.path(),
        "c.md",
        &ticket("X3", "blocks: [X4]\nblocked_by: [X1]"),
    );
    write(
        dir.path(),
        "d.md",
        &ticket("X4", "blocks: [X1]\nblocked_by: [X3]"),
    );
    let run = run(dir.path());
    assert_eq!(run.code, 1);
    assert_eq!(run.lines.len(), 1, "{:?}", run.lines);
    let line = &run.lines[0];
    assert!(line.contains("dependency cycle"), "{line}");
    let message = line.split("dependency cycle").nth(1).unwrap();
    for id in ["X1", "X2", "X3", "X4"] {
        assert!(message.contains(id), "{id}: {line}");
    }
}

#[test]
fn f_0002_12_problems_are_sorted_by_first_file_then_message() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", &ticket("A", "blocks: [Q, P]"));
    write(dir.path(), "b.md", &ticket("Q", ""));
    write(dir.path(), "z.md", &ticket("P", ""));
    let run = run(dir.path());
    assert_eq!(run.lines.len(), 2, "{:?}", run.lines);
    assert!(run.lines[0].contains("blocks P"), "{:?}", run.lines);
    assert!(run.lines[1].contains("blocks Q"), "{:?}", run.lines);
}
