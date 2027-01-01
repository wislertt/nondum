import json
from pathlib import Path
from typing import Any

import pytest
from bake import Context, context

from scripts.bakefile.mixins.testing import CargoTestMixin, RootPythonTestMixin

ROOT = Path(__file__).resolve().parents[1]


class _Bakebook(CargoTestMixin, RootPythonTestMixin):
    pass


def _sonar() -> dict[str, str]:
    lines = (ROOT / "sonar-project.properties").read_text(encoding="utf-8").splitlines()
    return dict(line.split("=", 1) for line in lines if line and not line.startswith("#"))


def test_sonarqube_reads_the_report_of_the_crate_tests(monkeypatch: pytest.MonkeyPatch) -> None:
    commands: list[str] = []

    def record(_: Context, cmd: str, **__: Any) -> None:
        commands.append(cmd)

    monkeypatch.setattr(Context, "run", record)
    with context():
        _Bakebook()._get_test_steps()["cargo-test"].run()

    folder, report = _sonar()["sonar.rust.cobertura.reportPaths"].split("/")
    assert f"--out Xml --output-dir {folder} " in commands[0]
    assert report == "cobertura.xml"


def test_sonarqube_reads_the_report_of_the_npm_tests() -> None:
    script = json.loads((ROOT / "nodejs/package.json").read_text(encoding="utf-8"))["scripts"]
    report = _sonar()["sonar.javascript.lcov.reportPaths"]

    assert f"--test-reporter-destination={report} " in script["test"]


def test_ci_hands_over_every_report_that_sonarqube_reads_and_no_other() -> None:
    reports = {path for key, path in _sonar().items() if key.endswith("reportPaths")}

    assert _Bakebook()._get_ci_report_files() == reports


@pytest.mark.parametrize("key", ["sonar.sources", "sonar.tests"])
def test_every_folder_that_sonarqube_scans_exists(key: str) -> None:
    assert [folder for folder in _sonar()[key].split(",") if not (ROOT / folder).is_dir()] == []
