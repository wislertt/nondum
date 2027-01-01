import json
import subprocess
from pathlib import Path
from typing import Any

import pytest
import typer
from bake import Context, context

from scripts.bakefile.mixins.github_release import _is_prerelease, _version_key
from scripts.bakefile.mixins.wheel import WheelMixin


@pytest.mark.parametrize(
    ("older", "newer"),
    [("v1.2.9", "v1.2.10"), ("v1.9.0", "v1.10.0"), ("v9.9.9", "v10.0.0")],
)
def test_versions_compare_as_numbers(older: str, newer: str) -> None:
    assert _version_key(older) < _version_key(newer)


@pytest.mark.parametrize("tag", ["v1.2.3-rc.4", "v1.2.3+build.9", "1.2.3"])
def test_only_the_three_version_numbers_count(tag: str) -> None:
    assert _version_key(tag) == [1, 2, 3]


@pytest.mark.parametrize(
    ("tag", "prerelease"),
    [
        ("v1.2.3", False),
        ("v1.2.3-rc.1", True),
        ("v0.0.1-beta.1.post.5", True),
        ("v1.2.3+linux-x64", False),
        ("v1.2.3-rc.1+linux-x64", True),
    ],
)
def test_a_prerelease_has_a_hyphen_before_any_build_metadata(tag: str, prerelease: bool) -> None:
    assert _is_prerelease(tag) is prerelease


ASSETS = [
    "nondum-aarch64-apple-darwin",
    "nondum-aarch64-pc-windows-msvc.exe",
    "nondum-aarch64-unknown-linux-gnu",
    "nondum-aarch64-unknown-linux-musl",
    "nondum-x86_64-apple-darwin",
    "nondum-x86_64-pc-windows-msvc.exe",
    "nondum-x86_64-unknown-linux-gnu",
    "nondum-x86_64-unknown-linux-musl",
]
Calls = list[list[str]]


class _Bakebook(WheelMixin):
    def _get_release_assets(self, artifacts_dir: Path) -> list[Path]:
        return [artifacts_dir / name for name in ASSETS]


def _fake_gh(
    monkeypatch: pytest.MonkeyPatch, *, draft: bool = False, assets: list[str] | None = None
) -> Calls:
    calls: Calls = []

    def run(_: Context, cmd: list[str], **__: Any) -> subprocess.CompletedProcess[str]:
        calls.append(cmd)
        shown: Any = None
        if cmd[:3] == ["gh", "release", "list"]:
            release = {"tagName": "v1.2.3", "isDraft": draft, "isLatest": not draft}
            shown = [] if assets is None else [release]
        if cmd[:3] == ["gh", "release", "view"]:
            if assets is None or cmd[3] != "v1.2.3":
                raise typer.Exit(1)
            shown = {"isDraft": draft, "assets": [{"name": name} for name in assets]}
        return subprocess.CompletedProcess(cmd, 0, json.dumps(shown), "")

    monkeypatch.setattr(Context, "run", run)
    return calls


def _changes(calls: Calls) -> list[str]:
    return [call[2] for call in calls if call[2] not in ("list", "view")]


def _deploy() -> None:
    with context():
        _Bakebook().deploy("1.2.3", registry="github-release")


def _check_deploy(version: str) -> None:
    with context():
        _Bakebook().check_deploy(version, registry="github-release")


@pytest.mark.parametrize("held", [[], ASSETS[:3], ASSETS])
def test_a_deploy_completes_a_draft_then_publishes_it(
    monkeypatch: pytest.MonkeyPatch, held: list[str]
) -> None:
    calls = _fake_gh(monkeypatch, draft=True, assets=held)

    _deploy()

    assert _changes(calls) == ["upload", "edit"]
    assert "--clobber" in calls[-2]


def test_a_deploy_creates_a_missing_release(monkeypatch: pytest.MonkeyPatch) -> None:
    calls = _fake_gh(monkeypatch)

    _deploy()

    assert _changes(calls) == ["create", "upload", "edit"]


def test_a_deploy_never_changes_a_complete_published_release(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    calls = _fake_gh(monkeypatch, assets=ASSETS)

    _deploy()

    assert _changes(calls) == []
    assert "v1.2.3 is already published" in "".join(capsys.readouterr())


def test_a_deploy_refuses_a_published_release_without_an_asset(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    calls = _fake_gh(monkeypatch, assets=ASSETS[1:])

    with pytest.raises(typer.Exit) as stopped:
        _deploy()

    assert stopped.value.exit_code == 1
    assert _changes(calls) == []
    assert ASSETS[0] in "".join(capsys.readouterr())


def test_the_check_passes_a_published_release_with_every_asset(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls = _fake_gh(monkeypatch, assets=ASSETS)

    _check_deploy("1.2.3")

    assert [call[:4] for call in calls] == [["gh", "release", "view", "v1.2.3"]]


@pytest.mark.parametrize(
    ("version", "draft", "assets"),
    [("9.9.9", False, ASSETS), ("1.2.3", True, ASSETS), ("1.2.3", False, ASSETS[1:])],
    ids=["no-release", "draft", "missing-asset"],
)
def test_the_check_refuses_a_release_users_cannot_install_from(
    monkeypatch: pytest.MonkeyPatch, version: str, draft: bool, assets: list[str]
) -> None:
    _fake_gh(monkeypatch, draft=draft, assets=assets)

    with pytest.raises(typer.Exit) as stopped:
        _check_deploy(version)
    assert stopped.value.exit_code == 1
