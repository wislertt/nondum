import pytest
from bakelib.spaces.github_actions import ZervFlowJob

from scripts.bakefile.mixins.upload_gate import _wait_for_checks


def test_an_upload_waits_for_every_check_once_and_for_what_it_already_needed() -> None:
    job = ZervFlowJob("deploy-pypi", "name: deploy-pypi\nneeds: [build, zerv-versioning]\nif: x\n")

    waiting = _wait_for_checks(job)

    assert waiting.name == "deploy-pypi"
    assert waiting.text == (
        "name: deploy-pypi\nneeds: [build, test, lint, zerv-versioning]\nif: x\n"
    )


def test_only_the_needs_of_the_job_change() -> None:
    steps = "steps:\n- run: |\n    needs: [nothing]\n"
    job = ZervFlowJob("deploy-crates", f"needs: [zerv-versioning]\n{steps}")

    assert _wait_for_checks(job).text == f"needs: [build, test, lint, zerv-versioning]\n{steps}"


@pytest.mark.parametrize("text", ["name: deploy-pypi\n", "needs: build\n"])
def test_a_job_whose_needs_cannot_be_read_is_an_error(text: str) -> None:
    with pytest.raises(ValueError, match="deploy-pypi"):
        _wait_for_checks(ZervFlowJob("deploy-pypi", text))
