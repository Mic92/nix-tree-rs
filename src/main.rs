use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use nix_tree::{cli, diff, dot, nix, path_stats, ui};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, IsTerminal};
use std::process::ExitCode;
use std::time::Duration;

#[tokio::main]
async fn main() -> ExitCode {
    let config = match cli::parse_args() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("error: {e}\n\nTry 'nix-tree --help' for more information.");
            return ExitCode::from(2);
        }
    };
    match run(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(config: cli::Config) -> Result<()> {
    if config.help {
        cli::print_help();
        return Ok(());
    }

    if config.version {
        cli::print_version();
        return Ok(());
    }

    let mut paths = if config.paths.is_empty() {
        nix::get_default_roots().await?
    } else {
        config.paths
    };

    // Profile symlinks such as /run/current-system are not store paths
    // themselves, and installables like nixpkgs#hello simply fail to resolve.
    for path in &mut paths {
        if !path.starts_with("/nix/store/")
            && let Ok(resolved) = tokio::fs::canonicalize(&path).await
        {
            *path = resolved.to_string_lossy().into_owned();
        }
    }

    let opts = nix::QueryOptions {
        store: config.store,
        nix_options: config.nix_options,
        file: config.file,
        derivation: config.derivation,
        impure: config.impure,
    };

    if config.diff {
        let [old, new] = paths.as_slice() else {
            unreachable!("checked while parsing arguments");
        };
        let old = nix::query_path_info(std::slice::from_ref(old), &opts).await?;
        let new = nix::query_path_info(std::slice::from_ref(new), &opts).await?;
        diff::write(&old, &new, &mut io::stdout().lock())?;
        return Ok(());
    }

    let interactive = !config.dot;
    if interactive && !io::stdout().is_terminal() {
        anyhow::bail!("stdout is not a terminal; use --dot or --diff for non-interactive output");
    }

    if interactive {
        eprintln!("Loading store paths...");
    }
    let graph = nix::query_path_info(&paths, &opts).await?;

    if config.dot {
        dot::write(&graph, &mut io::stdout().lock())?;
        return Ok(());
    }

    eprintln!("Calculating sizes...");
    let stats = path_stats::calculate_stats(&graph);

    run_tui(ui::App::new(graph, stats))
}

fn run_tui(mut app: ui::App) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let result = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut ui::App) -> Result<()> {
    // Key repeat can queue events faster than frames render; handling a few
    // per frame keeps scrolling responsive without skipping visibly.
    const MAX_KEYS_PER_FRAME: usize = 11;

    loop {
        terminal.draw(|f| ui::render_frame(f, app))?;

        // Block until something happens that requires a redraw.
        let mut keys = 0;
        let mut dirty = false;
        while !dirty || (keys < MAX_KEYS_PER_FRAME && event::poll(Duration::ZERO)?) {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if app.handle_key(key)? {
                        return Ok(());
                    }
                    keys += 1;
                    dirty = true;
                }
                Event::Resize(_, _) => dirty = true,
                _ => {}
            }
        }
    }
}
