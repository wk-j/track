mod ansi;
mod cli;
mod event;
mod options;
mod tui;
mod watcher;
mod worker;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use clap::Parser;

use cli::Cli;
use options::Options;
use watcher::setup_watchers;
use worker::spawn_worker;

fn main() {
    let cli = Cli::parse();
    let opts = Options::from_cli(cli);

    // If no command and no watch dirs, just show help text in the TUI
    // (the worker/updater handles the "no command" case)

    // Bounded channel (capacity 1) for back-pressure between worker and TUI
    let (event_tx, event_rx) = mpsc::sync_channel(1);

    // Shared state: manual update request (initially true to trigger first run)
    let update_request = Arc::new(Mutex::new(true));

    // Set up file watchers
    let (_watcher, last_fs_event) = match setup_watchers(&opts) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Error setting up file watchers: {}", e);
            // Still run with no watchers — user can use Space for manual updates
            let dummy_state = Arc::new(Mutex::new(None));
            // Create a dummy watcher situation
            (
                notify::recommended_watcher(|_: notify::Result<notify::Event>| {}).unwrap(),
                dummy_state,
            )
        }
    };

    // Spawn the worker thread
    let worker_handle = spawn_worker(
        opts.clone(),
        Arc::clone(&last_fs_event),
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
