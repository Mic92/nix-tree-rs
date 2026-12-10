pub mod app;
pub mod pane;
pub mod widgets;

pub use app::App;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};

/// Single source of truth for the per-frame layout so the live TUI, the
/// snapshot example and the scroll bench cannot drift apart.
pub fn render_frame(f: &mut Frame, app: &App) {
    let [panes, details, footer] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(4),
        Constraint::Length(1),
    ])
    .areas(f.area());

    pane::render_panes(f, app, panes);
    widgets::render_details(f, app, details);
    widgets::render_footer(f, app, footer);

    if app.show_help {
        widgets::render_help(f, f.area());
    }
    widgets::render_modal(f, app, f.area());
}
