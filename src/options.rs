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
    pub debug: bool,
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

        // Always exclude .git directory to prevent the command itself
        // (e.g. `git status`) from triggering an infinite re-trigger loop
        // where .git writes keep resetting the stabilization timer.
        let mut exclude = cli.exclude;
        let default_excludes = [".git"];
        for pat in default_excludes {
            let full = format!("{}/**", pat);
            if !exclude.iter().any(|e| e == pat || e == &full) {
                exclude.push(full);
                exclude.push(pat.to_string());
            }
        }

        Options {
            watch_dirs,
            command: cli.command,
            follow_tail: cli.follow_tail,
            show_running,
            incremental: cli.incremental,
            stabilization: Duration::from_millis(stab_ms),
            exclude_patterns: exclude,
            debug: cli.debug,
        }
    }
}
