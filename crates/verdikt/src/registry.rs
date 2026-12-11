//! The `registry` commands, and the choice of registry for `check`.

use crate::cli::RegistryCommand;
use crate::input::InputError;
use std::path::{Path, PathBuf};
use verdikt_core::registry::fingerprint;
use verdikt_core::{BuildOptions, ModSource, Registry, ingest};

/// Where `registry update` downloads the newest registry from.
pub const DEFAULT_URL: &str = "https://raw.githubusercontent.com/Stiven-Gjekaj/Verdikt/main/crates/verdikt-core/data/registry.json";

/// The file that `registry update` writes. `VERDIKT_CACHE_DIR` changes the
/// folder.
pub fn cache_file() -> Option<PathBuf> {
    let dir = match std::env::var_os("VERDIKT_CACHE_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => dirs::cache_dir()?.join("verdikt"),
    };
    Some(dir.join("registry.json"))
}

/// The registry for a check: the downloaded copy if it is there and valid,
/// else the copy from the time of the build. The text says which.
pub fn load() -> (Registry, String) {
    if let Some(path) = cache_file()
        && let Ok(text) = std::fs::read_to_string(&path)
    {
        match Registry::from_json(&text) {
            Ok(registry) => return (registry, format!("downloaded copy at {}", path.display())),
            Err(e) => eprintln!(
                "warning: the downloaded registry at {} is not valid ({e}); using the built-in copy",
                path.display()
            ),
        }
    }
    (Registry::builtin(), "built-in copy".to_string())
}

/// Run a `registry` command.
pub fn run(command: RegistryCommand) -> Result<i32, Box<dyn std::error::Error>> {
    match command {
        RegistryCommand::Show => {
            let (registry, source) = load();
            println!("Registry: {source}, {} entries", registry.entries.len());
            for entry in &registry.entries {
                println!(
                    "  {:<8}  {}  [{}, {}]",
                    entry.severity.as_str().to_uppercase(),
                    entry.title,
                    entry.id,
                    entry.game
                );
            }
            Ok(0)
        }
        RegistryCommand::Update { url } => {
            let path =
                cache_file().ok_or_else(|| InputError("no cache folder on this system".into()))?;
            let text = download(&url)?;
            let registry = Registry::from_json(&text)?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let temp = path.with_extension("json.part");
            std::fs::write(&temp, &text)?;
            std::fs::rename(&temp, &path)?;
            println!(
                "Downloaded {} entries to {}",
                registry.entries.len(),
                path.display()
            );
            Ok(0)
        }
        RegistryCommand::Fingerprint { path, files } => {
            let source = ModSource::Path(path);
            let manifest = ingest(&source, &BuildOptions::default())?;
            print!("{}", fingerprint(&manifest, files));
            Ok(0)
        }
        RegistryCommand::Build {
            entries,
            output,
            check,
        } => build(&entries, &output, check),
    }
}

fn download(url: &str) -> Result<String, Box<dyn std::error::Error>> {
    // The process uses the ring crypto provider for TLS, because it builds
    // on each release target without a C toolchain. Rustls marks it as
    // deprecated only because it has no post-quantum key exchange, which
    // does not matter for the download of a public file. A second call to
    // install it fails, which is not a problem.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent(concat!("verdikt/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let text = agent.get(url).call()?.body_mut().read_to_string()?;
    Ok(text)
}

/// Build the registry file from the entry files. With `check`, compare it
/// with the file that is there and fail if they differ.
fn build(entries: &Path, output: &Path, check: bool) -> Result<i32, Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    let dir = std::fs::read_dir(entries)
        .map_err(|e| InputError(format!("cannot read {}: {e}", entries.display())))?;
    for item in dir {
        let path = item?.path();
        if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            files.push((name, std::fs::read_to_string(&path)?));
        }
    }
    files.sort();
    let registry = Registry::from_entries(&files)?;
    let text = registry.to_json();
    if check {
        // Compare the content, not the bytes. Git on Windows can check the
        // file out with other line ends, and the content is still the same.
        let current = std::fs::read_to_string(output)
            .ok()
            .and_then(|t| Registry::from_json(&t).ok());
        if current.as_ref() != Some(&registry) {
            eprintln!(
                "error: {} is not up to date; run `verdikt registry build`",
                output.display()
            );
            return Ok(1);
        }
        println!(
            "{} is up to date ({} entries)",
            output.display(),
            registry.entries.len()
        );
        return Ok(0);
    }
    std::fs::write(output, &text)?;
    println!(
        "Wrote {} entries to {}",
        registry.entries.len(),
        output.display()
    );
    Ok(0)
}
