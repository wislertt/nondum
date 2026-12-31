from bakelib import PythonSpace, RustSpace, TestStep, TestSteps


class CargoTestMixin(RustSpace):
    def _get_test_steps(self, **options: object) -> TestSteps:
        return (
            super()
            ._get_test_steps(**options)
            .add(
                {
                    "cargo-test": TestStep(
                        lambda: self._rust_run("cargo test"),
                        at="test",
                        help="Run the crate's tests",
                    )
                }
            )
        )


class RootPythonTestMixin(PythonSpace):
    def _get_test_steps(self, **options: object) -> TestSteps:
        return (
            super()
            ._get_test_steps(**options)
            .add(
                {
                    "root-pytest": TestStep(
                        lambda: self.ctx.run("uv run pytest tests"),
                        at="test",
                        help="Run the tests of the release tooling",
                    )
                }
            )
        )
