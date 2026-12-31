import subprocess
from pathlib import Path
from typing import Any

import pytest
import yaml
from bake import Context, context

from scripts.bakefile.mixins.crate import CrateMixin

DEPLOY_CRATES = Path(__file__).resolve().parents[1] / ".github/workflows/deploy-crates.yml"
REAL_UPLOAD = "${{ !inputs.dry_run }}"


class _Bakebook(CrateMixin):
    pass


Calls = list[tuple[str, dict[str, str]]]


@pytest.fixture
def cargo(monkeypatch: pytest.MonkeyPatch) -> Calls:
    calls: Calls = []

    def record(_: Context, cmd: str, **kwargs: Any) -> subprocess.CompletedProcess[str]:
        calls.append((cmd, kwargs["env"]))
        return subprocess.CompletedProcess(args=cmd, returncode=0, stdout="", stderr="")

    monkeypatch.setattr(Context, "run", record)
    return calls


def test_the_upload_holds_the_token_and_builds_nothing(cargo: Calls) -> None:
    _Bakebook().get_publisher("crates").upload(context(), "made-up")

    assert cargo == [
        ("cargo publish --allow-dirty --no-verify", {"CARGO_REGISTRY_TOKEN": "made-up"})
    ]


def test_the_check_builds_the_crate_without_a_token(cargo: Calls) -> None:
    _Bakebook().get_publisher("crates").upload(context(), None, check=True)

    assert cargo == [("cargo publish --allow-dirty --dry-run", {})]


def test_the_workflow_builds_the_crate_before_a_token_exists() -> None:
    jobs = yaml.safe_load(DEPLOY_CRATES.read_text(encoding="utf-8"))["jobs"]
    job = jobs["deploy-crates"]
    steps = job["steps"][-4:]
    verify, auth, deploy, _ = steps

    names = [step["name"] for step in steps]
    assert names == ["verify-crate", "crates-io-auth", "deploy", "check-deploy"]
    assert verify["if"] == auth["if"] == REAL_UPLOAD
    assert set(job["env"]) == {"REGISTRY", "VERSION", "DRY_RUN"}
    assert "env" not in verify
    assert not any("continue-on-error" in part for part in (job, *steps))
    assert verify["run"] == (
        "env -u ACTIONS_ID_TOKEN_REQUEST_TOKEN -u ACTIONS_ID_TOKEN_REQUEST_URL "
        'bake deploy --registry "$REGISTRY" --version "$VERSION" --dry-run'
    )
    assert "if" not in deploy
    assert deploy["run"] == (
        'bake deploy --registry "$REGISTRY" --version "$VERSION" ${DRY_RUN:+"$DRY_RUN"}'
    )
