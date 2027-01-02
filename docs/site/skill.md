---
name: nondum
description: Writes, lists and checks TODO-style comment markers with owners and dates, using the nondum command line. Use when adding a TODO, FIXME, WAITING or similar comment in a repository that has a nondum.toml or runs nondum, when asked which TODOs are overdue or due, when nondum lint or nondum list --check fails, or when setting up nondum. Do NOT use for issue trackers or to-do apps.
license: Apache-2.0
metadata:
    version: "1.0"
    repository: https://github.com/wislertt/nondum
---

# nondum

A TODO tracker. Get things done at the right time. Nothing gets forgotten.

nondum reads the comments of a repository and never changes a file. A date in a marker says when to look at it again.

## Write a marker

```text
MARKER(owner, defer, due=date): title
body line
```

- The marker word is in capitals and is the first word of the comment. The colon and the title are required.
- Owner, defer date and `due=` are optional, in that order. With none, leave out the parentheses: `TODO: title`.
- Dates are `YYYY-MM-DD`. The marker is ready from the defer date. It is overdue after the due date, 14 days later unless written or configured.
- Read `nondum.toml` at the root of the repository first. It names the allowed words (`[markers]`), the forbidden ones and the required fields (`require`). Without it the words are `TODO`, `FIXME`, `HACK` and `XXX`.

```rust
// TODO(ana, 2027-01-01): drop the old flag
// Nobody reads it now.
```

## Commands

| Command                     | Purpose                                                           |
| --------------------------- | ----------------------------------------------------------------- |
| `nondum lint [PATHS]`       | Check syntax, forbidden words and missing fields. Ignores dates.  |
| `nondum list [PATHS]`       | List every marker with what its date says today.                  |
| `nondum list --due`         | Only the overdue and ready markers.                               |
| `nondum list --check`       | The list with levels. Fails on an overdue marker or wrong syntax. |
| `nondum list --format json` | One JSON object with `markers` and `problems`.                    |

Run it without installing: `uvx nondum lint` or `npx nondum lint`.

Exit codes of `lint` and `list --check`: 0 is clean or only warned, 1 is at least one error, 2 is that it could not run.

## Gotchas

- Run `nondum lint <file>` after you write a marker.
- `nondum list` may use a default view that hides markers. Add `--no-view` to see all of them. `--format json` never uses it.
- The last line counts files of an unknown type. Markers in them are not found.
- Do not fix an overdue marker by moving its date, unless the user says to wait longer. Do the work, or ask.
- `--today YYYY-MM-DD` shows what the list says on another day.
