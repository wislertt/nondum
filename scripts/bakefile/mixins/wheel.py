import os
import re
import zipfile
from pathlib import Path

import typer
from bake import Context, Step, Steps, console
from bakelib import (
    BuildTarget,
    BunSpace,
    DeployJob,
    PythonLibSpace,
    PythonSpace,
    RustLibSpace,
    RustSpace,
)

from scripts.bakefile.mixins.github_release import GitHubReleaseSpace

DIST = "dist"
# the build job uploads each leg's dist/ as an artifact named dist-<target>
ARTIFACT_PREFIX = "dist-"
RELEASE_BIN = Path("bin")
SDIST_TARGET = "x86_64-unknown-linux-gnu"
BUILD_TARGETS = [
    BuildTarget("ubuntu-24.04", "x86_64-unknown-linux-gnu"),
    BuildTarget("ubuntu-24.04", "aarch64-unknown-linux-gnu"),
    BuildTarget("ubuntu-24.04", "x86_64-unknown-linux-musl"),
    BuildTarget("ubuntu-24.04", "aarch64-unknown-linux-musl"),
    BuildTarget("macos-latest", "aarch64-apple-darwin"),
    BuildTarget("macos-latest", "x86_64-apple-darwin"),
    BuildTarget("windows-latest", "x86_64-pc-windows-msvc"),
    BuildTarget("windows-latest", "aarch64-pc-windows-msvc"),
]
# how a wheel's file name starts and ends its platform tag
WHEEL_PLATFORMS = {
    ("manylinux", "_x86_64"): "x86_64-unknown-linux-gnu",
    ("manylinux", "_aarch64"): "aarch64-unknown-linux-gnu",
    ("musllinux", "_x86_64"): "x86_64-unknown-linux-musl",
    ("musllinux", "_aarch64"): "aarch64-unknown-linux-musl",
    ("macosx", "_arm64"): "aarch64-apple-darwin",
    ("macosx", "_x86_64"): "x86_64-apple-darwin",
    ("win", "_amd64"): "x86_64-pc-windows-msvc",
    ("win", "_arm64"): "aarch64-pc-windows-msvc",
}


def _dist_from(project_dir: str) -> str:
    # maturin runs in the package folder, but the wheels and sdist land in the root's dist/
    return f"{Path(os.path.relpath(DIST, project_dir)).as_posix()}/"


def _is_linux(target: str | None) -> bool:
    return target is not None and "-linux-" in target


def _wheel_build_command(target: str | None, project_dir: str) -> tuple[str, dict[str, str] | None]:
    cmd = f"uv run --no-sync maturin build --release --strip --out {_dist_from(project_dir)}"
    env: dict[str, str] | None = None

    if target:
        cmd += f" --target {target}"

    if target and _is_linux(target):
        compatibility = "musllinux_1_2" if target.endswith("-musl") else "manylinux_2_17"
        cmd += f" --zig --compatibility {compatibility}"
        # zig comes from the venv's python-zig (maturin[zig]); a system maturin would not see it
        venv_bin = Path(".venv/bin").resolve()
        env = {"PATH": f"{venv_bin}{os.pathsep}{os.environ['PATH']}"}

    return cmd, env


def _build_wheel(ctx: Context, target: str | None, project_dir: str) -> None:
    cmd, env = _wheel_build_command(target, project_dir)
    ctx.run(cmd, env=env, cwd=project_dir)


def _only_wheel(dist: Path) -> Path:
    wheels = list(dist.glob("*.whl"))
    if len(wheels) != 1:
        console.error(f"Expected exactly one wheel in {dist}/, found: {[w.name for w in wheels]}")
        raise typer.Exit(1)
    return wheels[0]


def _read_wheel_binary(dist: Path = Path(DIST)) -> tuple[Path, str, bytes]:
    wheel = _only_wheel(dist)
    with zipfile.ZipFile(wheel) as zf:
        # maturin's bindings = "bin" places the binary in <pkg>.data/scripts/
        bins = [
            name
            for name in zf.namelist()
            if name.endswith((".data/scripts/nondum", ".data/scripts/nondum.exe"))
        ]
        if len(bins) != 1:
            console.error(f"Expected one bundled binary in {wheel.name}, found: {bins}")
            raise typer.Exit(1)
        return wheel, Path(bins[0]).name, zf.read(bins[0])


def _extract_binary(dist: Path, target: str, out: Path) -> Path:
    wheel, name, binary = _read_wheel_binary(dist)
    out.mkdir(parents=True, exist_ok=True)
    binary_path = out / f"nondum-{target}{Path(name).suffix}"
    binary_path.write_bytes(binary)
    binary_path.chmod(0o755)
    console.success(f"Extracted {binary_path} from {wheel.name}")
    return binary_path


