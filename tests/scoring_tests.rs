//! Severity scoring: one representative extension per rule row, plus fallbacks.

use verdikt::graph::types::Severity;
use verdikt::scoring::severity_for_path;

#[test]
fn one_extension_per_severity_row() {
    // Game logic → Critical.
    assert_eq!(severity_for_path("scripts/init.lua"), Severity::Critical);
    assert_eq!(severity_for_path("plugins/core.dll"), Severity::Critical);
    // Config → High.
    assert_eq!(severity_for_path("config/settings.ini"), Severity::High);
    assert_eq!(severity_for_path("data/values.json"), Severity::High);
    // Shader → High.
    assert_eq!(severity_for_path("shaders/light.hlsl"), Severity::High);
    // Mesh → Medium.
    assert_eq!(severity_for_path("meshes/rock.nif"), Severity::Medium);
    // Texture → Low.
    assert_eq!(severity_for_path("textures/rock.dds"), Severity::Low);
    // Audio → Low.
    assert_eq!(severity_for_path("sound/wind.wav"), Severity::Low);
}

#[test]
fn unknown_and_no_extension_default_to_medium() {
    assert_eq!(severity_for_path("data/blob.xyz"), Severity::Medium);
    assert_eq!(severity_for_path("readme"), Severity::Medium);
    // A leading-dot filename has no stem before the dot → not an extension.
    assert_eq!(severity_for_path(".gitignore"), Severity::Medium);
}

#[test]
fn severity_is_ordered() {
    assert!(Severity::Low < Severity::Medium);
    assert!(Severity::Medium < Severity::High);
    assert!(Severity::High < Severity::Critical);
}
