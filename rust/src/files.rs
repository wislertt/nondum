//! Which files the named paths stand for, and the config of each.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ignore::WalkBuilder;

use crate::config::{self, Config};

/// Absolute paths, each once, with the config of the path that named it.
pub fn collect(paths: &[PathBuf]) -> Result<BTreeMap<PathBuf, Arc<Config>>, String> {
    let mut configs: BTreeMap<Option<PathBuf>, Arc<Config>> = BTreeMap::new();
    let mut files = BTreeMap::new();
    for named in paths {
        let fail = |error: std::io::Error| format!("{}: {error}", named.display());
        let kind = fs::metadata(named).map_err(fail)?;
        let path = resolve(named, kind.is_dir()).map_err(fail)?;
        let folder = if kind.is_dir() {
            path.as_path()
        } else {
            path.parent().unwrap_or(&path)
        };
        let found = config::find(folder);
        let config = match configs.get(&found) {
            Some(config) => Arc::clone(config),
            None => {
                let config = Arc::new(Config::load(found.as_deref())?);
                configs.insert(found, Arc::clone(&config));
                config
            }
        };
        if kind.is_dir() {
            walk(&path, &config, &mut files)?;
        } else if !kind.is_file() {
            return Err(format!("{}: not a file or a folder", named.display()));
        } else if !config.excludes(&path, false) {
            files.insert(path, config);
        }
    }
    Ok(files)
}

// A named link keeps its own name, so only the folders above it are resolved.
fn resolve(path: &Path, is_folder: bool) -> std::io::Result<PathBuf> {
    match (is_folder, path.file_name()) {
        (false, Some(name)) => {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty());
            Ok(fs::canonicalize(parent.unwrap_or(Path::new(".")))?.join(name))
        }
        _ => fs::canonicalize(path),
    }
}

fn walk(
    folder: &Path,
    config: &Arc<Config>,
    files: &mut BTreeMap<PathBuf, Arc<Config>>,
) -> Result<(), String> {
    let excluding = Arc::clone(config);
    let walker = WalkBuilder::new(folder)
        .hidden(false)
        .ignore(false)
        .filter_entry(move |entry| {
            let is_folder = entry.file_type().is_some_and(|kind| kind.is_dir());
            entry.file_name() != ".git" && !excluding.excludes(entry.path(), is_folder)
        })
        .build();
    for entry in walker {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry.file_type().is_some_and(|kind| kind.is_file()) {
            files.insert(entry.into_path(), Arc::clone(config));
        }
    }
    Ok(())
}
