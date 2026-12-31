from bakelib import (
    BaseFactory,
    BaseLibSpace,
    LocalMarkdownTrackerFactory,
    PreCommitSpace,
    PythonSpace,
    RenovateSpace,
    RustSpace,
    SecurityGitHubActionsSpace,
    ZervFlowFactory,
    ZervFlowGitHubSettingsSpace,
)
from bakelib.spaces.github_actions import ZERV_FLOW_PYTHON_LIB

from scripts.bakefile.mixins import (
    CargoTestMixin,
    CrateMixin,
    NightlyToolchainMixin,
    NoCoverageServicesMixin,
    NpmMixin,
    RootPythonLintMixin,
    RootPythonTestMixin,
    UploadGateMixin,
    WheelMixin,
)


class MyBakebook(
    WheelMixin,
    UploadGateMixin,
    CargoTestMixin,
    NightlyToolchainMixin,
    CrateMixin,
    NoCoverageServicesMixin,
    RootPythonLintMixin,
    RootPythonTestMixin,
    RustSpace,
    PythonSpace,
    NpmMixin,
    ZervFlowFactory,
    ZervFlowGitHubSettingsSpace,
    SecurityGitHubActionsSpace,
    RenovateSpace,
    PreCommitSpace,
    LocalMarkdownTrackerFactory,
    BaseFactory,
    BaseLibSpace,
):
    bake_manage_content = True
    rust_project_dir = "rust"
    python_project_dir = "python"
    node_project_dir = "nodejs"
    zerv_flow = ZERV_FLOW_PYTHON_LIB
    # every pull request builds all targets once; its deploys still wait for the label
    ci_build = "always"


bakebook = MyBakebook()
