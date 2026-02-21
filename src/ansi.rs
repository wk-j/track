use ratatui::style::{Color, Modifier, Style};

/// A text segment paired with a style attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub style: Style,
    pub content: String,
}

/// Convert all tab characters to 8 spaces.
pub fn conv_tabs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\t' {
            out.push_str("        "); // 8 spaces
        } else {
            out.push(c);
        }
    }
    out
}

/// Total visible length of a segment list.
pub fn length_segs(segs: &[Segment]) -> usize {
    segs.iter().map(|s| s.content.len()).sum()
}

/// Take at most `n` visible characters from the front of a segment list,
/// preserving style attributes.
pub fn take_segs(n: usize, segs: &[Segment]) -> Vec<Segment> {
    let mut result = Vec::new();
    let mut remaining = n;
    for seg in segs {
        if remaining == 0 {
            break;
        }
        let len = seg.content.len();
        if len <= remaining {
            result.push(seg.clone());
            remaining -= len;
        } else {
            // Take only `remaining` chars from this segment
            let content: String = seg.content.chars().take(remaining).collect();
            result.push(Segment {
                style: seg.style,
                content,
            });
            break;
        }
    }
    result
}

/// Drop `n` visible characters from the front of a segment list,
/// preserving style attributes on the remainder.
pub fn drop_segs(n: usize, segs: &[Segment]) -> Vec<Segment> {
    if n == 0 {
        return segs.to_vec();
    }
    let mut remaining = n;
    let mut result = Vec::new();
    let mut started = false;
    for seg in segs {
        if started {
            result.push(seg.clone());
            continue;
        }
        let len = seg.content.len();
        if len <= remaining {
            remaining -= len;
            if remaining == 0 {
                started = true;
            }
        } else {
            // Drop `remaining` chars from this segment, keep the rest
            let content: String = seg.content.chars().skip(remaining).collect();
            result.push(Segment {
                style: seg.style,
                content,
            });
            started = true;
        }
    }
    result
}

/// Apply a single SGR code to an existing style, mutating it in place.
fn apply_sgr_code(style: &mut Style, code: u32) {
    match code {
        // Reset
        0 => *style = Style::default(),

        // Bold / dim / italic / underline
        1 => *style = style.add_modifier(Modifier::BOLD),
        2 => *style = style.add_modifier(Modifier::DIM),
        3 => *style = style.add_modifier(Modifier::ITALIC),
        4 => *style = style.add_modifier(Modifier::UNDERLINED),
        7 => *style = style.add_modifier(Modifier::REVERSED),
        8 => *style = style.add_modifier(Modifier::HIDDEN),
        9 => *style = style.add_modifier(Modifier::CROSSED_OUT),

        // Remove modifiers
        22 => *style = style.remove_modifier(Modifier::BOLD | Modifier::DIM),
        23 => *style = style.remove_modifier(Modifier::ITALIC),
        24 => *style = style.remove_modifier(Modifier::UNDERLINED),
        27 => *style = style.remove_modifier(Modifier::REVERSED),
        28 => *style = style.remove_modifier(Modifier::HIDDEN),
        29 => *style = style.remove_modifier(Modifier::CROSSED_OUT),

        // Standard foreground colors (30-37)
        30 => style.fg = Some(Color::Black),
        31 => style.fg = Some(Color::Red),
        32 => style.fg = Some(Color::Green),
        33 => style.fg = Some(Color::Yellow),
        34 => style.fg = Some(Color::Blue),
        35 => style.fg = Some(Color::Magenta),
        36 => style.fg = Some(Color::Cyan),
        37 => style.fg = Some(Color::White),
        39 => style.fg = None, // Default foreground

        // Standard background colors (40-47)
        40 => style.bg = Some(Color::Black),
        41 => style.bg = Some(Color::Red),
        42 => style.bg = Some(Color::Green),
        43 => style.bg = Some(Color::Yellow),
        44 => style.bg = Some(Color::Blue),
        45 => style.bg = Some(Color::Magenta),
        46 => style.bg = Some(Color::Cyan),
        47 => style.bg = Some(Color::White),
        49 => style.bg = None, // Default background

        // Bright foreground colors (90-97)
        90 => style.fg = Some(Color::DarkGray),
        91 => style.fg = Some(Color::LightRed),
        92 => style.fg = Some(Color::LightGreen),
        93 => style.fg = Some(Color::LightYellow),
        94 => style.fg = Some(Color::LightBlue),
        95 => style.fg = Some(Color::LightMagenta),
        96 => style.fg = Some(Color::LightCyan),
        97 => style.fg = Some(Color::White),

        // Bright background colors (100-107)
        100 => style.bg = Some(Color::DarkGray),
        101 => style.bg = Some(Color::LightRed),
        102 => style.bg = Some(Color::LightGreen),
        103 => style.bg = Some(Color::LightYellow),
        104 => style.bg = Some(Color::LightBlue),
        105 => style.bg = Some(Color::LightMagenta),
        106 => style.bg = Some(Color::LightCyan),
        107 => style.bg = Some(Color::White),

        // Unknown codes are silently ignored (not reset)
        _ => {}
    }
}

