//! Turn the command line arguments into mod sources and options.

use crate::cli::InputArgs;
use std::path::{Path, PathBuf};
use verdikt_core::ingest::detect;
use verdikt_core::{ModSource, Profile, RunOptions};

/// An error in the input that the user must fix.
#[derive(Debug)]
pub struct InputError(pub String);

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InputError {}

/// The mod sources, in load order.
///
/// One folder argument is a folder of mods when it holds two or more mods
/// (folders or archives). Its mods load in name order, without letter case.
pub fn sources(paths: &[PathBuf]) -> Result<Vec<ModSource>, InputError> {
    for path in paths {
        if !path.exists() {
            return Err(InputError(format!("{} does not exist", path.display())));
        }
    }
    if paths.len() == 1 && paths[0].is_dir() {
        let children = mods_in_folder(&paths[0])?;
        if children.len() >= 2 {
            return Ok(children.into_iter().map(ModSource::Path).collect());
        }
        return Err(InputError(format!(
            "{} holds fewer than two mods; give two or more mods, or a folder of mods",
            paths[0].display()
        )));
    }
    if paths.len() < 2 {
        return Err(InputError(
            "give two or more mods, or one folder of mods".to_string(),
        ));
    }
    Ok(paths.iter().cloned().map(ModSource::Path).collect())
}

/// The folders and archives directly in `folder`, in name order.
fn mods_in_folder(folder: &Path) -> Result<Vec<PathBuf>, InputError> {
    let entries = std::fs::read_dir(folder)
        .map_err(|e| InputError(format!("cannot read {}: {e}", folder.display())))?;
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            let hidden = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            !hidden && (p.is_dir() || is_archive(p))
        })
        .collect();
    out.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    Ok(out)
}

fn is_archive(path: &Path) -> bool {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut magic = Vec::new();
    if file.take(8).read_to_end(&mut magic).is_err() {
        return false;
    }
    detect(&magic).is_some()
}

/// The run options that come from the input flags: the profile and the
/// ignore rules. The other options keep their default values.
pub fn run_options(args: &InputArgs) -> Result<RunOptions, Box<dyn std::error::Error>> {
    Ok(RunOptions {
        profile: profile(args)?,
        extra_ignore: args.ignore.clone(),
        default_ignores: !args.no_default_ignores,
        ..RunOptions::default()
    })
}

/// The game profile from `--profile` or `--game`.
pub fn profile(args: &InputArgs) -> Result<Profile, Box<dyn std::error::Error>> {
    if let Some(path) = &args.profile {
        let text = std::fs::read_to_string(path)
            .map_err(|e| InputError(format!("cannot read {}: {e}", path.display())))?;
        return Ok(Profile::from_toml(&path.display().to_string(), &text)?);
    }
    Profile::builtin(&args.game).ok_or_else(|| {
        InputError(format!(
            "the game profile `{}` does not exist; use one of: {}",
            args.game,
            Profile::builtin_names().join(", ")
        ))
        .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_mods_loads_in_name_order() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("b_mod")).unwrap();
        std::fs::create_dir(dir.path().join("A_mod")).unwrap();
        std::fs::write(dir.path().join("c.zip"), b"PK\x05\x06rest").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"text").unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        let found = sources(&[dir.path().to_path_buf()]).unwrap();
        let names: Vec<String> = found.iter().map(|s| s.mod_name()).collect();
        assert_eq!(names, ["A_mod", "b_mod", "c"]);
    }

    #[test]
    fn one_mod_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("only")).unwrap();
        assert!(sources(&[dir.path().to_path_buf()]).is_err());
        assert!(sources(&[dir.path().join("only")]).is_err());
    }

    #[test]
    fn a_missing_path_is_an_error() {
        let err = sources(&[PathBuf::from("/no/such/mod.zip"), PathBuf::from("x")]).unwrap_err();
        assert!(err.0.contains("does not exist"));
    }
}
