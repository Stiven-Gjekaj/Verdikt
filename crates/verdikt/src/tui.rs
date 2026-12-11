//! The terminal UI: browse the conflicts and their differences.

use crate::cli::TuiArgs;
use crate::input;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap};
use verdikt_core::diff::FileDiff;
use verdikt_core::report::{Conflict, Report};
use verdikt_core::{RunOptions, Severity, run};

/// Read the mods, then open the UI. Return the exit code of `check`.
pub fn tui(args: TuiArgs) -> Result<i32, Box<dyn std::error::Error>> {
    let sources = input::sources(&args.input.paths)?;
    let profile = input::profile(&args.input)?;
    let options = RunOptions {
        profile,
        extra_ignore: args.input.ignore.clone(),
        default_ignores: !args.input.no_default_ignores,
        min_severity: Severity::Low,
        deep: true,
        suggest_order: true,
        merge_ini: false,
        registry: Some(crate::registry::load().0),
    };
    eprintln!("Reading {} mods...", sources.len());
    let report = run(&sources, &options)?.report;
    let code = if report.conflicts.is_empty() { 0 } else { 1 };

    let mut app = App::new(report);
    let mut terminal = ratatui::init();
    let result = (|| -> std::io::Result<()> {
        while !app.quit {
            terminal.draw(|frame| draw(frame, &mut app))?;
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                app.handle(key);
            }
        }
        Ok(())
    })();
    ratatui::restore();
    result?;
    Ok(code)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    List,
    Detail,
}

/// The state of the UI.
pub struct App {
    report: Report,
    /// The indexes of the conflicts that the filters let through, sorted by
    /// severity and then by path.
    visible: Vec<usize>,
    list: ListState,
    min: Severity,
    query: String,
    searching: bool,
    focus: Focus,
    detail_scroll: u16,
    show_info: bool,
    quit: bool,
}

impl App {
    pub fn new(report: Report) -> Self {
        let mut app = App {
            report,
            visible: Vec::new(),
            list: ListState::default(),
            min: Severity::Low,
            query: String::new(),
            searching: false,
            focus: Focus::List,
            detail_scroll: 0,
            show_info: false,
            quit: false,
        };
        app.refilter();
        app
    }

