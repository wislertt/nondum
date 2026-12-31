from dataclasses import replace

import typer
from bake import console
from bakelib import RegistryJob, RustLibSpace
from bakelib.spaces.base import LintStep, LintSteps
from bakelib.spaces.lib import Publisher
from bakelib.spaces.rust.crates import CratesPublisher
from bakelib.spaces.rust.lib import CRATES_AUTH

# what crates.io gets: rust/Cargo.toml's `include` plus the files cargo itself adds
CRATE_FILES = frozenset(
    {".cargo_vcs_info.json", "Cargo.lock", "Cargo.toml", "Cargo.toml.orig", "LICENSE", "README.md"}
)
CRATE_DIRS = ("src/",)

# the build runs the dependencies' build scripts, so it goes first and is handed no token access
VERIFY_CRATE = """\
- name: verify-crate
  run: >-
      env -u ACTIONS_ID_TOKEN_REQUEST_TOKEN -u ACTIONS_ID_TOKEN_REQUEST_URL
      bake deploy --registry "$REGISTRY" --version "$VERSION" --dry-run

"""
AUTH_NAME = "- name: crates-io-auth\n"
# bakelib adds this line to the first step of `auth` only
REAL_UPLOAD_ONLY = "  if: ${{ !inputs.dry_run }}\n"


def unexpected_crate_files(listing: str) -> list[str]:
    return [
        name
        for name in (line.strip() for line in listing.splitlines())
        if name and name not in CRATE_FILES and not name.startswith(CRATE_DIRS)
    ]


class VerifiedCratesPublisher(CratesPublisher):
    def _upload_command(self, *, token: bool, check: bool) -> str:
        command = super()._upload_command(token=token, check=check)
        return command if check else f"{command} --no-verify"


class CrateMixin(RustLibSpace):
    def get_publisher(self, registry: str) -> Publisher:
        if registry in VerifiedCratesPublisher.valid_registries:
            return VerifiedCratesPublisher(registry)
        return super().get_publisher(registry)

    def _get_registry_jobs(self) -> dict[str, RegistryJob]:
        jobs = super()._get_registry_jobs()
        auth = CRATES_AUTH.replace(AUTH_NAME, AUTH_NAME + REAL_UPLOAD_ONLY)
        crates = replace(
            jobs["crates"], publisher=VerifiedCratesPublisher, auth=VERIFY_CRATE + auth
        )
        return {**jobs, "crates": crates}

    def _check_crate_files(self) -> None:
        listing = self._rust_run(
            "cargo package --list --allow-dirty --quiet", capture_output=True, stream=False
        )
        if self.ctx.dry_run:
            return
        if leaks := unexpected_crate_files(listing.stdout or ""):
            console.error(
                f"{self._cargo_toml()} `include` lets files outside the crate allowlist into the "
                f"package: {', '.join(leaks)}"
            )
            raise typer.Exit(1)

    def _get_lint_steps(self, **options: object) -> LintSteps:
        return (
            super()
            ._get_lint_steps(**options)
            .add(
                {
                    "crate-files": LintStep(
                        self._check_crate_files, at="check", tier="fast", parallel=True
                    )
                }
            )
        )
