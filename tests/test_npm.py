import json
import shlex
import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest
import typer
import yaml
from bake import Context, context

from scripts.bakefile.mixins.npm import NpmMixin

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github" / "workflows"
PLATFORMS = [
    f"@wisl/nondum-{platform}"
    for platform in (
        "darwin-arm64",
        "darwin-x64",
        "linux-arm64",
        "linux-arm64-musl",
        "linux-x64",
        "linux-x64-musl",
        "win32-arm64",
        "win32-x64",
    )
]
TRUSTED = "needs.check-trust.outputs.trusted == 'true'"


class _Bakebook(NpmMixin):
    node_project_dir = str(ROOT / "nodejs")


TOKEN_ACCESS = ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL")
Answer = Callable[[list[str]], tuple[int, str]]
Calls = list[list[str]]


def _answer(monkeypatch: pytest.MonkeyPatch, answer: Answer) -> Calls:
    calls: Calls = []

    def run(_: Context, cmd: Any, **options: Any) -> subprocess.CompletedProcess[str]:
        args = shlex.split(cmd) if isinstance(cmd, str) else [str(part) for part in cmd]
        # npm is a script on Windows, which only a shell starts
        assert isinstance(cmd, str) or args[:2] != ["npm", "pack"]
        calls.append(args)
        if args[:3] == ["bun", "run", "build"]:
            assert options["env"] == dict.fromkeys(TOKEN_ACCESS, "")
        code, stdout = answer(args)
        return subprocess.CompletedProcess(args, code, stdout, "")

    monkeypatch.setattr(Context, "run", run)
    return calls


def test_every_platform_package_goes_up_before_the_main_one() -> None:
    with context():
        assert _Bakebook()._npm_packages() == [PLATFORMS, ["nondum"]]


LEG_BINARY = "nondum-aarch64-apple-darwin"
RELEASE_BINARIES = [LEG_BINARY, "nondum-x86_64-pc-windows-msvc.exe"]


@pytest.fixture
def packing(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Calls:
    """Stand-ins that pack a platform package for each program they are given."""
    monkeypatch.chdir(tmp_path)

    def extract(names: list[str]) -> Callable[[Path, Path], None]:
        def write(_: Path, out: Path) -> None:
            out.mkdir(parents=True)
            for name in names:
                (out / name).touch()

        return write

    mixin = "scripts.bakefile.mixins.npm"
    monkeypatch.setattr(f"{mixin}.extract_leg_binary", extract([LEG_BINARY]))
    monkeypatch.setattr(f"{mixin}.extract_release_binaries", extract(RELEASE_BINARIES))

    def answer(args: list[str]) -> tuple[int, str]:
        if "--out" in args:
            binaries = Path(args[args.index("--binaries") + 1])
            out = Path(args[args.index("--out") + 1])
            for name in ("nondum", *(binary.stem for binary in binaries.iterdir())):
                (out / name).mkdir(parents=True)
        if args[:2] == ["npm", "pack"]:
            packed = [Path(arg).name for arg in args[args.index("--pack-destination") + 2 :]]
            return 0, json.dumps([{"filename": f"{name}.tgz"} for name in packed])
        return 0, ""

    return _answer(monkeypatch, answer)


def _packed() -> list[list[str]]:
    with context():
        phases = _Bakebook()._npm_publish_phases("1.2.3")
    return [[path.name for path in phase] for phase in phases]


def test_a_build_leg_packs_its_own_platform_and_the_main_package(packing: Calls) -> None:
    assert _packed() == [["nondum-aarch64-apple-darwin.tgz"], ["nondum.tgz"]]
    assert ["bun", "run", "build"] in packing


@pytest.mark.usefixtures("packing")
def test_with_every_wheel_downloaded_each_platform_is_packed_before_the_main_package() -> None:
    Path("artifacts").mkdir()

    assert _packed() == [
        ["nondum-aarch64-apple-darwin.tgz", "nondum-x86_64-pc-windows-msvc.tgz"],
        ["nondum.tgz"],
    ]


def _installed(version: str, lint_code: int) -> Answer:
    def answer(args: list[str]) -> tuple[int, str]:
        if args[-1] == "--version":
            return 0, f"nondum {version}\n"
        if "lint" in args:
            return lint_code, ""
        return 0, ""

    return answer


def test_the_rehearsal_installs_this_version_from_the_local_registry(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls = _answer(monkeypatch, _installed("1.2.3", 1))

    with context():
        _Bakebook()._npm_rehearse("http://127.0.0.1:1/", "1.2.3")

    install = next(call for call in calls if call[:2] == ["npm", "install"])
    assert install[-3:] == ["--registry", "http://127.0.0.1:1/", "nondum@1.2.3"]


@pytest.mark.parametrize(("version", "lint_code"), [("1.2.2", 1), ("1.2.3", 0), ("1.2.3", 2)])
def test_the_rehearsal_refuses_another_version_or_a_lost_exit_code(
    monkeypatch: pytest.MonkeyPatch, version: str, lint_code: int
) -> None:
    _answer(monkeypatch, _installed(version, lint_code))
    bakebook = _Bakebook()

    with context(), pytest.raises(typer.Exit):
        bakebook._npm_rehearse("http://127.0.0.1:1/", "1.2.3")


def _jobs(workflow: str) -> dict[str, Any]:
    text = (WORKFLOWS / f"{workflow}.yml").read_text(encoding="utf-8")
    return yaml.safe_load(text)["jobs"]


def test_every_pull_request_of_this_repo_rehearses_npm() -> None:
    job = _jobs("ci")["deploy-local-npm"]

    assert set(job["needs"]) == {"check-trust", "build", "zerv-versioning"}
    assert job["if"] == f"${{{{ github.event_name != 'workflow_dispatch' && {TRUSTED} }}}}"
    assert job["env"]["REGISTRY"] == "local-npm"


@pytest.mark.parametrize("workflow", ["ci", "cd"])
def test_the_rehearsal_cannot_upload(workflow: str) -> None:
    job = _jobs(workflow)["deploy-local-npm"]

    assert job["permissions"] == {"contents": "read"}
    assert "secrets." not in str(job)


def test_the_ci_upload_has_the_gate_of_the_crate_upload() -> None:
    jobs = _jobs("ci")
    npm, crates = jobs["deploy-npm"], jobs["deploy-crates"]

    assert npm["if"] == crates["if"]
    assert "needs.check-pre-release.outputs.is_valid == 'true'" in npm["if"]
    assert TRUSTED in npm["if"]
    assert set(npm["needs"]) == {"check-trust", "build", "check-pre-release"}


def test_a_release_uploads_only_what_was_built_and_never_from_a_fork() -> None:
    job = _jobs("cd")["deploy-npm"]

    assert job["if"] == f"${{{{ {TRUSTED} }}}}"
    assert set(job["needs"]) == {"check-trust", "build"}
