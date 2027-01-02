from bakelib import (
    BaseFactory,
    BaseLibSpace,
    CodecovSpace,
    LocalMarkdownTrackerFactory,
    MintlifySpace,
    PreCommitSpace,
    PythonSpace,
    RenovateSpace,
    RustSpace,
    SecurityGitHubActionsSpace,
    SonarQubeSpace,
    ZervFlowFactory,
    ZervFlowGitHubSettingsSpace,
)
from bakelib.spaces.github_actions import ZERV_FLOW_PYTHON_LIB

from scripts.bakefile.mixins import (
    CargoTestMixin,
    CrateMixin,
    NightlyToolchainMixin,
    NpmMixin,
    RootPythonLintMixin,
    RootPythonTestMixin,
    RulesetsMixin,
    WheelMixin,
)


class MyBakebook(
    WheelMixin,
    CargoTestMixin,
    NightlyToolchainMixin,
    CrateMixin,
    RootPythonLintMixin,
    RootPythonTestMixin,
    SonarQubeSpace,
    CodecovSpace,
    RustSpace,
    PythonSpace,
    NpmMixin,
    RulesetsMixin,
    ZervFlowFactory,
    ZervFlowGitHubSettingsSpace,
    SecurityGitHubActionsSpace,
    RenovateSpace,
    MintlifySpace,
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
