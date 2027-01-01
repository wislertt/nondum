from bakelib import CiStep, RustSpace

NIGHTLY_TOOLCHAIN = """\
- name: install-nightly-toolchain
  run: rustup toolchain install nightly --component rustfmt --component clippy

"""


class NightlyToolchainMixin(RustSpace):
    # the nightly that rustup installs on demand has neither rustfmt nor clippy
    def _get_ci_steps(self) -> dict[str, CiStep]:
        return {
            **super()._get_ci_steps(),
            "install-nightly-toolchain": CiStep(
                "after_install", NIGHTLY_TOOLCHAIN, frozenset({"lint"})
            ),
        }
