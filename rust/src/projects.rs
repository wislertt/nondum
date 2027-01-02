use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// The folders of a monorepo's projects, each as its folder names; `*` is any one.
#[derive(Default)]
pub struct Projects(Vec<Vec<String>>);

impl Projects {
    pub fn new(patterns: &[String]) -> Result<Self, String> {
        patterns
            .iter()
            .map(|pattern| {
                let trimmed = pattern.strip_suffix('/').unwrap_or(pattern);
                let names: Vec<String> = trimmed.split('/').map(str::to_string).collect();
                if names
                    .iter()
                    .any(|name| matches!(name.as_str(), "" | "." | ".." | "**"))
                {
                    return Err(format!(
                        "projects: `{pattern}` is not a project folder, such as `services/*`"
                    ));
                }
                if names.iter().any(|name| name != "*" && name.contains('*')) {
                    return Err(format!(
                        "projects: in `{pattern}`, `*` stands for one whole folder name"
                    ));
                }
                Ok(names)
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The deepest project folder that `file` is in; both from the folder of the config.
    pub fn of(&self, file: &Path) -> Option<PathBuf> {
        let folders: Vec<&OsStr> = file
            .parent()?
            .components()
            .map(Component::as_os_str)
            .collect();
        let holds = |names: &&Vec<String>| {
            names.len() <= folders.len()
                && names
                    .iter()
                    .zip(&folders)
                    .all(|(name, folder)| name == "*" || OsStr::new(name) == *folder)
        };
        let depth = self.0.iter().filter(holds).map(Vec::len).max()?;
        Some(folders[..depth].iter().collect())
    }
}
