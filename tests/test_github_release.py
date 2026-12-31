import pytest

from scripts.bakefile.mixins.github_release import _is_prerelease, _version_key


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