    fn refilter(&mut self) {
        let query = self.query.to_lowercase();
        let mut visible: Vec<usize> = self
            .report
            .conflicts
            .iter()
            .enumerate()
            .filter(|(_, c)| c.severity >= self.min)
            .filter(|(_, c)| {
                query.is_empty()
                    || c.path.contains(&query)
                    || c.providers
                        .iter()
                        .any(|p| p.mod_name.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        let conflicts = &self.report.conflicts;
        visible.sort_by(|&a, &b| {
            conflicts[b]
                .severity
                .cmp(&conflicts[a].severity)
                .then_with(|| conflicts[a].path.cmp(&conflicts[b].path))
        });
        self.visible = visible;
        self.list.select(if self.visible.is_empty() {
            None
        } else {
            Some(0)
        });
        self.detail_scroll = 0;
    }

    fn selected(&self) -> Option<&Conflict> {
        let index = *self.visible.get(self.list.selected()?)?;
        self.report.conflicts.get(index)
    }

    fn step(&mut self, delta: isize) {
        if self.visible.is_empty() {
            return;
        }
        let current = self.list.selected().unwrap_or(0) as isize;
        let last = self.visible.len() as isize - 1;
        self.list
            .select(Some((current + delta).clamp(0, last) as usize));
        self.detail_scroll = 0;
    }

    /// Change the state for one key press.
    pub fn handle(&mut self, key: KeyEvent) {
        if self.searching {
            match key.code {
                KeyCode::Enter | KeyCode::Esc => self.searching = false,
                KeyCode::Backspace => {
                    self.query.pop();
                    self.refilter();
                }
                KeyCode::Char(c) => {
                    self.query.push(c);
                    self.refilter();
                }
                _ => {}
            }
            return;
        }
        if self.show_info {
            self.show_info = false;
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('c') if ctrl => self.quit = true,
            KeyCode::Tab | KeyCode::Left | KeyCode::Right => {
                self.focus = match self.focus {
                    Focus::List => Focus::Detail,
                    Focus::Detail => Focus::List,
                };
            }
            KeyCode::Char('/') => {
                self.searching = true;
            }
            KeyCode::Char('i') => self.show_info = true,
            KeyCode::Char(c @ '1'..='4') => {
                self.min = Severity::ALL[(c as u8 - b'1') as usize];
                self.refilter();
            }
            KeyCode::Down | KeyCode::Char('j') => match self.focus {
                Focus::List => self.step(1),
                Focus::Detail => self.detail_scroll = self.detail_scroll.saturating_add(1),
            },
            KeyCode::Up | KeyCode::Char('k') => match self.focus {
                Focus::List => self.step(-1),
                Focus::Detail => self.detail_scroll = self.detail_scroll.saturating_sub(1),
            },
            KeyCode::PageDown => match self.focus {
                Focus::List => self.step(10),
                Focus::Detail => self.detail_scroll = self.detail_scroll.saturating_add(10),
            },
            KeyCode::PageUp => match self.focus {
                Focus::List => self.step(-10),
                Focus::Detail => self.detail_scroll = self.detail_scroll.saturating_sub(10),
            },
            KeyCode::Home | KeyCode::Char('g') => self.step(isize::MIN / 2),
            KeyCode::End | KeyCode::Char('G') => self.step(isize::MAX / 2),
            _ => {}
        }
    }
}

fn severity_color(severity: Severity) -> Color {
    match severity {
        Severity::Critical => Color::Red,
        Severity::High => Color::Yellow,
        Severity::Medium => Color::Cyan,
        Severity::Low => Color::Green,
    }
}

fn severity_span(severity: Severity) -> Span<'static> {
    Span::styled(
        format!("{:<8}", severity.as_str().to_uppercase()),
        Style::new()
            .fg(severity_color(severity))
            .add_modifier(Modifier::BOLD),
    )
}

/// Draw the full UI.
pub fn draw(frame: &mut Frame, app: &mut App) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(body);

    draw_header(frame, header, app);
    draw_list(frame, left, app);
    draw_detail(frame, right, app);
    draw_footer(frame, footer, app);
    if app.show_info {
        draw_info(frame, app);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let report = &app.report;
    let mut spans = vec![
        " Verdikt ".bold().reversed(),
        Span::raw(format!(
            "  {} mods  {} of {} conflicts  at or above {}",
            report.mods.len(),
            app.visible.len(),
            report.conflicts.len(),
            app.min
        )),
    ];
    if !report.registry.is_empty() {
        spans.push(Span::styled(
            format!("  {} known problems (i)", report.registry.len()),
            Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
        ));
    }
    frame.render_widget(Line::from(spans), area);
}

fn draw_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let items: Vec<ListItem> = app
        .visible
        .iter()
        .map(|&i| {
            let c = &app.report.conflicts[i];
            ListItem::new(Line::from(vec![
                severity_span(c.severity),
                Span::raw(" "),
                Span::raw(c.path.clone()),
            ]))
        })
        .collect();
    let title = if app.query.is_empty() {
        " Conflicts ".to_string()
    } else {
        format!(" Conflicts matching \"{}\" ", app.query)
    };
    let list = List::new(items)
        .block(block(&title, app.focus == Focus::List))
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("> ");
    frame.render_stateful_widget(list, area, &mut app.list);
}

fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    let text = match app.selected() {
        Some(c) => detail_text(c),
        None if app.report.conflicts.is_empty() => {
            Text::from("No conflicts. These mods do not overwrite each other.")
        }
        None => Text::from("No conflict matches the filters. Press 1 to show all severities."),
    };
    let paragraph = Paragraph::new(text)
        .block(block(" Details ", app.focus == Focus::Detail))
        .wrap(Wrap { trim: false })
        .scroll((app.detail_scroll, 0));
    frame.render_widget(paragraph, area);
}

