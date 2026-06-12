//! Graphviz `.dot` export (§8.3).

use crate::graph::types::{ConflictReport, Severity};

fn edge_color(sev: Severity) -> &'static str {
    match sev {
        Severity::Critical => "red",
        Severity::High => "orange",
        Severity::Medium => "blue",
        Severity::Low => "green",
    }
}

fn escape(name: &str) -> String {
    name.replace('"', "\\\"")
}

/// Render the conflict graph as a Graphviz `graph` document.
pub fn render(report: &ConflictReport) -> String {
    let mut out = String::from("graph verdikt {\n  node [shape=box];\n");
    for edge in &report.conflicts {
        let unit = if edge.count == 1 { "file" } else { "files" };
        out.push_str(&format!(
            "  \"{}\" -- \"{}\" [label=\"{} {} / {}\", color=\"{}\"];\n",
            escape(&edge.mod_a),
            escape(&edge.mod_b),
            edge.count,
            unit,
            edge.max_severity.token(),
            edge_color(edge.max_severity),
        ));
    }
    out.push_str("}\n");
    out
}
