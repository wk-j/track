use clap::Parser;
use std::path::PathBuf;

/// A file-watching command runner with scrollable TUI output.
///
/// Watches directories for file system changes and re-executes a shell command,
/// displaying the output in a scrollable, ANSI-color-aware terminal buffer.
#[derive(Parser, Debug)]
#[command(name = "track", version)]
pub struct Cli {
    /// Directory to watch for changes (not sub-directories). Repeatable.
    #[arg(short = 'd', long = "watch-dir", value_name = "DIR")]
    pub watch_dir: Vec<PathBuf>,

    /// Directory tree to watch for changes (including sub-directories). Repeatable.
    #[arg(short = 't', long = "watch-tree", value_name = "DIR")]
    pub watch_tree: Vec<PathBuf>,

    /// Command to run.
    #[arg(short = 'c', long)]
    pub command: Option<String>,

    /// Glob pattern for files/directories to ignore. Repeatable.
    #[arg(short = 'x', long = "exclude", value_name = "PATTERN")]
    pub exclude: Vec<String>,

    /// Only trigger on files with this extension (without dot). Repeatable.
    #[arg(short = 'e', long = "ext", value_name = "EXT")]
    pub ext: Vec<String>,

    /// Follow the tail of the generated output.
    #[arg(short = 'f', long = "follow-tail")]
    pub follow_tail: bool,

    /// Display a message while the command is running.
    #[arg(short = 'r', long = "show-running")]
    pub show_running: bool,

    /// Allow output to be updated incrementally. Implies --show-running.
    #[arg(short = 'i', long)]
    pub incremental: bool,

    /// Minimal time (ms) between any file event and the next command update (default: 200).
    #[arg(short = 's', long, value_name = "MS")]
    pub stabilization: Option<u64>,

    /// Show debug information in the lower right corner.
    #[arg(short = 'g', long)]
    pub debug: bool,
}
