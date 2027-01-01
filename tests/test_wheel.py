import zipfile
from pathlib import Path

import pytest
import typer

from scripts.bakefile.mixins.wheel import extract_release_binaries

TARGETS = [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
]


def _wheel(path: Path, *names: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w") as wheel:
        wheel.writestr("nondum-1.2.3.dist-info/METADATA", "Name: nondum\n")
        for name in names:
            wheel.writestr(f"nondum-1.2.3.data/scripts/{name}", f"program of {path.parent.name}")


@pytest.fixture
def artifacts(tmp_path: Path) -> Path:
    folder = tmp_path / "artifacts"
    for target in TARGETS:
        name = "nondum.exe" if "windows" in target else "nondum"
        _wheel(folder / f"dist-{target}" / "nondum.whl", name)
    (folder / "dist-x86_64-unknown-linux-gnu" / "nondum-1.2.3.tar.gz").write_text("sdist")
    return folder


def _assert_refused(artifacts: Path, out: Path) -> None:
    with pytest.raises(typer.Exit) as stopped:
        extract_release_binaries(artifacts, out)
    assert stopped.value.exit_code == 1


def test_each_target_gives_its_own_program(artifacts: Path, tmp_path: Path) -> None:
    binaries = extract_release_binaries(artifacts, tmp_path / "bin")

    assert {path.name: path.read_text() for path in binaries} == {
        f"nondum-{target}{'.exe' if 'windows' in target else ''}": f"program of dist-{target}"
        for target in TARGETS
    }


def test_a_missing_target_stops_the_release(artifacts: Path, tmp_path: Path) -> None:
    (artifacts / "dist-aarch64-apple-darwin").rename(tmp_path / "elsewhere")

    _assert_refused(artifacts, tmp_path / "bin")


def test_an_unknown_target_stops_the_release(artifacts: Path, tmp_path: Path) -> None:
    _wheel(artifacts / "dist-riscv64-unknown-linux-gnu" / "nondum.whl", "nondum")

    _assert_refused(artifacts, tmp_path / "bin")


def test_a_second_wheel_for_a_target_stops_the_release(artifacts: Path, tmp_path: Path) -> None:
    _wheel(artifacts / "dist-aarch64-apple-darwin" / "old.whl", "nondum")

    _assert_refused(artifacts, tmp_path / "bin")


@pytest.mark.parametrize("names", [(), ("other",), ("nondum", "nondum.exe")])
def test_a_wheel_without_exactly_one_program_stops_the_release(
    artifacts: Path, tmp_path: Path, names: tuple[str, ...]
) -> None:
    _wheel(artifacts / "dist-aarch64-apple-darwin" / "nondum.whl", *names)

    _assert_refused(artifacts, tmp_path / "bin")