def extract_release_binaries(artifacts: Path, out: Path) -> list[Path]:
    expected = {leg.target for leg in BUILD_TARGETS if leg.target}
    found = {
        path.name.removeprefix(ARTIFACT_PREFIX): path
        for path in artifacts.glob(f"{ARTIFACT_PREFIX}*")
        if path.is_dir()
    }
    if found.keys() != expected:
        console.error(f"Expected build artifacts for {sorted(expected)}, found: {sorted(found)}")
        raise typer.Exit(1)

    return [_extract_binary(dist, target, out) for target, dist in sorted(found.items())]


def extract_leg_binary(dist: Path, out: Path) -> Path:
    wheel = _only_wheel(dist)
    platform = wheel.stem.rpartition("-")[2]
    for (start, end), target in WHEEL_PLATFORMS.items():
        if platform.startswith(start) and platform.endswith(end):
            return _extract_binary(dist, target, out)
    console.error(f"{wheel.name} is for no build target")
    raise typer.Exit(1)


def _check_wheel_glibc(target: str | None) -> None:
    """maturin tags the wheel from --compatibility, not the binary's symbols; enforce the claim."""
    wheel, _, binary = _read_wheel_binary()

    text = binary.decode("ascii", errors="ignore")
    versions = {
        tuple(int(part) for part in match.split("."))
        for match in re.findall(r"GLIBC_(\d+(?:\.\d+)*)", text)
    }

    if target and target.endswith("-musl"):
        if versions:
            console.error(
                f"musl wheel {wheel.name} must be static but references glibc: {sorted(versions)}"
            )
            raise typer.Exit(1)
        console.success(f"{wheel.name}: static, no glibc references")
    else:
        highest = max(versions, default=(0,))
        if highest > (2, 17):
            console.error(
                f"{wheel.name} claims manylinux_2_17 but binary requires "
                f"glibc {'.'.join(map(str, highest))}"
            )
            raise typer.Exit(1)
        console.success(
            f"{wheel.name}: max glibc reference "
            f"{'.'.join(map(str, highest)) if versions else 'none'}"
        )


class WheelMixin(RustLibSpace, PythonLibSpace, GitHubReleaseSpace):
    def _default_registry(self) -> str:
        return "test-pypi"

    def _get_build_targets(self) -> list[BuildTarget]:
        return BUILD_TARGETS

    def _get_deploy_jobs(self) -> list[DeployJob]:
        return [
            # TestPyPI is not reliable enough to fail a run
            DeployJob("cd", "test-pypi", allow_fail=True),
            DeployJob("cd", "pypi"),
            DeployJob("cd", "github-release"),
            # cargo-binstall fetches the release binaries of the crate's version
            DeployJob("cd", "crates", after=("github-release",)),
            DeployJob("cd", "local-npm"),
            DeployJob("cd", "npm"),
            # registries keep every version, so only a labelled release branch publishes
            DeployJob("ci", "test-pypi", allow_fail=True, when="release-candidate"),
            DeployJob("ci", "pypi", when="release-candidate"),
            DeployJob("ci", "crates", when="release-candidate"),
            DeployJob("ci", "local-npm"),
            DeployJob("ci", "npm", when="release-candidate"),
        ]

    def _get_release_assets(self, artifacts_dir: Path) -> list[Path]:
        if self.ctx.dry_run:
            console.echo(
                f"Would extract nondum-<target>[.exe] from the wheels in {artifacts_dir}/ into "
                f"{RELEASE_BIN}/"
            )
            return []
        return extract_release_binaries(artifacts_dir, RELEASE_BIN)

    def _get_version(self) -> str:
        return self._get_consistent_version((RustSpace, PythonSpace, BunSpace))

    def _get_build_steps(
        self, version: str, *, target: str | None = None, **options: object
    ) -> Steps[Step]:
        steps = super()._get_build_steps(version, target=target, **options).remove("uv-build")
        project_dir = self.python_project_dir
        steps.add(
            {
                "maturin-build": Step(
                    lambda: _build_wheel(self.ctx, target, project_dir),
                    help=f"Build the wheel into {DIST}/",
                ),
            }
        )
        # one leg ships the sdist so platforms without a wheel have a fallback
        if target in (None, SDIST_TARGET):
            steps.add(
                {
                    "sdist": Step(
                        lambda: self.ctx.run(
                            f"uv run --no-sync maturin sdist --out {_dist_from(project_dir)}",
                            cwd=project_dir,
                        ),
                        help=f"Build the sdist into {DIST}/",
                    )
                }
            )
        if _is_linux(target):
            steps.add(
                {
                    "libc-check": Step(
                        lambda: self._check_built_wheel(target),
                        help="Check the wheel's binary against the libc its tag claims",
                    )
                }
            )
        return steps

    def _check_built_wheel(self, target: str | None) -> None:
        # a dry run's build only printed, so dist/ holds no wheel
        if not self.ctx.dry_run:
            _check_wheel_glibc(target)
