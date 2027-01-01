# npm

`npm install nondum` gets two packages: `nondum`, a small launcher, and the one platform package that holds the program for this computer.

| Package                         | For                                  |
| ------------------------------- | ------------------------------------ |
| `nondum`                        | every system: the `nondum` command   |
| `@wisl/nondum-linux-x64`        | Linux with glibc, x64                |
| `@wisl/nondum-linux-arm64`      | Linux with glibc, arm64              |
| `@wisl/nondum-linux-x64-musl`   | Linux with musl, such as Alpine, x64 |
| `@wisl/nondum-linux-arm64-musl` | Linux with musl, arm64               |
| `@wisl/nondum-darwin-x64`       | macOS, Intel                         |
| `@wisl/nondum-darwin-arm64`     | macOS, Apple silicon                 |
| `@wisl/nondum-win32-x64`        | Windows, x64                         |
| `@wisl/nondum-win32-arm64`      | Windows, arm64                       |

- `nondum` lists the eight others as optional dependencies at its own version. npm skips those whose `os`, `cpu` or `libc` does not match.
- The launcher (`nodejs/src/cli.ts`) passes the arguments, stdin, stdout, stderr, the exit code, and SIGINT, SIGTERM and SIGHUP through. It has no `exports`, so nothing can be imported from it.
- Nothing runs on install.

## Build and upload

- `bake deploy --registry local-npm --version <version>` takes the programs out of the eight wheels in `artifacts/`, or out of the one in `dist/` when that folder is missing. It packs their platform packages and `nondum` in `target/npm/`, uploads them to a throwaway Verdaccio container, installs `nondum` from it and runs the command. It needs Docker, and nothing leaves the computer.
- CI runs that rehearsal as the job `deploy-local-npm` on every pull request from this repository. A pull request from a fork skips it.
- Each leg of the job `build` packs the platform package of the wheel it built, and `nondum`, into `dist/npm/` with `bake deploy --registry npm --version <version> --tier pre-deploy`. A leg without its wheel fails.
- The job `deploy-npm` uploads those packages to npm and runs no code of this repository. In CI it has the condition of `deploy-crates`: the label `pre-release` on a pull request from `develop`, `beta/*` or `release/*`. In CD it runs when a release is due.
- npm serves a new version some minutes after its upload. The job waits until npm serves all eight platform packages, then uploads `nondum`. A second run of a failed job skips what npm already has.
- A pre-release goes under the npm tag `pre-release`, and a release under `latest`.
- `deploy-npm` holds no stored token. Each package trusts `ci.yml` and `cd.yml` of this repository, and the job runs in the GitHub environment `npm`. Renaming either file or the environment breaks the upload.
- The job `check-deploy-npm` then checks that npm serves all nine packages at the version.
