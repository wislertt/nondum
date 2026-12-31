import re
from dataclasses import replace

from bakelib import ZervFlowGitHubActionsSpace
from bakelib.spaces.github_actions import ZervFlowJob, ZervFlowJobs

CI_UPLOAD_JOBS = ("deploy-test-pypi", "deploy-pypi", "deploy-crates", "deploy-npm")
CI_CHECK_JOBS = ("build", "test", "lint")
NEEDS = re.compile(r"^needs: \[(?P<jobs>[^\]]+)\]$", re.MULTILINE)


def _wait_for_checks(job: ZervFlowJob) -> ZervFlowJob:
    needs = NEEDS.search(job.text)
    if needs is None:
        raise ValueError(f"job {job.name!r} has no `needs: [...]` line to extend")
    jobs = ", ".join(dict.fromkeys([*CI_CHECK_JOBS, *needs["jobs"].split(", ")]))
    return replace(job, text=NEEDS.sub(f"needs: [{jobs}]", job.text, count=1))


class UploadGateMixin(ZervFlowGitHubActionsSpace):
    # a registry never takes a version twice, so a broken push must not use one up
    def _get_zerv_flow_jobs(self) -> ZervFlowJobs:
        flow = super()._get_zerv_flow_jobs()
        section = flow.ci.deploy_without_env
        for name in CI_UPLOAD_JOBS:
            position = section.index(name)
            section.jobs[position] = _wait_for_checks(section.jobs[position])
        return flow
