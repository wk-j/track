use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::event::TrackEvent;
use crate::options::Options;

/// Run the command (eager mode) and return all output lines.
fn run_cmd(command: &str) -> Vec<String> {
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();

    match output {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout);
            text.lines().map(|l| l.to_string()).collect()
        }
        Err(_) => vec!["Error: failed to run command".to_string()],
    }
}

/// Run the command incrementally, sending each line as it's produced.
fn run_cmd_incremental(command: &str, sender: &Sender<TrackEvent>) {
    let child = Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();

    match child {
        Ok(mut child) => {
            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    match line {
                        Ok(l) => {
                            let _ = sender.send(TrackEvent::AddLine(l));
                        }
                        Err(_) => break,
                    }
                }
            }
            let _ = child.wait();
        }
        Err(_) => {
            let _ = sender.send(TrackEvent::AddLine(
                "Error: failed to run command".to_string(),
            ));
        }
    }
}

/// Run the command and feed the output to the TUI via the event sender.
fn updater(opts: &Options, sender: &Sender<TrackEvent>) {
    match &opts.command {
        None => {
            let help = vec![
                "No command provided. Run 'track --help' for help.".to_string(),
                String::new(),
                "Press 'q' to exit this window.".to_string(),
            ];
            let reversed: Vec<String> = help.into_iter().rev().collect();
            let _ = sender.send(TrackEvent::UpdateBuffer(reversed));
        }
        Some(cmd) => {
            if opts.incremental {
                let _ = sender.send(TrackEvent::Start);
                run_cmd_incremental(cmd, sender);
                let _ = sender.send(TrackEvent::Done);
            } else {
                if opts.show_running {
                    let _ = sender.send(TrackEvent::Running);
                }
                let lines = run_cmd(cmd);
                let reversed: Vec<String> = lines.into_iter().rev().collect();
                let _ = sender.send(TrackEvent::UpdateBuffer(reversed));
            }
        }
    }
}

/// The worker loop. Continuously polls for file events and manual update requests,
/// running the command when appropriate.
pub fn spawn_worker(
    opts: Options,
    fs_changed: Arc<AtomicBool>,
    update_request: Arc<AtomicBool>,
    sender: Sender<TrackEvent>,
) -> thread::JoinHandle<()> {
    let stabilization = opts.stabilization;
    let poll_interval = Duration::from_millis(10);

    thread::spawn(move || {
        // Track when we last saw a filesystem change for stabilization
        let mut last_change_time: Option<Instant> = None;

        loop {
            thread::sleep(poll_interval);

            // Check for manual update request (Space key)
            if update_request.swap(false, Ordering::AcqRel) {
                last_change_time = None;
                fs_changed.store(false, Ordering::Release);
                updater(&opts, &sender);
                continue;
            }

            // Check for filesystem changes
            if fs_changed.swap(false, Ordering::AcqRel) {
                // New change detected — record/reset the stabilization timer
                last_change_time = Some(Instant::now());
            }

            // If we have a pending change, check if stabilization period has elapsed
            if let Some(t) = last_change_time {
                if t.elapsed() >= stabilization {
                    last_change_time = None;
                    updater(&opts, &sender);
                }
            }
        }
    })
}
