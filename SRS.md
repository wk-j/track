# Software Requirements Specification (SRS)

## track — A File-Watching Command Runner with TUI

**Version:** 1.1  
**Date:** 2026-02-21  
**Based on:** [trackit](https://hackage.haskell.org/package/trackit) by Emil Axelsson (Haskell, BSD-3-Clause)  
**Target Language:** Rust

---

## 1. Introduction

### 1.1 Purpose

This document specifies the requirements for `track`, a Rust reimplementation of the Haskell tool `trackit`. `track` is a command-line TUI application that watches directories for file system changes, re-executes a user-specified shell command on each change, and displays the output in a scrollable, ANSI-color-aware terminal buffer.

### 1.2 Scope

`track` is a developer productivity tool. It replaces polling-based tools like `watch(1)` with an event-driven approach, reacting only to actual file system changes. It supports scrollable output, ANSI color rendering, incremental streaming, and configurable debouncing.

### 1.3 Definitions and Acronyms

| Term | Definition |
|---|---|
| TUI | Terminal User Interface — full-screen interactive terminal application |
| ANSI | American National Standards Institute — here referring to ANSI/VT100 escape codes for terminal colors and styles |
| Debounce | Waiting for a quiet period after the last event before triggering an action |
| Glob | Shell-style wildcard pattern (e.g., `**/*.tmp`) |
| FSEvents | macOS file system event notification API |
| inotify | Linux kernel subsystem for file system event monitoring |

### 1.4 References

- Original Haskell source: `~/Source/trackit/` (~653 lines, 4 source files)
- [trackit on Hackage](https://hackage.haskell.org/package/trackit)
- [trackit README](https://github.com/emilaxelsson/trackit)

---

## 2. Overall Description

### 2.1 Product Perspective

`track` is a standalone CLI/TUI tool with no server component, no database, no network dependencies, and no authentication. It operates entirely locally, executing shell commands under the invoking user's permissions.

### 2.2 Product Functions (Summary)

1. Watch one or more directories (recursive or non-recursive) for file system changes.
2. Execute a user-specified shell command when changes are detected.
3. Display command output in a scrollable, full-screen terminal buffer with ANSI color support.
4. Support incremental (streaming) and eager (batch) output modes.
5. Provide configurable debounce to coalesce rapid file changes.
6. Allow glob-based exclusion of files/directories from triggering updates.

### 2.3 User Characteristics

Target users are software developers working in terminals who want live feedback from shell commands as they edit files. Typical use cases include:

- Monitoring `git status` or `git log` as files change
- Running compilers/linters on save and viewing output
- Watching directory listings, build output, or test results

### 2.4 Constraints

- Must compile and run on Linux and macOS.
- Windows support is optional (stretch goal).
- Must use OS-native file watching APIs (inotify on Linux, FSEvents/kqueue on macOS) — no polling.
- Must handle terminals that support VT100/ANSI escape sequences.

### 2.5 Assumptions and Dependencies

- A POSIX-compatible shell (`/bin/sh`) is available for command execution.
- The terminal supports standard ANSI escape codes and alternate screen buffer.

---

## 3. Functional Requirements

### 3.1 Command-Line Interface

#### FR-3.1.1 Option Parsing

The application shall accept the following command-line options:

| Flag | Short | Type | Default | Description |
|---|---|---|---|---|
| `--watch-dir` | `-d` | `Vec<PathBuf>` | `[]` | Directory to watch non-recursively. Repeatable. |
| `--watch-tree` | `-t` | `Vec<PathBuf>` | `[]` | Directory tree to watch recursively. Repeatable. |
| `--command` | `-c` | `Option<String>` | `None` | Shell command to execute. |
| `--exclude` | `-x` | `Vec<String>` | `[]` | Glob pattern(s) to exclude from watch events. Repeatable. |
| `--ext` | `-e` | `Vec<String>` | `[]` | Only trigger on files with this extension (without dot). Repeatable. Case-insensitive. |
| `--follow-tail` | `-f` | `bool` | `false` | Auto-scroll to output tail on each update. |
| `--show-running` | `-r` | `bool` | `false` | Display "running.." indicator while command executes. |
| `--incremental` | `-i` | `bool` | `false` | Stream output line-by-line as produced. Implies `--show-running`. |
| `--stabilization` | `-s` | `Option<u64>` | `200` | Debounce period in milliseconds. |
| `--version` | `-v` | `bool` | `false` | Print version and exit. |
| `--debug` | `-g` | `bool` | `false` | Show update count in bottom-right corner. |

#### FR-3.1.2 Help and Version

- `--help` / `-h` shall print usage information and exit.
- `--version` / `-v` shall print the version string and exit.

#### FR-3.1.3 No Command Provided

If `--command` is not provided, the application shall display a helpful message directing the user to run `track --help`, then exit.

---

### 3.2 File System Watching

#### FR-3.2.1 Non-Recursive Watch

Each path specified with `--watch-dir` shall be monitored for file creation, modification, deletion, and rename events within that single directory (not its subdirectories).

#### FR-3.2.2 Recursive Watch

Each path specified with `--watch-tree` shall be monitored recursively, including all current and future subdirectories.

#### FR-3.2.3 Path Canonicalization

All watch paths shall be canonicalized to absolute paths before registration.

#### FR-3.2.4 Multiple Watch Sources

The user may specify any combination and number of `--watch-dir` and `--watch-tree` flags. All specified paths shall be watched concurrently.

#### FR-3.2.5 Glob-Based Exclusion

When `--exclude` patterns are provided:

1. On each file event, match the full path against all compiled glob patterns.
2. Additionally, match each individual **path component** against the patterns (e.g., a pattern `.git` matches any path containing a `.git` component).
3. If any pattern matches, suppress the event (do not trigger a command re-run).

#### FR-3.2.6 Default `.git` Exclusion

The `.git` directory shall **always** be excluded from triggering events, even without explicit `--exclude` flags. This prevents commands that interact with git (e.g., `git status`) from creating infinite re-trigger loops where `.git` writes reset the stabilization timer.

#### FR-3.2.7 Automatic `.gitignore` Loading

On startup, the application shall parse `.gitignore` files from:

1. Each watched directory.
2. The current working directory.

Patterns from `.gitignore` are added to the exclusion list. Comment lines (`#`), empty lines, and negation patterns (`!`) are skipped. Leading `/` (root-relative) and trailing `/` (directory indicator) are stripped. Each pattern also generates a recursive variant (`pattern/**`).

#### FR-3.2.8 Extension Include Filter

When `--ext` flags are provided:

1. Only file events whose file extension matches one of the specified extensions shall trigger a command re-run.
2. Files with no extension are ignored.
3. Matching is case-insensitive.
4. Extensions are specified without the leading dot (e.g., `-e rs -e toml`), though a leading dot is stripped if provided.
5. When no `--ext` flags are given, all files trigger as before (no filtering).

#### FR-3.2.9 Debounce (Stabilization)

After the **last** file system event, the application shall wait for the stabilization period (default: 200ms) before triggering a command re-run. This ensures rapid sequences of changes (e.g., `git checkout`) produce only one re-run.

**Key behavior:** The debounce reacts to the *last* event in a rapid sequence, not the first. No events shall be permanently lost.

---

### 3.3 Command Execution

#### FR-3.3.1 Shell Invocation

Commands shall be executed via `/bin/sh -c "<command>"`, inheriting the user's environment.

#### FR-3.3.2 Eager (Non-Incremental) Mode (Default)

1. Run the command to completion.
2. Collect all stdout output.
3. Send the complete output to the TUI for display as a single atomic update.

#### FR-3.3.3 Incremental Mode

When `--incremental` is active:

1. Start the command.
2. As each line of stdout is produced, immediately send it to the TUI for display.
3. When the command completes, signal completion to the TUI.

#### FR-3.3.4 Running Indicator

When `--show-running` is active (or implied by `--incremental`), the TUI shall display "running.." in the top-right corner while the command is executing.

#### FR-3.3.5 Manual Re-Run

Pressing the `Space` key in the TUI shall immediately trigger a command re-run, regardless of file system events.

#### FR-3.3.6 Process Lifecycle

When a new command execution is triggered (by file event, debounce expiry, or manual re-run), any currently running command process should be allowed to complete naturally. The new execution begins after the current one finishes.

---

### 3.4 Terminal User Interface

#### FR-3.4.1 Full-Screen Buffer

The application shall use the terminal's alternate screen buffer to provide a full-screen display. The cursor shall be hidden.

#### FR-3.4.2 Output Display

Command output lines shall be displayed in the buffer. Lines longer than the viewport width shall be accessible via horizontal scrolling. Output with more lines than the viewport height shall be accessible via vertical scrolling.

#### FR-3.4.3 ANSI Color Rendering

The TUI shall parse and render the following ANSI SGR escape codes from command output:

| Code | Effect |
|---|---|
| `0` | Reset all attributes |
| `1`, `2`, `3`, `4`, `7`, `8`, `9` | Bold, dim, italic, underline, reverse, hidden, strikethrough |
| `22`-`29` | Remove corresponding modifiers |
| `30`-`37` | Standard foreground colors |
| `39` | Default foreground |
| `40`-`47` | Standard background colors |
| `49` | Default background |
| `90`-`97` | Bright foreground colors |
| `100`-`107` | Bright background colors |
| `38;5;N` | 256-color foreground |
| `48;5;N` | 256-color background |
| `38;2;R;G;B` | Truecolor (24-bit) foreground |
| `48;2;R;G;B` | Truecolor (24-bit) background |

Unrecognized SGR codes are silently ignored (not treated as reset). Compound codes (e.g., `\e[1;32m`) are supported. Style state is carried across consecutive escape sequences within a line, so `\e[1m\e[31m` correctly produces bold red text.

#### FR-3.4.4 Tab Handling

Tab characters (`\t`) in command output shall be converted to 8-space equivalents before display.

#### FR-3.4.5 Scroll Position Preservation

Scroll position shall be preserved across output updates, unless `--follow-tail` is active.

#### FR-3.4.6 Scroll Position Clamping

After any state change, scroll offsets shall be clamped to valid bounds:
- `x_offset`: `[0, max(0, buffer_width - viewport_width)]`
- `y_offset`: `[0, max(0, buffer_height - viewport_height)]`

#### FR-3.4.7 Keyboard Input

| Input | Action |
|---|---|
| `q` | Quit the application |
| `Space` | Manually re-run the command |
| `Up` / `k` | Scroll up 1 line |
| `Down` / `j` | Scroll down 1 line |
| `Left` / `h` | Scroll left half a viewport width |
| `Right` / `l` | Scroll right half a viewport width |
| `PgUp` | Scroll up one full page |
| `PgDown` | Scroll down one full page |
| `Home` / `g` | Scroll to top (y=0) |
| `End` / `G` | Scroll to bottom |
| `Ctrl-u` | Scroll up 25 lines |
| `Ctrl-d` | Scroll down 25 lines |

#### FR-3.4.8 Follow-Tail Mode

When `--follow-tail` is active, the TUI shall auto-scroll to the last line of output after each update or new incremental line.

#### FR-3.4.9 Debug Display

When `--debug` is active, the TUI shall display the total update count in the bottom-right corner.

---

### 3.5 Application Lifecycle

#### FR-3.5.1 Startup Sequence

1. Parse and validate CLI options.
2. Canonicalize all watch paths.
3. Compile all glob exclude patterns.
4. Initialize shared concurrency state.
5. Spawn file watcher(s).
6. Spawn worker thread.
7. Enter TUI main loop.

#### FR-3.5.2 Shutdown

When the user presses `q`:

1. Exit the TUI, restoring the terminal to its original state.
2. Terminate the worker thread.
3. Stop all file watchers.
4. Exit the process cleanly (exit code 0).

---

## 4. Non-Functional Requirements

### 4.1 Performance

| Requirement | Target |
|---|---|
| **NFR-4.1.1** Startup time | < 50ms to TUI display |
| **NFR-4.1.2** Event latency | < 10ms from FS event to worker notification |
| **NFR-4.1.3** Debounce precision | Within 10% of configured stabilization period |
| **NFR-4.1.4** Idle CPU usage | < 1% when no file events are occurring |
| **NFR-4.1.5** Memory usage | Proportional to output size; no unbounded growth for fixed-size output |
| **NFR-4.1.6** Render latency | < 16ms per frame for outputs up to 10,000 lines |

### 4.2 Reliability

| Requirement | Description |
|---|---|
| **NFR-4.2.1** | The application shall not crash on invalid ANSI sequences in command output. |
| **NFR-4.2.2** | The application shall handle watched directories being deleted or becoming inaccessible gracefully (log warning, continue watching remaining paths). |
| **NFR-4.2.3** | The application shall restore terminal state on panic (via panic hook). |

### 4.3 Portability

| Requirement | Description |
|---|---|
| **NFR-4.3.1** | Shall compile and run on Linux (x86_64, aarch64). |
| **NFR-4.3.2** | Shall compile and run on macOS (x86_64, aarch64). |
| **NFR-4.3.3** | Shall use native file-watching APIs per platform (inotify, FSEvents/kqueue). |

### 4.4 Usability

| Requirement | Description |
|---|---|
| **NFR-4.4.1** | Keyboard bindings shall be consistent with vi conventions. |
| **NFR-4.4.2** | The application shall be a single static binary with no runtime dependencies beyond the system shell. |

### 4.5 Binary Size

| Requirement | Target |
|---|---|
| **NFR-4.5.1** | Release binary size | < 5 MB |

---

## 5. Data Model

`track` is stateless — there is no persistent storage. All state exists in memory for the duration of execution.

### 5.1 Options (Parsed CLI Configuration)

```rust
enum WatchDepth {
    Single,
    Recursive,
}

struct Options {
    watch_dirs: Vec<(PathBuf, WatchDepth)>,
    command: Option<String>,
    follow_tail: bool,
    show_running: bool,
    incremental: bool,
    stabilization: Duration,  // default: 200ms
    exclude_patterns: Vec<String>,  // includes .git, .gitignore patterns, and user -x flags
    include_extensions: Vec<String>,  // empty = all files; non-empty = filter by extension
    debug: bool,
}
```

### 5.2 Application State (TUI)

```rust
struct AppState {
    /// Lines of command output (stored in reverse order for efficient prepend)
    command_output: Vec<String>,
    /// Whether a command is currently executing
    command_running: bool,
    /// Width of the widest output line (in visible characters)
    buffer_width: usize,
    /// Total number of output lines
    buffer_height: usize,
    /// Horizontal scroll offset
    x_offset: usize,
    /// Vertical scroll offset
    y_offset: usize,
    /// Number of output updates received (for debug display)
    update_count: u64,
}
```

### 5.3 Events (Worker-to-TUI Communication)

```rust
enum TrackEvent {
    /// Non-incremental command started
    Running,
    /// Incremental command started (clear buffer)
    Start,
    /// Command finished
    Done,
    /// One line of incremental output
    AddLine(String),
    /// Complete output buffer (non-incremental)
    UpdateBuffer(Vec<String>),
}
```

### 5.4 ANSI Segment (Parsed Output Fragment)

```rust
struct Segment {
    /// Terminal style attributes (fg/bg color, bold, dim, italic, underline, etc.)
    style: Style,
    /// The text content of this segment
    content: String,
}
```

---

## 6. Architecture

### 6.1 Component Overview

```
+------------------+       +----------------+       +-----------------+
|  File Watcher(s) | ----> |  Worker Thread | ----> |   TUI (main)    |
|  (notify crate)  |       |  (debounce +   |       |  (ratatui crate)|
+------------------+       |   execution)   |       +-----------------+
                           +----------------+              |
                                  ^                        |
                                  |  manual re-run (Space) |
                                  +------------------------+
```

### 6.2 Concurrency Model

| Component | Thread | Communication |
|---|---|---|
| File watcher | OS threads (managed by `notify` crate) | Sets atomic flag on relevant events |
| Worker thread | Dedicated spawned thread | Polls atomic flags; sends `TrackEvent` via channel |
| TUI main loop | Main thread | Receives `TrackEvent` from channel; handles keyboard input |

**Shared state:**

- `fs_changed`: `Arc<AtomicBool>` — set by the watcher callback when a non-excluded file event occurs. The worker polls and clears it. Using atomics instead of `Mutex` eliminates lock contention when the watcher fires at high frequency (e.g., `.git` event floods on macOS FSEvents).
- `update_request`: `Arc<AtomicBool>` — set by the TUI on Space key; cleared by the worker.
- `event_sender` / `event_receiver`: Unbounded `mpsc::channel` carrying `TrackEvent` from worker to TUI. An unbounded channel prevents the worker from blocking on send while the TUI is in its poll/draw cycle.

### 6.3 Worker Loop Algorithm

```
last_change_time = None

loop (poll interval = 10ms):
    if update_request.swap(false):           # Manual re-run (Space)
        last_change_time = None
        fs_changed.store(false)
        run_command() -> send events to TUI
        continue

    if fs_changed.swap(false):               # New filesystem change
        last_change_time = now()             # Reset stabilization timer

    if last_change_time is Some(t) AND t.elapsed() >= stabilization:
        last_change_time = None
        run_command() -> send events to TUI
```

### 6.4 ANSI Parsing Pipeline

```
Raw output line
  -> Convert tabs to 8 spaces
  -> Split on ESC[ sequences
  -> Parse SGR codes (including 256-color and truecolor sub-sequences)
  -> Carry style state across consecutive escape sequences
  -> Produce Vec<Segment>
```

The parser supports correct horizontal panning: `take_segments(n)` and `drop_segments(n)` operations that split on character boundaries while preserving active style attributes across the split. Style state is accumulated across escape sequences within a line, so split sequences like `\e[1m\e[31m` produce the correct combined style.

---

## 7. Recommended Rust Crate Mapping

| Haskell Library | Rust Crate | Purpose |
|---|---|---|
| `brick` | `ratatui` + `crossterm` | TUI framework and terminal backend |
| `vty` / `vty-crossplatform` | `crossterm` | Cross-platform terminal I/O |
| `fsnotify` | `notify` | OS-native file system watching |
| `Glob` | `glob` | Glob pattern matching |
| `optparse-generic` | `clap` (derive) | CLI argument parsing |
| `process` / `process-extras` | `std::process` | Command spawning and output capture |
| `stm` (TVars) | `std::sync` (Arc, AtomicBool) + `std::sync::mpsc` | Concurrency primitives |
| `text` | `String` / standard library | Text handling |
| `time` | `std::time` | Timing and duration |

---

## 8. Module Structure

```
src/
  main.rs          -- Entry point: CLI parsing, watcher setup, worker spawn, TUI launch
  cli.rs           -- Clap-derived CLI option types and parsing
  options.rs       -- Processed Options struct and conversion from CLI args
  watcher.rs       -- File system watcher setup, event filtering, glob exclusion
  worker.rs        -- Worker loop: debounce logic, command execution, event emission
  tui/
    mod.rs         -- TUI setup, main loop, event handling, shutdown
    state.rs       -- AppState struct, state transitions (step_state, clamp_state)
    render.rs      -- Rendering logic: viewport, scrolling, overlays
    input.rs       -- Keyboard input handling -> state mutations
  ansi.rs          -- ANSI escape code parser, Segment type, take/drop operations
  event.rs         -- TrackEvent enum definition
```

---

## 9. Testing Strategy

The original `trackit` has no tests. This reimplementation should include:

### 9.1 Unit Tests

| Area | Tests |
|---|---|
| ANSI parser | Parse basic colors, bold, reset, compound codes, malformed sequences, empty input |
| Segment operations | `take_segments` / `drop_segments` preserve style across splits, boundary conditions |
| Tab conversion | Tabs converted to 8-space equivalents |
| State transitions | Each `TrackEvent` variant produces correct `AppState` changes |
| Scroll clamping | Offsets clamped to valid bounds for various viewport/buffer size combinations |
| Keyboard mapping | Each key input maps to the correct scroll delta or action |
| Glob exclusion | Matching, non-matching, relative paths, escaped paths, multiple patterns |
| Debounce logic | Events within stabilization period are coalesced; events after period trigger action |
| CLI parsing | Valid flags, defaults, repeated flags, missing command |

### 9.2 Integration Tests

| Area | Tests |
|---|---|
| End-to-end command execution | Run a simple command, verify output appears in state |
| File watcher integration | Create/modify/delete files, verify events are received and debounced |
| Incremental streaming | Slow command streams lines one at a time to TUI |

### 9.3 Property-Based Tests (as noted in original TODO)

- `take_segments(n) ++ drop_segments(n) == original` for all n and segment lists.
- `step_state` is idempotent for duplicate events where applicable.
- Scroll clamping is idempotent: `clamp(clamp(state)) == clamp(state)`.

---

## 10. Acceptance Criteria

| # | Criterion |
|---|---|
| AC-1 | `track -d . -c "ls --color"` displays colored directory listing and updates on file changes. |
| AC-2 | `track -t . -c "git status"` monitors git status recursively with debouncing. |
| AC-3 | `track -i -f -t . -c "cargo build 2>&1"` streams build output incrementally with auto-scroll. |
| AC-4 | Arrow keys, vi keys, PgUp/PgDown, Home/End, Ctrl-u/Ctrl-d all scroll correctly. |
| AC-5 | `--exclude '**/*.tmp'` prevents `.tmp` file changes from triggering re-runs. |
| AC-6 | Pressing `Space` manually re-runs the command. |
| AC-7 | Pressing `q` exits cleanly, restoring the terminal. |
| AC-8 | Scroll position is preserved across updates (without `--follow-tail`). |
| AC-9 | With `--follow-tail`, output auto-scrolls to the last line. |
| AC-10 | ANSI colors render correctly in the TUI. |
| AC-11 | Horizontal scrolling works correctly with ANSI-colored output (no visual corruption). |
| AC-12 | `--stabilization 1000` debounces for 1 second. |
| AC-13 | Multiple `--watch-dir` and `--watch-tree` flags work together. |
| AC-14 | Running with no `--command` prints a helpful message and exits. |
| AC-15 | `--version` prints the version and exits. |
| AC-16 | `.git` directory changes never trigger command re-runs, even without explicit `--exclude`. |
| AC-17 | Patterns from `.gitignore` are automatically excluded from watch events. |
| AC-18 | `--ext rs --ext toml` only triggers on `.rs` and `.toml` file changes. |
| AC-19 | 256-color and truecolor ANSI output renders correctly in the TUI. |
| AC-20 | Pressing `Space` immediately re-runs the command (no deadlock or delay). |

---

## 11. Out of Scope (Version 1.0)

- Configuration files (all config is via CLI flags).
- Network/remote file watching.
- Windows support (stretch goal for future version).
- Persistent state or logging to disk.
- Custom color themes or user-defined key bindings.

---

## 12. Future Considerations

- **Regex-based exclusion:** In addition to glob patterns.
- **Multiple commands:** Run and display output from multiple commands in split panes.
- **Configuration file:** TOML/YAML config for default options.
- **Windows support:** Via `ReadDirectoryChangesW` and `crossterm` backend.
- **Process kill on re-trigger:** Optionally kill a long-running command when a new trigger occurs instead of waiting for completion.
