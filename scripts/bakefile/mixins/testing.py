from bakelib import PythonSpace, RustSpace, TestStep, TestSteps

# llvm, unlike ptrace, counts the program the tests start; other flags need their own target folder
CARGO_COVERAGE = (
    "cargo tarpaulin --engine llvm --target-dir target/tarpaulin "
    "--out Xml --output-dir coverage --timeout 600 --skip-clean --implicit-test-threads"
)


class CargoTestMixin(RustSpace):
    def _get_test_steps(self, **options: object) -> TestSteps:
        return (
            super()
            ._get_test_steps(**options)
            .add(
                {
                    "cargo-test": TestStep(
                        lambda: self.ctx.run(CARGO_COVERAGE),
                        at="test",
                        help="Run the crate's tests and write their coverage",
                    )
                }
            )
        )


class RootPythonTestMixin(PythonSpace):
    def _get_ci_report_files(self) -> set[str]:
        # super() adds python/coverage.xml, which no test writes, so CI would fail on it
        return {"coverage/cobertura.xml", "nodejs/coverage/lcov.info"}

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
