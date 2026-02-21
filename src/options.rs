use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::cli::Cli;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchDepth {
    Single,
    Recursive,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub watch_dirs: Vec<(PathBuf, WatchDepth)>,
    pub command: Option<String>,
    pub follow_tail: bool,
    pub show_running: bool,
    pub incremental: bool,
    pub stabilization: Duration,
    pub exclude_patterns: Vec<String>,
    /// If non-empty, only trigger on files whose extension matches one of these.
    pub include_extensions: Vec<String>,
    pub debug: bool,
}

/// Parse a .gitignore file and return glob patterns suitable for exclusion.
fn parse_gitignore(path: &std::path::Path) -> Vec<String> {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let mut patterns = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        // Skip empty lines and comments
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // Skip negation patterns (we can't un-exclude)
        if trimmed.starts_with('!') {
            continue;
        }

        let pat = trimmed.to_string();
        // Strip leading slash (means repo-root-relative, but we treat all as relative)
        let pat = pat.strip_prefix('/').unwrap_or(&pat).to_string();
        // Strip trailing slash (directory indicator, we match both ways)
        let pat = pat.strip_suffix('/').unwrap_or(&pat).to_string();

        patterns.push(pat.clone());
        // Also add a recursive variant so "target" matches "target/debug/foo"
        patterns.push(format!("{}/**", pat));
    }

    patterns
}

impl Options {
    pub fn from_cli(cli: Cli) -> Self {
        let mut watch_dirs: Vec<(PathBuf, WatchDepth)> = Vec::new();

        for d in cli.watch_dir {
            watch_dirs.push((d, WatchDepth::Single));
        }
        for t in cli.watch_tree {
            watch_dirs.push((t, WatchDepth::Recursive));
        }

        let stab_ms = cli.stabilization.unwrap_or(200);
        let show_running = cli.show_running || cli.incremental;

        let mut exclude = cli.exclude;

        // Always exclude .git
        let default_excludes = [".git"];
        for pat in default_excludes {
            if !exclude.iter().any(|e| e == pat) {
                exclude.push(pat.to_string());
                exclude.push(format!("{}/**", pat));
            }
        }

        // Load .gitignore patterns from each watched directory
        for (dir, _) in &watch_dirs {
            let gitignore = dir.join(".gitignore");
            if gitignore.exists() {
                exclude.extend(parse_gitignore(&gitignore));
            }
        }
        // Also check cwd
        let cwd_gitignore = PathBuf::from(".gitignore");
        if cwd_gitignore.exists() {
            exclude.extend(parse_gitignore(&cwd_gitignore));
        }

        // Normalize extensions: strip leading dots if provided
        let include_extensions: Vec<String> = cli
            .ext
            .iter()
            .map(|e| e.strip_prefix('.').unwrap_or(e).to_string())
            .collect();

        Options {
            watch_dirs,
            command: cli.command,
            follow_tail: cli.follow_tail,
            show_running,
            incremental: cli.incremental,
            stabilization: Duration::from_millis(stab_ms),
            exclude_patterns: exclude,
            include_extensions,
            debug: cli.debug,
        }
    }
}
