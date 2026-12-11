//! WebAssembly bindings for the Verdikt engine.
//!
//! The web page adds each mod to a [`Session`] and then calls
//! [`Session::analyze`]. The files stay in the memory of the browser. They
//! never go to a server.

use serde::{Deserialize, Serialize};
use verdikt_core::{ModSource, Profile, Registry, RunOptions, Severity, run};
use wasm_bindgen::prelude::*;

/// The version of the engine.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The names of the built-in game profiles.
#[wasm_bindgen]
pub fn profiles() -> Vec<String> {
    Profile::builtin_names()
        .into_iter()
        .map(String::from)
        .collect()
}

/// The options of a run, as the page sends them in JSON.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Options {
    game: String,
    deep: bool,
    suggest_order: bool,
    merge_ini: bool,
    min_severity: Severity,
    ignore: Vec<String>,
    default_ignores: bool,
    registry: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            game: "generic".into(),
            deep: true,
            suggest_order: true,
            merge_ini: true,
            min_severity: Severity::Low,
            ignore: Vec::new(),
            default_ignores: true,
            registry: true,
        }
    }
}

/// The result that goes back to the page.
#[derive(Serialize)]
struct Output<'a> {
    report: &'a verdikt_core::Report,
    merged: Vec<Merged<'a>>,
}

#[derive(Serialize)]
struct Merged<'a> {
    path: &'a str,
    text: &'a str,
}

/// A list of mods in load order.
#[wasm_bindgen]
#[derive(Default)]
pub struct Session {
    sources: Vec<ModSource>,
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Session {
        Session::default()
    }

    /// Add an archive (zip, 7z, BSA, or BA2) as the next mod.
    #[wasm_bindgen(js_name = addArchive)]
    pub fn add_archive(&mut self, name: String, data: Vec<u8>) {
        self.sources.push(ModSource::Bytes { name, data });
    }

    /// Add a file of a folder mod. The files of one folder can come in any
    /// order. A new folder name starts a new mod.
    #[wasm_bindgen(js_name = addFolderFile)]
    pub fn add_folder_file(&mut self, folder: String, path: String, data: Vec<u8>) {
        if let Some(ModSource::Files { name, files }) = self.sources.last_mut()
            && *name == folder
        {
            files.push((path, data));
            return;
        }
        self.sources.push(ModSource::Files {
            name: folder,
            files: vec![(path, data)],
        });
    }

    /// The number of mods in the session.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.sources.len()
    }

    /// Compare the mods. `options` is JSON. The result is JSON with the
    /// report and the merged INI files.
    pub fn analyze(&self, options: &str) -> Result<String, JsError> {
        analyze(&self.sources, options).map_err(|e| JsError::new(&e))
    }
}

fn analyze(sources: &[ModSource], options: &str) -> Result<String, String> {
    let options: Options = if options.trim().is_empty() {
        Options::default()
    } else {
        serde_json::from_str(options).map_err(|e| format!("bad options: {e}"))?
    };
    let profile = Profile::builtin(&options.game)
        .ok_or_else(|| format!("the game profile `{}` does not exist", options.game))?;
    let run_options = RunOptions {
        profile,
        extra_ignore: options.ignore,
        default_ignores: options.default_ignores,
        min_severity: options.min_severity,
        deep: options.deep,
        suggest_order: options.suggest_order,
        merge_ini: options.merge_ini,
        registry: options.registry.then(Registry::builtin),
    };
    let output = run(sources, &run_options).map_err(|e| e.to_string())?;
    let merged = output
        .merged
        .iter()
        .map(|(path, text)| Merged { path, text })
        .collect();
    serde_json::to_string(&Output {
        report: &output.report,
        merged,
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_files_group_into_mods() {
        let mut session = Session::new();
        session.add_folder_file("A".into(), "x.ini".into(), b"[S]\nk=1\n".to_vec());
        session.add_folder_file("A".into(), "y.dds".into(), b"y".to_vec());
        session.add_folder_file("B".into(), "x.ini".into(), b"[S]\nk=2\n".to_vec());
        assert_eq!(session.length(), 2);
        let json = analyze(&session.sources, r#"{"game": "generic"}"#).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["report"]["conflicts"][0]["path"], "x.ini");
        assert_eq!(value["report"]["conflicts"][0]["diff"]["kind"], "keys");
        assert_eq!(value["merged"][0]["path"], "x.ini");
    }

    #[test]
    fn bad_options_are_errors() {
        let session = Session::new();
        assert!(analyze(&session.sources, "{").is_err());
        assert!(analyze(&session.sources, r#"{"game": "nope"}"#).is_err());
        assert!(analyze(&session.sources, r#"{"other": 1}"#).is_err());
        let err = analyze(&session.sources, "").unwrap_err();
        assert!(err.contains("at least two mods"));
    }

    #[test]
    fn lists_profiles() {
        assert!(profiles().contains(&"generic".to_string()));
        assert!(!version().is_empty());
    }
}