/// Apply a sequence of SGR codes to an existing style.
fn apply_codes(style: &mut Style, codes: &[u32]) {
    for &code in codes {
        apply_sgr_code(style, code);
    }
}

/// Parse a text preceded by an ESC[ sequence.
/// Mutates `current_style` in place and returns the remaining text after 'm'.
fn parse_esc<'a>(s: &'a str, current_style: &mut Style) -> Option<&'a str> {
    // Find the 'm' terminator
    let m_pos = s.find('m')?;
    let codes_str = &s[..m_pos];
    let rest = &s[m_pos + 1..];

    // Parse semicolon-separated codes
    let codes: Vec<u32> = if codes_str.is_empty() {
        vec![0] // ESC[m is equivalent to ESC[0m
    } else {
        let mut result = Vec::new();
        let parts: Vec<&str> = codes_str.split(';').collect();
        let mut i = 0;
        while i < parts.len() {
            if parts[i].is_empty() {
                i += 1;
                continue;
            }
            match parts[i].parse::<u32>() {
                Ok(38) if i + 2 < parts.len() => {
                    // 256-color foreground: 38;5;N
                    if parts[i + 1] == "5" {
                        if let Ok(n) = parts[i + 2].parse::<u8>() {
                            current_style.fg = Some(Color::Indexed(n));
                        }
                        i += 3;
                        continue;
                    }
                    // Truecolor foreground: 38;2;R;G;B
                    if parts[i + 1] == "2" && i + 4 < parts.len() {
                        if let (Ok(r), Ok(g), Ok(b)) = (
                            parts[i + 2].parse::<u8>(),
                            parts[i + 3].parse::<u8>(),
                            parts[i + 4].parse::<u8>(),
                        ) {
                            current_style.fg = Some(Color::Rgb(r, g, b));
                        }
                        i += 5;
                        continue;
                    }
                    i += 1;
                }
                Ok(48) if i + 2 < parts.len() => {
                    // 256-color background: 48;5;N
                    if parts[i + 1] == "5" {
                        if let Ok(n) = parts[i + 2].parse::<u8>() {
                            current_style.bg = Some(Color::Indexed(n));
                        }
                        i += 3;
                        continue;
                    }
                    // Truecolor background: 48;2;R;G;B
                    if parts[i + 1] == "2" && i + 4 < parts.len() {
                        if let (Ok(r), Ok(g), Ok(b)) = (
                            parts[i + 2].parse::<u8>(),
                            parts[i + 3].parse::<u8>(),
                            parts[i + 4].parse::<u8>(),
                        ) {
                            current_style.bg = Some(Color::Rgb(r, g, b));
                        }
                        i += 5;
                        continue;
                    }
                    i += 1;
                }
                Ok(c) => {
                    result.push(c);
                    i += 1;
                }
                Err(_) => {
                    i += 1; // Skip malformed
                }
            }
        }
        result
    };

    apply_codes(current_style, &codes);
    Some(rest)
}

const ESC_SEQ: &str = "\x1b[";

