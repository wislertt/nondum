import json
import shlex
import tempfile
from pathlib import Path

import typer
from bake import Step, Steps, console
from bakelib import BunSpace, NodeLibSpace
from bakelib.utils.dry_run import remove_tree

from scripts.bakefile.mixins.github_release import ARTIFACTS_DIR
from scripts.bakefile.mixins.wheel import DIST, extract_leg_binary, extract_release_binaries

MAIN_PACKAGE = "nondum"
NPM_WORK = Path("target/npm")
PLATFORM_NAMES = """
const { PLATFORM_TARGETS } = await import("./src/platforms.ts")
console.log(JSON.stringify(PLATFORM_TARGETS.map((target) => target.packageName)))
"""
# the compiler is a dependency, so it gets no way to ask for an upload token
NO_TOKEN_ACCESS = {"ACTIONS_ID_TOKEN_REQUEST_TOKEN": "", "ACTIONS_ID_TOKEN_REQUEST_URL": ""}
WRONG_SYNTAX = "# TODO water the plants\n"


class NpmMixin(BunSpace, NodeLibSpace):
    def _get_stack_build_steps(self) -> Steps[Step]:
        # `bake build` makes the wheels, which hold no launcher
        return super()._get_stack_build_steps().remove("build-script")

    def _npm_packages(self) -> list[list[str]]:
        listing = self._node_run(
            ["node", "--input-type=module", "-e", PLATFORM_NAMES], capture_output=True, stream=False
        )
        if self.ctx.dry_run:
            return []
        return [sorted(json.loads(listing.stdout or "")), [MAIN_PACKAGE]]

    def _npm_publish_phases(self, version: str) -> list[list[Path]]:
        if self.ctx.dry_run:
            console.echo(f"Would pack the npm packages at {version} into {NPM_WORK.as_posix()}/")
            return []
        work = NPM_WORK.resolve()
        remove_tree(work, dry_run=False)
        binaries, packages = work / "bin", work / "packages"
        # a build leg has only the wheel it built, a deploy job downloads every leg's
        if (artifacts := Path(ARTIFACTS_DIR)).is_dir():
            extract_release_binaries(artifacts, binaries)
        else:
            extract_leg_binary(Path(DIST), binaries)
        self._node_run("bun run build", env=NO_TOKEN_ACCESS)
        self._node_run(
            [
                *("node", "scripts/packages.ts", "--version", version),
                *("--binaries", binaries.as_posix(), "--out", packages.as_posix()),
            ]
        )
        main = packages / MAIN_PACKAGE
        platforms = sorted(path for path in packages.iterdir() if path != main)
        return [self._npm_pack(work, platforms), self._npm_pack(work, [main])]

    def _npm_pack(self, out: Path, packages: list[Path]) -> list[Path]:
        folders = shlex.join(package.as_posix() for package in packages)
        # a string goes through the shell, which Windows needs to start npm, a script there
        packed = self.ctx.run(
            f"npm pack --json --pack-destination {shlex.quote(out.as_posix())} {folders}",
            capture_output=True,
            stream=False,
        )
        return [out / tarball["filename"] for tarball in json.loads(packed.stdout)]

    def _npm_rehearse(self, registry_url: str, version: str) -> None:
        with tempfile.TemporaryDirectory(prefix="nondum-npm-") as tmp:
            folder = Path(tmp)
            spec = f"{MAIN_PACKAGE}@{version}"
            self.ctx.run(["npm", "init", "-y"], cwd=folder, capture_output=True, stream=False)
            self.ctx.run(
                ["npm", "install", "--no-audit", "--no-fund", "--registry", registry_url, spec],
                cwd=folder,
            )
            (folder / "wrong.py").write_text(WRONG_SYNTAX, encoding="utf-8")
            npx = ["npx", "--no-install", MAIN_PACKAGE]
            shown = self.ctx.run([*npx, "--version"], cwd=folder, capture_output=True)
            linted = self.ctx.run([*npx, "lint", "wrong.py"], cwd=folder, check=False)
        if self.ctx.dry_run:
            return
        if shown.stdout.strip() != f"{MAIN_PACKAGE} {version}":
            console.error(f"`npx nondum --version` printed {shown.stdout!r}", markup=False)
            raise typer.Exit(1)
        if linted.returncode != 1:
            console.error(f"`npx nondum lint` on wrong syntax exited {linted.returncode}, not 1")
            raise typer.Exit(1)
        console.success(f"npm installed and ran {spec}")
