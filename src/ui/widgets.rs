use crate::ui::app::{App, Modal};
use ratatui::{
    Frame,
    layout::{Constraint, Margin, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation},
};

/// Named ANSI colours only, so the user's terminal theme decides the shades.
pub const ACCENT: Color = Color::Blue;
pub const MUTED: Color = Color::DarkGray;

/// Reversed accent rather than a fixed foreground: themes differ on whether
/// the accent is light or dark, but it always contrasts with the background.
pub fn cursor_style() -> Style {
    Style::new()
        .fg(ACCENT)
        .add_modifier(Modifier::REVERSED | Modifier::BOLD)
}

fn muted(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::new().fg(MUTED))
}

fn key(s: &'static str) -> Span<'static> {
    Span::styled(s, Style::new().fg(Color::Yellow))
}

pub fn popup_block(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .title(Line::from(format!(" {title} ")).style(Style::new().add_modifier(Modifier::BOLD)))
}

pub fn render_help(f: &mut Frame, area: Rect) {
    const KEYS: &[(&str, &[(&str, &str)])] = &[
        (
            "Navigation",
            &[
                ("j ↓  k ↑", "Move down / up"),
                ("l →  h ←", "Descend into dependencies / go back"),
                ("g Home  G End", "Jump to first / last"),
                ("PgUp  PgDn", "Move by page"),
                ("r", "Jump back to the roots"),
            ],
        ),
        (
            "Actions",
            &[
                ("/", "Search all paths"),
                ("s", "Cycle sort order"),
                ("w", "Why does the root depend on this path?"),
                ("y", "Copy the store path to the clipboard"),
                ("?", "Toggle this help (Esc closes it too)"),
                ("q Esc", "Quit"),
            ],
        ),
        (
            "Sizes",
            &[
                ("NAR", "The path itself"),
                ("Closure", "The path and everything it references"),
                ("Added", "Freed from the parent if only this path went away"),
            ],
        ),
    ];

    let mut lines = Vec::new();
    for (section, entries) in KEYS {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        lines.push(Line::styled(
            *section,
            Style::new().add_modifier(Modifier::BOLD),
        ));
        for (keys, what) in *entries {
            lines.push(Line::from(vec![
                Span::raw("  "),
                key(keys),
                Span::raw(" ".repeat(16usize.saturating_sub(keys.chars().count()))),
                Span::raw(*what),
            ]));
        }
    }

    let help_area = centered_rect(72, lines.len() as u16 + 2, area);
    f.render_widget(Clear, help_area);
    f.render_widget(
        Paragraph::new(lines)
            .block(popup_block("Help").padding(ratatui::widgets::Padding::horizontal(1))),
        help_area,
    );
}

/// Details of the selected path, headed by the path itself.
pub fn render_details(f: &mut Frame, app: &App, area: Rect) {
    let title = app.current_path.as_deref().unwrap_or("no selection");
    let block = Block::new()
        .borders(Borders::TOP)
        .border_style(Style::new().fg(MUTED))
        .title(
            Line::from(format!(" {title} "))
                .style(Style::new().fg(Color::Reset).add_modifier(Modifier::BOLD)),
        );

    let Some(path) = &app.current_path else {
        f.render_widget(block, area);
        return;
    };
    let Some(store_path) = app.graph.get_path(path) else {
        f.render_widget(block, area);
        return;
    };
    let stats = app.stats.get(path);

    let size = |label: &'static str, bytes: u64, color: Color| {
        [
            muted(label),
            Span::styled(
                format!(" {}", bytesize::ByteSize(bytes)),
                Style::new().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::raw("    "),
        ]
    };
    let mut sizes = vec![Span::raw(" ")];
    sizes.extend(size("NAR", store_path.nar_size, Color::Yellow));
    sizes.extend(size(
        "Closure",
        stats.map_or(0, |s| s.closure_size),
        Color::Green,
    ));
    sizes.extend(size("Added", app.added_size_of(path), Color::Cyan));

    // The key name identifies the signer; the base64 payload is noise here.
    let signers: Vec<&str> = store_path
        .signatures
        .iter()
        .map(|s| s.split_once(':').map_or(s.as_str(), |(name, _)| name))
        .collect();
    let signed_by = if signers.is_empty() {
        muted("unsigned")
    } else {
        Span::styled(signers.join(", "), Style::new().fg(Color::Magenta))
    };

    const PREVIEW: usize = 5;
    let parents = stats.map_or(&[][..], |s| s.immediate_parents.as_slice());
    let mut names: Vec<&str> = parents
        .iter()
        .take(PREVIEW)
        .filter_map(|p| app.graph.get_path(p))
        .map(|p| p.name.as_str())
        .collect();
    if parents.len() > PREVIEW {
        names.push("…");
    }
    let referrers = if parents.is_empty() {
        muted("none")
    } else {
        Span::raw(names.join(", "))
    };

    let lines = vec![
        Line::from(sizes),
        Line::from(vec![muted(" Signed by  "), signed_by]),
        Line::from(vec![
            muted(format!(" Referrers ({})  ", parents.len())),
            referrers,
        ]),
    ];
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// Bottom line: search prompt, transient message, or key hints.
pub fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    let line = if app.searching {
        f.set_cursor_position(Position::new(
            area.x + 2 + app.search_query.chars().count() as u16,
            area.y,
        ));
        Line::from(vec![
            Span::styled(
                " /",
                Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ),
            Span::raw(app.search_query.as_str()),
        ])
    } else if let Some(msg) = &app.status_message {
        Line::styled(format!(" {msg}"), Style::new().fg(Color::Yellow))
    } else {
        const HINTS: &[(&str, &str)] = &[
            ("↑↓", "move"),
            ("←→", "back/descend"),
            ("/", "search"),
            ("s", "sort"),
            ("w", "why-depends"),
            ("y", "yank"),
            ("?", "help"),
            ("q", "quit"),
        ];
        let mut spans = Vec::new();
        for (keys, what) in HINTS {
            spans.extend([Span::raw(" "), key(keys), muted(format!(" {what}  "))]);
        }
        Line::from(spans)
    };
    f.render_widget(Paragraph::new(line), area);
}

pub fn render_why_depends(f: &mut Frame, area: Rect, modal: &Modal) {
    let Modal::WhyDepends {
        paths: _,
        formatted_lines,
        max_line_width,
        selected,
        vertical_scroll_state,
        horizontal_scroll_state,
        horizontal_scroll,
    } = modal;
    let (max_line_width, selected, horizontal_scroll) =
        (*max_line_width, *selected, *horizontal_scroll);

    let modal_area = centered_rect(area.width.saturating_sub(8), area.height * 6 / 10, area);

    f.render_widget(Clear, modal_area);

    let block = popup_block("Why depends").title_bottom(
        Line::from(vec![
            Span::raw(" "),
            key("Enter"),
            muted(" jump  "),
            key("y"),
            muted(" yank  "),
            key("q"),
            muted(" close "),
        ])
        .right_aligned(),
    );

    let inner_area = block.inner(modal_area);
    f.render_widget(block, modal_area);

    // The last row belongs to the horizontal scrollbar.
    let visible_height = inner_area.height.saturating_sub(1) as usize;

    let scroll_offset = if visible_height > 0 && selected >= visible_height {
        selected.saturating_sub(visible_height / 2)
    } else {
        0
    };

    let visible_lines = formatted_lines
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(visible_height)
        .map(|(i, text)| {
            let style = if i == selected {
                cursor_style()
            } else {
                Style::default()
            };

            let text: String = text.chars().skip(horizontal_scroll).collect();
            Line::from(text).style(style)
        })
        .collect::<Vec<_>>();

    f.render_widget(Paragraph::new(visible_lines), inner_area);

    if formatted_lines.len() > visible_height {
        let vertical_scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(Some("↑"))
            .end_symbol(Some("↓"));

        let mut v_state = *vertical_scroll_state;
        if inner_area.height > 2 {
            f.render_stateful_widget(
                vertical_scrollbar,
                inner_area.inner(Margin {
                    vertical: 1,
                    horizontal: 0,
                }),
                &mut v_state,
            );
        }
    }

    if max_line_width > inner_area.width as usize && inner_area.width > 2 {
        let horizontal_scrollbar = Scrollbar::new(ScrollbarOrientation::HorizontalBottom)
            .begin_symbol(Some("←"))
            .end_symbol(Some("→"));

        let mut h_state = *horizontal_scroll_state;
        f.render_stateful_widget(
            horizontal_scrollbar,
            inner_area.inner(Margin {
                vertical: 0,
                horizontal: 1,
            }),
            &mut h_state,
        );
    }
}

pub fn render_modal(f: &mut Frame, app: &App, area: Rect) {
    if let Some(modal) = &app.modal {
        match modal {
            Modal::WhyDepends { .. } => render_why_depends(f, area, modal),
        }
    }
}

/// A `width` x `height` rectangle in the middle of `area`, shrunk to fit.
fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let [row] = ratatui::layout::Layout::vertical([Constraint::Length(height)])
        .flex(ratatui::layout::Flex::Center)
        .areas(area);
    let [rect] = ratatui::layout::Layout::horizontal([Constraint::Length(width)])
        .flex(ratatui::layout::Flex::Center)
        .areas(row);
    rect
}
