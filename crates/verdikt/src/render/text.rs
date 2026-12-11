//! The text report for a terminal.

use crate::color::Paint;
use std::fmt::Write;
use verdikt_core::Severity;
use verdikt_core::diff::FileDiff;
use verdikt_core::report::Report;

/// The most redundant files that the report lists by name.
const REDUNDANT_LIST_LIMIT: usize = 10;

/// Render the report as text. The text uses only ASCII characters.
pub fn render(report: &Report, paint: Paint, profile: &str) -> String {
    let mut out = String::new();
    let o = &mut out;
    let _ = writeln!(
        o,
        "{}  {} mods, profile {}",
        paint.bold(&report.generator.replacen("verdikt", "Verdikt", 1)),
        report.mods.len(),
        profile
    );

    let _ = writeln!(o, "\n{}", paint.bold("Mods, in load order"));
    let width = report.mods.iter().map(|m| m.name.len()).max().unwrap_or(0);
    for (i, m) in report.mods.iter().enumerate() {
        let _ = writeln!(
            o,
            "  {:>2}. {:<width$}  {:<6}  {} {}",
            i + 1,
            m.name,
            m.format.label(),
            thousands(m.files as u64),
            if m.files == 1 { "file" } else { "files" },
        );
    }

    section_conflicts(o, report, paint);

    if !report.redundant.is_empty() {
        let _ = writeln!(
            o,
            "\n{} {}",
            paint.bold("Identical copies"),
            paint.dim(&format!(
                "({} files; the copies are the same, so they are not conflicts)",
                report.redundant.len()
            ))
        );
        for r in report.redundant.iter().take(REDUNDANT_LIST_LIMIT) {
            let _ = writeln!(o, "  {}  {}", r.path, paint.dim(&r.mods.join(", ")));
        }
        if report.redundant.len() > REDUNDANT_LIST_LIMIT {
            let _ = writeln!(
                o,
                "  {}",
                paint.dim(&format!(
                    "... and {} more (use --format json for all)",
                    report.redundant.len() - REDUNDANT_LIST_LIMIT
                ))
            );
        }
    }

    if !report.registry.is_empty() {
        let _ = writeln!(o, "\n{}", paint.bold("Known problems from the registry"));
        for m in &report.registry {
            let _ = writeln!(
                o,
                "  {} {}  {}",
                paint.severity(m.severity),
                m.title,
                paint.dim(&format!("[{}]", m.id))
            );
            let _ = writeln!(o, "           mods: {}", m.mods.join(", "));
            let _ = writeln!(o, "           {}", m.note);
            if let Some(fix) = &m.fix {
                let _ = writeln!(o, "           fix: {fix}");
            }
            for link in &m.links {
                let _ = writeln!(o, "           {}", paint.dim(link));
            }
        }
    }

    if let Some(order) = &report.suggested_order {
        let _ = writeln!(o, "\n{}", paint.bold("Suggested load order"));
        for (i, name) in order.iter().enumerate() {
            let _ = writeln!(o, "  {:>2}. {name}", i + 1);
        }
    }

    if !report.patches.is_empty() {
        let _ = writeln!(o, "\n{}", paint.bold("Merged INI files"));
        for p in &report.patches {
            let target = p.written_to.as_deref().unwrap_or("(not written)");
            let _ = writeln!(o, "  {} -> {}", p.path, target);
            for overlap in &p.overlaps {
                let _ = writeln!(
                    o,
                    "    {} {} uses the value of {}",
                    paint.yellow("overlap:"),
                    overlap.key,
                    overlap.chosen
                );
            }
        }
    }

    if !report.warnings.is_empty() {
        let _ = writeln!(o, "\n{}", paint.bold("Warnings"));
        for w in &report.warnings {
            let _ = writeln!(o, "  {} {w}", paint.yellow("!"));
        }
    }

    let _ = writeln!(o);
    match report.max_severity() {
        None => {
            let _ = writeln!(o, "{}", paint.green("Result: no conflicts."));
        }
        Some(max) => {
            let noun = if report.conflicts.len() == 1 {
                "conflict"
            } else {
                "conflicts"
            };
            let _ = writeln!(
                o,
                "Result: {} {noun} in {} pairs. The highest severity is {}.",
                report.conflicts.len(),
                report.pairs.len(),
                paint.severity(max).trim_end()
            );
        }
    }
    out
}