fn detail_text(c: &Conflict) -> Text<'static> {
    let mut lines = vec![
        Line::from(c.path.clone()).bold(),
        Line::from(vec![Span::raw("Severity "), severity_span(c.severity)]),
        Line::from(""),
        Line::from("Load order (the last copy that the game reads wins):").italic(),
    ];
    for (i, p) in c.providers.iter().enumerate() {
        let mut spans = vec![
            Span::raw(format!("  {}. ", i + 1)),
            Span::raw(p.mod_name.clone()).bold(),
            Span::raw(format!(
                "  {}  {}",
                &p.hash.to_hex()[..12],
                human_size(p.size)
            )),
        ];
        if let Some(archive) = &p.container {
            spans.push(Span::raw(format!("  in {archive}")).dim());
        }
        if p.mod_name == c.winner {
            spans.push(Span::styled("  wins", Style::new().fg(Color::Green).bold()));
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::from(""));
    match &c.diff {
        None => lines
            .push(Line::from("This is not a text file, so there is no difference to show.").dim()),
        Some(FileDiff::Skipped { reason }) => {
            lines.push(Line::from(format!("No difference: {reason}.")).dim());
        }
        Some(FileDiff::Keys { changes }) => {
            lines.push(Line::from("Keys that differ:").italic());
            if changes.is_empty() {
                lines.push(Line::from("  none; only the layout of the file differs").dim());
            }
            for change in changes {
                lines.push(Line::from(Span::styled(
                    format!("  {}", change.key),
                    Style::new().fg(Color::Cyan),
                )));
                for v in &change.values {
                    let value = v.value.clone().unwrap_or_else(|| "(not set)".into());
                    lines.push(Line::from(format!("      {} = {value}", v.mod_name)));
                }
            }
        }
        Some(FileDiff::Lines { diffs }) => {
            for d in diffs {
                for line in d.text.lines() {
                    let style = if line.starts_with("+++") || line.starts_with("---") {
                        Style::new().bold()
                    } else if line.starts_with('+') {
                        Style::new().fg(Color::Green)
                    } else if line.starts_with('-') {
                        Style::new().fg(Color::Red)
                    } else if line.starts_with("@@") {
                        Style::new().fg(Color::Cyan)
                    } else {
                        Style::new()
                    };
                    lines.push(Line::from(Span::styled(line.to_string(), style)));
                }
                if d.truncated {
                    lines.push(Line::from("... the diff is cut here").dim());
                }
            }
        }
    }
    Text::from(lines)
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let line = if app.searching {
        Line::from(vec![
            Span::raw(" Search: ").bold(),
            Span::raw(app.query.clone()),
            Span::raw("_").slow_blink(),
            Span::raw("   Enter to keep, Esc to close").dim(),
        ])
    } else {
        Line::from(" j/k move  Tab switch pane  1-4 minimum severity  / search  i info  q quit")
            .dim()
    };
    frame.render_widget(line, area);
}

fn draw_info(frame: &mut Frame, app: &App) {
    let area = centered(frame.area(), 80, 80);
    let report = &app.report;
    let mut lines = vec![Line::from("Mods, in load order").bold()];
    for (i, m) in report.mods.iter().enumerate() {
        lines.push(Line::from(format!(
            "  {:>2}. {}  ({}, {} files)",
            i + 1,
            m.name,
            m.format.label(),
            m.files
        )));
    }
    if let Some(order) = &report.suggested_order {
        lines.push(Line::from(""));
        lines.push(Line::from("Suggested load order").bold());
        for (i, name) in order.iter().enumerate() {
            lines.push(Line::from(format!("  {:>2}. {name}", i + 1)));
        }
    }
    if !report.registry.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from("Known problems from the registry").bold());
        for m in &report.registry {
            lines.push(Line::from(vec![
                Span::raw("  "),
                severity_span(m.severity),
                Span::raw(format!(" {} ({})", m.title, m.mods.join(", "))),
            ]));
            lines.push(Line::from(format!("      {}", m.note)));
            if let Some(fix) = &m.fix {
                lines.push(Line::from(format!("      fix: {fix}")));
            }
        }
    }
    if !report.warnings.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from("Warnings").bold());
        for w in &report.warnings {
            lines.push(Line::from(format!("  ! {w}")).fg(Color::Yellow));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from("Press a key to close.").dim());
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block(" Info ", true))
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn block(title: &str, focused: bool) -> Block<'static> {
    let style = if focused {
        Style::new().fg(Color::White).bold()
    } else {
        Style::new().fg(Color::DarkGray)
    };
    Block::bordered()
        .title(title.to_string())
        .border_style(style)
}

