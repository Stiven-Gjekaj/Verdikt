//! Mermaid graph export (§8.4).

use crate::graph::types::ConflictReport;
use std::collections::HashMap;

fn escape(name: &str) -> String {
    name.replace('"', "&quot;")
}

/// Render the conflict graph as a Mermaid `graph LR` document.
///
/// Node ids are `n<index>` to sidestep Mermaid id character restrictions;
/// the display name lives in the bracket label.
pub fn render(report: &ConflictReport) -> String {
    let mut out = String::from("graph LR\n");
    let mut ids: HashMap<&str, String> = HashMap::new();
    for (i, m) in report.mods.iter().enumerate() {
        let id = format!("n{i}");
        out.push_str(&format!("  {id}[\"{}\"]\n", escape(&m.name)));
        ids.insert(m.name.as_str(), id);
    }
    for edge in &report.conflicts {
        let unit = if edge.count == 1 { "file" } else { "files" };
        let a = &ids[edge.mod_a.as_str()];
        let b = &ids[edge.mod_b.as_str()];
        out.push_str(&format!(
            "  {a} ---|\"{} {} / {}\"| {b}\n",
            edge.count,
            unit,
            edge.max_severity.token(),
        ));
    }
    out
}
