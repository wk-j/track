use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use glob::Pattern;
use notify::{
    event::EventKind, Event, RecommendedWatcher, RecursiveMode, Result as NotifyResult, Watcher,
};

use crate::options::{Options, WatchDepth};

/// Holds the last file system event and the time it was received.
#[derive(Debug, Clone)]
pub struct FsEvent {
    pub time: Instant,
}

/// Determines whether a file event should be processed (not excluded by glob patterns).
fn should_notify(base: &Path, event_path: &Path, exclude_globs: &[Pattern]) -> bool {
    if exclude_globs.is_empty() {
        return true;
    }

    let rel_path = match event_path.strip_prefix(base) {
        Ok(rel) => rel.to_path_buf(),
        Err(_) => event_path.to_path_buf(),
    };

    let match_str = rel_path.to_string_lossy();

    // Check if relative path escapes the base
    let is_outside = match_str.starts_with("..");
    let match_path = if !is_outside && rel_path.is_relative() {
        match_str.to_string()
    } else {
        event_path.to_string_lossy().to_string()
    };

    !exclude_globs.iter().any(|p| p.matches(&match_path))
}

/// Set up file watchers for all configured directories.
/// Returns the watcher (must be kept alive) and the shared event state.
pub fn setup_watchers(
    opts: &Options,
) -> NotifyResult<(RecommendedWatcher, Arc<Mutex<Option<FsEvent>>>)> {
    let last_fs_event: Arc<Mutex<Option<FsEvent>>> = Arc::new(Mutex::new(None));
    let event_state = Arc::clone(&last_fs_event);

    // Compile glob patterns
    let exclude_globs: Vec<Pattern> = opts
        .exclude_patterns
        .iter()
        .filter_map(|p| Pattern::new(p).ok())
        .collect();

    // We need to associate each watched path with its base for glob filtering.
    // Collect canonicalized watch dirs.
    let watch_dirs: Vec<(PathBuf, WatchDepth)> = opts
        .watch_dirs
        .iter()
        .filter_map(|(path, depth)| std::fs::canonicalize(path).ok().map(|p| (p, *depth)))
        .collect();

    let watch_dirs_for_closure = watch_dirs.clone();
    let globs = exclude_globs.clone();

    let mut watcher = notify::recommended_watcher(move |res: NotifyResult<Event>| {
        if let Ok(event) = res {
            // Only care about create/modify/remove events
            match event.kind {
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {}
                _ => return,
            }

            // Check all event paths against exclusion patterns
            let dominated_by_exclude = event.paths.iter().all(|path| {
                // Find the best matching base directory
                let base = watch_dirs_for_closure
                    .iter()
                    .find(|(dir, _)| path.starts_with(dir))
                    .map(|(dir, _)| dir.as_path());
                match base {
                    Some(b) => !should_notify(b, path, &globs),
                    None => false, // No base found, let it through
                }
            });

            if dominated_by_exclude {
                return;
            }

            if let Ok(mut state) = event_state.lock() {
                *state = Some(FsEvent {
                    time: Instant::now(),
                });
            }
        }
    })?;

    // Register all watch paths
    for (path, depth) in &watch_dirs {
        let mode = match depth {
            WatchDepth::Single => RecursiveMode::NonRecursive,
            WatchDepth::Recursive => RecursiveMode::Recursive,
        };
        if let Err(e) = watcher.watch(path, mode) {
            eprintln!("Warning: failed to watch {}: {}", path.display(), e);
        }
    }

    Ok((watcher, last_fs_event))
}
