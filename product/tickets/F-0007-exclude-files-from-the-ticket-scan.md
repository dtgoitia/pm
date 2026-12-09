---
id: F-0007
title: Exclude files from the ticket scan
type: feature
status: idea
created_at: 2026-12-09T13:16:39+01:00
related_to: [F-0002]
blocks: []
blocked_by: []
supersedes: []
superseded_by: []
---

## Problem

`pm` scans every markdown file under the root directory and has no way to skip files. The root directory contains Obsidian templates with unfilled `{{date}}` and `{{time}}` placeholders and `type: ticket` in their frontmatter, so `pm check` reports them as tickets with unparseable frontmatter. Those reports are noise, and the user has no way to silence them.

## Proposed behaviour

The user can list files or folders that `pm` must not scan for tickets. Options considered so far:

- A root-level config file (e.g. `pm.yaml`) with an `exclude` list.
- A root-level ignore file (e.g. `.pmignore`) with gitignore-style patterns.
- A user-level config file.
- Skipping any folder named `Templates/` without configuration.

No option has been chosen yet.

## Acceptance criteria

## Open questions

- Where does the config live: in the root directory, or at user level?
- What format does it use: YAML (already a dependency via `yaml-rust2`) or gitignore-style patterns?
- Does matching glob patterns need a new crate, which would need an ADR like ADR-0001?
- Are excluded files also skipped by the duplicate-ID and graph checks, or only by the scan?

<!-- what keeps this ticket at "clarifying" -->

## Notes / history
