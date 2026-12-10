use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem},
};

use crate::path_stats::{PathStats, SortOrder};
use crate::store_path::StorePathGraph;
use crate::ui::app::App;
use crate::ui::widgets::{ACCENT, MUTED};
use std::collections::HashMap;

pub fn render_panes(f: &mut Frame, app: &App, area: Rect) {
    let chunks = ratatui::layout::Layout::horizontal([
        Constraint::Percentage(30),
        Constraint::Percentage(40),
        Constraint::Percentage(30),
    ])
    .split(area);

    render_pane(
        f,
        chunks[0],
        "Referrers",
        &PaneRenderContext {
            items: &app.previous_items,
            added: &app.previous_added,
            state: &app.previous_state,
            is_active: false,
            graph: &app.graph,
            stats: &app.stats,
            sort_order: app.sort_order,
        },
    );

    let title = format!("Current · by {}", app.sort_order.as_str());
    render_pane(
        f,
        chunks[1],
        &title,
        &PaneRenderContext {
            items: &app.current_items,
            added: &app.current_added,
            state: &app.current_state,
            is_active: true,
            graph: &app.graph,
            stats: &app.stats,
            sort_order: app.sort_order,
        },
    );

    render_pane(
        f,
        chunks[2],
        "Dependencies",
        &PaneRenderContext {
            items: &app.next_items,
            added: &app.next_added,
            state: &app.next_state,
            is_active: false,
            graph: &app.graph,
            stats: &app.stats,
            sort_order: app.sort_order,
        },
    );
}

struct PaneRenderContext<'a> {
    items: &'a [String],
    added: &'a HashMap<String, u64>,
    state: &'a ratatui::widgets::ListState,
    is_active: bool,
    graph: &'a StorePathGraph,
    stats: &'a HashMap<String, PathStats>,
    sort_order: SortOrder,
}

fn render_pane(f: &mut Frame, area: Rect, title: &str, ctx: &PaneRenderContext) {
    let (border_style, title_style) = if ctx.is_active {
        (
            Style::new().fg(ACCENT),
            Style::new().add_modifier(Modifier::BOLD),
        )
    } else {
        (Style::new().fg(MUTED), Style::new().fg(MUTED))
    };

    let inner_width = area.width.saturating_sub(2) as usize;
    const SIGN_W: usize = 2;

    let list_items: Vec<ListItem> = ctx
        .items
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            // Only the middle pane has a cursor; the side panes just list.
            let is_selected = ctx.is_active && ctx.state.selected() == Some(idx);
            let store_path = ctx.graph.get_path(path);
            let path_stats = ctx.stats.get(path);

            let name = store_path.map_or(path.as_str(), |p| p.name.as_str());

            let size = if ctx.sort_order == SortOrder::AddedSize {
                ctx.added.get(path).copied()
            } else {
                None
            }
            .or_else(|| path_stats.map(|s| s.closure_size));
            let size_str = size
                .map(|s| format!("{:>10}", bytesize::ByteSize(s)))
                .unwrap_or_default();

            let signed = store_path
                .map(|p| if p.is_signed() { "✓ " } else { "  " })
                .unwrap_or("  ");

            let name_budget = inner_width
                .saturating_sub(SIGN_W)
                .saturating_sub(size_str.len() + 1);
            let (name, pad) = fit_and_pad(name, name_budget);

            // On the cursor row everything takes the highlight colours, as
            // green on blue is hard to read.
            let (row, sign_style, size_style) = if is_selected {
                let row = Style::new()
                    .bg(ACCENT)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD);
                (row, Style::new(), Style::new())
            } else {
                (
                    Style::new(),
                    Style::new().fg(Color::Green),
                    Style::new().fg(if ctx.is_active { Color::Green } else { MUTED }),
                )
            };

            let line = Line::from(vec![
                Span::styled(signed, sign_style),
                Span::raw(name),
                Span::raw(" ".repeat(pad + 1)),
                Span::styled(size_str, size_style),
            ]);

            ListItem::new(line).style(row)
        })
        .collect();

    let position = match ctx.state.selected() {
        Some(i) if ctx.is_active => format!(" {}/{} ", i + 1, ctx.items.len()),
        _ => format!(" {} ", ctx.items.len()),
    };

    let list = List::new(list_items).block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(border_style)
            .title(Line::from(format!(" {title} ")).style(title_style))
            .title_bottom(Line::from(position).right_aligned()),
    );

    f.render_stateful_widget(list, area, &mut ctx.state.clone());
}

/// Truncate `s` to at most `budget` columns (appending `…` if cut) and report
/// remaining columns so the caller can right-align the next span. Store path
/// names are restricted to ASCII so byte length equals display width here.
fn fit_and_pad(s: &str, budget: usize) -> (String, usize) {
    if s.len() <= budget {
        return (s.to_string(), budget - s.len());
    }
    if budget == 0 {
        return (String::new(), 0);
    }
    let mut out: String = s.chars().take(budget - 1).collect();
    out.push('…');
    (out, 0)
}