fn section_conflicts(o: &mut String, report: &Report, paint: Paint) {
    if report.conflicts.is_empty() {
        return;
    }
    let counts: Vec<String> = Severity::ALL
        .iter()
        .rev()
        .filter_map(|s| {
            let n = report.conflicts.iter().filter(|c| c.severity == *s).count();
            (n > 0).then(|| format!("{n} {s}"))
        })
        .collect();
    let _ = writeln!(
        o,
        "\n{} {}",
        paint.bold(&format!("Conflicts ({})", report.conflicts.len())),
        paint.dim(&format!("({})", counts.join(", ")))
    );

    let mut sorted: Vec<_> = report.conflicts.iter().collect();
    sorted.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.path.cmp(&b.path))
    });
    for c in sorted {
        let chain: Vec<String> = c
            .providers
            .iter()
            .map(|p| match &p.container {
                Some(archive) => format!("{} [{}]", p.mod_name, archive),
                None => p.mod_name.clone(),
            })
            .collect();
        let _ = writeln!(o, "  {}  {}", paint.severity(c.severity), c.path);
        let _ = writeln!(
            o,
            "            {}  {}",
            paint.dim(&chain.join(" -> ")),
            paint.bold(&format!("({} wins)", c.winner))
        );
        if let Some(diff) = &c.diff {
            render_diff(o, diff, paint);
        }
    }

    if report.pairs.len() > 1 {
        let _ = writeln!(o, "\n{}", paint.bold("Pairs"));
        let names: Vec<String> = report
            .pairs
            .iter()
            .map(|p| format!("{} <-> {}", p.mod_a, p.mod_b))
            .collect();
        let width = names.iter().map(|n| n.len()).max().unwrap_or(0);
        for (p, name) in report.pairs.iter().zip(&names) {
            let noun = if p.count == 1 { "file" } else { "files" };
            let _ = writeln!(
                o,
                "  {name:<width$}  {:>4} {noun:<5}  highest {}",
                p.count,
                paint.severity(p.max_severity).trim_end()
            );
        }
    }
}

fn render_diff(o: &mut String, diff: &FileDiff, paint: Paint) {
    const INDENT: &str = "              ";
    match diff {
        FileDiff::Keys { changes } => {
            if changes.is_empty() {
                let _ = writeln!(
                    o,
                    "{INDENT}{}",
                    paint.dim("same keys and values; only the layout differs")
                );
            }
            for change in changes {
                let values: Vec<String> = change
                    .values
                    .iter()
                    .map(|v| match &v.value {
                        Some(value) => format!("{}={value}", v.mod_name),
                        None => format!("{}=(none)", v.mod_name),
                    })
                    .collect();
                let _ = writeln!(
                    o,
                    "{INDENT}{}: {}",
                    paint.cyan(&change.key),
                    values.join("  ")
                );
            }
        }
        FileDiff::Lines { diffs } => {
            for d in diffs {
                for line in d.text.lines() {
                    let shown = if line.starts_with("+++") || line.starts_with("---") {
                        paint.bold(line)
                    } else if line.starts_with('+') {
                        paint.green(line)
                    } else if line.starts_with('-') {
                        paint.red(line)
                    } else if line.starts_with("@@") {
                        paint.cyan(line)
                    } else {
                        line.to_string()
                    };
                    let _ = writeln!(o, "{INDENT}{shown}");
                }
                if d.truncated {
                    let _ = writeln!(o, "{INDENT}{}", paint.dim("... the diff is cut here"));
                }
            }
        }
        FileDiff::Skipped { reason } => {
            let _ = writeln!(o, "{INDENT}{}", paint.dim(&format!("no diff: {reason}")));
        }
    }
}

/// Write a number with a comma between each group of three digits.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use verdikt_core::{ModSource, RunOptions, run};

    pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (path, data) in files {
            writer
                .start_file(*path, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn report(options: RunOptions) -> Report {
        let sources = vec![
            ModSource::Bytes {
                name: "Alpha.zip".into(),
                data: zip(&[("a.esp", b"1"), ("t.dds", b"x"), ("c.ini", b"[S]\nk=1\n")]),
            },
            ModSource::Bytes {
                name: "Beta.zip".into(),
                data: zip(&[("a.esp", b"2"), ("t.dds", b"x"), ("c.ini", b"[S]\nk=2\n")]),
            },
        ];
        run(&sources, &options).unwrap().report
    }

    #[test]
    fn text_report_has_each_part() {
        let text = render(
            &report(RunOptions {
                deep: true,
                suggest_order: true,
                ..RunOptions::default()
            }),
            Paint::plain(),
            "generic",
        );
        assert!(text.contains("Mods, in load order"));
        assert!(text.contains("Conflicts (2)"));
        assert!(text.contains("CRITICAL  a.esp"));
        assert!(text.contains("Alpha -> Beta  (Beta wins)"));
        assert!(text.contains("[S] k: Alpha=1  Beta=2"));
        assert!(text.contains("Identical copies"));
        assert!(text.contains("Suggested load order"));
        assert!(text.contains("The highest severity is CRITICAL."));
        assert!(text.is_ascii());
        assert!(!text.contains('\x1b'));
    }

    #[test]
    fn says_when_there_are_no_conflicts() {
        let text = render(
            &report(RunOptions {
                min_severity: Severity::Critical,
                extra_ignore: vec!["*.esp".into()],
                ..RunOptions::default()
            }),
            Paint::plain(),
            "generic",
        );
        assert!(text.contains("Result: no conflicts."));
    }

    #[test]
    fn groups_digits() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(1234), "1,234");
        assert_eq!(thousands(1234567), "1,234,567");
    }
}
