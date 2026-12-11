//! The conflict graph for Graphviz.

use verdikt_core::Severity;
use verdikt_core::report::Report;

/// Render the graph. Each mod is a node. Each pair of mods with conflicts
/// is an edge with the number of files and the highest severity.
pub fn render(report: &Report) -> String {
    let mut out = String::from(
        "graph verdikt {\n  graph [overlap=false, splines=true];\n  node [shape=box, style=rounded, fontname=\"Helvetica\"];\n  edge [fontname=\"Helvetica\", fontsize=10];\n",
    );
    for m in &report.mods {
        out.push_str(&format!("  {};\n", quote(&m.name)));
    }
    for p in &report.pairs {
        let noun = if p.count == 1 { "file" } else { "files" };
        out.push_str(&format!(
            "  {} -- {} [label={}, color=\"{}\", penwidth={:.1}];\n",
            quote(&p.mod_a),
            quote(&p.mod_b),
            quote(&format!("{} {noun}, {}", p.count, p.max_severity)),
            color(p.max_severity),
            1.0 + (p.count as f64).log2().max(0.0),
        ));
    }
    out.push_str("}\n");
    out
}

fn color(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "#d62728",
        Severity::High => "#ff7f0e",
        Severity::Medium => "#1f77b4",
        Severity::Low => "#2ca02c",
    }
}

/// A Graphviz string with each backslash and quote escaped.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_backslashes_and_quotes() {
        assert_eq!(quote(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(quote(r"C:\mods"), r#""C:\\mods""#);
    }
}
