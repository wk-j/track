use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::event::TrackEvent;
use crate::options::Options;
use crate::watcher::FsEvent;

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
fn run_cmd_incremental(command: &str, sender: &SyncSender<TrackEvent>) {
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
fn updater(opts: &Options, sender: &SyncSender<TrackEvent>) {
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
    last_fs_event: Arc<Mutex<Option<FsEvent>>>,
    update_request: Arc<Mutex<bool>>,
    sender: SyncSender<TrackEvent>,
) -> thread::JoinHandle<()> {
    let stabilization = opts.stabilization;
    let loop_period = Duration::from_millis(10).max(stabilization / 5);

    thread::spawn(move || {
        loop {
            thread::sleep(loop_period);

            let should_act = {
                let mut upd = update_request.lock().unwrap();
                if *upd {
                    // Manual update request takes priority
                    *upd = false;
                    if let Ok(mut ev) = last_fs_event.lock() {
                        *ev = None;
                    }
                    true
                } else {
                    let mut ev = last_fs_event.lock().unwrap();
                    match &*ev {
                        Some(fs_ev) => {
                            let elapsed = Instant::now().duration_since(fs_ev.time);
                            if elapsed >= stabilization {
                                *ev = None;
                                drop(ev);
                                if let Ok(mut u) = update_request.lock() {
                                    *u = false;
                                }
                                true
                            } else {
                                false
                            }
                        }
                        None => false,
                    }
                }
            };

            if should_act {
                updater(&opts, &sender);
            }
        }
    })
}
