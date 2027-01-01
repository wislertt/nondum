import pytest

from tests.workflows import workflow_jobs


@pytest.mark.parametrize("registry", ["crates", "npm", "pypi", "test-pypi"])
@pytest.mark.parametrize("workflow", ["ci", "cd"])
def test_an_upload_proves_who_it_is_and_runs_no_project_code(workflow: str, registry: str) -> None:
    job = workflow_jobs(workflow)[f"deploy-{registry}"]

    assert job["environment"] == registry
    assert job["permissions"] == {"id-token": "write"}
    assert "secrets." not in str(job)
    assert not any("checkout" in step.get("uses", "") for step in job["steps"])
    assert not any("bake " in step.get("run", "") for step in job["steps"])


@pytest.mark.parametrize("registry", ["crates", "npm", "pypi", "test-pypi"])
def test_the_build_checks_what_the_upload_takes(registry: str) -> None:
    steps = {step["name"]: step for step in workflow_jobs("build")["build"]["steps"]}
    check = f"pre-deploy-{registry}"

    names = list(steps)
    assert names.index("build") < names.index(check) < names.index("upload-dist")
    assert f"--registry {registry} " in steps[check]["run"]
    assert steps[check]["run"].endswith(" --tier pre-deploy")


@pytest.mark.parametrize("workflow", ["ci", "cd"])
def test_a_pull_request_from_a_fork_is_not_trusted(workflow: str) -> None:
    (step,) = workflow_jobs(workflow)["check-trust"]["steps"]

    assert "github.event.pull_request.head.repo.full_name == github.repository" in str(step["env"])
