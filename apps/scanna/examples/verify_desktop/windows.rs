//! Keep the complete native window tree off the interactive desktop.

use anyhow::{Context, Result, ensure};
use winsafe::{GetCurrentThreadId, HDESK, HWND, co::DESKTOP_RIGHTS, guard::CloseDesktopGuard};

/// Bind the event loop thread before winit can create its first window.
/// Never request permission to switch the input desktop.
pub(super) fn isolate(fixture: &tempfile::TempDir) -> Result<CloseDesktopGuard> {
    let thread = GetCurrentThreadId();
    let original = HDESK::GetThreadDesktop(thread).context("Identify the original desktop")?;
    let original_window = HWND::GetDesktopWindow();
    let suffix = fixture.path().file_name().context("Identify this run")?;
    let name = format!(
        "Scanna-verification-{}-{}",
        std::process::id(),
        suffix.to_string_lossy()
    );
    let access = DESKTOP_RIGHTS::CREATEWINDOW
        | DESKTOP_RIGHTS::CREATEMENU
        | DESKTOP_RIGHTS::READOBJECTS
        | DESKTOP_RIGHTS::WRITEOBJECTS
        | DESKTOP_RIGHTS::ENUMERATE;
    let private = HDESK::CreateDesktop(&name, None, access, None)
        .context("Create a private verification desktop")?;
    private
        .SetThreadDesktop()
        .context("Isolate the verification event loop")?;
    let actual = HDESK::GetThreadDesktop(thread).context("Check the event loop desktop")?;
    ensure!(
        **actual == *private
            && **actual != **original
            && HWND::GetDesktopWindow() != original_window,
        "Refusing to open verification windows without a separate desktop"
    );
    Ok(private)
}

#[test]
fn the_event_loop_uses_a_different_desktop_without_opening_a_window() -> Result<()> {
    let original = HDESK::GetThreadDesktop(GetCurrentThreadId())?;
    let fixture = tempfile::tempdir()?;
    let private = isolate(&fixture)?;
    assert_ne!(*private, **original);
    original.SetThreadDesktop()?;
    assert_eq!(**HDESK::GetThreadDesktop(GetCurrentThreadId())?, **original);
    Ok(())
}
