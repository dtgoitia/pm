---
id: ADR-0001
title: "CLI dependencies: clap, yaml-rust2 and walkdir"
question: Q-0002
created_at: 2026-12-09T10:31:03+01:00
---

## Decision

Made while designing [F-0002](../../tickets/F-0002-check-ticket-graph-integrity.md), the first feature with real code.

- `pm` parses its command line with `clap` (derive API): one subcommand per feature (`pm check`, later `pm graph`).
- Ticket frontmatter is parsed with `yaml-rust2` into a generic YAML value, not into a typed `serde` struct. A value is needed to tell a partial ticket (missing fields) or an unparseable frontmatter apart from a non-ticket, which a typed deserializer reports only as one error. `serde_yaml` is deprecated.
- The root directory is walked with `walkdir`, without following symlinks.
- Tests use `tempfile` and `assert_cmd` as dev-dependencies, to build ticket trees on disk and run the `pm` binary.

## Consequences

- Later subcommands reuse the same ticket-reading module and these crates.
- The Nix package builds from `Cargo.lock` (`cargoLock.lockFile`), so a new dependency needs no flake change.
