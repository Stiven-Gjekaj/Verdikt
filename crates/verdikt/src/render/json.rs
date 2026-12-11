//! The JSON report.

use verdikt_core::report::Report;

/// Render the full report as JSON, with a line break at the end.
pub fn render(report: &Report) -> String {
    let mut text = serde_json::to_string_pretty(report).expect("a report is valid JSON");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use verdikt_core::{ModSource, RunOptions, run};

    #[test]
    fn json_has_the_schema_and_the_conflicts() {
        let zip = crate::render::text::tests::zip;
        let sources = vec![
            ModSource::Bytes {
                name: "A.zip".into(),
                data: zip(&[("a.esp", b"1")]),
            },
            ModSource::Bytes {
                name: "B.zip".into(),
                data: zip(&[("a.esp", b"2")]),
            },
        ];
        let report = run(&sources, &RunOptions::default()).unwrap().report;
        let value: serde_json::Value = serde_json::from_str(&render(&report)).unwrap();
        assert_eq!(value["schema"], 1);
        assert_eq!(value["conflicts"][0]["path"], "a.esp");
        assert_eq!(value["conflicts"][0]["severity"], "critical");
        assert_eq!(value["conflicts"][0]["winner"], "B");
        assert_eq!(value["conflicts"][0]["providers"][0]["mod"], "A");
        assert_eq!(value["pairs"][0]["mod_a"], "A");
        assert_eq!(value["mods"][0]["format"], "zip");
    }
}
