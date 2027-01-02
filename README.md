[![tests](https://img.shields.io/github/actions/workflow/status/wislertt/nondum/cd.yml?branch=main&label=tests&logo=github)](https://github.com/wislertt/nondum/actions/workflows/cd.yml)
[![release](https://img.shields.io/github/actions/workflow/status/wislertt/nondum/cd.yml?branch=main&label=release&logo=github)](https://github.com/wislertt/nondum/actions/workflows/cd.yml)
[![quality-gate-status](https://sonarcloud.io/api/project_badges/measure?project=wislertt_nondum&metric=alert_status)](https://sonarcloud.io/summary/new_code?id=wislertt_nondum)
[![security-rating](https://sonarcloud.io/api/project_badges/measure?project=wislertt_nondum&metric=security_rating)](https://sonarcloud.io/summary/new_code?id=wislertt_nondum)
[![vulnerabilities](https://sonarcloud.io/api/project_badges/measure?project=wislertt_nondum&metric=vulnerabilities)](https://sonarcloud.io/summary/new_code?id=wislertt_nondum)
[![codecov](https://codecov.io/gh/wislertt/nondum/graph/badge.svg)](https://codecov.io/gh/wislertt/nondum)
[![crates.io](https://img.shields.io/crates/v/nondum?color=green)](https://crates.io/crates/nondum)
[![pypi](https://img.shields.io/pypi/v/nondum.svg?color=blue)](https://pypi.org/project/nondum/)
[![npm](https://img.shields.io/npm/v/nondum?color=green)](https://www.npmjs.com/package/nondum)
[![status](https://img.shields.io/pypi/status/nondum)](https://pypi.org/project/nondum/)
[![license](https://img.shields.io/pypi/l/nondum)](https://pypi.org/project/nondum/)
[![downloads](https://static.pepy.tech/personalized-badge/nondum?period=total&units=international_system&left_color=grey&right_color=blue&left_text=pypi%20downloads)](https://pepy.tech/projects/nondum)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://cdn.jsdelivr.net/gh/wislertt/nondum@main/docs/site/img/brand/nondum-wordmark-dark.svg">
    <img src="https://cdn.jsdelivr.net/gh/wislertt/nondum@main/docs/site/img/brand/nondum-wordmark.svg" width="300" alt="nondum logo">
  </picture>
</p>

# nondum

A TODO tracker. Get things done at the right time. Nothing gets forgotten.

nondum is Latin for "not yet": a command-line tool that checks and lists comment markers such as `TODO` in any repository, and it only reads files.

```text
TODO(ana, 2027-01-15, due=2027-01-31): drop the old flag
Nobody reads it now.
```

## Install

Use one of these:

```sh
uvx nondum --help                    # run it from PyPI without installing
uv tool install nondum               # PyPI
npx nondum --help                    # run it from npm without installing
npm install --global nondum          # npm, for Node.js 22 or later
cargo install nondum                 # crates.io, builds from source
mise use github:wislertt/nondum      # the binary of a GitHub release
```

## Write a marker

A marker is a marker word in capitals that is the first word of a comment:

```text
MARKER(owner, defer, due=date): title
body line
```

- Owner, defer date and due date are optional. With none, leave out the parentheses. The title is required.
- The **defer date** is the day to look at the marker again. The **due date** is the last day before it counts as overdue, 14 days after the defer date unless you write it.
- Owner and defer date go by position, in that order, or as `owner=` and `defer=` after the positions. The due date is always `due=`.
- Dates are `YYYY-MM-DD`. An owner starts with a letter and holds letters, digits, `_` and `-`.
- With only `due=`, the marker is ready 14 days before it. `due_days` in the [config](#config) changes both numbers.
- The body is the comment lines directly below at the same indent, up to code, an empty line, an empty comment line or another marker. A comment after code has no body.

`todo x` and "see the TODO list" are ordinary text. `TODO fix this`, without the colon, is a syntax error. So is `todo: x`: a marker word in the wrong case counts when `:` or `(` comes right after it. A forbidden word in the wrong case is still forbidden, by the same rule.

## Commands

In a terminal the output of `list` and `lint` has colour. A pipe, a file, `json` and `github` get none, and `NO_COLOR` turns it off. The help has colour too.

Each command takes files and folders, and reads the current folder when you name none. `--today 2027-03-01` sets another day than the computer's. The examples below run on this folder, which also has a `LICENSE`:

`src/app.rs`:

```rust
// TODO(ana, 2027-01-01): drop the old flag
// Nobody reads it now.

// WAITING(2027-02-25): the upstream fix
// https://example.com/issues/7

// SOMEDAY: a faster parser
```

`src/setup.py`:

```python
# TODO remove this
# TODO(2027-04-01): bump the version
```

`nondum.toml`:

```toml
exclude = ["vendor/"]

[owners]
ana = { github = "ana-example" }

[markers.TODO]
[markers.WAITING]
require = ["defer", "link"]
[markers.SOMEDAY]
due_days = false

[views.daily]
status = ["overdue", "ready"]
```

### lint: the syntax

`lint` shows each marker that has a syntax error, a forbidden word or a missing field: its level, the marker word and title, each message and the place. It ignores today's date.

```console
$ nondum lint
● error  TODO  remove this                                          syntax error
         no `:` before the title
         src/setup.py:1

1 error, 0 warnings, 0 info. Files checked: 3. Skipped, unknown type: 1.
```

With nothing found, the last line reads `No problems.` and the count of files.

### list: every marker

Each marker is two lines: a mark, the marker word, the title and, at the right edge, what its date says today; then the owner and the place. `--body` puts the body between them.

The markers come by state:

1. **Syntax error**: the marker has a syntax error, a forbidden word or a missing field. `nondum lint` says which.
2. **Overdue**: the due date is over.
3. **Ready**: the defer date has come, and the due date is not over.
4. **Unscheduled**: no date.
5. **Deferred**: the defer date has not come. Its mark is `○`, and a terminal shows it dim.

In a terminal the text is as wide as the window, at most 100 characters, and a title or a body line that does not fit is cut with `…`. In a pipe it is laid out for 80 characters and nothing is cut: a long title pushes what follows it.

```console
$ nondum list --today 2027-03-01
● TODO  remove this                                                 syntax error
  src/setup.py:1

● TODO  drop the old flag                                           45 days late
  ana · src/app.rs:1

● WAITING  the upstream fix                                         10 days left
  src/app.rs:4

● SOMEDAY  a faster parser                                           unscheduled
  src/app.rs:7

○ TODO  bump the version                                              in 31 days
  src/setup.py:2

5 markers: 1 syntax error, 1 overdue, 1 ready, 1 unscheduled, 1 deferred. Files checked: 3. Skipped, unknown type: 1.
What is wrong with the syntax: nondum lint
```

The dates themselves are in `--format json`.

#### Group

`--group-by` puts the markers under headings with their counts:

| Group     | Order of the headings                                                     |
| --------- | ------------------------------------------------------------------------- |
| `status`  | as above                                                                  |
| `marker`  | as in `nondum.toml`; the rows leave out the word                          |
| `owner`   | by name, `No owner` last                                                  |
| `file`    | by path                                                                   |
| `project` | by path, `No project` last; `projects` in the [config](#config) sets them |

```console
$ nondum list --today 2027-03-01 --group-by owner
ana 1

● TODO  drop the old flag                                           45 days late
  ana · src/app.rs:1


No owner 4

● TODO  remove this                                                 syntax error
  src/setup.py:1

● WAITING  the upstream fix                                         10 days left
  src/app.rs:4

● SOMEDAY  a faster parser                                           unscheduled
  src/app.rs:7

○ TODO  bump the version                                              in 31 days
  src/setup.py:2

5 markers: 1 syntax error, 1 overdue, 1 ready, 1 unscheduled, 1 deferred. Files checked: 3. Skipped, unknown type: 1.
What is wrong with the syntax: nondum lint
```

Name several to group within a group, the outer one first: `--group-by owner,marker` gives the headings `ana · TODO`, `No owner · TODO` and so on.

`--body` and `--group-by` are for the text alone, not `--format json` or `github`. The JSON always has the body.

#### Filter

Each of these may be given more than once, and different ones narrow the list together:

- `--status overdue` keeps one status: `syntax-error`, `overdue`, `ready`, `unscheduled` or `deferred`. A marker with a syntax error whose date has come counts under both.
- `--due` is short for `--status overdue --status ready`.
- `--marker TODO` keeps one word.
- `--owner ana` keeps one owner. `--no-owner` keeps the markers without one, and next to `--owner` it adds them.

#### Views

A view is a name in `nondum.toml` for filters and a layout. `--view` uses one:

```console
$ nondum list --today 2027-03-01 --view daily
● TODO  drop the old flag                                           45 days late
  ana · src/app.rs:1

● WAITING  the upstream fix                                         10 days left
  src/app.rs:4

2 markers: 1 overdue, 1 ready. Files checked: 3. Skipped, unknown type: 1.
Hidden by the view daily: 3 markers. To show them, replace --view daily with: --no-view
```

- A view holds `status`, `marker`, `owner`, `no_owner`, `group_by` and `body`. Each means the same as its flag.
- A flag you type replaces the same key of the view. `--due` replaces `status`, and `--owner` or `--no-owner` replaces both `owner` and `no_owner`.
- When the view hides markers, the last line counts them. Markers that a typed flag hides are not in that count.
- `default_view = "daily"` uses that view each time you run `nondum list`. `--no-view` turns it off.
- `default_view` never applies to `--check`, `--format json` or `--format github`. A `--view` you type does. In `json` and `github` only its filters count.
- When the paths you name use different `nondum.toml` files, no default view applies, and `--view` is an error.

### list --check: the dates and the syntax

`list --check` is the list with a level on each marker: `error`, `warn` or `info`. A deferred marker has none. Each message about the syntax stands on a line of its own, above the place. When a marker with a syntax error is also overdue or ready, that message stands on a line below them.

```console
$ nondum list --check --today 2027-03-01
● error  TODO  remove this                                          syntax error
         no `:` before the title
         src/setup.py:1

● error  TODO  drop the old flag                                    45 days late
         ana · src/app.rs:1

● warn   WAITING  the upstream fix                                  10 days left
         src/app.rs:4

● info   SOMEDAY  a faster parser                                    unscheduled
         src/app.rs:7

○        TODO  bump the version                                       in 31 days
         src/setup.py:2

2 errors (1 syntax, 1 overdue), 1 warning (ready), 1 info (unscheduled), 1 deferred. Files checked: 3. Skipped, unknown type: 1.
```

A marker with several findings stands once and counts once, at its highest level. The filters, `--view`, `--body` and `--group-by` work with it, and the totals and the exit code cover only what is shown.

A flag sets the level of one finding to `info`, `warn` or `error`:

| Flag            | What it finds          | Default |
| --------------- | ---------------------- | ------- |
| `--unscheduled` | a marker with no date  | `info`  |
| `--ready`       | a defer date that came | `warn`  |
| `--overdue`     | an overdue marker      | `error` |
| `--syntax`      | a syntax error         | `error` |

The first three need `--check`. `lint` takes `--syntax` only.

A marker is ready from its defer date on. It is overdue only from the day after its due date.

### Exit codes

| Code | `lint` and `list --check` | `list`           |
| ---- | ------------------------- | ---------------- |
| 0    | clean, or only warned     | listed           |
| 1    | at least one error        | not used         |
| 2    | it could not run          | it could not run |

It could not run when, for example, a path is missing, a file cannot be read, or the config is wrong.

### JSON

`--format json` on `lint` and `list` prints one object. `markers` holds every marker shown, and every key is always there, `null` or `[]` when empty. `due` is the worked-out date. `path` starts from the current folder. `problems` holds one entry for each finding: the syntax, and with `--check` the dates too.

```console
$ nondum lint --today 2027-03-01 --format json
{
  "version": 1,
  "today": "2027-03-01",
  "markers": [
    {
      "path": "src/app.rs",
      "line": 1,
      "end_line": 2,
      "marker": "TODO",
      "owner": "ana",
      "defer": "2027-01-01",
      "due": "2027-01-15",
      "title": "drop the old flag",
      "body": "Nobody reads it now.",
      "links": []
    }
  ],
  "problems": [
    {
      "path": "src/setup.py",
      "line": 1,
      "level": "error",
      "message": "TODO: no `:` before the title"
    }
  ]
}
```

The output above shows one of the five markers.

### The text of a GitHub issue

`nondum list --check --format github` prints Markdown for a GitHub issue: the overdue and ready markers, and each syntax error whose level is `error`. A mistyped date is listed at any level, since it would otherwise never remind anyone. It prints nothing when there is nothing to remind of. It sends nothing to GitHub.

```console
$ nondum list --check --today 2027-03-01 --format github
### Overdue

- `src/app.rs:1` TODO (`ana`), due 2027-01-15: `drop the old flag` @ana-example

### Ready

- `src/app.rs:4` WAITING, ready since 2027-02-25: `the upstream fix`

### Syntax errors

- `src/setup.py:1` ``TODO: no `:` before the title``
```

Titles are written as code, so a mention, HTML or a link in a comment stays plain text. Only an owner listed in `[owners]` is mentioned, and only for an overdue marker. A long list is cut to fit in one issue.

## Remind with a GitHub issue

A date passes without a commit, so nobody runs the check on that day. The reusable workflow `shared-remind.yml` keeps one issue in your repository with the text of `nondum list --check --format github`. It opens the issue, updates it, and closes it when there is nothing left to remind of.

Call it from a workflow of your own, with a [released version](https://github.com/wislertt/nondum/releases) in place of both `X.Y.Z`:

```yaml
name: remind

on:
    push:
        branches: [main]
    schedule:
        - cron: "0 6 * * 1"

permissions:
    contents: read

jobs:
    remind:
        permissions:
            contents: read
            issues: write
        uses: wislertt/nondum/.github/workflows/shared-remind.yml@vX.Y.Z
        with:
            version: "X.Y.Z"
            strict: false
```

- `version` is the nondum release to install from PyPI.
- `strict` is `false` by default: an overdue marker leaves the job green. With `true` the job fails on an overdue marker, after it has updated the issue. It follows your config: when `nondum.toml` lowers `overdue`, the job stays green. If you set it, also run `nondum list --check` on pull requests.
- In both, the job fails when it could not do its work, such as with a broken `nondum.toml`. The issue then stays as it was.
- The workflow only touches an open issue that `github-actions[bot]` wrote and whose text starts with `<!-- nondum shared-remind -->`. Keep that line. An edit below it is lost on the next run.
- If it finds two such issues, it keeps the oldest and closes the others as not planned.
- If you close the issue while a marker is still ready or overdue, the next run opens a new one.
- "Today" is the date in UTC.
- In a public repository, GitHub disables scheduled workflows after 60 days without activity in the repository.
- Call it once per repository, and only for your default branch: every call writes to the same issue.
- It does not run on GitHub Enterprise Server.

## Config

`nondum.toml` is optional. Without it, `TODO`, `FIXME`, `HACK` and `XXX` are markers, and nothing is required or forbidden. It is looked for from each path you name upwards, to the first one found or the root of the git repository.

```toml
forbidden = ["FIXME", "HACK", "XXX"]
exclude = ["vendor/"] # as in .gitignore, from this file's folder
due_days = 14
require = ["owner"] # of every marker: owner, defer, due or link
projects = ["services/*", "web"] # folders for `--group-by project`
default_view = "daily"

[levels] # a flag wins
unscheduled = "info"
ready = "warn"
overdue = "error"
syntax = "error" # lower it to adopt nondum in a repo full of old TODOs

[markers.TODO] # [markers] replaces the default words

[markers.WAITING]
due_days = 30
require = ["owner", "defer", "link"] # in place of the top one
levels = { unscheduled = "error" } # only what differs

[markers.SOMEDAY]
due_days = false # no due date unless written
require = []

[views.daily] # for `list --view daily`
status = ["overdue", "ready"]
group_by = ["project", "owner"]

[views.mine]
owner = ["ana"]
no_owner = true # and the markers with no owner
body = true

[owners]
ana = { github = "ana-example" } # who `--format github` mentions

[languages.nix] # a language of your own, or other marks for a known one
extensions = ["nix"]
line = ["#"]
block = [["/*", "*/"]]
strings = ["\""]
```

A flag wins over a marker's own level, which wins over `[levels]`. An unknown key is an error, and so is a word that is both a marker and forbidden.

- `due_days` is the number of days from the defer date to the due date. `false` sets none. A due date you write still warns, by the number at the top or 14 days before.
- `projects` are folders, from this file's folder. `*` stands for one folder name. In a project inside another, a marker belongs to the inner one.

## Which files are read

- Built-in languages: Rust, Python, JavaScript and TypeScript, shell, YAML, TOML, SQL, Terraform and HCL, Dockerfile, Makefile, HTML and Markdown.
- A file without an extension whose `#!` line names a shell or Python is read as that language.
- A file of another type is skipped and counted.
- In a folder, what git ignores is skipped. Hidden files such as `.github/` are read, and `.git/` is not.
- `exclude` also holds for a file you name, as pre-commit does.
- In Markdown, only `<!-- -->` comments count, and not in a code block or inline code.

## Known limits

- Comments in `<script>` and `<style>` of an HTML file are not read.
- Lines of a shell or Terraform heredoc are skipped.
- SQL: no MySQL `#` comments, no `\'` in strings, no nested block comments.
- In JavaScript, telling a regular expression from a division is a guess.
- A backtick in JSX text hides the comments up to the next backtick.
- In Python 3.12, a `#` in a string with the same quotes as the f-string around it, such as `f"{d["#"]}"`, hides a comment after it on that line.
- In shell, a `case` inside `"$(...)"` can hide a comment, or make text in quotes count as one.
- In a YAML `|` or `>` block, a `# TODO` in a quoted string over several lines counts as a comment.
- In Markdown front matter, `<!-- TODO -->` counts as a comment.
- UTF-16 files are not read.
- A marker behind a second comment sign, such as `// // TODO` or `# x = 1  # TODO` in commented-out code, is not found.
- A `TODO` in a Python docstring is not found: a docstring is a string, not a comment.
- Go, Kotlin and other types that are not built in are skipped until a `[languages]` table names them.
- In a folder, a file that matches `.gitignore` is skipped even when git tracks it.
- A `nondum.toml` in a folder below the path you name is not used. Name that folder to use it.

## License

[Apache-2.0](LICENSE)

The wordmark in `docs/site/img/brand/` uses outlined paths from [Outfit](https://fonts.google.com/specimen/Outfit), licensed under the [SIL Open Font License 1.1](https://openfontlicense.org/open-font-license-official-text/).
