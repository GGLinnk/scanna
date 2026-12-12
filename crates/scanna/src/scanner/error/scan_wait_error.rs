/// The caller must keep delivering scanner events while a transfer is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ScanWaitError {
    /// A callback must return before its scan can finish.
    #[error("Return from the scanner callback before waiting for a scan")]
    Callback,
    /// Image Capture needs the main run loop to remain responsive.
    #[error("Wait on a worker thread or use the final callback on macOS")]
    MainThread,
}
