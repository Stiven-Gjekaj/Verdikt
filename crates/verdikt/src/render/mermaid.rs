//! The conflict graph for Mermaid, for example in a README file.

use verdikt_core::report::Report;

/// Render the graph. The node ids are `m0`, `m1`, and so on, because
/// Mermaid does not accept all characters in an id. The name is the label.
pub fn render(report: &Report) -> String {
    let mut out = String::from("graph LR\n");
    for (i, m) in report.mods.iter().enumerate() {
        out.push_str(&format!("  m{i}[\"{}\"]\n", escape(&m.name)));
    }
    let id = |name: &str| {
        report
            .mods
            .iter()
            .position(|m| m.name == name)
            .map(|i| format!("m{i}"))
            .unwrap_or_default()
    };
    for p in &report.pairs {
        let noun = if p.count == 1 { "file" } else { "files" };
        out.push_str(&format!(
            "  {} ---|\"{} {noun}, {}\"| {}\n",
            id(&p.mod_a),
            p.count,
            p.max_severity,
            id(&p.mod_b)
        ));
    }
    out
}

/// Mermaid uses `#quot;` for a quote inside a label.
fn escape(text: &str) -> String {
    text.replace('"', "#quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_quotes() {
        assert_eq!(escape("a \"b\""), "a #quot;b#quot;");
    }
}