/// Parse a text containing ANSI escape codes into segments.
/// Style state is carried across escape sequences within a line, so
/// `\x1b[1m\x1b[31mtext` correctly produces bold+red text.
pub fn parse_ansi(text: &str) -> Vec<Segment> {
    let tabbed = conv_tabs(text);
    let parts: Vec<&str> = tabbed.split(ESC_SEQ).collect();
    let mut segments = Vec::new();
    let mut current_style = Style::default();

    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            // First part has no preceding ESC[, so it's plain text
            segments.push(Segment {
                style: current_style,
                content: part.to_string(),
            });
        } else {
            // This part was preceded by ESC[
            match parse_esc(part, &mut current_style) {
                Some(rest) => {
                    if !rest.is_empty() {
                        segments.push(Segment {
                            style: current_style,
                            content: rest.to_string(),
                        });
                    }
                }
                None => {
                    // Malformed escape, treat as plain text (include the ESC[ back)
                    segments.push(Segment {
                        style: current_style,
                        content: format!("\x1b[{}", part),
                    });
                }
            }
        }
    }

    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conv_tabs() {
        assert_eq!(conv_tabs("a\tb"), "a        b");
        assert_eq!(conv_tabs("no tabs"), "no tabs");
        assert_eq!(conv_tabs(""), "");
    }

    #[test]
    fn test_parse_plain_text() {
        let segs = parse_ansi("hello world");
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].content, "hello world");
        assert_eq!(segs[0].style, Style::default());
    }

    #[test]
    fn test_parse_single_color() {
        let segs = parse_ansi("\x1b[31mred text");
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].content, "red text");
        assert_eq!(segs[0].style, Style::default().fg(Color::Red));
    }

    #[test]
    fn test_parse_bold_and_color() {
        let segs = parse_ansi("\x1b[1;32mbold green");
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].content, "bold green");
        assert_eq!(
            segs[0].style,
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD)
        );
    }

    #[test]
    fn test_parse_reset() {
        let segs = parse_ansi("\x1b[31mred\x1b[0mnormal");
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].content, "red");
        assert_eq!(segs[0].style, Style::default().fg(Color::Red));
        assert_eq!(segs[1].content, "normal");
        assert_eq!(segs[1].style, Style::default());
    }

    #[test]
    fn test_parse_with_prefix() {
        let segs = parse_ansi("prefix\x1b[34mblue");
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].content, "prefix");
        assert_eq!(segs[0].style, Style::default());
        assert_eq!(segs[1].content, "blue");
        assert_eq!(segs[1].style, Style::default().fg(Color::Blue));
    }

    #[test]
    fn test_length_segs() {
        let segs = parse_ansi("hello\x1b[31m world");
        assert_eq!(length_segs(&segs), 11); // "hello" + " world"
    }

    #[test]
    fn test_take_segs_basic() {
        let segs = parse_ansi("hello\x1b[31m world");
        let taken = take_segs(7, &segs);
        assert_eq!(taken.len(), 2);
        assert_eq!(taken[0].content, "hello");
        assert_eq!(taken[1].content, " w");
    }

    #[test]
    fn test_drop_segs_basic() {
        let segs = parse_ansi("hello\x1b[31m world");
        let dropped = drop_segs(5, &segs);
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].content, " world");
        assert_eq!(dropped[0].style, Style::default().fg(Color::Red));
    }

    #[test]
    fn test_take_drop_roundtrip() {
        let segs = parse_ansi("abc\x1b[32mdef\x1b[0mghi");
        for n in 0..=length_segs(&segs) {
            let taken = take_segs(n, &segs);
            let dropped = drop_segs(n, &segs);
            assert_eq!(
                length_segs(&taken) + length_segs(&dropped),
                length_segs(&segs),
                "roundtrip failed for n={}",
                n
            );
        }
    }

    #[test]
    fn test_empty_input() {
        let segs = parse_ansi("");
        assert!(segs.is_empty());
    }

    #[test]
    fn test_tabs() {
        let segs = parse_ansi("\t");
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].content, "        "); // 8 spaces
    }
}
