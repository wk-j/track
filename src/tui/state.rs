use crate::ansi::{length_segs, parse_ansi};
use crate::event::TrackEvent;

/// The TUI application state.
#[derive(Debug, Clone)]
pub struct AppState {
    /// Lines of command output, stored in reverse order for efficient prepend.
    pub command_output: Vec<String>,
    /// Whether a command is currently executing.
    pub command_running: bool,
    /// Width of the widest line in the buffer (visible characters, not bytes).
    pub buffer_width: usize,
    /// Total number of output lines.
    pub buffer_height: usize,
    /// Horizontal scroll offset.
    pub x_offset: usize,
    /// Vertical scroll offset.
    pub y_offset: usize,
    /// Number of output updates received (for debug display).
    pub update_count: u64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            command_output: Vec::new(),
            command_running: false,
            buffer_width: 0,
            buffer_height: 0,
            x_offset: 0,
            y_offset: 0,
            update_count: 0,
        }
    }

    /// Apply a TrackEvent to produce a new state.
    pub fn step_event(&mut self, event: TrackEvent, follow_tail: bool, viewport_height: usize) {
        match event {
            TrackEvent::Running => {
                self.command_running = true;
            }
            TrackEvent::Start => {
                self.command_output.clear();
                self.command_running = true;
                self.buffer_width = 0;
                self.buffer_height = 0;
            }
            TrackEvent::Done => {
                self.command_running = false;
                self.update_count += 1;
            }
            TrackEvent::AddLine(line) => {
                let line_width = length_segs(&parse_ansi(&line));
                self.buffer_width = self.buffer_width.max(line_width);
                self.command_output.push(line); // push to end (reverse order)
                self.buffer_height += 1;
                if follow_tail {
                    self.y_offset = self.buffer_height.saturating_sub(viewport_height);
                }
            }
            TrackEvent::UpdateBuffer(buf) => {
                let len = buf.len();
                let width = buf
                    .iter()
                    .map(|l| length_segs(&parse_ansi(l)))
                    .max()
                    .unwrap_or(0);
                self.command_output = buf;
                self.command_running = false;
                self.buffer_width = width;
                self.buffer_height = len;
                self.update_count += 1;
                if follow_tail {
                    self.y_offset = len.saturating_sub(viewport_height);
                }
            }
        }
    }

    /// Clamp scroll offsets to valid bounds.
    pub fn clamp(&mut self, viewport_width: usize, viewport_height: usize) {
        let max_x = self.buffer_width.saturating_sub(viewport_width);
        let max_y = self.buffer_height.saturating_sub(viewport_height);
        self.x_offset = self.x_offset.min(max_x);
        self.y_offset = self.y_offset.min(max_y);
    }

    /// Scroll by a delta, then clamp. Positive = down/right.
    pub fn scroll_y(&mut self, delta: isize, vw: usize, vh: usize) {
        if delta < 0 {
            self.y_offset = self.y_offset.saturating_sub(delta.unsigned_abs());
        } else {
            self.y_offset = self.y_offset.saturating_add(delta as usize);
        }
        self.clamp(vw, vh);
    }

    pub fn scroll_x(&mut self, delta: isize, vw: usize, vh: usize) {
        if delta < 0 {
            self.x_offset = self.x_offset.saturating_sub(delta.unsigned_abs());
        } else {
            self.x_offset = self.x_offset.saturating_add(delta as usize);
        }
        self.clamp(vw, vh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let s = AppState::new();
        assert_eq!(s.buffer_height, 0);
        assert_eq!(s.buffer_width, 0);
        assert_eq!(s.x_offset, 0);
        assert_eq!(s.y_offset, 0);
        assert!(!s.command_running);
    }

    #[test]
    fn test_step_running() {
        let mut s = AppState::new();
        s.step_event(TrackEvent::Running, false, 24);
        assert!(s.command_running);
    }

    #[test]
    fn test_step_start_clears_buffer() {
        let mut s = AppState::new();
        s.command_output = vec!["line1".into(), "line2".into()];
        s.buffer_height = 2;
        s.step_event(TrackEvent::Start, false, 24);
        assert!(s.command_output.is_empty());
        assert_eq!(s.buffer_height, 0);
        assert!(s.command_running);
    }

    #[test]
    fn test_step_update_buffer() {
        let mut s = AppState::new();
        let buf = vec!["aaa".into(), "bbbbbb".into(), "cc".into()];
        s.step_event(TrackEvent::UpdateBuffer(buf), false, 24);
        assert_eq!(s.buffer_height, 3);
        assert_eq!(s.buffer_width, 6);
        assert!(!s.command_running);
        assert_eq!(s.update_count, 1);
    }

    #[test]
    fn test_step_add_line() {
        let mut s = AppState::new();
        s.step_event(TrackEvent::Start, false, 24);
        s.step_event(TrackEvent::AddLine("hello".into()), false, 24);
        assert_eq!(s.buffer_height, 1);
        assert_eq!(s.buffer_width, 5);
        s.step_event(TrackEvent::AddLine("world!!".into()), false, 24);
        assert_eq!(s.buffer_height, 2);
        assert_eq!(s.buffer_width, 7);
    }

    #[test]
    fn test_follow_tail() {
        let mut s = AppState::new();
        let buf: Vec<String> = (0..50).map(|i| format!("line {}", i)).collect();
        let reversed: Vec<String> = buf.into_iter().rev().collect();
        s.step_event(TrackEvent::UpdateBuffer(reversed), true, 24);
        assert_eq!(s.y_offset, 50 - 24);
    }

    #[test]
    fn test_clamp() {
        let mut s = AppState::new();
        s.buffer_width = 100;
        s.buffer_height = 50;
        s.x_offset = 200;
        s.y_offset = 200;
        s.clamp(80, 24);
        assert_eq!(s.x_offset, 20); // 100 - 80
        assert_eq!(s.y_offset, 26); // 50 - 24
    }

    #[test]
    fn test_clamp_when_buffer_smaller_than_viewport() {
        let mut s = AppState::new();
        s.buffer_width = 10;
        s.buffer_height = 5;
        s.x_offset = 5;
        s.y_offset = 5;
        s.clamp(80, 24);
        assert_eq!(s.x_offset, 0);
        assert_eq!(s.y_offset, 0);
    }
}
