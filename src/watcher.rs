use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use glob::Pattern;
use notify::{
    event::EventKind, Event, RecommendedWatcher, RecursiveMode, Result as NotifyResult, Watcher,
};

use crate::options::{Options, WatchDepth};

/// Determines whether a file event should be processed (not excluded by glob patterns).
fn should_notify(event_path: &Path, exclude_globs: &[Pattern]) -> bool {
    if exclude_globs.is_empty() {
        return true;
    }

    let path_str = event_path.to_string_lossy();

    // Check each component of the path against patterns.
    // Also check the full path.
    for pat in exclude_globs {
        if pat.matches(&path_str) {
            return false;
        }
        // Check individual path components (e.g. ".git" matches any path containing .git/)
        for component in event_path.components() {
            if pat.matches(component.as_os_str().to_string_lossy().as_ref()) {
                return false;
            }
        }
    }

    true
}

/// Set up file watchers for all configured directories.
/// Returns the watcher (must be kept alive) and an atomic flag indicating a change occurred.
pub fn setup_watchers(opts: &Options) -> NotifyResult<(RecommendedWatcher, Arc<AtomicBool>)> {
    let has_changed = Arc::new(AtomicBool::new(false));
    let change_flag = Arc::clone(&has_changed);

    // Compile glob patterns
    let exclude_globs: Vec<Pattern> = opts
        .exclude_patterns
        .iter()
        .filter_map(|p| Pattern::new(p).ok())
        .collect();

    let mut watcher = notify::recommended_watcher(move |res: NotifyResult<Event>| {
        if let Ok(event) = res {
            // Only care about create/modify/remove events
            match event.kind {
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {}
                _ => return,
            }

            // Check all event paths against exclusion patterns
            let dominated_by_exclude = event
                .paths
                .iter()
                .all(|path| !should_notify(path, &exclude_globs));

            if dominated_by_exclude {
                return;
            }

            // Just set the flag — no mutex, no contention
            change_flag.store(true, Ordering::Release);
        }
    })?;

    // Register all watch paths
    for (path, depth) in &opts.watch_dirs {
        let canonical = match std::fs::canonicalize(path) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Warning: cannot resolve {}: {}", path.display(), e);
                continue;
            }
        };
        let mode = match depth {
            WatchDepth::Single => RecursiveMode::NonRecursive,
            WatchDepth::Recursive => RecursiveMode::Recursive,
        };
        if let Err(e) = watcher.watch(&canonical, mode) {
            eprintln!("Warning: failed to watch {}: {}", canonical.display(), e);
        }
    }

    Ok((watcher, has_changed))
}