fn centered(area: Rect, width_percent: u16, height_percent: u16) -> Rect {
    let [_, middle, _] = Layout::vertical([
        Constraint::Percentage((100 - height_percent) / 2),
        Constraint::Percentage(height_percent),
        Constraint::Percentage((100 - height_percent) / 2),
    ])
    .areas(area);
    let [_, center, _] = Layout::horizontal([
        Constraint::Percentage((100 - width_percent) / 2),
        Constraint::Percentage(width_percent),
        Constraint::Percentage((100 - width_percent) / 2),
    ])
    .areas(middle);
    center
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use verdikt_core::ModSource;

    fn app() -> App {
        let zip = crate::render::text::tests::zip;
        let sources = vec![
            ModSource::Bytes {
                name: "Alpha.zip".into(),
                data: zip(&[("a.esp", b"1"), ("t.dds", b"x"), ("c.ini", b"[S]\nk=1\n")]),
            },
            ModSource::Bytes {
                name: "Beta.zip".into(),
                data: zip(&[("a.esp", b"2"), ("t.dds", b"y"), ("c.ini", b"[S]\nk=2\n")]),
            },
        ];
        let options = RunOptions {
            deep: true,
            ..RunOptions::default()
        };
        App::new(run(&sources, &options).unwrap().report)
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn screen(app: &mut App) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|f| draw(f, app)).unwrap();
        let buffer = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn lists_conflicts_by_severity() {
        let mut app = app();
        let order: Vec<&str> = app
            .visible
            .iter()
            .map(|&i| app.report.conflicts[i].path.as_str())
            .collect();
        assert_eq!(order, ["a.esp", "c.ini", "t.dds"]);
        let text = screen(&mut app);
        assert!(text.contains("CRITICAL"));
        assert!(text.contains("Beta"));
        assert!(text.contains("wins"));
    }

    #[test]
    fn severity_keys_filter_the_list() {
        let mut app = app();
        press(&mut app, KeyCode::Char('3'));
        assert_eq!(app.visible.len(), 2);
        press(&mut app, KeyCode::Char('4'));
        assert_eq!(app.visible.len(), 1);
        press(&mut app, KeyCode::Char('1'));
        assert_eq!(app.visible.len(), 3);
    }

    #[test]
    fn search_filters_by_path() {
        let mut app = app();
        press(&mut app, KeyCode::Char('/'));
        for c in "ini".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.visible.len(), 1);
        assert!(screen(&mut app).contains("[S] k"));
    }

    #[test]
    fn moves_and_quits() {
        let mut app = app();
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(app.selected().unwrap().path, "c.ini");
        press(&mut app, KeyCode::Char('G'));
        assert_eq!(app.selected().unwrap().path, "t.dds");
        press(&mut app, KeyCode::Char('g'));
        assert_eq!(app.selected().unwrap().path, "a.esp");
        press(&mut app, KeyCode::Char('i'));
        assert!(screen(&mut app).contains("Mods, in load order"));
        press(&mut app, KeyCode::Char('x'));
        assert!(!app.show_info);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.quit);
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(human_size(10), "10 B");
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
    }
}
