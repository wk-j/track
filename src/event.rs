/// Events sent from the worker thread to the TUI.
#[derive(Debug, Clone)]
pub enum TrackEvent {
    /// A non-incremental command started running.
    Running,
    /// An incremental command started running (clear buffer).
    Start,
    /// A command finished.
    Done,
    /// An incremental command produced a line of output.
    AddLine(String),
    /// A non-incremental command finished with the given output (lines in reverse order).
    UpdateBuffer(Vec<String>),
}
