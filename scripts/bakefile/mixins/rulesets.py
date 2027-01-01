from bakelib import GitHubRuleset, GitHubSettingsSpace
from bakelib.spaces.github_settings.space import DEFAULT_BRANCH_RULESET, RELEASE_TAGS_RULESET


class RulesetsMixin(GitHubSettingsSpace):
    def _get_github_rulesets(self) -> list[GitHubRuleset]:
        return [*super()._get_github_rulesets(), DEFAULT_BRANCH_RULESET, RELEASE_TAGS_RULESET]
