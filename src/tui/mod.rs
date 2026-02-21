pub mod input;
pub mod render;
pub mod state;

use std::io;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::event::TrackEvent;
use crate::options::Options;

use self::input::{handle_key, Action};
use self::render::draw;
use self::state::AppState;

/// Run the TUI main loop.
pub fn run(
    opts: &Options,
    event_rx: Receiver<TrackEvent>,
    update_request: Arc<Mutex<bool>>,
) -> io::Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    // Install panic hook to restore terminal on panic
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        original_hook(panic_info);
    }));

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.hide_cursor()?;

    let mut state = AppState::new();

    loop {
        // Draw
        terminal.draw(|frame| {
            draw(frame, &state, opts);
        })?;

        let area = terminal.size()?;
        let vw = area.width as usize;
        let vh = area.height as usize;

        // Drain all pending TrackEvents from the worker
        while let Ok(track_event) = event_rx.try_recv() {
            state.step_event(track_event, opts.follow_tail, vh);
            state.clamp(vw, vh);
        }

        // Poll for terminal events with a short timeout
        if event::poll(Duration::from_millis(16))? {
            if let Event::Key(key) = event::read()? {
                // Only handle key press events (not release/repeat on some terminals)
                if key.kind == KeyEventKind::Press {
                    match handle_key(key, &mut state, vw, vh) {
                        Action::Quit => break,
                        Action::ManualUpdate => {
                            if let Ok(mut req) = update_request.lock() {
                                *req = true;
                            }
                        }
                        Action::Handled | Action::Ignored => {}
                    }
                }
            }
        }
    }

    // Restore terminal
    terminal.show_cursor()?;
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    Ok(())
}
