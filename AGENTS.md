<!-- managed by bakefile; run `bake mc view <path>` to see what you may edit -->

# AGENTS.md

nondum is a command-line tool in Rust that checks and lists comment markers such as `TODO`, with owners and dates, in any repository. It ships only a CLI: the Python package carries the program and has no Python code, and the npm package in `nodejs/` is a launcher for the program and has nothing to import. The crate lives in `rust/`, but the root `Cargo.toml` is a virtual workspace, so run cargo and `bake` from the root.

## Commands

- Quick automated checks (before you commit): `bake lint`.
- Automated checks (before you open a pull request): `bake test`. Leave `bake lint --all-tiers` to the pull request's CI. Run it locally only to reproduce a CI failure or when CI does not run it.
- Read `CONTRIBUTING.md` before running any other command.

## Read before

- Read `CODING_STANDARDS.md` before writing code or reviewing a diff.
- Read `docs/agents/steering.md` before editing a Steering file.
- Read `GLOSSARY.md` before naming anything about markers or dates.

## Rules

- During work, run only the related test: `cargo test --test cli` or `cargo test <name>`.

## Agent skills

- **Issue tracker**: local markdown in `.tracker/`, committed. Read `docs/agents/issue-tracker.md` before reading or writing a spec or ticket.
- **Triage labels**: canonical names, unchanged. Read `docs/agents/triage-labels.md` before labelling a ticket.
- **Domain docs**: multi-context. Read `docs/agents/domain.md` before naming a new class, command, option or step, or exploring code.
- **Debrief**: every session that changes the repo writes one before it reports its work done, unless it has no fact to report. Read `docs/agents/debrief.md` before writing it.
- **Retro**: read "Running a retro" in `docs/agents/steering.md` before acting on "run retro", and follow it. When the `retro` skill is installed, first open its skill file and do its step 1 (load `writing-for-agents`). "Running a retro" replaces its steps 2 to 4. Without the skill, follow "Running a retro" alone.
