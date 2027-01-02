use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::parser::{Rule, Rules, is_owner_name};
use crate::projects::Projects;
use crate::scanner::Language;
use crate::view::{self, View};

const FILE_NAME: &str = "nondum.toml";
const DEFAULT_MARKERS: [&str; 4] = ["TODO", "FIXME", "HACK", "XXX"];
const DEFAULT_DUE_DAYS: u32 = 14;
pub const DEFAULT_UNSCHEDULED: Level = Level::Info;
pub const DEFAULT_READY: Level = Level::Warn;
pub const DEFAULT_OVERDUE: Level = Level::Error;
pub const DEFAULT_SYNTAX: Level = Level::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Levels {
    pub unscheduled: Option<Level>,
    pub ready: Option<Level>,
    pub overdue: Option<Level>,
    pub syntax: Option<Level>,
}

impl Levels {
    fn or(self, other: Self) -> Self {
        Self {
            unscheduled: self.unscheduled.or(other.unscheduled),
            ready: self.ready.or(other.ready),
            overdue: self.overdue.or(other.overdue),
            syntax: self.syntax.or(other.syntax),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Owner,
    Defer,
    Due,
    Link,
}

pub struct Config {
    /// The words the parser looks for: the markers and the forbidden words.
    pub rules: Rules,
    /// The same words in the order of the file, the forbidden ones last.
    pub words: Vec<String>,
    pub require: BTreeMap<String, Vec<Field>>,
    /// Owner to GitHub login.
    pub github: BTreeMap<String, String>,
    pub languages: Vec<Language>,
    levels: Levels,
    /// Only what a marker sets itself.
    marker_levels: BTreeMap<String, Levels>,
    projects: Projects,
    /// In the order of the file.
    views: Vec<(String, View)>,
    default_view: Option<String>,
    root: PathBuf,
    exclude: Gitignore,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Written {
    forbidden: Vec<String>,
    exclude: Vec<String>,
    due_days: Option<DueDays>,
    levels: Levels,
    markers: Option<BTreeMap<Spanned<String>, WrittenMarker>>,
    owners: BTreeMap<String, Owner>,
    require: Vec<Field>,
    languages: BTreeMap<String, WrittenLanguage>,
    projects: Vec<String>,
    default_view: Option<String>,
    views: BTreeMap<Spanned<String>, View>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WrittenMarker {
    due_days: Option<DueDays>,
    require: Option<Vec<Field>>,
    levels: Levels,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "toml::Value")]
enum DueDays {
    Days(u32),
    Off,
}

impl TryFrom<toml::Value> for DueDays {
    type Error = &'static str;

    fn try_from(value: toml::Value) -> Result<Self, Self::Error> {
        let days = value.as_integer().and_then(|days| days.try_into().ok());
        match (days, value.as_bool()) {
            (Some(days), _) => Ok(Self::Days(days)),
            (None, Some(false)) => Ok(Self::Off),
            _ => Err("`due_days` is a number of days, or `false` for no automatic due date"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Owner {
    github: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenLanguage {
    extensions: Vec<String>,
    #[serde(default)]
    line: Vec<String>,
    #[serde(default)]
    block: Vec<(String, String)>,
    #[serde(default)]
    strings: Vec<String>,
}

pub fn find(folder: &Path) -> Option<PathBuf> {
    for folder in folder.ancestors() {
        let file = folder.join(FILE_NAME);
        if file.is_file() {
            return Some(file);
        }
        if folder.join(".git").exists() {
            break;
        }
    }
    None
}

impl Config {
    /// Without a file, the defaults.
    pub fn load(file: Option<&Path>) -> Result<Self, String> {
        let Some(file) = file else {
            return Self::build(Written::default(), Path::new(""));
        };
        let fail = |error: String| format!("{}: {error}", file.display());
        let text = fs::read_to_string(file).map_err(|error| fail(error.to_string()))?;
        let written = toml::from_str(&text).map_err(|error| fail(toml_error(&error)))?;
        let root = file.parent().unwrap_or(Path::new(""));
        Self::build(written, root).map_err(fail)
    }

    fn build(written: Written, root: &Path) -> Result<Self, String> {
        let mut markers: Vec<(Spanned<String>, WrittenMarker)> = match written.markers {
            Some(markers) => markers.into_iter().collect(),
            None => DEFAULT_MARKERS
                .into_iter()
                .filter(|word| !written.forbidden.iter().any(|one| one == word))
                .map(|word| (Spanned::new(0..0, word.to_string()), Default::default()))
                .collect(),
        };
        markers.sort_by_key(|(word, _)| word.span().start);
        let mut words: Vec<String> = markers
            .iter()
            .map(|(word, _)| word.get_ref().clone())
            .collect();
        for word in &written.forbidden {
            if markers.iter().any(|(marker, _)| marker.get_ref() == word) {
                return Err(format!("`{word}` is both a marker and forbidden"));
            }
            if !words.contains(word) {
                words.push(word.clone());
            }
        }
        if let Some(word) = words.iter().find(|word| !is_marker_word(word)) {
            return Err(format!(
                "`{word}` is not a marker word: capitals, digits and `_`, starting with a capital"
            ));
        }
        let top = written.due_days.unwrap_or(DueDays::Days(DEFAULT_DUE_DAYS));
        let rule = |own: Option<DueDays>, forbidden: bool| {
            let from_defer = matches!(own.unwrap_or(top), DueDays::Days(_));
            let days = match (own, top) {
                (Some(DueDays::Days(days)), _) | (_, DueDays::Days(days)) => days,
                _ => DEFAULT_DUE_DAYS,
            };
            Rule {
                days,
                from_defer,
                forbidden,
            }
        };
        let mut rules = Rules::new();
        let mut require = BTreeMap::new();
        let mut marker_levels = BTreeMap::new();
        for (word, marker) in markers {
            let word = word.into_inner();
            rules.insert(word.clone(), rule(marker.due_days, false));
            let fields = marker.require.unwrap_or_else(|| written.require.clone());
            require.insert(word.clone(), fields);
            marker_levels.insert(word, marker.levels);
        }
        for word in written.forbidden {
            rules.insert(word, rule(None, true));
        }
        let mut github = BTreeMap::new();
        for (owner, entry) in written.owners {
            if !is_owner_name(&owner) {
                return Err(format!("[owners] `{owner}` is not an owner name"));
            }
            let login = entry.github;
            // The login is printed unescaped, so that GitHub notifies the person.
            let valid = !login.is_empty()
                && login
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !valid {
                return Err(format!("[owners] `{login}` is not a GitHub login"));
            }
            github.insert(owner, login);
        }
        let languages = written
            .languages
            .into_iter()
            .map(|(name, language)| {
                Language::new(
                    language.extensions,
                    language.line,
                    language.block,
                    language.strings,
                )
                .map_err(|error| format!("[languages.{name}] {error}"))
            })
            .collect::<Result<_, _>>()?;
        let mut views: Vec<(Spanned<String>, View)> = written.views.into_iter().collect();
        views.sort_by_key(|(name, _)| name.span().start);
        let views: Vec<(String, View)> = views
            .into_iter()
            .map(|(name, view)| (name.into_inner(), view))
            .collect();
        for (name, view) in &views {
            if let Some(mistake) = view.mistake(&words) {
                return Err(format!("[views.{name}] {mistake}"));
            }
        }
        let mut exclude = GitignoreBuilder::new(root);
        for pattern in &written.exclude {
            exclude
                .add_line(None, pattern)
                .map_err(|error| format!("exclude: {error}"))?;
        }
        let exclude = exclude
            .build()
            .map_err(|error| format!("exclude: {error}"))?;
        let config = Self {
            rules,
            words,
            require,
            github,
            languages,
            levels: written.levels,
            marker_levels,
            projects: Projects::new(&written.projects)?,
            views,
            default_view: written.default_view,
            root: root.to_path_buf(),
            exclude,
        };
        config
            .default_view()
            .map_err(|error| format!("default_view: {error}"))?;
        Ok(config)
    }

    /// The view and its name.
    pub fn view(&self, name: &str) -> Result<(String, View), String> {
        if let Some(found) = self.views.iter().find(|(one, _)| one == name) {
            return Ok(found.clone());
        }
        let known: Vec<String> = self.views.iter().map(|(name, _)| name.clone()).collect();
        Err(match known.as_slice() {
            [] => format!("no view `{name}`; no view is set up in {FILE_NAME}"),
            known => format!("no view `{name}`; the views are {}", view::names(known)),
        })
    }

    pub fn default_view(&self) -> Result<Option<(String, View)>, String> {
        let name = self.default_view.as_deref();
        name.map(|name| self.view(name)).transpose()
    }

    /// A flag wins, then the marker's own level, then `[levels]`.
    pub fn levels_of(&self, word: &str, flags: Levels) -> Levels {
        let own = self.marker_levels.get(word).copied().unwrap_or_default();
        flags.or(own).or(self.levels)
    }

    /// The folder of the project `path` is in, and that folder from the config's own.
    pub fn project(&self, path: &Path) -> Option<(PathBuf, PathBuf)> {
        let inside = self.projects.of(path.strip_prefix(&self.root).ok()?)?;
        Some((self.root.join(&inside), inside))
    }

    pub fn excludes(&self, path: &Path, is_folder: bool) -> bool {
        if self.exclude.is_empty() {
            return false;
        }
        path.strip_prefix(&self.root).is_ok_and(|inside| {
            !inside.as_os_str().is_empty()
                && self
                    .exclude
                    .matched_path_or_any_parents(inside, is_folder)
                    .is_ignore()
        })
    }
}

fn toml_error(error: &toml::de::Error) -> String {
    let removed = error.message().starts_with("unknown field `due`")
        && error.message().contains("`due_days`");
    if removed {
        format!("{error}write `due_days = false` for no automatic due date")
    } else {
        error.to_string()
    }
}

fn is_marker_word(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_uppercase())
        && word
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}
