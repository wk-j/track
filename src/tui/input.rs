use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::state::AppState;

/// Actions that can result from keyboard input.
pub enum Action {
    Quit,
    ManualUpdate,
    Handled,
    Ignored,
}

/// Handle a key event, mutating state as needed. Returns the resulting action.
pub fn handle_key(
    key: KeyEvent,
    state: &mut AppState,
    viewport_width: usize,
    viewport_height: usize,
) -> Action {
    let vw = viewport_width;
    let vh = viewport_height;

    // Ctrl combinations
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Char('u') => {
                state.scroll_y(-25, vw, vh);
                return Action::Handled;
            }
            KeyCode::Char('d') => {
                state.scroll_y(25, vw, vh);
                return Action::Handled;
            }
            _ => return Action::Ignored,
        }
    }

    match key.code {
        KeyCode::Char('q') | KeyCode::Char('Q') => Action::Quit,
        KeyCode::Char(' ') => Action::ManualUpdate,

        // Vertical scrolling
        KeyCode::Up | KeyCode::Char('k') => {
            state.scroll_y(-1, vw, vh);
            Action::Handled
        }
        KeyCode::Down | KeyCode::Char('j') => {
            state.scroll_y(1, vw, vh);
            Action::Handled
        }
        KeyCode::PageUp => {
            state.scroll_y(-(vh as isize), vw, vh);
            Action::Handled
        }
        KeyCode::PageDown => {
            state.scroll_y(vh as isize, vw, vh);
            Action::Handled
        }
        KeyCode::Home | KeyCode::Char('g') => {
            state.y_offset = 0;
            state.clamp(vw, vh);
            Action::Handled
        }
        KeyCode::End | KeyCode::Char('G') => {
            state.y_offset = state.buffer_height.saturating_sub(vh);
            state.clamp(vw, vh);
            Action::Handled
        }

        // Horizontal scrolling
        KeyCode::Left | KeyCode::Char('h') => {
            let half_w = (vw / 2).max(1) as isize;
            state.scroll_x(-half_w, vw, vh);
            Action::Handled
        }
        KeyCode::Right | KeyCode::Char('l') => {
            let half_w = (vw / 2).max(1) as isize;
            state.scroll_x(half_w, vw, vh);
            Action::Handled
        }

        _ => Action::Ignored,
    }
}
