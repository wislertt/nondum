from bakelib import CiStep, PythonSpace

# this repo has no Codecov or SonarQube Cloud project
SERVICE_STEPS = ("upload-coverage-reports-to-codecov", "sonarqube-scan")


class NoCoverageServicesMixin(PythonSpace):
    def _get_ci_steps(self) -> dict[str, CiStep]:
        steps = super()._get_ci_steps()
        return {name: step for name, step in steps.items() if name not in SERVICE_STEPS}
