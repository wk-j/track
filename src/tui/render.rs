use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::ansi::{drop_segs, parse_ansi, take_segs};
use crate::options::Options;
use crate::tui::state::AppState;

/// The main buffer widget that renders command output with ANSI colors and scrolling.
pub struct BufferWidget<'a> {
    pub state: &'a AppState,
}

impl Widget for BufferWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let w = area.width as usize;
        let h = area.height as usize;

        if self.state.command_output.is_empty() {
            return;
        }

        // command_output is stored in reverse order.
        // We need to display lines from y_offset to y_offset + h.
        // In reverse storage: index 0 = last line, index len-1 = first line.
        let total = self.state.buffer_height;
        let offset_from_end = total.saturating_sub(self.state.y_offset + h);
        let visible_reversed: Vec<&String> = self
            .state
            .command_output
            .iter()
            .skip(offset_from_end)
            .take(h)
            .collect();
        // Reverse to get display order (top to bottom)
        let visible_lines: Vec<&&String> = visible_reversed.iter().rev().collect();

        for (row, line) in visible_lines.iter().enumerate() {
            let y = area.y + row as u16;
            if y >= area.y + area.height {
                break;
            }

            let segments = parse_ansi(line);
            let panned = drop_segs(self.state.x_offset, &segments);
            let cropped = take_segs(w, &panned);

            let spans: Vec<Span> = cropped
                .into_iter()
                .map(|seg| Span::styled(seg.content, seg.style))
                .collect();

            let line_widget = Line::from(spans);
            let line_area = Rect::new(area.x, y, area.width, 1);
            line_widget.render(line_area, buf);
        }
    }
}

/// Overlay widget for "running.." indicator in the top-right corner.
pub struct RunningWidget;

impl Widget for RunningWidget {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let text = "running..";
        let text_len = text.len() as u16;
        if area.width < text_len {
            return;
        }
        let x = area.x + area.width - text_len;
        let style = Style::default()
            .fg(ratatui::style::Color::Black)
            .bg(ratatui::style::Color::White);
        buf.set_string(x, area.y, text, style);
    }
}

/// Overlay widget for debug info (update count) in the bottom-right corner.
pub struct DebugWidget {
    pub update_count: u64,
}

impl Widget for DebugWidget {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let text = format!("Update count: {}", self.update_count);
        let text_len = text.len() as u16;
        if area.width < text_len || area.height == 0 {
            return;
        }
        let x = area.x + area.width - text_len;
        let y = area.y + area.height - 1;
        let style = Style::default()
            .fg(ratatui::style::Color::Black)
            .bg(ratatui::style::Color::White);
        buf.set_string(x, y, &text, style);
    }
}

/// Draw the full application frame.
pub fn draw(frame: &mut ratatui::Frame, state: &AppState, opts: &Options) {
    let area = frame.area();

    // Main buffer
    frame.render_widget(BufferWidget { state }, area);

    // Running indicator overlay
    if state.command_running && opts.show_running {
        frame.render_widget(RunningWidget, area);
    }

    // Debug overlay
    if opts.debug {
        frame.render_widget(
            DebugWidget {
                update_count: state.update_count,
            },
            area,
        );
    }
}
