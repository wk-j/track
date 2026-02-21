mod ansi;
mod cli;
mod event;
mod options;
mod tui;
mod watcher;
mod worker;

use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;

use clap::Parser;

use cli::Cli;
use options::Options;
use watcher::setup_watchers;
use worker::spawn_worker;

fn main() {
    let cli = Cli::parse();
    let opts = Options::from_cli(cli);

    // Unbounded channel so the worker never blocks waiting for the TUI to drain.
    let (event_tx, event_rx) = mpsc::channel();

    // Manual update request (initially true to trigger first run)
    let update_request = Arc::new(AtomicBool::new(true));

    // Set up file watchers
    let (_watcher, fs_changed) = match setup_watchers(&opts) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Error setting up file watchers: {}", e);
            // Still run with no watchers — user can use Space for manual updates
            (
                notify::recommended_watcher(|_: notify::Result<notify::Event>| {}).unwrap(),
                Arc::new(AtomicBool::new(false)),
            )
        }
    };

    // Spawn the worker thread
    let worker_handle = spawn_worker(
        opts.clone(),
        Arc::clone(&fs_changed),
        Arc::clone(&update_request),
        event_tx,
    );

    // Run the TUI (blocks until user quits)
    if let Err(e) = tui::run(&opts, event_rx, update_request) {
        eprintln!("TUI error: {}", e);
    }

    // Clean up: drop the worker handle (it's a daemon thread, will die with process)
    drop(worker_handle);
}
