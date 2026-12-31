from bakelib import (
    BaseFactory,
    LocalMarkdownTrackerFactory,
    PreCommitSpace,
    PythonSpace,
    RenovateSpace,
    RustSpace,
    SecurityGitHubActionsSpace,
    ZervFlowFactory,
    ZervFlowGitHubSettingsSpace,
)
from bakelib.spaces.github_actions import ZERV_FLOW

from scripts.bakefile.mixins import (
    CargoTestMixin,
    NightlyToolchainMixin,
    NoCoverageServicesMixin,
    RootPythonLintMixin,
)


class MyBakebook(
    CargoTestMixin,
    NightlyToolchainMixin,
    NoCoverageServicesMixin,
    RootPythonLintMixin,
    RustSpace,
    PythonSpace,
    ZervFlowFactory,
    ZervFlowGitHubSettingsSpace,
    SecurityGitHubActionsSpace,
    RenovateSpace,
    PreCommitSpace,
    LocalMarkdownTrackerFactory,
    BaseFactory,
):
    bake_manage_content = True
    rust_project_dir = "rust"
    python_project_dir = "python"
    zerv_flow = ZERV_FLOW


bakebook = MyBakebook()
