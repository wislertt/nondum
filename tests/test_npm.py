import json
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
OWN_REPO = (
    "(!github.event.pull_request || "
    "github.event.pull_request.head.repo.full_name == github.repository)"
)


class _Bakebook(NpmMixin):
    node_project_dir = str(ROOT / "nodejs")


TOKEN_ACCESS = ("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL")
Answer = Callable[[list[str]], tuple[int, str]]


def _answer(monkeypatch: pytest.MonkeyPatch, answer: Answer) -> list[list[str]]:
    calls: list[list[str]] = []

    def run(_: Context, cmd: Any, **options: Any) -> subprocess.CompletedProcess[str]:
        args = cmd.split() if isinstance(cmd, str) else [str(part) for part in cmd]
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


def test_packing_keeps_that_order_and_builds_without_token_access(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr("scripts.bakefile.mixins.npm.extract_release_binaries", lambda *_: [])

    def answer(args: list[str]) -> tuple[int, str]:
        if "--out" in args:
            out = Path(args[args.index("--out") + 1])
            for name in ("nondum-linux-x64", "nondum", "nondum-win32-arm64"):
                (out / name).mkdir(parents=True)
        if args[:2] == ["npm", "pack"]:
            packed = [Path(arg).name for arg in args[args.index("--pack-destination") + 2 :]]
            return 0, json.dumps([{"filename": f"{name}.tgz"} for name in packed])
        return 0, ""

    calls = _answer(monkeypatch, answer)
    with context():
        phases = _Bakebook()._npm_publish_phases("1.2.3")

    assert [[path.name for path in phase] for phase in phases] == [
        ["nondum-linux-x64.tgz", "nondum-win32-arm64.tgz"],
        ["nondum.tgz"],
    ]
    assert ["bun", "run", "build"] in calls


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

    assert job["needs"] == ["build", "zerv-versioning"]
    assert job["if"] == f"${{{{ github.event_name != 'workflow_dispatch' && {OWN_REPO} }}}}"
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
    assert OWN_REPO in npm["if"]
    assert set(npm["needs"]) == set(crates["needs"])
    assert {"build", "test", "lint", "check-pre-release"} <= set(npm["needs"])


@pytest.mark.parametrize("workflow", ["ci", "cd"])
def test_the_upload_may_only_read_the_repo_and_prove_who_it_is(workflow: str) -> None:
    job = _jobs(workflow)["deploy-npm"]

    assert job["permissions"] == {"contents": "read", "id-token": "write"}
    assert job["uses"].endswith("/.github/workflows/deploy-npm.yml")


def test_a_release_uploads_only_what_was_built_and_never_from_a_fork() -> None:
    job = _jobs("cd")["deploy-npm"]

    assert job["if"] == f"${{{{ {OWN_REPO} }}}}"
    assert set(job["needs"]) == {"build", "zerv-versioning"}
