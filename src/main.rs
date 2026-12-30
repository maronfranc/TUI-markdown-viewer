use std::{io, path::PathBuf};

use anyhow::Result;
use clap::Parser;
use crossterm::{
    clipboard::CopyToClipboard,
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, MouseEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use tui_markdown_viewer::{
    app::{App, Notice},
    file, input, theme, ui,
};

#[derive(Debug, Parser)]
#[command(version, about = "Terminal markdown file viewer")]
struct Cli {
    /// Markdown or Mermaid file to view (relative or absolute path)
    #[arg(value_name = "FILE")]
    file: PathBuf,
}

type Tui = Terminal<CrosstermBackend<io::Stdout>>;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let path = file::resolve(&cli.file)?;
    let loaded = theme::load();
    let mut app = App::new(path, loaded.theme)?;
    if let Some(warning) = loaded.warning {
        app.notice = Some(Notice::warning(warning));
    }
    install_panic_hook();
    let mut terminal = setup_terminal()?;
    let result = run(&mut terminal, &mut app);
    restore_terminal();
    result
}

fn run(terminal: &mut Tui, app: &mut App) -> Result<()> {
    loop {
        let frame = terminal.draw(|frame| ui::draw(frame, app))?;
        // Only redraw once an event actually changes what is on screen; plain
        // mouse movement is reported by the terminal but ignored here.
        loop {
            match event::read()? {
                Event::Key(key) => {
                    input::handle_key(app, key);
                    break;
                }
                Event::Mouse(mouse) if !matches!(mouse.kind, MouseEventKind::Moved) => {
                    if let Some(text) = input::handle_mouse(app, mouse, frame.buffer)
                        && let Err(error) = copy_to_clipboard(&text)
                    {
                        app.notice = Some(Notice::warning(format!("Copy failed: {error}")));
                    }
                    break;
                }
                Event::Resize(..) => break,
                _ => {}
            }
        }
        if app.should_quit {
            return Ok(());
        }
    }
}

fn copy_to_clipboard(text: &str) -> io::Result<()> {
    execute!(io::stdout(), CopyToClipboard::to_clipboard_from(text))
}

fn setup_terminal() -> io::Result<Tui> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), DisableMouseCapture, LeaveAlternateScreen);
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        default_hook(info);
    }));
}
