# Verification

The matrix distinguishes automated behavior, native execution and physical evidence.
A sample source cannot establish driver behavior.
Run the full local checks before publishing changes.
The [local runner](../apps/scanna/examples/verify_local.rs) stops on a failed check.
It uses Cargo on this machine and creates no remote jobs.
The historical hosted runs below used revision `6fe05f1`.

## Reproduce

Run the desktop and console checks in sequence when they share the same target directory.

Finish the checks before packaging or use a separate Cargo target directory for each build.

The [Windows archive test](#local-coverage-and-limits-for-0265) illustrates how overlapping builds can replace the executable under test.

| Command | Check |
| --- | --- |
| `cargo fmt --all --check` | Verify Rust formatting. |
| `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` | Check every target on the host. |
| `cargo test --locked --workspace --release` | Exercise library, CLI, GUI state and documentation examples. |
| `cargo test --locked --release -p scanna-app --no-default-features` | Run console tests without linking the desktop. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna --test streaming --test airscan --test airscan_limits` | Check ownership, delivery order, cancellation and partial transfers with local sources. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --lib -- desktop::workspace::tests::airscan::` | Exercise offline profile edits, discovery changes and explicit scanner selection. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna --test duplex_back` | Check physical pairing, page callbacks, cropping and interruption. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --test commands -- duplex_back::` | Compare selected pairs, feeder groups, host output and recognition. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna --test blank_backs` | Check blank fronts, incomplete pairs, transparent originals and printed sides with white crops. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --test commands -- blank_backs::` | Verify physical counts, retained output, host settings and protected destinations. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --lib -- blank_back feeder_fields_fit the_compact_feeder` | Exercise review, undo, source changes and the visible bounds of feeder fields. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna --test corrections` | Check text revisions, isolation, word positions and Unicode extraction. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --no-default-features --test commands -- corrections::` | Apply valid revisions and verify preservation after a late failure. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --lib -- reading::apply::tests` | Exercise correction history, selection changes and unsaved content. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop --example verify_local` | Check input routing and desktop isolation without opening windows. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --ignored verify_private_display_without_opening_windows` | Check a private Linux display without opening a window. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --lib -- pages::selection` | Exercise side choices, arrow keys, focus, invalid ranges, pairing and undo offscreen. |
| `cargo test --manifest-path Cargo.toml --release --locked -p scanna-app --lib -- interaction::` | Drive the menu, page number field, document history and print range through egui_kittest. |
| `cargo test --locked --release -p scanna --test large_tiff -- --ignored --nocapture` | Write and reopen a real BigTIFF with a directory beyond 4 GiB. Keep at least 5 GiB free in the local temporary directory. |
| `cargo test --locked --release -p scanna-app --no-default-features --test cups -- --ignored` | Exercise an isolated print queue as an unprivileged user on Linux with cups-daemon and cups-client. |
| `cargo doc --locked --workspace --no-deps --document-private-items` | Build the workspace reference. |
| `cargo run --locked --release -p scanna-app --example verify_desktop -- --isolated-desktop target/native-wide` | Exercise native windows at 1220 by 780 in dark mode. |
| `cargo run --locked --release -p scanna-app --example verify_desktop -- --isolated-desktop target/native-compact --compact` | Exercise the minimum size of 880 by 580 in light mode. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --tiff-groups target/tiff` | Limit the isolated desktop run to grouped TIFF export and reopening. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --filing target/filing` | Check filename insertion, error explanations and preview stability on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --airscan target/airscan` | Check mode recovery, four simulated faces, rotation, navigation, AirScan timeouts, SANE page limits, scan limits and export quality on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --batch-report target/reports` | Exercise partial grouped export and retry on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --save-conflict target/conflicts` | Verify file conflicts and concurrent edits on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --file-groups target/file-groups` | Change groups between four file scans, reuse a name on eight pages and undo the assignment on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --histogram target/histogram` | Check two crops, exact levels, shortcuts and centering on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --page-orientation target/orientation` | Check a mixed series, both target directions, undo and PDF output on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --page-copies target/copies` | Verify saved images at each manual pause on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --copy-progress target/live-copies` | Inspect front, back and live views alongside four saved TIFFs while a loopback feeder waits for release. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --menus target/menus` | Visit all six menus, compare available page commands and open [export from File](#export-from-an-open-menu) with the platform shortcut. Verify [folder recovery](#recovering-an-export-after-a-folder-error). |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --ocr-languages target/recognition` | Check the reader menu, Escape and the language field on a private display. |
| `cargo run --manifest-path Cargo.toml --release --locked -p scanna-app --example verify_desktop -- --isolated-desktop --scan-area target/area` | Check the scan area window, a two-page series and a third scan to the bottom edge on a private display. |
| `cargo run --release --locked -p scanna-app --example verify_local` | Check formatting, lints, documentation, offscreen interactions and console mode. |
| `cargo run --release --locked -p scanna-app --example verify_local -- --isolated-desktop` | Include both native sizes on a private display. |
| `cargo run --release --locked -p scanna-app --example verify_local -- --target aarch64-apple-darwin` | Add a Clippy pass for an installed cross target. |
| `cargo run --release --locked -p scanna-app --example verify_local -- --sane-library <absolute-dll-path>` | Check two Windows SANE sessions with a trusted DLL and a temporary empty backend list. |
| `cargo run --release --locked -p scanna-app --example verify_local -- --linux-drivers` | Also exercise the SANE test driver and the isolated CUPS scheduler in both Linux builds. |
| `cargo run --release --locked -p scanna-app --no-default-features --example verify_local -- --console-only` | Run library and console checks on a host without a desktop session. |

## Keyboard focus during checks

Use targeted offscreen tests while editing.
Reuse valid results for unchanged functionality.
Reserve full native scenarios for the final layout and run only a missing scenario after an interruption.
The local runner opens no native test windows by default.
Even a direct call to the desktop scenario requires `--isolated-desktop`.

The [test launcher](../apps/scanna/tests/support/process.rs) disconnects standard input and clears inherited `SCANNA_` settings.
On Windows it requests [CREATE_NO_WINDOW](https://learn.microsoft.com/en-us/windows/win32/procthread/process-creation-flags) for console children.
The [CLI fixtures](../apps/scanna/tests/support/mod.rs) require headless mode even when testing the desktop executable.
Interactive cases provide their own input pipes.
On Linux the fixtures also remove both display names and the inherited Wayland socket.

On Windows the [display check](../apps/scanna/examples/verify_desktop/windows.rs) binds the event loop to a private [Windows desktop](https://learn.microsoft.com/en-us/windows/win32/winstation/desktops).
It checks the thread's desktop handle and the desktop window before creating any Scanna windows.
It never requests permission to switch the input desktop.
A refusal stops the scenario before rendering.
Ignoring input events or starting the parent without activation alone cannot prevent a child window from taking focus.

On Linux the [display check](../apps/scanna/examples/verify_desktop/linux.rs) inspects the [Unix socket table](https://docs.rs/procfs/latest/procfs/net/index.html#functions) without connecting to a display.
It matches every candidate socket to a single server through `/proc`.
The client and server must see the same file for a visible socket.
A duplicate name or an unverified owner stops the scenario.
Under WSL, choose a display number unused by WSLg even when Xvfb has its own temporary directory.
Unset `WAYLAND_SOCKET` and select exactly one display.

| Display | Requirement |
| --- | --- |
| X11 | Unset `WAYLAND_DISPLAY` and use a local Xvfb display such as `:99`. Both socket types must lead to the same Xvfb process when present. |
| Wayland | Unset `DISPLAY` and point `WAYLAND_DISPLAY` at a private [Weston](https://wayland.pages.freedesktop.org/weston/toc/running-weston.html) instance with an explicit headless backend. |

On macOS the flag confirms that the caller has provided a dedicated test session.
Leave native evidence open if no isolated environment is available.

## Native scenario

The [workflow](../.github/workflows/native.yml) allows manual runs and pull requests targeting `main` or `dev`.
A direct push has no trigger.
New commits to an open pull request can generate a [pull request synchronization event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#pull_request).

The [desktop scenario](../apps/scanna/examples/verify_desktop.rs) sends input to its own event loop.
It discards unscripted input in both the main window and child windows before egui processes it.

It uses sample sheets, synthetic files and a disposable output directory.
Frame requests capture application surfaces only.
The script verifies series advancement, menu mnemonics, page rotation, a local image source, simultaneous windows, three imported images and a five-page PDF reopened with an independent parser.
A second session starts a three-scan series and pauses with `Ctrl+Shift+L`.
Enter advances once and keeps the timer paused.
The script opens the Scan menu, resumes with `T` and waits for automatic completion.
It checks the final page count and the release of the series settings.
A separate session pauses after the first scan, advances once and deletes the second page.
The script undoes the deletion, redoes it and finishes with Ctrl+Enter.
The two completed scans leave one page in the document.
It opens **Select pages** with `Ctrl+Shift+A` and submits a page beyond the end of the document.
The window stays open until a corrected list is submitted.
The script moves pages 1 and 3 with `Ctrl+Right` and verifies the order 2, 1, 3 against the three original snapshots.
Undo restores the original order and focus.
The script opens **Move pages** with `Ctrl+Shift+M`, enters 2 and chooses **After** with `Alt+A`.
It verifies the same order and undoes the move.
It reopens **Select pages** through `Alt+E` and `P`, cancels a different list and removes the two original marks.
Undo restores the three pages.
The script enters a group name, changes the selection in the main window and tries Enter again.
It checks that no page was changed and that the draft remains open.
It then adopts the new selection with `Alt+U` and groups all three pages.
The script rescans the first page with `Ctrl+Shift+K` and checks the new snapshot, its group and the two untouched neighbors.
It undoes the replacement and uses `Alt+P` followed by `I` to insert a scan after the first page.
Two separate undo steps restore the original three pages and remove the group.
It clears the marks and extends the range from page 1 to page 3 using Shift+Right and the Edit menu.
Shift+Left shortens the range to pages 1 and 2.
After a removal and undo, the script opens **Select group** with `Ctrl+J`, filters by part of a name and confirms with Enter.
It removes the group from all three pages with `Alt+E` and `N` and checks both levels of group history.
It checks 37 window centers with a tolerance of two physical pixels when the host exposes bounds.
The folder, post-save program, color profile, private HTTPS authority and OCR program windows use a deliberately moved profile window as their parent.
The model chooser uses a separately moved analysis window as its parent.
The protected destination uses the last center of the password window after a deliberate move.
The ordinary and encrypted save windows remain open together, and both files reopen with five pages each.
The script assigns two pages to a group with Enter and adds three ungrouped pages.
It reopens the password window, selects group splitting with `Alt+G`, opens a separate folder window and verifies two encrypted PDFs containing two and three pages.
It chooses the same folder in the output settings and uses `Alt+F` followed by `S` to file all five pages directly.
It checks the new PDF and the two earlier groups before closing the session.
The [print range test](../apps/scanna/src/desktop/workspace/peripherals/print_scope.rs) clears the marks after choosing **Selection** and checks that no pages would be sent.
The script opens the two text export destinations with `Alt+F` followed by `B` or `T`.
It verifies [correction, restoration and undo](#applying-and-restoring-corrections) before the final crop undo.
The script also checks that a window stays where the operator moved it.
A missing position is reported separately on desktops that restrict positioning.

## Local verification for 0.2.69

### Editing a filename

The [desktop scenario](../apps/scanna/examples/verify_desktop/filing.rs) opens **Output** and enters `Dossier/Scan {counter:02}`.

Enabling automatic saving without a destination previously moved the example 38 pixels to the right on Windows.

A second error shared the same explanation with the missing folder.

The [output panel](../apps/scanna/src/desktop/layout/tools/profiles.rs) now reserves a separate information target beside each field.

The scenario changes the counter width to 13 and reaches its explanation with Tab.

Escape dismisses the explanation and leaves the draft in place.

**Insert field** replaces the selection with the group name.

Typing `/Été {counter:02}` restores a valid example while the folder still needs attention.

Hovering over the other icon explains how to set the destination.

Turning off automatic saving clears the remaining error and preserves the preview.

### Field selection and layout

The first native run exposed a lost selection when the picker took focus.

The [filename editor](../apps/scanna/src/desktop/layout/tools/profiles/filename.rs) retains the selection only for the corresponding draft.

The [interaction checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) use a pointer and the keyboard to replace one accented character and continue typing.

Another check replaces a reversed selection in a name with French and Japanese characters.

All 17 entries in the picker have distinct labels and valid preview expressions.

The picker draws its chevron independently of the installed fonts.

The controls retained their bounds in both themes at two window sizes and four scales from 100% to 200%.

The native captures compare the preview caption, folder controls, template label, picker and group options before and after each correction.

| Output window | Scale | Icon contrast | Maximum center offset in pixels | Center samples |
| --- | ---: | ---: | ---: | ---: |
| Windows dark 600 by 760 | 100% | 8.508 | 0 | 35 |
| Ubuntu light 600 by 580 | 100% | 6.909 | 0 | 35 |
| Ubuntu dark 900 by 1140 | 150% | 8.508 | 0 | 35 |

The contrast values sample the strong pixels of each information icon against its local background.

Each center sample compares the same open child with its parent during one run.

### Screen reader navigation on Linux

The first check exposed only the 61 items in the main window while **Profiles and devices** was open.

Orca echoed typed keys without naming the active field.

The [window adapter](../apps/scanna/src/desktop/accessibility/linux/mod.rs) now gives each open tool its own controls and routes assistive actions to that tool.

The [window name](../apps/scanna/src/desktop/accessibility.rs) remains available when the platform returns an empty title.

The check used a private X11 display, session bus and accessibility registry under Ubuntu in WSL.

Orca 46.1 sent its announcements to Speech Dispatcher and eSpeak NG wrote them to audio files.

The recording adapter decoded the middle dot in the window title as Latin-1.

No sound went to the system speakers.

| Action | Observed result |
| --- | --- |
| Open **Profiles and devices** | Orca reads the window title and AT-SPI reports 91 items across two windows. |
| Enable automatic saving without a folder and enter `scan {counter:13}` | The template carries its correction and each error has a separate information target. |
| Move to either target with Tab or Shift+Tab | Orca speaks the correction once, down from three times. |
| Press Escape | The tooltip disappears and focus stays on its target. |
| Select **File counter** from **Insert field** | Focus returns to the editor and only the missing folder still needs attention. |
| Invoke **Insert field** through AT-SPI | The menu opens with **Group name** focused. |
| Close the tool with Ctrl+W | All 61 original items remain and the child controls disappear. |
| Reopen the tool | A new window exposes the current settings without stale controls. |

The [feedback checks](../apps/scanna/src/desktop/theme/feedback/tests.rs) distinguish a field description from a live announcement.

The [callback checks](../apps/scanna/src/desktop/accessibility/linux/tests.rs) cover window lifetime and scaled screen coordinates.

### Filename validation

The [library checks](../crates/scanna/tests/workflow.rs) cover path components, fields, date formats and counter widths.

The [command checks](../apps/scanna/tests/commands/recovery.rs) verify that an invalid filename takes precedence over a missing input.

The four packaged programs rejected an unknown field, a width of 13, a slash within a date and a parent directory in both scan and conversion commands.

All 32 rejected commands left the source, folder contents and existing file intact.

After correction each program saved `Receipts/Été 02.pdf` beside the original `Receipts/Été 01.pdf`.

Poppler reopened all four corrected PDFs and matched 24,576 pixels exactly.

### Grouped TIFF and JPEG XL after the encoder updates

Each packaged program scanned the same 509 by 251 pixel synthetic page twice from a file source.

The first capture belonged to **First** and the second to **Second**.

Splitting each spread and rotating the views by 90 degrees produced four TIFF pages per program.

All four TIFF files were identical.

Pillow verified the group labels and libtiff matched 1,022,072 individual 16-bit samples in capture order.

The independent libjxl decoder read 24 JPEG XL files from the same four programs.

Grayscale mean absolute error fell from 494.8549 at quality 35 to 147.3369 at quality 88 and zero at quality 100.

Default grayscale with alpha and default RGBA output preserved every sample.

RGBA at quality 75 preserved the alpha channel exactly.

### Local coverage and limits for 0.2.69

The final runs use zlib-rs 0.6.10, zune-core 0.5.5 and zune-jpegxl 0.5.4.

The dependency check covered 53 direct dependencies and Cargo found no compatible update.

The application suite includes 277 checks on Windows and 279 on Linux.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 817 | 157 | 1 | 975 |
| Ubuntu x64 under WSL | 800 | 156 | 14 | 970 |

Both hosts passed formatting, strict Clippy and public and private documentation checks.

Windows also checked Linux x64 and macOS ARM64 with Clippy.

The native captures and speech recordings used the final interface code before the JPEG XL dependency updates.

The private Windows desktop used Vulkan with a GeForce RTX 4090.

The [egui 0.38.1 release notes](https://github.com/emilk/egui/releases/tag/0.38.1) cover screenshot fixes.

This run did not reproduce the earlier [index buffer failure](#device-settings-and-keyboard-navigation).

The four packaged programs exercised 24 simulated scanner queries and 40 duplex jobs including 24 recoveries.

Pillow and libtiff checked 19,230,720 pixels across 112 sides including 56 copies.

Poppler compared 122,880 more pixels in 20 PDFs from partial saves and retries.

The Windows SDK unpacked the unsigned MSIX without registration and verified 1,365 SHA-256 blocks across eleven entries.

Ubuntu verified the checksums of both ZIPs and the MSIX.

Windows reported no present Image device and no online hardware print queue among the ports checked.

Native macOS, physical scanners and printing, live discovery, Windows and macOS screen readers, LM Studio and Wayland placement still need direct evidence.

The earlier [graphics failure](#device-settings-and-keyboard-navigation) and [intermittent SANE transfer stall](#sane-recovery) remain open.

## Local verification for 0.2.68

### Keeping the capture panel stable through a source change

The [AirScan fixture](../apps/scanna/tests/fixtures/airscan.rs) advertises a 600 DPI grayscale feeder.

The [desktop scenario](../apps/scanna/examples/verify_desktop/airscan.rs) enables back rotation and blank back removal.

A refresh replaces 600 DPI with 550 DPI while leaving two other modes available.

The source list asks for an explicit choice.

The previous settings stay visible while the [capture panel](../apps/scanna/src/desktop/layout/peripherals/scan.rs) disables acquisition.

Pressing the scan shortcut leaves the document empty.

The information bubble names the missing setting and offers a choice between refreshing and selecting a replacement.

Escape dismisses the explanation without changing the source.

The next refresh returns the original mode with both duplex choices intact.

Choosing the 450 DPI grayscale mode then starts a separate 16-bit job on request.

The four resulting pages retain their front and back order.

### Preserving edits during recovery

The [workspace checks](../apps/scanna/src/desktop/workspace/tests/lookup.rs) exercise a timeout followed by an empty source list.

A retry recovers both crop regions and keeps the second region active.

The next flatbed series uses the revised group and A5 paper with the original delay.

Deleting the active profile while the source is missing cannot authorize a different mode.

An explicit replacement clears the old sheet limit and duplex choices while retaining the edited group and existing page.

The interface tests check both window sizes at 100%, 125%, 150% and 200%.

### Legibility of unavailable commands

The first captures showed little contrast between inactive primary labels and their backgrounds.

The [primary command](../apps/scanna/src/desktop/theme/primary.rs) now uses the enabled state of the command and its parent when choosing colors.

The [theme checks](../apps/scanna/src/desktop/theme.rs) compare the exact bounds of regular commands, icon commands and commands with an access letter.

The following measurements sample the strongest letter pixels against the local background.

| Display | Scan before | Scan after | Export before | Export after | Full bed before | Full bed after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ubuntu light 880 by 580 | 2.768 | 6.287 | 2.846 | 6.201 | 3.795 | 6.472 |
| Ubuntu dark 1830 by 1170 | 3.304 | 6.734 | 3.406 | 6.409 | 5.203 | 7.557 |
| Windows dark 1220 by 780 | 3.304 | 6.734 | 3.406 | 6.409 | 5.203 | 7.557 |

The measurements cover the capture panel and toolbar in this scenario.

The original and restored windows matched pixel for pixel on each display.

The scanner, group, refresh action, profile control and preview also matched during the error and after dismissal.

The center of **Profiles and devices** matched its parent in all 24 comparisons.

### Local coverage and limits for 0.2.68

The totals count each group once, using the final 270 application tests on each host.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 808 | 156 | 1 | 965 |
| Ubuntu x64 under WSL | 789 | 155 | 14 | 958 |

Formatting, strict Clippy and public and private documentation checks passed on both hosts.

Clippy also checked Linux x64 and macOS ARM64 from Windows.

Each packaged program exercised six simulated maintenance lookups.

They covered a timeout, a disabled deadline, a driver error, a missing reply, a stalled shutdown and a normal response.

No lookup activated a scanner control or left a working directory behind.

The four packaged programs completed 40 simulated duplex jobs including 24 recoveries.

Pillow and libtiff checked 19,230,720 pixels across 112 sides including 56 copies.

Poppler reopened 20 PDFs from partial saves and retries and compared 122,880 rendered pixels.

The Windows SDK unpacked the unsigned MSIX without registration and verified 1,365 SHA-256 blocks across eleven entries.

Ubuntu verified the checksums of both ZIPs and the MSIX.

Windows reported no present Image device and no online hardware print queue among the ports checked.

Native macOS, physical scanners and printing, live discovery, spoken feedback, LM Studio and Wayland placement still need direct evidence.

The earlier [graphics failure](#device-settings-and-keyboard-navigation) and [intermittent SANE transfer stall](#sane-recovery) remain open.

These simulations cannot establish how a physical device recovers after a forced stop.

## Local verification for 0.2.67

### Recovering a SANE lookup

A simulated driver took five seconds to answer discovery on Ubuntu.

The direct call reached its deadline after one second and left one request running.

An immediate source query returned `Busy`.

The [isolated lookup](../crates/scanna/src/scanner/sane/worker/query/mod.rs) returned after 1,001 ms with zero outstanding calls.

The next request in the same process returned the duplex feeder.

The [reply checks](../crates/scanna/src/scanner/sane/worker/query/tests.rs) reject missing, truncated and unrelated answers.

On Windows and Ubuntu, a maintenance lookup reserved the device until the process stopped.

A concurrent source query returned `Busy`.

Listing maintenance actions after the timeout succeeded without starting calibration.

The same applications recovered from a worker exit and from SANE status 4.

A complete reply survived a stall during library shutdown after the device closed.

### Retrying a source query in the desktop

The [interface checks](../apps/scanna/src/desktop/workspace/tests/lookup.rs) distinguish discovery from reading the selected scanner.

**Refresh** repeats discovery.

**Reload scan sources** keeps the selected scanner and the current page.

Pressing Enter on the latter action starts a lookup without scanning.

The first Windows captures showed **Refresh** moving six pixels when the scrollbar appeared.

The progress indicator also sat to the left of the information bubble.

The revised panel reserves space for both the scrollbar and the indicator.

The scanner selector, source selector and **Refresh** kept their positions at 100%, 125%, 150% and 200% in both window sizes.

The native scenarios used isolated displays at 1220 by 780 on Windows and at 880 by 580 and 1830 by 1170 on Ubuntu under WSL.

Hovering over the information bubble revealed the recovery action.

Escape dismissed the explanation while leaving the pointer over the indicator.

Clicking the retry action restored the duplex controls without feeding a sheet.

The preview and page strip stayed pixel identical during the wait, failure, dismissal and recovery.

The compact layout places **Group** beside **Profiles** when a feeder becomes available.

The two larger captures kept the group field in the settings column.

### Local coverage and limits for 0.2.67

The totals count each group once, using the final 266 application tests on each host.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 804 | 156 | 1 | 961 |
| Ubuntu x64 under WSL | 785 | 155 | 14 | 954 |

Formatting, strict Clippy and public and private documentation checks passed on both hosts.

Clippy also checked Linux x64 and macOS ARM64 from Windows.

Each packaged program exercised six simulated maintenance lookups.

They covered a timeout, a disabled deadline, a driver error, a missing reply, a stalled shutdown and a normal response.

No lookup activated a scanner control or left a working directory behind.

The four packaged programs completed 40 simulated duplex jobs including 24 recoveries.

Pillow and libtiff checked 19,230,720 pixels across 112 sides including 56 copies.

Poppler reopened 20 PDFs from partial saves and retries and compared 122,880 rendered pixels.

The Windows SDK unpacked the unsigned MSIX without registration and verified 1,365 SHA-256 blocks across eleven entries.

Ubuntu verified the checksums of both ZIPs and the MSIX.

Windows reported no present Image device and no online hardware print queue among the ports checked.

Native macOS, physical scanners and printing, live discovery, spoken feedback, LM Studio and Wayland placement still need direct evidence.

The earlier graphics failure and intermittent SANE transfer stall remain open.

These simulations cannot establish how a physical device recovers after a forced stop.

## Local verification for 0.2.66

### Recovering an export after a folder error

After a failed directory read, the previous file window could submit the last open folder.

The [folder state](../apps/scanna/src/desktop/layout/files/browser/folder.rs) now requires a successful read of the edited address.

The tests reject late replies, clear pending replacements and preserve the file name.

The [copy window test](../apps/scanna/src/desktop/layout/files/browser/copy_tests.rs) also checks the disabled scan action and Ctrl+Enter.

The [desktop scenario](../apps/scanna/examples/verify_desktop/menus.rs) opens **File**, presses Ctrl+S and enters a missing folder.

Pressing Enter again leaves the original destination untouched.

The pointer opens the explanation beside the address and Escape dismisses it in the same window.

Alt+D selects the address for correction.

After opening `Receipts`, Ctrl+Shift+N starts a new folder.

Trying `Existing` selects the rejected name for correction.

Typing `Sorted` and pressing Enter opens the new folder.

One more Enter saves both pages as `Receipts/Sorted/Scanna.pdf`.

The root, `Receipts` and `Receipts/Existing` received no PDF.

The missing folder stayed absent.

Poppler reopened the three PDFs and compared 36,864 rendered pixels.

Both captures used the same sample on the flatbed, so this comparison cannot establish page order.

### Stable navigation and keyboard cues

The isolated displays used Windows at 1220 by 780 and Ubuntu under WSL at 880 by 580 and 1830 by 1170.

The fifteen comparisons of the parent and child centers differed by at most half a pixel.

The file name, page count and Cancel action were pixel identical before and after the correction.

The first group name, command and shortcut shared a vertical center in the menu captures.

The lowest sampled menu text contrast was 4.98 to 1 in the light theme and 5.65 to 1 in the dark theme.

The layout checks cover both themes at 100%, 125%, 150% and 200%.

### Local coverage and limits for 0.2.66

The first page copy test kept focus in the address field, where Enter retried navigation.

Moving to **Scan series** before Ctrl+Enter exercised the unavailable destination directly.

The corrected library group passed all 263 tests on both hosts.

A dependency check found [egui 0.38.1](https://github.com/emilk/egui/releases/tag/0.38.1) after the first checks.

The application and desktop driver checks ran again with the updated renderer.

All 39 comparable frames matched the earlier captures pixel for pixel.

The dependency trees showed no change to the scanning library or the console binaries.

The totals count only the final result for each group.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 797 | 156 | 1 | 954 |
| Ubuntu x64 under WSL | 776 | 155 | 14 | 945 |

Formatting, strict Clippy and public and private documentation checks passed on both hosts.

Clippy also checked Linux x64 and macOS ARM64 from Windows.

The four packaged programs completed 40 simulated duplex jobs including 24 recoveries.

Pillow and libtiff checked 19,230,720 pixels across 112 sides including 56 copies.

Poppler reopened 20 PDFs from partial saves and retries and compared 122,880 rendered pixels.

The Windows SDK unpacked the unsigned MSIX without registration and verified 1,359 SHA-256 blocks across eleven entries.

Ubuntu verified the checksums of both ZIPs and the MSIX.

Windows reported no present Image device and no online hardware print queue among the ports checked.

Native macOS, physical scanners and printing, live discovery, spoken feedback, LM Studio and Wayland placement still need direct evidence.

The earlier graphics failure and intermittent SANE stall remain open.

## Local verification for 0.2.65

### Export from an open menu

With **File** open, the previous key handler treated Ctrl+S as the access letter **S**.

A configured profile could then save directly without showing the requested destination.

The [menu handler](../apps/scanna/src/desktop/layout/menu/mod.rs) now checks the full combination separately from the access letter.

The [menu tests](../apps/scanna/src/desktop/layout/menu/tests.rs) set a valid output folder before opening **File** or focusing the menu bar with F10.

Both Ctrl+S and the simulated Command+S open one chooser, leave the output folder empty and start no worker.

With an empty document, Ctrl+R and Ctrl+Alt+R leave the current menu and row intact.

The letter **R** alone still opens the profile editor.

The [native menu scenario](../apps/scanna/examples/verify_desktop/menus.rs) opens **Page** with the pointer and visits all six menus from the keyboard.

It selects the first page by its access letter, checks **Page** again and opens **File**.

Ctrl+S opens the export chooser for the two pages.

The chooser opened within half a pixel of the parent center on all three displays and closed with Escape.

### Visible shortcuts and stable labels

The sample flatbed has no active series and no duplex output.

The **Scan** menu now shows five of the eleven possible shortcuts in that state.

The other six commands retain their positions.

Compared with the earlier menu captures, all changes inside **Scan** were confined to the shortcut column.

In **Page**, switching from the last page to the first changed only the two move commands.

The **M** underline extends to the left of the first letter in **Move later**.

Comparing the glyphs above the underline confirmed that both names kept their origins as the active command changed.

The pointer and keyboard captures differed below the focused command at seven underline regions.

In the first row, the group name, command and shortcut shared a vertical center.

The lowest sampled text contrast was 4.98 to 1 in the light menu and 5.65 to 1 in the dark menu.

The layout tests check both sizes and themes at 100%, 125%, 150% and 200%.

### Local coverage and limits for 0.2.65

The native checks ran on a private Windows desktop at 1220 by 780 and isolated Ubuntu X displays at 880 by 580 and 1830 by 1170.

A concurrent Windows packaging build replaced the executable used by the console integration tests.

The [portable archive assertion](../apps/scanna/tests/commands.rs) caught a missing console entry.

The observed hash matched the packaged desktop program.

The console suite then ran alone and all 156 tests passed.

Cargo reported separate binaries for the console test, console build and desktop build.

Each hash matched the corresponding artifact when checked separately.

The totals count only the successful console run.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 791 | 156 | 1 | 948 |
| Ubuntu x64 under WSL | 770 | 155 | 14 | 939 |

Formatting, strict Clippy and public and private documentation checks passed on both hosts.

Clippy also checked Linux x64 and macOS ARM64 from Windows.

The Windows and Linux ZIPs contained the same guide and license as the checkout.

The four packaged programs completed 40 simulated duplex jobs including 24 recoveries.

Pillow and libtiff checked 19,230,720 pixels across 112 sides including 56 copies.

Poppler reopened 20 PDFs from partial saves and retries and compared 122,880 rendered pixels.

The Windows SDK unpacked the unsigned MSIX without registration and verified 1,358 SHA-256 blocks across eleven entries.

Ubuntu verified the checksums of the MSIX and both ZIPs.

Native macOS, physical scanners and printing, live discovery, spoken feedback, LM Studio and Wayland placement still need direct evidence.

The earlier graphics failure and intermittent SANE stall remain open.

## Local verification for 0.2.64

### Dismissing an explanation during capture

The [native transfer scenario](../apps/scanna/examples/verify_desktop/copy_progress.rs) holds a loopback duplex feeder open after four sides.

The keyboard enters 5 as the requested side and moves focus to the information target.

Escape hides the explanation while the invalid value, focused target and live preview stay in place.

The scenario checks that the scanner received no cancellation request.

The live report of saved copies stays open through completion.

The final document contains the original four sides in order with both backs turned.

The [feedback tests](../apps/scanna/src/desktop/theme/feedback/tests.rs) check reopening the message by pointer and keyboard.

The [page test](../apps/scanna/src/desktop/layout/menu/interaction.rs) verifies that the page draft and selection survive dismissal and Tab returns the field to its original number.

The [profile scenario](../apps/scanna/examples/verify_desktop/airscan.rs) enters zero as a page limit and moves the pointer over the explanation.

Escape leaves the same settings window open and preserves the active limit.

The scenario then applies a valid pair in that window.

### Status and recovery after a partial save

The [status tests](../apps/scanna/src/desktop/layout/chrome/tests.rs) exercise a stalled scanner, a report and the option to undo a removal at the same time.

They compare the text origin, the undo and report positions and the next row at four scales in both themes.

A file source failure now refers to **Tools > Use image as scanner**.

The [native grouped export](../apps/scanna/examples/verify_desktop/batch_report.rs) saves three groups with an existing file in the first folder and a file blocking the third folder.

The first attempt keeps the original file and writes two PDFs.

The script opens the explanation, dismisses it without moving the pointer and opens the full report.

It checks both saved paths and the two earlier files before and after the retry.

All three PDFs reopen in the second destination.


### Layout stability during recovery

The native checks ran on a private Windows desktop at 1220 by 780 and isolated Ubuntu X displays at 880 by 580 and 1830 by 1170.

In all three sets of captures, every pixel above the status bar matched before the partial save, after the failure and after retrying.

The left edge of the message and the right edge of the action text varied by at most one point across the measured strings.

Dismissing the side explanation changed only the bubble and the spinning activity indicator.

All 54 center comparisons were within half a pixel of the parent, including the folder chooser opened from the profile editor.

### Local coverage and limits for 0.2.64

On both hosts the first [compact recovery check](../apps/scanna/src/desktop/layout/tests.rs) expected **Details** to precede the message.

It now checks the gap after the message, the vertical centers and the right edge at 100%, 125%, 150% and 200% in both themes.

Each total counts the corrected 255 desktop library tests once.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 789 | 156 | 1 | 946 |
| Ubuntu x64 under WSL | 768 | 155 | 14 | 937 |

Formatting, strict Clippy and public and private documentation checks passed on both hosts.

Clippy also checked Linux x64 and macOS ARM64 from Windows.

The two packaged desktop programs and the two console programs each completed ten simulated duplex jobs, including six recoveries.

Pillow and libtiff checked the order, group, depth and 19,230,720 pixels across 112 sides including 56 copies.

All four programs preserved the existing document and blocking file during a partial export and retry.

Poppler reopened the 20 resulting PDFs and rendered 122,880 pixels.

Each repeated group produced identical colors across attempts and executables.

The Windows SDK unpacked the unsigned MSIX without registration.

The contents matched the Windows ZIP and the block map covered 1,358 SHA-256 blocks across eleven entries.

Ubuntu verified the checksums of the MSIX and both ZIPs.

Native macOS, physical scanners and printing, live discovery, spoken feedback, LM Studio and Wayland placement still need direct evidence.

The earlier graphics failure and intermittent SANE stall remain open.

## Local verification for 0.2.63

### Finishing an active transfer

The [series tests](../crates/scanna/tests/series.rs) request a finish during delivery, preserve the original limit and count the last capture once.

The [desktop tests](../apps/scanna/src/desktop/workspace/tests/series.rs) cover both forms of an empty feeder response.

Neither response starts another poll or counts a batch.

A successful flatbed finish files only the pages that belong to this series.

An interrupted final scan keeps the completed spreads and their group without creating a partial automatic export.

A busy flatbed leaves the timer paused after a manual retry.

The [console test](../apps/scanna/tests/commands/series_groups.rs) sends `q` after the fourth side while the loopback feeder still holds the transfer.

The test checks that no output exists before release, then reopens the only saved TIFF and checks side order, back rotation, resolution, depth and all four group names.

### Series controls and the next group

The [menu test](../apps/scanna/src/desktop/layout/menu/interaction.rs) requests a finish with the pointer in light mode and the Scan menu in dark mode at 150%.

The three controls keep their rectangles, including the option to cancel after requesting a finish.

The [first frame test](../apps/scanna/src/desktop/layout/tests.rs) now checks the current **Side** label and compares the action positions before and after the transfer.

The 0.2.62 totals below included a run of that test before the final label change.

Its last focused check missed the obsolete **Incoming** expectation.

The [native feeder scenario](../apps/scanna/examples/verify_desktop/copy_progress.rs) checks the pending request before it releases the scanner and opens the live list of saved copies.

The [native group scenario](../apps/scanna/examples/verify_desktop/file_groups.rs) sends Enter and Ctrl+N to the main window while a separate group editor holds an unconfirmed change.

The series stays at one capture and two pages with the timer paused.

The parent frames matched pixel for pixel before and after the two attempts.

### Compact labels and access letters

At 880 by 580 the AirScan mode repeated the resolution and color.

The back rotation wrapped and clipped the line about locked settings.

The [revised summary](../apps/scanna/src/desktop/layout/peripherals/scan/series.rs) shows the selected mode once and keeps the full source name on hover.

The first native comparison of the Page menu showed movement inside four commands as their access letters appeared.

The button rectangles stayed in place.

Adjacent text sections with identical formatting had merged while the letters were hidden.

The [letter layout](../apps/scanna/src/desktop/theme/access.rs) now keeps the same section boundaries in both states.

The [regression test](../apps/scanna/src/desktop/theme/feedback/tests.rs) compares glyph positions in both themes at 100%, 125%, 150% and 200%.

On each display, the final pointer and keyboard captures differed below the focused command only at seven underlines.

The first group name, command and shortcut shared a vertical center in the measured Page menu row.

### Local coverage and limits for 0.2.63

The [six menus](../apps/scanna/examples/verify_desktop/menus.rs) worked on a private Windows desktop at 1220 by 780 and on isolated Ubuntu X displays at 880 by 580 and 1830 by 1170.

All 18 opening centers were within half a pixel of their parent centers.

In the feeder panel only the transfer state, the finish button appearance and the activity indicator changed after the finish request.

Both hosts ran the full local checks before the final two visual corrections.

The totals replace the original 250 desktop library tests with the 252 tests run after the corrections.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 786 | 156 | 1 | 943 |
| Ubuntu x64 under WSL | 765 | 155 | 14 | 934 |

Formatting, strict Clippy and the public and private documentation passed on both hosts.

Clippy also checked the Linux x64 and macOS ARM64 targets from Windows.

Each of the four packaged executables completed ten simulated duplex jobs, including six intentional limits that triggered recovery.

Pillow and libtiff independently checked 19,230,720 pixels across 112 sides including 56 copies.

The programs produced matching files across all 24 outputs per executable.

The Windows SDK unpacked the unsigned MSIX without registering it.

The extracted contents matched the Windows ZIP and the block map covered 1,358 SHA-256 blocks across eleven entries.

Ubuntu verified the SHA-256 sums of both ZIPs and the MSIX.

Native macOS, physical scanners and printing, live discovery, spoken feedback, LM Studio and Wayland placement still need direct evidence.

The earlier graphics failure and intermittent SANE stall remain open.

## Local verification for 0.2.62

### Inspecting sides during capture

The [library test](../crates/scanna/tests/streaming.rs) kept side one selected during a six-side transfer.

The [desktop test](../apps/scanna/src/desktop/worker/tests.rs) selected a tile, opened an older side by number, zoomed in and checked that a new arrival left the displayed texture intact.

The cache holds at most four tiles.

Every completed side remains available by number until the transfer ends.

The [console test](../apps/scanna/tests/commands/page_copies.rs) received four physical sides and eight crop files before it released a loopback feeder.

The optional `--side-details` output identifies the recorded face and bit depth independently of the copy paths.

The [native scenario](../apps/scanna/examples/verify_desktop/copy_progress.rs) opened the first front, moved to its back, selected the last side and returned to the live scanner.

The document stayed empty during inspection and received all four pages after the transfer.

### Stable feedback and access letters

The [feedback tests](../apps/scanna/src/desktop/theme/feedback/tests.rs) compared the field below an error before, during and after validation.

They moved the pointer from the information target into the message, left the message and opened it again with keyboard focus.

The same target worked in light and dark at 100%, 125%, 150% and 200%.

The [scanner layout test](../apps/scanna/src/desktop/layout/tests.rs) checked eight positions after a discovery failure.

The first compact layout reserved a separate row for the scanner error.

At 580 points high the last settings extended beyond the visible area.

Moving the information target into the scanner heading kept the controls in place.

The [access key check](../apps/scanna/src/desktop/theme/feedback/tests.rs) compared the letter and control bounds before, during and after Alt.

The first 880 by 580 capture exposed a collision between the last two side numbers and **Live preview**.

The [strip](../apps/scanna/src/desktop/layout/pages/incoming.rs) now reserves that action before dividing the remaining space among the four positions.

The first keyboard capture showed that Tab dismissed an invalid page number before it could focus the explanation.

The [regression test](../apps/scanna/src/desktop/layout/menu/interaction.rs) now tabs from the invalid field to the explanation and then to the group control.

The first Tab keeps the invalid draft and the second restores the original page number.

Neither step changes the selection.

The [native device checks](../apps/scanna/examples/verify_desktop/airscan.rs) entered 5 on page 3 of a four-page document.

The information target revealed the valid range while page 3 stayed selected.

The compact capture kept the fourth side clear of **Live preview**.

The 150% capture showed the four available access letters in the visible device settings.

Only four thin underline regions changed in that pair of images.

The checks compared AirScan response time, SANE memory, scan totals, page limits and the page number with and without an error.

The positions of the following controls stayed fixed.

### Local results for side inspection

The native scenarios ran on a private Windows desktop at 1220 by 780 and isolated X displays under Ubuntu at 880 by 580 and 1830 by 1170 pixels.

All 27 center comparisons were within half a pixel of the parent center.

The Windows and Ubuntu checks combined the initial suites with corrected groups and three final interaction checks.

Each result counts once per configuration.

| Host | Workspace | Console only | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 774 | 155 | 1 | 930 |
| Ubuntu x64 under WSL | 753 | 154 | 14 | 921 |

The Windows SANE check enumerated twice with an empty backend list.

The Linux checks exercised the SANE test driver and an isolated CUPS queue in both builds.

Formatting, strict Clippy and the public and private documentation passed on both hosts.

Clippy also checked macOS ARM64.

The two packaged applications and their two console companions each completed ten simulated duplex jobs.

Six intentional stops per program recovered the first side without replacing the existing document or recovery file.

Packed, planar color and 16-bit cases used the extended side reports.

Pillow and libtiff checked the order, group, depth and pixels across 112 sides including 56 copies.

All four programs agreed on the 19,230,720 pixels.

The Windows SDK unpacked the unsigned MSIX and the check verified 1,357 SHA-256 blocks across eleven entries.

The test left the package unregistered.

Ubuntu verified the SHA-256 checksums of both ZIP files and the MSIX.

This release still needs native macOS execution, a physical duplex feeder and printer, network device discovery, spoken feedback and Wayland placement checks.

Live LM Studio, an intermittent SANE stall and the earlier graphics failure also remain open.

## Local verification for 0.2.61

### Reading the six menus

The original **Scan** and **Page** menus each needed fourteen rows.

At 880 by 580 points the last command fitted, but the gap between groups fell to six points.

The revised [menu definitions](../apps/scanna/src/desktop/layout/menu/defaults.rs) keep all 69 commands within the [GNOME recommendation of three to twelve items per menu](https://developer.gnome.org/hig/patterns/controls/menus.html).

| Menu | Commands | Groups | Compact row height in points |
| --- | ---: | --- | ---: |
| File | 11 | Input, Export, PDF & print, Application | 40 |
| Edit | 11 | History, Selection, Grouping, Removal | 40 |
| Scan | 12 | Capture, Series, Duplex, Devices | 36 |
| Page | 11 | Orientation, Order, Scanning | 40 |
| Tools | 12 | Image, Areas, Analysis, Sources | 36 |
| View | 12 | Preview, Navigation, Activity, Theme | 36 |

The [layout checks](../apps/scanna/src/desktop/layout/menu/tests.rs) covered six menus, two sizes, two appearances and four scales from 100% to 200%.

All 96 combinations left at least 24 points between groups and 56 points between each command and its shortcut, allowing one point for pixel rounding.

The [interaction checks](../apps/scanna/src/desktop/layout/menu/interaction.rs) exercised the pointer and keyboard in both layouts.

The area tools still respond to `Alt+P` followed by `B`, `N` or `G`.

The two virtual sources still respond to `Alt+S` followed by `I` or `U`.

The same five keys now appear under **Tools**.

The [native scenario](../apps/scanna/examples/verify_desktop/menus.rs) opened **Page** with the pointer, parked the pointer there and crossed all six menus from **File** with the keyboard.

Only one title was highlighted in each of the 18 keyboard captures.

The first group name, command and accelerator in the pointer captures shared a vertical center.

| Rendered sample | Group heading contrast | Command contrast | Shortcut contrast | Unavailable command contrast |
| --- | ---: | ---: | ---: | ---: |
| Ubuntu, light, 880 by 580 | 7.09 | 16.21 | 8.51 | 4.98 |
| Ubuntu, dark, 1830 by 1170 at 150% | 8.66 | 13.33 | 9.59 | 5.65 |
| Windows, dark, 1220 by 780 | 8.66 | 13.33 | 9.59 | 5.65 |

These samples compare the highest contrast ink in the first **Orientation** row and the unavailable **Use landscape** label with the panel background.

A second comparison sampled the ten unselected **Page** commands under keyboard and pointer input.

The three unavailable labels had identical pixels in both modes.

The lowest sampled contrast was 4.75 for **Move later** on the light alternate background.

### Live file reports

The [Open Scanline workspace](https://github.com/sebastianspicker/open-scanline#open-scanline) reports individual files during a scan.

Scanna now distinguishes received sides, [saved image copies](../README.md#save-images-during-a-scan) and the final document.

The [loopback feeder](../apps/scanna/tests/fixtures/airscan.rs) sends four grayscale sides in one TIFF and waits for a signal before returning the end of the job.

The [console scenario](../apps/scanna/tests/commands/page_copies.rs) requests two areas per side and checks every announced file while the connection stays open.

The [desktop scenario](../apps/scanna/examples/verify_desktop/copy_progress.rs) opens the independent report with `Ctrl+Shift+D`, selects the last copy and releases the feeder.

The [library scenarios](../crates/scanna/tests/streaming.rs) cover an occupied destination, a later crop failure and a callback that panics.

All eight images were readable at 660 by 820 pixels before the final TIFF existed.

Each path appeared once in publication order on standard error.

Standard output stayed empty.

Closing the diagnostic pipe preserved the manual series and the partial document in the [recovery cases](../apps/scanna/tests/commands/progress.rs).

The desktop displayed four sides received and four copies saved while the document was still empty.

The selected fourth file stayed selected as the report changed from live progress to the final result.

The [report checks](../apps/scanna/src/desktop/layout/chrome/tests.rs) kept a separate report unchanged until the user asked to follow a different session.

Both independent windows opened at the parent center on a private Windows desktop and the compact Ubuntu display.

The largest measured offset on the Ubuntu display at 150% was half a physical pixel in the copy settings window.

Both Ubuntu displays ran on isolated X servers with software Vulkan rendering.

The X keyboard compiler warned about unsupported hardware key names.

The application received its test input through local events without using those keys.

### Local checks and packaged copies

The initial compilation caught an unused import and a temporary directory used in place of its path in two new tests.

Both issues were corrected before the Windows test suite ran.

Formatting, strict Clippy and Rustdoc checks passed with Rust 1.100.1.

The final layout checks included macOS ARM64 as a cross target.

| Local platform | Workspace | Console without desktop features | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 768 | 155 | 1 | 924 |
| Ubuntu x64 under WSL | 747 | 154 | 14 | 915 |

The totals count the final version of each case once within each configuration.

The final targeted pass covered 33 menu cases and the affected report case on each platform.

It included one new check for virtual sources.

The four packaged programs each ran ten simulated duplex jobs with progress reporting and TIFF copies.

Every reported copy appeared once at its actual path and in file order.

The 24 failing jobs preserved the original document and an earlier recovery.

Their new recovery files each contained the first side.

Pillow and libtiff checked 19,230,720 pixels across 112 sides in 16 complete documents, 24 recoveries and 56 individual copies.

The two ZIPs and the unsigned Windows MSIX passed SHA-256 verification.

The Windows SDK unpacked the MSIX and all 1,356 blocks matched the block map.

The package was neither installed nor registered.

Physical scanner and printer behavior, live discovery, native macOS, spoken feedback, LM Studio and Wayland placement still need separate observations.

The earlier graphics failure and intermittent SANE stall remain open.

## Local verification for 0.2.60

### Input bytes and pixels per side

The [page settings](../README.md#page-limits) match the defaults for [input bytes](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_PAGE_BYTES.html) and [decoded pixels](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_PAGE_PIXELS.html) in pagescan 0.1.1.

The [acquisition](../crates/scanna/src/scanner/acquisition/preview.rs) keeps the original pair for the duration of a transfer.

| Input | Observation |
| --- | --- |
| [Local files](../crates/scanna/tests/scan_limits.rs) | One TIFF shared a byte allowance across three directories. The two 1,024-pixel images fitted. A separate pixel limit stopped the 2,048-pixel image. |
| [BigTIFF](../crates/scanna/src/document/decode/mod.rs) | A two-page stream without a filename returned both images in order. With six pixels allowed, only the first image fitted. |
| [Sample scanner](../apps/scanna/tests/commands/scan_limits.rs) | Invalid settings failed before acquisition. A rejected page left an existing TIFF unchanged. Explicit options overrode invalid environment settings. |
| [AirScan](../crates/scanna/tests/waiting/documents.rs) | Both images in a TIFF response fitted the same input allowance. Reducing the byte or pixel setting by one stopped the job and released the scanner. |
| [Legacy WIA](../crates/scanna/src/scanner/wia/legacy/callback.rs) | A header rewrite fitted the original extent. An extra byte failed before copying the band. |
| [WIA 2](../crates/scanna/src/scanner/wia/transfer/callback.rs) | A native callback accepted eight bytes and rejected a ninth on both stream allocation and write. |
| [Image Capture](../crates/scanna/src/scanner/image_capture/transfer.rs) | The band and file checks compiled for macOS ARM64. Native execution remains open. |

The initial file reader lost its extension fallback when checking input size.

The revised decoder recognizes the [BigTIFF header](https://libtiff.gitlab.io/libtiff/specification/bigtiff.html) in either byte order and keeps the filename hint for unknown headers.

The original two-page export reopened with both resolutions, side order and group metadata intact.

A concurrent test changed the process limit to one side during the TIFF test.

Each page test now specifies the normal scan limits independently, and all ten cases passed together.

A local AirScan fixture sent a 96-byte image as a sequence of chunks.

The next side either declared 97 bytes, returned an extra byte in a final chunk or matched the limit.

Both excess cases returned failure and retained the first side.

Both sides survived an exact fit.

Each job released the device, and Pillow checked all saved pixels.

The initial check incorrectly expected a recovery suffix with a free destination.

The [recovery path](../crates/scanna/src/document/export/recovery.rs) keeps the requested name until a collision requires a numbered sibling.

The corrected check reopened the original output without repeating the scan.

### Duplex input on a simulated SANE driver

The [row check](../crates/scanna/src/scanner/sane/raster/transmission.rs) counts input padding and each color plane, with one pixel grid for the full side.

Each packaged program received the same 256 by 256 front before the following backs on Windows and Ubuntu.

| Back | Limit under test | Reads on the last frame | Result |
| --- | --- | ---: | --- |
| Known height | 1,048,576 bytes or 1,048,576 pixels | 0 | Reject both oversize declarations before the first read. |
| Unknown height | 1,048,575 bytes | 16 | Stop in the block containing the first excess row. |
| Packed monochrome | 1,000,000 pixels | 2 | Stop at the area limit despite the small input. |
| Three padded planes | 1,075,199 bytes | 0 | Stop before reading the third plane. |
| Padded rows | 1,050,623 bytes | 0 | Reject the header one byte over the limit. |
| Unknown height | 1,048,576 bytes and pixels | 17 | Keep both sides. |
| Padded rows | 1,050,624 bytes and 262,656 pixels | 18 | Accept the padding at the exact limit. |
| Three padded planes | 1,075,200 bytes and 262,144 pixels | 7 | Keep all channels. |
| 16-bit RGB | 1,050,624 bytes and 175,104 pixels | 18 | Keep the sample depth. |

A separate Rust client changed the process defaults after receiving the front.

Both [direct acquisition](../crates/scanna/src/scanner/sane/raster/transmission.rs) and the [isolated worker](../crates/scanna/src/scanner/sane/worker/job.rs) retained the original limits.

Reducing either limit by one preserved the front and returned the corresponding [typed error](../crates/scanna/src/scanner/acquisition/limits/page_exceeded.rs).

An exact fit delivered both sides in order.

The four programs produced 16 complete documents and 24 recoveries.

Every recovery preserved the earlier document and its first recovery copy.

Pillow checked the side and group metadata, and libtiff checked the samples in each row.

The 112 sides included 56 individual copies and 19,230,720 pixels in all.

Each program produced the same 24 file contents.

### Editing page limits

The [interaction checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) covered Alt+U, Tab, Alt+S, invalid entries, restoring both settings and disabled controls.

The layout checks used both themes, three window sizes and 100%, 125%, 150% and 200% scale.

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) rejected zero, applied 64,000,000 bytes and 12,000,000 pixels across a tab change and retained 24 sides and 512 MiB for the scan.

The first layout let the last error fall below the visible area.

The help and error use the same height, and the recovery link moves as a unit when space runs out.

A separate Windows desktop and two private X11 layouts saved 81 frames in all.

All 21 comparisons between the settings window and its parent measured zero offset.

The two capital initials and the numbers shared a center within 0.5 points of the fields.

At 150%, the full ink bounds of **Input bytes** extended 1.67 points off center because the p and y descend below the baseline.

The error and link initials aligned exactly and their nearest characters were at least 10 points apart.

The lowest measured foreground contrast among the field labels, values, error, link and help text was 6.91 to 1.

### Reading and navigating the menus

The six [menus](../apps/scanna/src/desktop/layout/menu/defaults.rs) contain 69 commands in 22 [groups](../apps/scanna/src/desktop/layout/menu/sections.rs).

The [layout checks](../apps/scanna/src/desktop/layout/menu/tests.rs) covered 880 by 580 and 1,220 by 780 points in both themes at 100%, 125%, 150% and 200%.

All commands fitted in each of the 96 combinations.

The first check counted the bottom edge of the title bar as a separator.

The revised check counts each divider between the first and last commands and compares that count with the headings.

The [interaction checks](../apps/scanna/src/desktop/layout/menu/interaction.rs) open the same commands by click, access key and accelerator.

The [native scenario](../apps/scanna/examples/verify_desktop/menus.rs) opens **Page** by pointer and leaves the pointer there.

It then opens **File** with Alt+F, visits all six menus with the right arrow and selects the first page with I.

In the first native frames, the stationary pointer over **Page** left a second highlight on the title bar.

The first automated check also counted two parts of the scanner emblem.

The revised check examines the six title positions and requires a single highlight on **View**.

The final 18 keyboard captures showed a single highlighted menu on a private Windows desktop and two private X11 layouts.

The three pointer captures showed **Page** without access key underlines.

The centers of **Orientation**, **Rotate left** and Ctrl+Shift+R matched in all three images.

| Appearance | Group | Command | Shortcut | Unavailable command |
| --- | ---: | ---: | ---: | ---: |
| Light at 100% | 7.09 | 16.21 | 8.51 | 4.98 |
| Dark at 100% and 150% | 8.66 | 13.33 | 9.59 | 5.65 |

Each ratio compares the strongest foreground pixel of the sampled label with its background.

The light theme previously measured 4.08 to 1 for **Use landscape** when unavailable.

### Local delivery checks

The [workspace](../Cargo.toml) used Rust 1.100.1 and egui 0.38.0.

A dependency check found no pending updates to the lockfile.

The local counts below include each passing case once per configuration after corrections.

| System | Workspace | Console | Driver checks | Total |
| --- | ---: | ---: | ---: | ---: |
| Windows x64 | 763 | 154 | 1 | 918 |
| Ubuntu x64 under WSL | 742 | 153 | 14 | 909 |

Each workspace count includes 32 menu cases and 21 profile cases.

Formatting, Rustdoc and Clippy passed locally.

Clippy also checked the macOS ARM64 target.

The X11 keymap compiler reported unavailable extended keys during startup.

These warnings did not prevent the application from starting or the scripted events from reaching the menus.

The documented [sample command](../README.md#page-limits) produced a 1,320 by 820 RGB TIFF with 3,247,200 decoded bytes.

The Windows and Linux ZIP files contained the desktop and console programs, the matching license, the user guide and the font and OCR notices.

Each executable matched its manifest.

The Windows SDK unpacked the unsigned MSIX, and all 1,354 SHA-256 blocks matched the 11 entries.

The files shared by the Windows ZIP and MSIX had identical content.

All three packages matched the SHA-256 list on a separate read.

Native macOS, physical scanners, printing, live discovery, spoken feedback and LM Studio still need verification.

The Wayland placement discrepancy, intermittent SANE stall and earlier graphics failure remain open.

The Windows package was extracted without installation or registration.

## Local verification for 0.2.59

### Checking the next side before decoding

The [reader](../crates/scanna/src/document/decode/mod.rs) asks whether the decoder's output fits before requesting the full image.
The [TIFF reader](../crates/scanna/src/document/decode/tiff.rs) checks every directory and accounts for expanding one, two or four bits to a full grayscale byte.
The final [delivery check](../crates/scanna/src/scanner/acquisition/preview.rs) still measures the page before any observer receives it.

The [local source tests](../crates/scanna/tests/scan_limits.rs) supplied incomplete images with valid headers and 1-bit, 8-bit and 16-bit samples.
Scanna rejected all five files because their headers declared more than 1 MiB of decoded data.
With a larger allowance the same files reached the pixel reader and reported missing data.
The [AirScan test](../crates/scanna/tests/waiting/documents.rs) stopped on the header of a truncated 16-bit PNG and released the scanner.
Neither source reported a completed page or generated a preview from absent pixels.

The [Windows transfer tests](../crates/scanna/src/scanner/wia/transfer/callback.rs) used a real WIA callback and synthetic files.
A three-page TIFF supplied a single accepted side before a one-side limit stopped the transfer.
The same result held when an exclusive lock delayed reading until after the transfer.
Both forms of [legacy bitmap](../crates/scanna/src/scanner/wia/legacy/transfer.rs) decoded with exactly enough space and failed when the remaining space was one byte short.
The [Image Capture band check](../crates/scanna/src/scanner/image_capture/raster.rs) compiled for macOS ARM64.
Its native execution remains open.

The guard applies to decoded page data.
A driver can still advance a sheet or supply a preview before the final height is known.
A codec can read compressed input or allocate internal storage before reporting its output layout.
Neither the total process memory nor the size of an entire series is bounded by the acquisition setting.

### Local file memory measurement

Both packaged Linux console programs received the same 4,096 by 4,096 RGB PNG with a 1 MiB acquisition limit.
The file occupied 230,964 bytes on disk and represented 48 MiB of decoded pixels.
Both versions refused it, kept the existing destination and wrote no recovery file.

| Version | Initial build in KiB | Final comparison in KiB |
| --- | ---: | ---: |
| 0.2.58 | 62,092 | 61,964 |
| 0.2.59 | 10,368 | 9,472 |

GNU time measured peak resident memory on Ubuntu under WSL.
The second comparison used the final packages after the SANE handoff correction.
The measured reduction of 83.3% to 84.7% applies to this rejection case.

### SANE row limits and ownership

The [SANE reader](../crates/scanna/src/scanner/sane/raster/transmission.rs) limits each frame to whole rows.
Padded input uses the SANE allowance.
All decoded channels share the remaining acquisition allowance.
A typed [worker result](../crates/scanna/src/scanner/sane/worker/outcome.rs) preserves the cause and the completed count.
The [parent](../crates/scanna/src/scanner/sane/worker/packets.rs) checks the transferred PNG before decoding the packet.

An Ubuntu client used the [streaming API](../crates/scanna/src/scanner/acquisition/stream.rs) with a 1 MiB allowance.
The simulated feeder supplied a 65,536-byte front and a 1,048,576-byte back of initially unknown height.
The client changed the process settings after receiving the front.
The active transfer kept its original limit.

| Consumer | Sides delivered | Direct reads on the back | Isolated reads on the back |
| --- | ---: | ---: | ---: |
| Count the retained front | 1 | 16 | 16 |
| Release the front at handoff | 2 | 17 | 17 |

Both modes reported the decoded size limit in the first case.
Both accepted the exact fit in the second case.

### Confirming a SANE handoff

The first Windows console package stopped after delivering the front of a duplex example with a 16-bit back.
The driver recorded one start and two reads.
The parent saved the front, but the report repeated the acquisition error and lost the system detail.
The only fallible step left in the worker after publishing that front and before the next start was polling the packet path.
The original operating system code is unknown.

A controlled run held the packet open during deletion.
The previous worker advanced as soon as the path disappeared.
That run demonstrated the implicit signal without reproducing the system error.
The [new worker](../crates/scanna/src/scanner/sane/worker/mod.rs) uses the control pipe.
The [parent](../crates/scanna/src/scanner/sane/worker/job.rs) confirms acceptance after the page callback returns.
Deleting the packet alone no longer starts the next side.
One receipt released the back and the second completed the transfer.
Closing the pipe at the first page kept the count at one and prevented a second start.

The [worker report](../crates/scanna/src/scanner/sane/worker/outcome.rs) now carries operating system error codes across the process boundary.
A test checked a missing file and a separate encoding error.
After the correction both platforms ran the affected worker checks.
Both Ubuntu configurations repeated the six SANE driver checks.
Unchanged cases count once across the local runs.

### Packaged reader checks

Each Windows and Linux ZIP contained the desktop and console programs.
Each program ran ten duplex scenarios against a simulated SANE driver.
The driver performed no reads on the back after a one-side limit.
The same held when the declared size of a grayscale or 16-bit RGB back exceeded the allowance.
The unknown-height packed image stopped on the second read.
Other cases covered row padding, separate color planes, a per-side driver limit, an exact fit and a complete 16-bit back.

Pillow checked page dimensions, side labels and group names.
libtiff compared each scan line with the expected samples.
The readers checked 19,230,720 pixels across 112 sides in 16 complete documents, 24 recoveries and 56 individual copies.
All four programs produced identical TIFF files for each corresponding output.
In every recovery case, the original document and an existing recovery file kept their original contents.

Both ZIPs and the unsigned MSIX passed SHA-256 checks.
The Windows SDK extracted the MSIX and all 1,354 blocks matched.
No package was registered.

### Local checks for 0.2.59

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 747 | 728 |
| Console | 153 | 152 |
| Driver checks | 1 | 14 |
| Total | 901 | 894 |

The [driver checks](../crates/scanna/src/scanner/driver/tests.rs) initially failed in five Windows cases.
Two failed on a lock left by an earlier assertion.
Running the five in series still left one timed-out call active during the next count.
The tests now wait for outstanding calls to finish before sharing the counter.
The simulated inactivity window increased from 100 ms to one second.
The active driver supplied input across two full periods.
They also reject premature timeouts.
The five-second upper bound and the application's timeouts are unchanged.
Both platforms ran the nine driver cases again after this correction.
The totals count each case once per configuration.
The Windows driver check used a SANE library with an empty backend list.
Both Ubuntu builds exercised the SANE test driver and submitted a two-page job to a stopped private CUPS queue.

Formatting, strict Clippy and Rust documentation checks passed with Rust 1.100.1.
Cross-target Clippy included Linux x64 and macOS ARM64.
Cargo reported no dependency updates.
All 51 direct dependencies with stable releases matched the registry.
Only a prerelease was available for `rustls-rustcrypto`.

This version changed acquisition and decoding.
The [native window measurements from 0.2.58](#scan-limit-fields) cover the unchanged controls.
Native macOS, physical scanners, printer output, live discovery, spoken feedback and LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery), [graphics failure](#device-settings-and-keyboard-navigation) and [absolute window placement on Wayland](#window-placement-on-wayland) remain open.

## Local verification for 0.2.58

### Limits during acquisition

The [library scenarios](../crates/scanna/tests/scan_limits.rs) count the original depth and channels of each side before any crop.
An exact fit succeeds.
The first side over either limit stays out of all completion callbacks.
A [background scan](../crates/scanna/src/scanner/acquisition/handle.rs) holds the combined allowance until it returns.
An owned stream releases each side at handoff unless the caller keeps the pages and opts into cumulative accounting.
Changing session limits during a transfer affects the next transfer.

A [simulated feeder](../crates/scanna/tests/waiting/documents.rs) reached the side limit inside a single multipage AirScan response.
The job closed once after delivering the first front and back.
The [driver checks](../crates/scanna/src/scanner/driver/tests.rs) covered stop requests and late callbacks.
The [console scenarios](../apps/scanna/tests/commands/scan_limits.rs) distinguished a successful feeder stop from a rejected back, retained earlier copies and repeated a manual scan with a fresh allowance.

The [defaults](../crates/scanna/src/scanner/defaults.rs) are 500 sides and 4,096 MiB per acquisition.
The check runs after decoding.
The scanner may already have advanced the last sheet.
Check both faces before resuming.
The limit excludes temporary buffers and documents assembled across multiple acquisitions.

### Scan limit fields

The [profile checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) originally looked for the default help text while editing two values.
They now check the initial explanation, the pending confirmation prompt and the inline error in separate frames.
The tests cover both themes at 100%, 125%, 150% and 200% in windows of 600 × 760, 600 × 580 and 500 × 370 points.
They require the values and captions to align within one point.
They also verify that restoring a pair returns focus to the invalid field.
The [status checks](../apps/scanna/src/desktop/layout/chrome/tests.rs) include recovery instructions for both limits.

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) reached **Sides** with `Alt+S`, rejected zero and moved to **Total (MiB)** with Tab.
Switching to **Quality** with `Alt+Q` applied 24 sides and 512 MiB.
The SANE setting remained at 704 MiB and AirScan retained its own timeouts.
Each of the three runs saved 24 frames on private desktops.
Five center comparisons per run gave zero offset on Windows at 100%, compact X11 at 100% and wide X11 at 150%.
The window opened at 600 × 580 points on the short parent and 600 × 760 elsewhere.
The selected fields, validation message and restoration link fit the compact view.

In the captured frames, the centers of the labels and digits were within half a point of the field centers.
The initial capitals of the error and the restoration link aligned exactly.
Comparing the entire ink bounds would include the descender in “greater” on one side.
The lowest measured contrast ratios for the error, restoration link and help text were 6.91, 7.09 and 8.51 to one respectively.
Windows used Vulkan on a GeForce RTX 4090.
The X11 runs used Vulkan on llvmpipe.
The earlier graphics failure did not recur in these runs.

### Duplex output after a rejected side

The desktop and console programs from each portable archive ran seven simulated duplex jobs.
Four stopped at the second side.
They covered the side count, the combined size of two grayscale images, 16-bit color and a separate SANE input limit.
Each stopped job retained its front, reported one completed side and preserved the existing document and previous recovery.
The three successful jobs covered an exact per-side fit, three color planes with padding and 16-bit samples.

Pillow and libtiff reopened 16 recoveries, 12 complete documents and 40 page copies.
The readers checked 15,556,608 pixels across 80 images, the group name and the front or back tag.
All 17 corresponding outputs per executable matched across the four programs by SHA-256.
The two portable archives and the unsigned MSIX passed checksum verification.
The Windows SDK unpacked the MSIX and all 1,353 block hashes matched.
No package was registered.

### Reading order across manual captures

The packaged Ubuntu console read a grayscale image as a local flatbed source.
Each acquisition used exactly one side and 1 MiB of decoded data.
After the first two copies appeared, the script replaced the source with a different spread and advanced once.
The four TIFF copies contained the expected gray levels 41, 89, 151 and 204 in reading order.
Poppler rendered the four PDF pages in the same order with central values 40, 88, 150 and 203.
These measurements confirm the page sequence and show a one-level difference in the PDF rendering.

### Local checks for 0.2.58

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 737 | 719 |
| Console | 153 | 152 |
| Driver checks | 1 | 14 |
| Total | 891 | 885 |

The totals count each case once per configuration.
After the initial profile check failed, verification resumed with 18 profile checks and the remaining commands.
The Windows driver check used a SANE library with an empty backend list.
Both Ubuntu builds exercised the SANE test driver and submitted a two-page job to a stopped private CUPS queue.
Formatting, strict Clippy and Rust documentation checks passed with Rust 1.100.1.
Cross-target Clippy included macOS ARM64.
All 51 direct dependencies with stable releases matched the registry.
Only a prerelease was available for `rustls-rustcrypto`.

Native macOS, physical scanners, printer output, live discovery, spoken feedback and LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery), [graphics failure](#device-settings-and-keyboard-navigation) and [absolute window placement on Wayland](#window-placement-on-wayland) remain open.

## Local verification for 0.2.57

### SANE size limits and interrupted transfers

The [input checks](../crates/scanna/src/scanner/sane/raster/transmission.rs) cover heights known in advance and the [SANE unknown height](https://sane-project.gitlab.io/standard/api.html#sane-get-parameters).
The [page limit](../crates/scanna/src/scanner/sane/page_limit.rs) applies separately to padded driver input and decoded pixels.
It defaults to 512 MiB per side.
The [Linux test backend](../apps/scanna/tests/sane.rs) checked rejection, preservation of an existing document and a new scan with a higher limit.

For both direct and isolated transfers, a local driver supplied two sides.
A callback raised the limit from 1 to 2 MiB after the first side.
The current job still stopped at 1 MiB.
The next job admitted both sides even when the callback lowered the limit to 1 MiB again.

### Memory use for three color planes

The same Ubuntu x64 environment under WSL ran each packaged console program once.
A synthetic flatbed supplied a 4,096 by 4,096 pixel image with three separate eight-bit channels.
GNU time reported peak resident memory of 256,512 KiB with 0.2.56 and 108,416 KiB with 0.2.57.
The [decoder](../crates/scanna/src/scanner/sane/raster.rs) writes the channels directly to the image buffer.
Pillow decoded 50,331,648 identical bytes from each TIFF.
These figures describe one input and include no estimate of memory use for an entire document.

### Device settings and keyboard navigation

The [field checks](../apps/scanna/src/desktop/layout/tools/profiles/sane.rs) exercised zero, a decimal, an integer beyond the accepted range, restoration and confirmation.
The first layout let **Revert** shift vertically beside an error.
The [alignment checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) now require both text centers to stay within one point at 100%, 125%, 150% and 200% in both themes.
The [status checks](../apps/scanna/src/desktop/layout/chrome/tests.rs) include recovery guidance for an oversized side.

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) reached the size field with `Alt+M`, rejected zero and accepted 768 MiB without changing either AirScan timeout.
Changing sections with `Alt+Q` could hide the field before it reported a loss of focus.
The scenario now checks that leaving **Devices** applies 90 seconds and 704 MiB on separate visits and ignores an invalid draft.

At full height the window shows the AirScan address and the SANE field together.
On a compact X11 display the original 660-point window extended 40 points above a 580-point parent.
The opening height now follows the shorter parent down to the tool minimum.
The first scrolled frame now shows the value, error and **Revert** together.
The child and parent centers matched exactly on a private Windows desktop at 100% and on X11 displays at 100% and 150%.

One isolated Windows run ended after the last capture with an index staging buffer error in egui-wgpu 0.38.0.
The [verification program](../apps/scanna/examples/verify_desktop.rs) now records the renderer and any device loss.
The two subsequent runs completed on Vulkan without reporting device loss.
The cause remains unknown.
A [similar upstream report](https://github.com/emilk/egui/issues/8450) describes the error.

### Packaged duplex transfers

Both ZIPs contained a desktop and a console executable.
Each program ran headless with 11 simulated duplex inputs.
Six cases stopped at 1 MiB on the second side.
These covered a known height, row padding, separate planes, 16-bit color, an unknown height and packed samples.
Known oversize inputs stopped before the first read of the offending frame.
Each failure kept the completed front and preserved both the original file and an earlier recovery.
The five successes covered the exact boundary, a higher limit, padded planes, 16-bit color and unpacked monochrome.

Pillow and libtiff reopened 24 recoveries, 20 complete documents and 64 individual copies.
They checked the groups, side tags and 34,447,360 pixels across 128 images.
Matching files from all four executables had identical SHA-256 digests.
The two portable archives and the unsigned MSIX passed integrity and checksum checks.
The Windows SDK unpacked the MSIX and all 1,351 block hashes matched.
No package was registered.

### Local checks for 0.2.57

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 724 | 706 |
| Console | 150 | 149 |
| Driver checks | 1 | 14 |
| Total | 875 | 869 |

The counts include the two new height and scrolling checks once per platform.
Windows resumed at the application crate after the alignment fix.
Subsequent checks targeted the changed layouts and native interactions.
Formatting, strict Clippy and Rust documentation checks passed with Rust 1.100.1.
Cross-target Clippy included macOS ARM64.
All 51 direct dependencies with stable releases matched the registry.
Only a prerelease was available for `rustls-rustcrypto`.

Native macOS, physical scanners, printer output, live discovery, spoken feedback and LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery) and [absolute window placement on Wayland](#window-placement-on-wayland) remain open.

## Local verification for 0.2.56

### Reusing groups on selected pages

The [group assignment checks](../crates/scanna/src/document/group_assignment.rs) exchanged two names that differed only in case.
All references used the names from the original page list.
Duplicate numbers within one selection counted once.
Overlapping selections, missing pages and references without names rejected the entire edit.
The focused page and unrelated views stayed unchanged.

The [executable checks](../apps/scanna/tests/commands/tiff_groups.rs) started with a four-scan series.
A rename, a reference to the renamed page and an explicit removal preceded a book split.
The eight output pages carried the expected names on both halves.
The OCR and histogram commands filtered by the new assignments.
Seven invalid conversions left the input file byte-identical.
A copy without permission to share names reopened without group names.

### Group selection in the desktop

The [existing group list](../apps/scanna/src/desktop/layout/existing_groups.rs) serves both the selected pages and future scans.
[Pointer and keyboard checks](../apps/scanna/src/desktop/layout/pages/grouping/tests.rs) covered dismissal, choosing a name, confirmation, stale targets and undo.
The [series checks](../apps/scanna/src/desktop/layout/peripherals/scan/next_group/tests.rs) include scrolling to a long name and keeping the timer paused.
The accessibility tree exposes names separately from counts, the shortcut and the expanded state.

Early frames showed field text through the opening menu.
The [theme check](../apps/scanna/src/desktop/theme.rs) now requires full opacity from the first visible frame.
The first Windows checks also exposed a shortcut and counts appended to accessible names.
All three affected cases passed after separating those properties.

The [native scenario](../apps/scanna/examples/verify_desktop/file_groups.rs) captured a two-page TIFF four times.
It dismissed the list during a pause, restored file groups and verified eight pages.
In **Group pages**, the first Enter chose the third group without changing the document.
The next Enter applied the group to all eight pages.
One undo restored the three original groups and two ungrouped pages.

The scenarios used a private Windows desktop at 100% in dark mode and private X11 displays on Ubuntu at 100% in light mode and 150% in dark mode.
All twelve child window centers matched the centers of their parents to the pixel.
The open list and the field shared the same 432-point width.
The first capital and the count digit shared the same vertical center in all 18 rows.
The lowest measured text contrast was 6.52 to 1 in light mode and 5.74 to 1 in dark mode.

The initial light frame showed the underlying checkbox text at a contrast of 3.67 to 1.
After the change, no sampled area over hidden text had higher peak contrast than an empty area of the same row.
The Windows background varied by up to two levels per color channel, including over empty space.
The highest background contrast across all three configurations was 1.022 to 1.
The application disables the default egui transition duration in both themes.

### Packaged group edits

Each extracted program captured the same 16-bit image twice with a separate group for each scan.
Each scan produced two rotated page copies and two views in the final TIFF.
The console and desktop programs ran in headless mode.
They copied groups, renamed a group with an accent, a comma and an equals sign, cleared another and filtered the output.
Environment overrides covered conversion, reading and histogram output.
Invalid edits never replaced the input.

Pillow and libtiff reopened 16 multipage documents and 16 single-page copies.
They verified dimensions, groups and 4,598,320 individual 16-bit samples across 72 regions.
Matching outputs from all four programs had identical SHA-256 digests.
Both portable archives and the unsigned Windows MSIX passed integrity and checksum checks.
The Windows SDK unpacked the MSIX and all 1,355 block hashes matched.
No package was registered.

### Local checks for 0.2.56

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 713 | 695 |
| Console | 150 | 149 |
| Driver checks | 1 | 12 |
| Total | 864 | 856 |

Each case counts once per configuration.
The Windows run resumed at the application crate after the accessibility corrections.
The [large file test](#large-image-sets) retained its earlier results.
Formatting, strict Clippy and Rust documentation checks passed with Rust 1.100.1.
Cross-target Clippy included macOS ARM64.
All 51 direct dependencies with stable releases matched the registry.
Only a prerelease was available for `rustls-rustcrypto`.

Native macOS, physical scanners, printer output, live discovery, spoken feedback and LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery) and [absolute window placement on Wayland](#window-placement-on-wayland) remain open.

## Local verification for 0.2.55

### SANE input before the first preview row

The isolated SANE process used to forward only previews and complete pages.
A scan line arriving in small pieces could exceed the inactivity limit while bytes kept arriving.
The [input check](../crates/scanna/src/scanner/sane/worker/packets.rs) now signals real data independently of the preview.
The [receiver](../crates/scanna/src/scanner/sane/worker/job.rs) consumes the signal once.
Signals contain no image data and share one pending slot in the private job directory.
A [successful read without bytes](https://sane-project.gitlab.io/standard/api.html) leaves the inactivity clock running.
Scanna waits one polling interval before reading again.

The [Linux integration check](../apps/scanna/tests/sane.rs) uses the SANE test backend.
Ubuntu supplied libsane 1.2.1-7build4.
The [solid white pattern](https://gitlab.com/sane-project/backends/-/blob/1.2.1/backend/test-picture.c) uses 64 KiB buffers.
The backend [delayed each buffer](https://manpages.debian.org/testing/libsane-common/sane-test.5.en.html) by 180 ms.
A single RGB row, 91,999 pixels wide at 16 bits per channel, required nine buffers.
The backend limited each read to 16 KiB.

| Portable Linux console | Idle limit | Elapsed | Result |
| --- | ---: | ---: | --- |
| 0.2.54 | 1 s | 1.150 s | Stopped without an image |
| 0.2.54 | 5 s | 1.673 s | Complete row |
| 0.2.55 | 1 s | 1.673 s | Byte-identical PNG |

### Slow duplex input and genuine stalls

A local Rust library supplied the SANE entry points to the packaged console on both systems.
Each side contained one 160-pixel grayscale row.
The slow path delivered 16 fragments of ten bytes at 90 ms intervals.
The earlier Windows executable stopped during its eleventh read.
The earlier Linux executable stopped during its twelfth.
Neither completed the first side.

Both clients used the same one-second inactivity limit throughout.
The second case delivered two sides normally and then returned zero bytes on each successful read.
The last case held the second call to `sane_start` for eight seconds.
The parent gave the private process two seconds to stop after the deadline.

| Simulated feeder | Windows x64 | Ubuntu x64 under WSL | Result on each system |
| --- | ---: | ---: | --- |
| Slow input on both sides | 3.141 s | 3.064 s | Saved both sides in order |
| Empty reads after both sides | 1.222 s | 1.141 s | Recovered two sides after 40 empty reads |
| Blocked start on the second side | 3.120 s | 3.100 s | Recovered the front without another feed attempt |

Both timeout cases returned status 1 and preserved the original file.
Scanna saved the completed sides to `book.recovered-1.pdf`.
Poppler extracted all ten images from the six PDF files.
Pillow verified each 160-pixel row against the expected level of 70 for a front and 140 for a back.
Pillow checked the ten TIFF copies for image values, group name and side order.
No temporary transfer directory remained.

The [suspended driver test](../apps/scanna/tests/sane.rs) checked an explicit interrupt separately.
It returned 130 without the timeout diagnostic.
The [intermittent SANE stall](#sane-recovery) during driver startup or shutdown remains open.

### Recovery guidance

The [status bar](../apps/scanna/src/desktop/workspace/status.rs) identifies a timeout and reports retained pages.
The [interface checks](../apps/scanna/src/desktop/layout/chrome/tests.rs) covered the glass, a one-sided feeder and a two-sided feeder.
They exercised 96 timeout layouts per system across two series states, two themes, two window sizes and four scales from 100% to 200%.
The rendered text stayed within the clip bounds.
The summary, recovery instructions and technical details occupied separate rows.

The [live status](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) kept the same identity and left keyboard focus in the text field.
A click or Enter on **Details** opened the requested report with instructions to check the front and back of the last sheet.
Neither action started a scan.
These checks used offscreen egui frames and simulated input.
They do not measure screen reader speech.

### Portable programs

Both programs in each portable ZIP scanned the same 16-bit source into two groups.
Pillow and libtiff checked four TIFF documents and 16 page copies.
All 2,044,144 samples matched the source after splitting and rotation.
Corresponding output files were byte-identical across the four programs.

The Windows SDK unpacked the unsigned MSIX without installing it.
The manifest, extracted files and 1,354 block hashes matched the expected contents.
Both ZIPs and the MSIX passed archive and SHA-256 checks.

### Local checks for 0.2.55

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 703 | 685 |
| Console | 147 | 146 |
| Driver checks | 1 | 12 |
| Total | 851 | 843 |

The full runs passed 850 cases on Windows and 842 on Ubuntu.
The final [desktop checks](../apps/scanna/src/desktop/layout/chrome/tests.rs) passed all 11 cases on each system, including one new interaction test.
Totals count each case once per configuration.
The unchanged [large file writer](#large-image-sets) retained its earlier results.

Formatting, strict Clippy and Rust documentation checks passed with Rust 1.100.1.
Cross-target Clippy included macOS ARM64.
All 51 direct dependencies with stable releases matched the registry.
Only a prerelease was available for `rustls-rustcrypto`.

Native macOS, physical scanners, printer output, live discovery, spoken feedback and LM Studio remain unverified.
[Absolute window placement on Wayland](#window-placement-on-wayland) remains open.

## Local verification for 0.2.54

### Capture groups in TIFF page copies

The [page writer](../crates/scanna/src/workflow/copies/mod.rs) applies the choice to the processed areas of each transfer.
The [cancellation check](../crates/scanna/tests/streaming.rs) stopped the sample feeder after both sides of one sheet.
After rotation and a book split, the four TIFF copies matched the four retained views in group, side, order and pixels.
Neither the document nor the reimported copies had permission to include names on another export.

The [console scenario](../apps/scanna/tests/commands/page_copies.rs) ended an open series with `q`.
The original group, a new Unicode name, no group and a return to the source name produced the following files.

| Capture | Command before capture | TIFF copy group | Final TIFF group |
| ---: | --- | --- | --- |
| 1 | Start | Original | None |
| 2 | `group Café, Lyon` | Café, Lyon | None |
| 3 | `ungroup` | None | None |
| 4 | `source` | Original | None |

A second job enabled names only for the final TIFF.
The explicit `--keep-page-groups=false` overrode the environment and left its copy unnamed.
Requests for named copies without a directory or with PNG or JPEG stopped before capture.

### Page copy controls

The [layout checks](../apps/scanna/src/desktop/layout/files/browser/copy_tests.rs) covered PNG and TIFF on a flatbed and a duplex feeder.
The 64 combinations include both themes, 500 × 370 and 760 × 494 points, and 100%, 125%, 150% and 200% scale.
The unencrypted file notice stayed above the actions.
The warning about blank backs remained visible at minimum width.
Leaving TIFF, changing the capture limit or changing the output format cleared the option.
Both pointer activation and `Alt+G` worked.

The [native scenario](../apps/scanna/examples/verify_desktop/page_copies.rs) opened the page copy window from **File**.
It used `Alt+I`, `Alt+S` and `Alt+G` to choose TIFF, a series and group names.
Enter alone left the scanner idle.
After `Ctrl+Enter` the first copy had no name.
The second contained **Café, Lyon** after a change with `Ctrl+Shift+J`.
Both files were readable at their respective pauses.
A subsequent ordinary scan left the two copies untouched.

Each run compared four initial window centers with the invoking window.
The contrast measurements use the darkest or lightest interior pixels of the new row against its background.
The text column reports the lowest of the four sampled text contrasts.
The only changed pixels between the two frames around `Alt+G` were inside the checkbox.

| Private display | Scale | Appearance | Largest center difference | Text | Empty checkbox |
| --- | ---: | --- | ---: | ---: | ---: |
| Windows x64 | 100% | Dark | 0 pixels | 9.59 to 1 | 4.40 to 1 |
| X11 under WSL | 100% | Light | 0 pixels | 8.51 to 1 | 3.71 to 1 |
| X11 under WSL | 150% | Dark | 0.5 pixels | 9.59 to 1 | 4.40 to 1 |

The desktop checks used a private Windows desktop and a private Xvfb server with synthetic input.
Xvfb reported unsupported multimedia key symbols.
None of the tested commands used those keys.

### Packaged TIFF copies

Each portable archive supplied a desktop executable and a console executable.
Each client read the same synthetic 509 × 251 grayscale spread twice at 16 bits per sample.
It split each spread into two areas and rotated each area 90 degrees.
The group changed between captures.
The series ended with `q` after the second capture.

Pillow reopened 16 single-image copies and four multipage documents.
The first two images in each sequence carried **First** and the next two carried **Second**.
Widths were 251 pixels and heights alternated between 255 and 254 pixels.
libtiff read each scanline and all 2,044,144 samples matched the input pattern after the split and rotation.
Each of the four copies and the finished document matched byte for byte across the four clients.

The Windows SDK unpacked the unsigned MSIX without installing or registering it.
The two executables matched the ZIP and all 1,354 block hashes matched.

### Local checks for 0.2.54

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 701 | 683 |
| Console | 147 | 146 |
| Driver checks | 1 | 10 |
| Total | 849 | 839 |

Each case counts once per configuration.
The first Windows documentation run could not find the Scanna library while the desktop scenario was rebuilding it.
The archive reappeared 19 seconds after the failure.
Running the documentation checks separately passed all 32 examples.
The console and driver checks then ran in sequence.
The optional [large file test](../crates/scanna/tests/large_tiff.rs) did not run again.
Its earlier [Windows and Linux results](#large-image-sets) cover the unchanged large file writer.

The local toolchain used [Rust 1.100.1](https://rust-lang.org/).
Formatting, strict Clippy and Rust documentation checks passed.
Cross-target Clippy included macOS ARM64.
The registry matched the locked versions of all 51 direct dependencies with stable releases.
Only a prerelease was available for `rustls-rustcrypto`.

Native macOS, physical scanners, printer output, network discovery, spoken feedback and live LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery) and [absolute window placement on Wayland](#window-placement-on-wayland) remain open.

## Local verification for 0.2.53

### JPEG XL quality

The [export settings](../crates/scanna/src/document/export/settings.rs) keep JPEG XL independent of the quality used for PDF and JPEG.
The [CLI checks](../apps/scanna/tests/commands/jpeg_xl.rs) used a profile with only a JPEG value and a second profile with both values.
They compared the resulting files after applying saved settings, environment values and job overrides.
The settings file stayed byte-identical.
Invalid levels preserved the existing destination and print preview rejected the JPEG XL override.

A local experiment compared the two compression modes of [oxideav-jpegxl 0.0.16](https://docs.rs/crate/oxideav-jpegxl/0.0.16).
The reference libjxl decoder read 64 files at 279 × 135 pixels.
The input covered grayscale and RGB with and without alpha at 8 and 16 bits per channel.
At level 90, quantized Modular changed some alpha values by 256 on a 16-bit grayscale page.
VarDCT kept every tested alpha sample at levels 1, 30 and 90.
The [encoder](../crates/scanna/src/document/export/raster.rs) uses VarDCT below 100.

### Lossless grayscale with alpha

The initial lossless round trip changed 5,202 samples on a 113 × 55 grayscale image with 16-bit alpha.
Both jxl-oxide and libjxl reported 3,272 changed alpha values.
The first changed sample fell from 32,789 to zero.
[The two-channel conversion in zune-jpegxl 0.5.3](https://docs.rs/crate/zune-jpegxl/0.5.3/source/src/color_convert.rs) reads the gray and alpha words as signed integers.

That layout now uses lossless Modular at level 100 and by default.
The other lossless layouts keep their original encoder.
The [round-trip tests](../crates/scanna/tests/jpeg_xl.rs) compare every byte for all eight integer layouts.
A separate case pairs each of 0, 1, 32,767, 32,768, 32,769 and 65,535 with every value in the same set for alpha.
The original and decoded pages match.

### Export quality controls

The [layout checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) covered 500 × 370 and 600 × 580 in both themes at 100%, 125%, 150% and 200%.
The five tabs fit on one row.
The initial wrapping row put the loss warning and its recovery link in overlapping layout bounds.
A single row now keeps the warning, link and shortcut apart.
The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) reached quality with `Alt+Q`, reduced the value to 99 and enabled JPEG recompression with `Alt+J`.
Restoring lossless JPEG XL with `Alt+X` kept JPEG at 94.

The initial slider track used the fill of a raised control.
The [shared slider](../apps/scanna/src/desktop/theme.rs) now uses the control outline color.
The measurements compare the center of each track with the surrounding panel.
The recovery link reached 7.09 to 1 or higher in all three captures.
The [minimum contrast for controls](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) is 3 to 1.

| Isolated surface | Original track | Final track | Child and parent centers |
| --- | ---: | ---: | --- |
| X11 light at 100% | 1.08 | 3.71 | (440, 290) |
| X11 dark at 150% | 1.24 | 4.40 | (915, 585) |
| Windows dark at 100% | 1.24 | 4.40 | (1130, 910) |

### Packaged JPEG XL output

The desktop and console executables in each ZIP processed synthetic 509 × 251 images.
Each executable wrote three grayscale levels, two RGBA images and a grayscale image with alpha.
The independent libjxl 0.7 decoder read all 24 files.
For each of the six cases the four clients produced byte-identical files.

| Grayscale level | Mean absolute sample error out of 65,535 | Bytes |
| --- | ---: | ---: |
| 35 | 494.8549 | 940 |
| 88 | 147.3369 | 2,667 |
| 100 | 0 | 111,121 |

These figures apply to the generated grayscale pattern.
The default RGBA output matched all four channels and level 75 preserved every alpha sample.
The grayscale and alpha pairs matched on both sides of 32,768.

### Local checks for 0.2.53

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 700 | 682 |
| Console | 146 | 145 |
| Driver checks | 1 | 10 |
| Total | 847 | 837 |

Each case counts once per configuration.
The first Windows link reported an unavailable spirv archive.
The archive was present and a build with two concurrent tasks linked successfully.
The cause of the initial link failure remains unknown.
The remaining targets and the cases affected by corrections ran locally.

The Windows process used a private desktop.
X11 used a private Xvfb server under WSL.
Both scenarios supplied input directly to Scanna.
The compiler, strict Clippy and Rust documentation checks used [Rust 1.100.1](https://blog.rust-lang.org/releases/).
Cross-target Clippy included macOS ARM64.
The registry check matched 51 direct dependencies with stable releases.
Only a prerelease was available for `rustls-rustcrypto`.

The Windows SDK unpacked the unsigned MSIX without registration.
The binaries matched the portable package and all 1,354 block hashes matched.
The four packaged clients each captured the 16-bit sheet twice, split both spreads and rotated all four pages.
Pillow and libtiff confirmed the dimensions, two groups per document and all 1,022,072 samples.

Native macOS, physical scanners, printer output, network discovery, spoken feedback and live LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery) and absolute window placement on Wayland remain open.

## Local verification for 0.2.52

### AirScan response and page deadlines

The [AirScan limits](../crates/scanna/src/scanner/airscan/timeouts.rs) default to 60 seconds for response headers and 90 seconds for a whole page.
The [loopback test](../crates/scanna/tests/airscan_limits.rs) withheld the headers for the back of a sheet, then tried a partial body in a separate job.
Each stalled phase had a one-second limit.
Restoring the defaults during the transfer left both active limits intact.
Each interruption kept one front and the next job delivered both sides.

The [retry checks](../crates/scanna/src/scanner/airscan/retry.rs) counted the wait suggested by the scanner against both limits.
The [CLI checks](../apps/scanna/tests/commands/airscan.rs) rejected zero, fractional and overflowing values while preserving an existing output.
An invalid environment value initially blocked a valid option after the subcommand.
Validating the chosen value after Clap merged the sources fixed both option positions.

### Cancellation during a stalled page

The [cancellation check](../crates/scanna/tests/airscan.rs) kept the response open after the scanner accepted the release request.
A blocking Windows read initially outlived the three-second check.
[Winsock shutdown](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-shutdown) prevents subsequent reads.
In a separate loopback measurement, the pending receive still waited 3.001 seconds for its socket timeout.

The [Windows transport](../crates/scanna/src/scanner/airscan/windows/socket.rs) uses a nonblocking socket and [Mio readiness notifications](https://docs.rs/mio/latest/mio/struct.Poll.html).
A [wake request](../crates/scanna/src/scanner/airscan/windows/interrupt.rs) interrupts the wait.
The previous connection pool closes before the release request uses a fresh pool with the same TLS settings.
Windows and Ubuntu delivered one completed front before the server closed the body.
An HTTP 500 response to a release during a stalled header remained visible to the caller.

### AirScan over private HTTPS

On Windows and Ubuntu, each private HTTPS fixture rejected an unknown issuer, a mismatched port, an incorrect fingerprint and a mismatched server name.
With the intended origin and authority, the service delivered the expected image.
An immediate header followed by 1.2 seconds of waiting for the body succeeded with a one-second header limit.

| Stalled response | Page connection on Windows | Entire command on Ubuntu |
| --- | ---: | ---: |
| No headers, one-second response limit | 1.003 s | 1.043 s |
| Partial body, one-second page limit | 1.001 s | 1.050 s |
| One-second retry followed by a partial body, two-second page limit | 2.001 s | 2.052 s |

The two columns measure different intervals.
Windows measured the time from the job creation reply to the closing of the page socket.
An earlier measurement included startup, scanner queries, TLS and cleanup and reached 2.272 seconds for the one-second body limit.
Ubuntu measured the entire command.
Every stalled job made one release request.
The retry case made two page requests under the same job.

### AirScan timing controls

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) opened **Profiles and devices** after a four-face TIFF.
Alt+W moved to **Response (s)**.
Entering zero left both original limits intact.
Tab and Enter committed 75 and 135 seconds respectively.
Escape closed the window with the document unchanged.

The first 600 × 534 rendering clipped a maintenance action at the lower edge of the scrolling area.
Validation moved the next heading by 12 points.
At 600 × 580 the error and the normal hint used the same space.
The section below remained pixel-identical in both states.
The [profile checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) covered 500 and 600 points of width at 100%, 125%, 150% and 200% in both themes.
The sample offered a maintenance query and the AirScan endpoint showed a short explanation.

| Native rendering | Offset from parent center | Center of capital letters and digits | Error contrast |
| --- | ---: | ---: | ---: |
| Windows, dark, 100% | 0 px | 315.5 pt | 8.51:1 |
| X11, light, 100% | 0 px | 315.5 pt | 6.91:1 |
| X11, dark, 150% | 0 px | 316.33 pt | 8.51:1 |

The measurements used the capital R and F of the labels and the digits of each value.
Including the label descenders moved the overall ink center down by up to 1.5 points.
The timing labels and values reached at least 13.33:1 contrast.

### Local checks for 0.2.52

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 694 | 676 |
| Console | 145 | 144 |
| Driver checks | 1 | 10 |
| Total | 840 | 830 |

The totals count each case once per configuration.
After each correction, the relevant cases and the remaining checks ran locally.
Windows ran on a private desktop and the Linux window scenarios used a private Xvfb display.
The runner supplied all keyboard input internally.

Formatting, strict Clippy and Rust documentation passed with [Rust 1.100.1](https://blog.rust-lang.org/releases/).
Cross-target Clippy covered macOS ARM64.
The refreshed index matched all 50 direct dependencies with stable releases.
Only a prerelease was available for `rustls-rustcrypto`.
Mio 1.2.6 was already in the lockfile.

The Windows SDK unpacked the unsigned MSIX without registration.
Its application files matched the Windows ZIP and all 1,327 block hashes matched.
Both clients on both systems processed two grouped captures of a 509 × 251 image with 16-bit samples.
Pillow and libtiff checked the four rotated pages per TIFF, their groups and 1,022,072 samples across the four files.

Network fixtures exercised local HTTP and HTTPS.
Physical scanner behavior, network discovery, printer output, native macOS, spoken feedback and live LM Studio remain unverified.
The [intermittent SANE stall](#sane-recovery) and absolute window placement under Wayland remain open.

## Local verification for 0.2.51

### Recovery from stalled local drivers

The [driver checks](../crates/scanna/src/scanner/driver/tests.rs) covered two independent timeouts, reservation release in reverse order, a cooperative stop, an ignored stop and cancellation with no idle limit.
They also covered a slow page observer and input that cannot yet produce a preview.
An observer retained by the simulated driver could no longer deliver frames or pages after the caller returned.

The [Windows callback check](../crates/scanna/src/scanner/wia/legacy/callback.rs) supplied a bitmap to the WIA 1 callback.
The front arrived once when [IT_MSG_NEW_PAGE](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wiamindr_lh/nf-wiamindr_lh-iwiaminidrvcallback-minidrvcallback) marked the page complete.
This exercised the callback without a physical WIA device.

A local Rust test library exposed the SANE entry points on Windows and Ubuntu.
It returned a 112 × 60 grayscale front and back, then stalled for five seconds on the next sheet.
The direct acquisition had a one-second idle limit and two seconds to stop.

| Observation | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Time until the caller regained control | 3.033 s | 3.021 s |
| Delivered sides in order | 2 | 2 |
| Outstanding calls before release | 1 | 1 |
| Outstanding calls after release | 0 | 0 |
| Sides in a subsequent successful scan | 2 | 2 |

The scanner remained reserved while its driver was active.
The original observer received no late pages.
A separate simulation delayed the calibration control descriptor past the deadline.
The driver received no calibration request after that delay.
It did receive the action when the descriptor arrived on time.

The packaged console clients reported one outstanding request on standard error and exited with code 1 after the maintenance list and calibration timeouts.
The Ubuntu console also reported the stalled SANE discovery.
A query with the deadline disabled returned the advertised calibration action.

### Scanner recovery on the desktop

The [status bar checks](../apps/scanna/src/desktop/layout/chrome/tests.rs) covered the live count at 100%, 125%, 150% and 200%.
They preserved the document result as the count changed and checked the retry link by pointer and Enter.

A private Windows desktop and two private X11 layouts rendered a five-second source lookup with a one-second deadline.
The File menu opened with Alt+F while the driver was still busy and closed with Escape.
The notice cleared without further input once the driver returned.

The first frames showed **Ready** after release while the scanner still had no sources.
The revised bar offered **Reload scan sources** and explained F5.
A scripted click restored the duplex source without a new device search.
The document stayed empty.

| Display | Theme | Smallest text contrast in the notice and recovery prompt | Largest difference between label centers |
| --- | --- | ---: | ---: |
| Windows 1220 × 780 at 100% | Dark | 9.72 to 1 | 0 points |
| X11 880 × 580 at 100% | Light | 6.49 to 1 | 0 points |
| X11 1220 × 780 at 150% | Dark | 9.72 to 1 | 0.34 points |

The contrast measurement compared the strongest glyph pixel of each label with the status bar background.
The center measurement used the vertical bounds of pixels above 2 to 1 contrast.
The X11 keymap compiler reported unsupported multimedia symbols.
The scripted shortcuts used Scanna's own event queue.

### Local checks for 0.2.51

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 687 | 669 |
| Console | 144 | 143 |
| Driver checks | 1 | 10 |
| Total | 832 | 822 |

The totals count each case once per configuration.
After the source retry change, the focused run covered three existing status checks and one new case.

Formatting, strict Clippy and Rust documentation passed with [Rust 1.100.1](https://blog.rust-lang.org/releases/).
Cross-target Clippy covered macOS ARM64.

The refreshed Cargo index matched 49 stable direct packages.
`rustls-rustcrypto` had only a prerelease.
After updating the indirect JNI packages to 0.22.5, the resolved package and feature trees stayed identical for both configurations on Windows x64, Linux x64 and macOS ARM64 and x64.
Cargo reported no further compatible updates.

The Windows SDK unpacked the unsigned MSIX without registering it.
Its payload matched the Windows ZIP and all 1,325 block hashes matched.
Both ZIP clients on each system processed two captures of a 509 × 251 image with 16-bit samples.
Each capture used a separate group and produced two rotated book halves.
Pillow and libtiff confirmed the order, groups, dimensions and 1,022,072 samples across four identical TIFF documents.

Physical scanners, printer output, native macOS, spoken feedback, live LM Studio and Wayland placement still need confirmation.
The simulated delays do not establish the cause of the [intermittent SANE stall](#sane-recovery).

## Local verification for 0.2.50

### Jumping to a source page

The [number field](../apps/scanna/src/desktop/layout/pages/navigation.rs) shows the position of the selected source in document order.

The [interaction checks](../apps/scanna/src/desktop/layout/menu/interaction.rs) used a five-page document and a group containing pages one and three.

- Enter the field by clicking it, pressing F6 or using the **View** mnemonic.
- Reject zero, a range, an overflowing integer and a number past the last source.
- Keep the page and marks while editing and after Escape.
- Accept a corrected number without adding a history entry.
- Reach both ends from the menu and keyboard while keeping Ctrl+End inside a focused field.

A five-source document with two crops on one source showed six pages on export and rejected a jump to page six.

The [geometry check](../apps/scanna/src/desktop/layout/pages/tests.rs) initially measured the digit 1.5 points above **Groups** at 100%.

The updated insets kept the heading, number, total and action label within one point of **Groups** at 100%, 125%, 150% and 200% in both themes.

### Native page navigation

The [AirScan scenario](../apps/scanna/examples/verify_desktop/airscan.rs) used four synthetic 16-bit faces.

After undoing a rotation, it visited the last and first pages, opened **View**, selected the field and rejected page five.

The current page stayed at one until Enter confirmed the corrected value of three.

| Private display | Image size in pixels | Theme and scale | Largest text center difference | Minimum strip contrast | Error contrast |
| --- | --- | --- | ---: | ---: | ---: |
| Windows x64 | 1220 × 780 | Dark at 100% | 0.50 pt | 9.59 to 1 | 9.72 to 1 |
| Ubuntu x64 under WSL with Xvfb | 880 × 580 | Light at 100% | 0.50 pt | 8.51 to 1 | 6.49 to 1 |
| Ubuntu x64 under WSL with Xvfb | 1830 × 1170 | Dark at 150% | 0.67 pt | 9.59 to 1 | 9.72 to 1 |

The measurements used **Pages**, the digit, the total and **Groups** after the jump.

Text centers use the top and bottom ink pixels above 2 to 1 contrast, divided by the display scale.

The contrast column uses the strongest text pixel against the local background for each label and reports the lowest of the four values.

The separate error sample uses the range message on the status bar.

Xvfb reported missing optional XF86 key symbols.

### Retained channels and page textures

The [preview checks](../crates/scanna/src/document/page/preview.rs) covered grayscale and RGB with and without alpha.

- Compare each full page and both book halves with an RGBA reference at all four quarter turns.
- Preserve Display P3 metadata on the oriented display image.
- Borrow the unrotated pixels of a small RGB scan.
- Compare [desktop textures](../apps/scanna/src/desktop/theme.rs) with the previous unmultiplied RGBA path on four 256 by 256 inputs.

The native comparison used the [0.2.48 frames](#when-an-airscan-mode-disappears) for the initial document, a half turn and a quarter turn.

All eighteen preview and thumbnail regions matched pixel for pixel across the three display configurations.

### Comparing the same long documents

The [previous navigation test](#navigating-long-grayscale-documents) showed a 5.105 ms increase on the first traversal of 64 color reports under Ubuntu.

A comparison in release order 0.2.48, 0.2.49, 0.2.49, 0.2.48 gave median times of 6.061 and 6.561 ms on Ubuntu and 7.369 and 7.360 ms on Windows.

The earlier increase did not recur at the same magnitude and its cause remains unknown.

The second comparison used the same offscreen program with versions 0.2.49, 0.2.50, 0.2.50 and 0.2.49 in that order.

Each input comprised 960 by 960 TIFF images.

The table reports median elapsed milliseconds per key-down frame over both traversals for each version, excluding acquisition, key release, GPU rendering and presentation.

| Input | Direction | Steps per traversal | Windows 0.2.49 | Windows 0.2.50 | Ubuntu 0.2.49 | Ubuntu 0.2.50 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 64 RGB reports | Forward | 63 | 7.096 | 5.731 | 5.348 | 4.226 |
| 64 RGB reports | Return | 63 | 3.600 | 2.837 | 2.514 | 1.964 |
| 24 grayscale noise pages | Forward | 23 | 3.656 | 1.433 | 2.788 | 1.103 |
| 24 grayscale noise pages | Return | 23 | 1.826 | 0.883 | 1.284 | 0.494 |
| 16 RGB noise pages | Forward | 15 | 4.093 | 2.074 | 2.777 | 1.937 |
| 16 RGB noise pages | Return | 15 | 1.934 | 1.038 | 1.244 | 0.632 |

The first traversal of the reports had a 95th percentile of 8.489 then 7.503 ms on Windows and 6.126 then 4.802 ms on Ubuntu.

Each document started with five thumbnails and reached one per page on the forward pass.

Every selection matched the requested position and no return step loaded another thumbnail.

The Ubuntu process used one guest CPU and no display.

Windows ran on a private desktop with no compiler or linker observed at either endpoint, although the number of Cargo processes changed from one to two.

These measurements describe this host and these files.

### Local checks for 0.2.50

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 676 | 659 |
| Console | 143 | 142 |
| Driver checks | 1 | 10 |
| Total | 820 | 811 |

The totals count each passing case once per configuration across the initial run and the checks following the alignment fix.

Only the four affected interaction checks ran again before the remaining suites continued.

Formatting, strict Clippy and Rust documentation passed with Rust 1.100.1.

The macOS ARM64 check covered cross-target Clippy only.

The Windows SDK unpacked the unsigned MSIX without registering it.

All 1,317 SHA-256 blocks across eleven entries matched the package map and the packaged executables matched the Windows ZIP.

The four ZIP clients scanned a 509 by 251 grayscale spread twice, changed groups and rotated all four crops by 90 degrees.

Pillow and libtiff recovered the same 1,022,072 sixteen-bit samples across the four byte-identical TIFF documents.

The physical devices, native macOS, Wayland placement, spoken feedback, live LM Studio and the intermittent SANE stall still need independent confirmation.

## Local verification for 0.2.49

### Navigating long grayscale documents

The [page strip](../apps/scanna/src/desktop/layout/pages.rs) creates thumbnails on first use.
The active page also needs its [uncropped preview](../crates/scanna/src/document/page.rs).
The [preview code](../crates/scanna/src/document/page/preview.rs) used a floating-point conversion to expand eight-bit gray samples to RGBA.
It now copies the display intensity into the three color channels and preserves the alpha byte.
A grayscale page without alpha stays opaque.

The comparison used the [same three TIFF inputs](#memory-between-manual-scans) in both releases.
An offscreen egui_kittest host opened a file scanner in a 1220 by 780 workspace.
It started a scan, waited for the document and stepped through every page with **Page Down**, then back with **Page Up**.
The host checked the selected page after each step.
It began with five cached thumbnails and finished the first pass with one per page.
No new thumbnail was needed on the return trip.

The table reports median elapsed milliseconds for a key-down frame.
Each cell covers a single traversal and excludes key release, acquisition, GPU rendering and display latency.

| Input and direction | Steps | Windows 0.2.48 | Windows 0.2.49 | Ubuntu 0.2.48 | Ubuntu 0.2.49 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Grayscale, forward | 23 | 13.393 | 4.553 | 13.150 | 3.368 |
| Grayscale, return | 23 | 6.650 | 2.172 | 6.672 | 2.027 |
| RGB reports, forward | 63 | 6.908 | 7.380 | 5.301 | 10.406 |
| RGB reports, return | 63 | 3.437 | 3.649 | 3.600 | 4.668 |
| RGB noise, forward | 15 | 3.603 | 4.242 | 2.609 | 2.660 |
| RGB noise, return | 15 | 1.797 | 1.988 | 1.127 | 1.581 |

Both hosts used the same Windows machine, with Ubuntu running under WSL.
The RGB measurements varied, especially on the first pass through the reports.
The host also handled compilation during the measurement session.
These observations cannot establish a change in general rendering speed.

### Grayscale conversion in isolation

The [regression test](../crates/scanna/src/document/page/preview.rs) checks all 256 intensities with each of the 256 opacity values.
It also checks an opaque copy without an alpha channel.
The packed and unpacked previews match the original conversion byte for byte and keep the Display P3 color space.

A separate program compiled the previous and current preview modules into one executable.
Each pair used identical input pixels at 960 by 960.
The program timed the expansion to RGBA, including decompression for packed images.
It alternated which version ran first and compared dimensions, color space and every output byte.

| Input | Windows 0.2.48 | Windows 0.2.49 | Ubuntu 0.2.48 | Ubuntu 0.2.49 |
| --- | ---: | ---: | ---: | ---: |
| Grayscale | 5.3135 | 0.6370 | 6.4265 | 0.9645 |
| Packed grayscale | 5.5285 | 0.7635 | 5.9905 | 0.9475 |
| Grayscale with alpha | 5.6100 | 0.6870 | 6.2025 | 1.0905 |
| Packed grayscale with alpha | 6.1240 | 1.2235 | 6.5790 | 1.4305 |
| RGB | 0.7185 | 0.6990 | 0.7935 | 0.7330 |
| Packed RGB | 1.6495 | 1.6250 | 1.3780 | 1.4765 |

Each cell gives the median of 24 measurements in milliseconds.
All 132,710,400 pixels per system matched.
The grayscale cases took less time on both systems.
The largest difference for either RGB path was under 0.1 ms in this comparison.
The [paired follow-up](#comparing-the-same-long-documents) measured a smaller difference on the same reports.

### Grouped grayscale exports

Each Windows and Linux ZIP supplied the desktop program in headless mode and its console companion.
Each program scanned the same 509 by 251 pixel grayscale PNG twice with the file scanner.
The high byte of each 16-bit pixel forms repeating bands.
The low byte varies with both coordinates.

The command used `--series 2 --group First --book-spread --rotate 90 --keep-tiff-groups`.
The script sent `group Second` and an empty line between scans.
The first crop includes column 254.
The second begins at column 255.

Pillow reopened all four TIFF documents and checked the group, bit depth and rotated dimensions of each page.
The first half measured 251 by 255 pixels and the second measured 251 by 254 pixels.
A separate libtiff reader checked each sample against its original coordinates.
All 1,022,072 samples across sixteen pages matched.
All four outputs had the same SHA-256 digest.
The input images remained unchanged.

### Local checks for 0.2.49

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 671 | 654 |
| Console | 143 | 142 |
| Driver checks | 1 | 10 |
| Total | 815 | 806 |

Each passing case counts once per configuration.
The checks used Rust 1.100.1, strict Clippy and the locked dependencies from 0.2.48.
Formatting and public and private documentation passed.
The runner kept native windows closed.
The navigation measurements used a private Windows desktop and a Linux environment without a display.
The [previous native frames](#when-an-airscan-mode-disappears) cover the unchanged scanner layout.

The Windows SDK unpacked the unsigned MSIX without registering it.
The two programs matched the ZIP and all 1,316 blocks across eleven entries matched the package map.
macOS ARM64 passed cross-target Clippy only.
The checks leave physical scanners and printers, native macOS, Wayland placement, live LM Studio, signed deployment and end-to-end rendering latency open.

## Local verification for 0.2.48

### Restoring a saved source

The [library tests](../crates/scanna/tests/sample.rs) check a saved request against the current device, feeder and controls.
The [desktop tests](../apps/scanna/src/desktop/workspace/tests/airscan.rs) remove the requested mode, change the filing group and save the profile.
When the mode returns at another position, Scanna restores the scan area, crop regions, face limit and duplex options.
The updated group stays in effect.

At 100%, 125%, 150% and 200%, the interaction test chooses the first available alternative in the **Source** list.
Before selection, preview and series controls are disabled and neither `Ctrl+N` nor `Ctrl+Shift+N` starts a job.
After selection, the controls return and the original document still has one page.

The first Windows frame showed **Ready** while the panel asked for a choice.
The panel now shows the previous mode and explains how to recover.
The status bar shows **Waiting for source selection** when no document result takes priority.
Three targeted tests on each system checked the accessible status, focus and selection after that correction.

### When an AirScan mode disappears

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) selected a 600 dpi duplex mode.
The [loopback service](../apps/scanna/tests/fixtures/airscan.rs) changed it to 550 dpi on the next query.
Scanna left the source field unselected and ignored `Ctrl+N`.
The script explicitly selected 16-bit grayscale at 450 dpi before starting the [four-face sequence](#duplex-capture-and-keyboard-navigation).

| Private display | Layout | Observation |
| --- | --- | --- |
| Windows x64 | Dark, 1220 by 780 at 100% | The previous mode and the waiting state were visible together. |
| X11 under WSL | Light, 880 by 580 at 100% | The prompt fitted above **Source** and **Group**. |
| X11 under WSL | Dark, 1220 by 780 at 150% | The panel showed the missing 600 dpi setting and the recovery instructions in full. |

The initial frame and five frames after selection matched the corresponding 0.2.47 PNG files byte for byte on each display.
The scenario delivered events directly to Scanna.

### Saved profiles in the portable packages

The desktop and console programs in both ZIP files ran without a window.
An independent loopback scanner supplied two 84 by 50 pixel grayscale PNG images with sixteen bits per sample.
The **Archive** profile requested 600 dpi, two faces, two crop regions and the group **Café, May**.

| Advertised mode | Command option | Observed requests and files |
| --- | --- | --- |
| 300 dpi | Saved settings | One capabilities query, no job and exit code 1. The existing destination stayed intact. |
| 300 dpi | `--dpi 300` | One duplex job at 300 dpi, two image transfers and one release. |
| 600 dpi | Saved settings | One duplex job at 600 dpi, two image transfers and one release. |

The profile file remained byte for byte identical after each command.
Pillow checked all 32 pages across eight TIFF files for dimensions, resolution, sample depth, side and group.
An independent libtiff reader matched all 67,200 samples in crop order, reversing both coordinates on each back.
The Windows SDK unpacked the unsigned MSIX without registration.
Both executables matched the ZIP copies and all 1,316 SHA-256 blocks across eleven entries matched the block map.

### Local checks for 0.2.48

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 670 | 653 |
| Console | 143 | 142 |
| Driver checks | 1 | 10 |
| Total | 814 | 805 |

Each case counts once per configuration.
The driver checks used an empty SANE backend list on Windows and virtual SANE and CUPS devices on Ubuntu.
Formatting, strict Clippy and public and private documentation passed on Rust 1.100.1.
The dependency check found no pending Cargo updates.
The [prerelease TLS provider](#airscan-connection-tests) and the two versions of `quick-xml` remain in the lockfile.

macOS ARM64 passed cross-target Clippy only.
These results cover a simulated scanner.
In the [Weston placement check](#window-placement-on-wayland), the centers of the child and parent windows differed.
Physical equipment, native macOS, live LM Studio and signed Windows deployment remain unverified.

## Local verification for 0.2.47

### AirScan color negotiation

The [AirScan capability tests](../crates/scanna/src/scanner/airscan/capabilities/tests.rs) combine several color modes at the same resolution.
They repeat the negotiation with the profiles in reverse order.
The scanner still offers its usual eight-bit choices first.
An explicit high-depth request fails if the source cannot supply the requested samples.

| Requested [eSCL mode](https://mopria.org/mopria-escl-specification) | Formats in the test | Requested transfer |
| --- | --- | --- |
| `RGB24` | JPEG, BMP, TIFF | JPEG |
| `BlackAndWhite1` | JPEG, BMP, TIFF | TIFF |
| `RGB48` | JPEG, BMP, TIFF | TIFF |
| `Grayscale16` | JPEG, BMP, TIFF and a separate PNG profile | PNG |

The same tests exclude JPEG as the only option for black and white or RGB48.
They exclude a grayscale 16-bit profile that offers only BMP.
The [transfer checks](../crates/scanna/src/scanner/airscan/transfer.rs) compare decoded channels and bit depth before accepting the next page.

### Scanner controls

The [interaction test](../apps/scanna/src/desktop/workspace/tests/airscan.rs) opens **Color mode** at the minimum window size.
It chooses each 16-bit mode and restores the saved profile in a new workspace.
At 100%, 125%, 150% and 200%, the selected mode and **600 DPI** must fit inside the controls and their clips without an ellipsis.

The first run exposed clipping in a 106.5-point field on both systems.
The compact layout now reserves at least 115 points for color.
The [layout tests](../apps/scanna/src/desktop/layout/tests.rs) also distinguish **B&W dither** from **Color dither** beside **1200 DPI** at all four scales.

### Duplex capture and keyboard navigation

The [test scanner](../apps/scanna/tests/fixtures/airscan.rs) announces JPEG and TIFF for a 450 dpi grayscale duplex mode.
It expects a TIFF request and returns four faces together.
Each face carries a marker whose low byte distinguishes the original sample from a conversion through eight bits.

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) ran on a private Windows desktop and two private X11 layouts under WSL.
The frame review covered a light 880 by 580 window at 100%, a dark 1220 by 780 window at 100% and the same dark layout at 150%.
The scenario sent input events directly to Scanna.
Xvfb reported missing optional XF86 key symbols.
None of the tested commands used those keys.

| Input | Observation |
| --- | --- |
| `Ctrl+Shift+U`, then `Ctrl+N` | Both backs turn 180°. Each face retains its position, resolution and low bits. |
| `Page Down`, then `Alt+P` | The first back becomes the current page. The Page menu shows mnemonics and accelerators. |
| `O` or `Ctrl+2` | The selected back turns a half turn. |
| `Ctrl+R` | Only the selected back changes orientation. |
| `Ctrl+Z` after each edit | The original markers, page order and selection return. |

### Portable AirScan exports

Each ZIP supplied a desktop program in headless mode and a console program.
Each program contacted a separate loopback service for three two-face jobs at 300 dpi.
The service generated 84 by 50 pixel [PNG images](https://www.w3.org/TR/png-3/#table111) independently of Scanna.
It advertised JPEG alongside PNG and checked the format, color mode, resolution and duplex flag in the submitted XML.

| Job | Expected result |
| --- | --- |
| RGB48 | Retain sixteen bits for each red, green and blue sample. |
| Grayscale16 | Retain sixteen bits for each grayscale sample. |
| RGB48 with an eight-bit back | Stop at the second face, name the affected page and save both faces in a recovery TIFF. |

Each job requested two images and released the scanner once.
The third job had no page limit.
It exited with code 1 and left the pre-existing destination intact.
The first packaged run showed the same mismatch twice in the console.
The [structured error](../crates/scanna/src/scanner/airscan/error/airscan_mode_mismatch.rs) now carries the face number, requested mode, channel layout and depth.
The desktop and packaged clients reported the affected page and requested mode once.
The twelve exports and four original destinations matched their earlier copies byte for byte.
The recovery file contained the front at its original depth and the back at its delivered depth.

Pillow checked page count, dimensions, resolution, sample depth and side labels in all twelve TIFF files.
An independent libtiff reader compared all 235,200 channel samples with the source formula, reversing both coordinates for backs.
All samples matched.

The Windows SDK unpacked the unsigned MSIX without registration.
Its two programs matched the portable copies.
All 1,316 SHA-256 blocks across eleven entries matched the block map.

### Local checks for 0.2.47

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 666 | 649 |
| Console | 142 | 141 |
| Driver checks | 1 | 10 |
| Total | 809 | 800 |

Each passing case counts once per configuration.
The first reduced-depth fixture used a sample image that already held sixteen bits per channel.
An explicit eight-bit back made the test exercise the intended failure.
The corrected fixture, compact controls and error details received targeted checks.
The totals exclude repeated runs of the same cases.

Formatting, strict Clippy and public and private documentation passed on Rust 1.100.1.
All 49 direct dependencies with stable releases matched the latest stable versions in the refreshed index.
The provider `rustls-rustcrypto` remains at `0.1.0-pre.0`.
Wayland still depends on `quick-xml` 0.41 alongside 0.42.

macOS ARM64 passed cross-target Clippy only.
The loopback service cannot establish behavior on physical scanners.
Native macOS, physical printing, Wayland placement, live LM Studio and signed Windows deployment remain open.

## Local verification for 0.2.46

### Memory between manual scans

The [preview](../crates/scanna/src/document/page/preview.rs) keeps up to 960 pixels on the longer edge.
It reduces the image at its original depth, then keeps eight bits per channel.
A grayscale page does not need four channels in memory.
For previews larger than a thumbnail, Scanna keeps a lossless LZ4 block only if it saves space.
Crops of one page share the same data.
The full-resolution snapshot still supplies recognition and export.

Each run used a fresh console process, an empty profile and a multipage TIFF at 254 dpi.
Each page measured 960 by 960 pixels.
The first file contained 64 numbered RGB reports with 24 lines of repeated text and colored marks.
The other files contained random bytes generated by Python with a separate seed of `1081 + page_index` for each zero-based page.

1. Run `scanna-cli --headless --config profile.json scan --device <file-URI> --series 2 -o result.tiff`.
2. Wait for the first prompt to replace the page.
3. Record the process [working set](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) on Windows or [VmRSS](https://man7.org/linux/man-pages/man5/proc_pid_status.5.html) on Linux.
4. Send `q` followed by Enter to keep the completed pages.
5. Check every page against the source in an independent reader.

| Retained input | Windows 0.2.45 | Windows 0.2.46 | Ubuntu 0.2.45 | Ubuntu 0.2.46 |
| --- | ---: | ---: | ---: | ---: |
| 64 RGB reports | 237.5 MiB | 16.3 MiB | 239.4 MiB | 21.6 MiB |
| 24 grayscale noise pages | 97.3 MiB | 34.6 MiB | 97.0 MiB | 33.5 MiB |
| 16 RGB noise pages | 69.4 MiB | 54.1 MiB | 78.1 MiB | 61.2 MiB |

Each cell is one observation at the prompt.
These measurements exclude later export work and desktop textures.
Memory still grows with the number and detail of distinct pages.
See [navigation timings](#navigating-long-grayscale-documents) for new and cached thumbnails and the [conversion measurements](#grayscale-conversion-in-isolation) for packed previews.

Both versions used the same three files on Windows x64 and Ubuntu x64 under WSL.
Pillow compared all 104 output pages per version on Ubuntu with the original pixels, dimensions and resolution.
For each input, the four output files had identical SHA-256 digests.
The source hashes stayed unchanged.

### Page and thumbnail fidelity

The [preview tests](../crates/scanna/src/document/page/preview.rs) compare grayscale, color, alpha, Display P3 and 16-bit samples with the previous display conversion.
They cover padded buffers and the order of resizing and depth conversion.
They also make a temporary snapshot unreadable.
The full render fails as expected while the preview, rotated crop and thumbnail remain available.

The [file scanner test](../crates/scanna/tests/file_scanner.rs) puts the source column, row and face into the channels of a 16-bit RGB image.
At 254 dpi, the requested area begins at pixel (7, 9) and spans 59 by 51 pixels.
The book profile splits it into widths of 30 and 29 pixels.
The test calculates the expected coordinates after a clockwise turn and checks both halves of each face.
The reopened TIFF retains the low bits, groups and resolution.

### Navigating the page strip

The [page strip](../apps/scanna/src/desktop/layout/pages.rs) previously centered a tile together with its trailing gap.
It could request a position beyond the last page.
After a batch arrived, egui could also spring back toward the preceding frame's limit.
Navigation now uses the tile center and the current [viewport and content width](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/scroll-controls).
Only the automatic jump suppresses the spring.

The [interaction test](../apps/scanna/src/desktop/layout/pages/tests.rs) adds six pages, then two more.
It checks four consecutive frames at 100%, 125%, 150% and 200%.
The narrower test viewport can center page seven.
The wider one reaches the edge with page eight in view.
Both cases check the last page, a middle page, manual wheel input and the first page.

The isolated `--file-groups` scenario took four scans from a two-page file.
It captured the selected tile after six pages and again after eight.
Positions below are physical pixels from the left of the window.

| Window | Selected tile at the pause | Selected tile at completion | Parent and child centers |
| --- | ---: | ---: | ---: |
| Windows, dark, 1220 by 780 | 828 | 828 | 3 of 3 matched |
| X11, light, 880 by 580 | 488 | 488 | 3 of 3 matched |
| X11, dark, 1830 by 1170 at 150% | 1242 | 1242 | 3 of 3 matched |

All six main preview regions matched 0.2.45 pixel for pixel.
The repeated first face also had identical thumbnail pixels at both stops in each window.
On Windows the final tile moved from x = 678 in the older capture to x = 828.
Comparing the translated thumbnail patches found 120 RGB channel values differing by one level.
All changes followed the direction of egui's screen-space dithering.
At x = 828 the same face matched across versions.

### Packaged output

Both ZIP archives include the desktop and console programs.
Each console executable matched the one used for the memory measurements byte for byte.
The unsigned Windows MSIX matched the ZIP payload and the Windows SDK extraction.
All 1316 SHA-256 blocks matched across 11 entries.
The check did not register or install a package.

All four programs stopped a five-scan file series after four scans.
The series used the file groups, cleared them, assigned **Été 2026** and restored the source groups.
Pillow checked 192,576 pixels across 128 TIFF regions with and without saved groups.
It also checked the face tags, group order, absent group metadata on private copies and 254 dpi.
The input remained unchanged.

Each program also selected **Café** from a sample duplex file, turned the first page clockwise, cropped it and turned it back before recognition.
The visible page measured 1188 by 615 pixels.
Poppler found all 12 expected words in order in each of the four PDFs.
Each of the 48 word boxes overlapped printed ink.

### Local checks for 0.2.46

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 657 | 640 |
| Console | 141 | 140 |
| Driver checks | 1 | 10 |
| Total | 799 | 790 |

The totals count each passing case once per configuration.
The full run preceded the page strip fix.
The targeted pass covered 39 existing layout cases and one new interaction case on both hosts.
The first assertion assumed the entire harness width was available to the strip.
Accounting for the panel margins distinguished a centered tile from a tile at the end of the strip.
Only that case needed another run.

Formatting, strict Clippy and public and private documentation passed.
Rust 1.100.1 resolved all 49 direct dependencies with stable releases to their latest stable versions in the refreshed index.
Only `rustls-rustcrypto` required a prerelease at `0.1.0-pre.0`.
Wayland still brings in `quick-xml` 0.41 alongside Scanna's 0.42.

macOS ARM64 passed cross-target Clippy only.
These checks cover file acquisition, sample devices and isolated desktop sessions.
They leave physical equipment, native macOS, Wayland placement and signed Windows deployment open.

## Local verification for 0.2.45

### File groups during a series

The Ubuntu console read a two-page TIFF at 254 dpi with the groups **Original A** and **Original B**.
Each run saved the result with `--keep-tiff-groups` and reopened it with `scanna groups`.

| Input to the file scanner | 0.2.44 | 0.2.45 |
| --- | --- | --- |
| Full pages | Original A, Original B | Original A, Original B |
| Crop the first 5 by 5 mm of each page | Both names lost | Original A, Original B |
| Assign April on scan one and send `ungroup` before scan two | April, April, Original A, Original B | April, April, ungrouped, ungrouped |

The [library checks](../crates/scanna/tests/series.rs) round trip the three choices through a saved profile.
The [console checks](../apps/scanna/tests/commands/tiff_groups.rs) cover profile overrides, conflicting options, duplex regions and an early stop.

The [native scenario](../apps/scanna/examples/verify_desktop/file_groups.rs) scanned one TIFF four times with a 60-second countdown.
`Ctrl+Shift+J` opened **Group for next scans**.
The timer stayed paused after each change.
Enter advanced one scan.

| Capture | Action | First page | Second page |
| --- | --- | --- | --- |
| 1 | Start with **Use file groups** | Orders | April |
| 2 | Clear the checkbox with `Alt+F` and apply with `Alt+A` | Ungrouped | Ungrouped |
| 3 | Enter one name and apply | Café, Lyon | Café, Lyon |
| 4 | Restore **Use file groups** and apply | Orders | April |

All eight pages retained their expected groups.
Importing the TIFF never enabled sharing those names in a new file.

### File scanner layout

At 880 by 580 points the original panel showed **Delay** and **Scans** with their fields below the visible area.
Removing the redundant series heading on compact file sources brought both fields above the actions.
The [layout checks](../apps/scanna/src/desktop/layout/tests.rs) covered light and dark themes at 100%, 125%, 150% and 200%.

| Private display | Main window in points | Child in points | Largest center offset in three openings |
| --- | --- | --- | ---: |
| Ubuntu X11, light, 100% | 880 by 580 | 464 by 264 | 0 pixels |
| Ubuntu X11, dark, 150% | 1220 by 780 | 464 by 264 | 0 pixels |
| Windows, dark, 100% | 1220 by 780 | 464 by 264 | 0 pixels |

The sampled initials in the group, timing and action rows differed in vertical center by at most 0.34 points.
The lowest sampled text contrast was 7.09 to 1 in the light theme and 8.6 to 1 in the dark theme.
The wider frames preceded the compact spacing fix and the change to **Full page** for file sources.
The compact frame includes both changes.

### Portable group exports

Each of the four packaged programs scanned a synthetic duplex TIFF at 150 dpi.
The job split a 10 by 10 mm area on each side into two regions.
It stopped after four of five captures and kept 16 regions.
The input file stayed byte-identical.

| Capture | Group choice | Groups in reading order |
| --- | --- | --- |
| 1 | Default | Café, Café, April, April |
| 2 | `ungroup` | Four ungrouped regions |
| 3 | `group Été 2026` | Four regions in Été 2026 |
| 4 | `source` | Café, Café, April, April |

Pillow compared each region with its source pixels and checked the recorded side.
The two regions measured 30 by 59 and 29 by 59 pixels.
All 128 comparisons passed across the grouped and ordinary copies.
The ordinary copies contained no group tags.

The first 128 crops covered a white margin.
That check alone cannot detect an offset within the margin.

A second TIFF stored position and side in every pixel.
Both pages measured 96 by 72 pixels at 254 dpi.
Each pixel used the one-based column as red and the one-based row as green.
Blue was 51 for the front and 201 for the back.

The four programs repeated the group changes with `--scan-area 0.7,0.9,5.9,5.1 --book-spread`.
The physical area starts at zero-based column 7 and row 9.
The extra column of the odd width belongs to the left page.

| Region | Columns in the source, starting at zero | Rows in the source, starting at zero | Size in pixels |
| --- | --- | --- | --- |
| Left | 7 through 36 | 9 through 59 | 30 by 51 |
| Right | 37 through 65 | 9 through 59 | 29 by 51 |

Pillow verified all 96,288 pixel values in 64 regions against the coordinate formula.
Each directory retained the expected group, side and resolution.
The input TIFF remained byte-identical.

Each program also selected **Café**, turned the page 90 degrees, cropped it and turned it another 270 degrees before recognition.
MuPDF read the Windows files and Poppler inspected all eight PDFs.
All 96 expected word boxes contained ink.
The document number appeared once in each file.

| Image in the PDF | Extracted text |
| --- | --- |
| 1188 by 820 pixels | All 12 words and an extra hyphen |
| 1188 by 615 pixels | Exactly the 12 expected words |

The [sample scanner](../crates/scanna/src/scanner/sample.rs) prints a blue bar on the front to identify the side.
The bar covered 96.1% of the extra hyphen's bounding box.
Cropping out the mark removed the extra character.

### Local checks for 0.2.45

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 651 | 634 |
| Console | 141 | 140 |
| Driver checks | 1 | 10 |
| Total | 793 | 784 |

Each case counts once per configuration.
Formatting, strict Clippy and public and private documentation passed.
macOS ARM64 passed cross-target Clippy only.

Rust 1.100.1 resolved the latest stable versions of all 48 direct dependencies with stable releases in the refreshed index.
Only `rustls-rustcrypto` required a prerelease at `0.1.0-pre.0`.
The Wayland dependency still requires `quick-xml` 0.41 alongside Scanna's 0.42.

Both ZIP archives and the unsigned MSIX passed decompression and SHA-256 checks.
The Windows SDK unpacked the MSIX without installing or registering it.
All 1316 blocks matched across 11 entries.

The file scenario leaves physical devices, native macOS and Wayland placement unverified for this version.

## Local verification for 0.2.44

### Image histogram

[Open Scanline](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#desktop-and-host-modes) lists a histogram among its image tools.

Scanna previously counted colors for automatic adjustments without exposing the distribution.

The [library checks](../crates/scanna/src/document/processing/histogram/image_histogram.rs) measure a complete 16-bit ramp, primary colors, white paper behind transparency and a neighboring black crop.

A pure green 8-bit pixel contributes 182 to luma after rounding 255 times 183 divided by 256.

Each ramp level appeared exactly once in each channel after rotation.

The [command checks](../apps/scanna/tests/commands/histogram.rs) cover groups, reading order, final orientation and invalid input before the first record.

### Histogram interaction

The [offscreen checks](../apps/scanna/src/desktop/layout/histogram/tests.rs) covered pointer selection, channel changes, scaling, arrow keys, Home, End, page steps and AccessKit actions.

They also checked a stopped decoder, a delayed result for another area of identical size and changes during a crop drag.

Both window sizes kept all measured rows visible within one point at 100%, 125%, 150% and 200% in both themes.

Spoken output still needs a screen reader check.

The [native scenario](../apps/scanna/examples/verify_desktop/histogram.rs) used a 1024 by 512 pixel spread with 16-bit channels.

The first shortcut conflicted with **Pause timer**.

The final run opened **Tools > Histogram** with `Alt+T`, then `H`, switched to red, changed scale and inspected level 1.

With the child still open, the main window framed the spread and selected the next half.

Each half contained 262,144 pixels.

Every red sample in the left half was below 32,768 and every sample in the right half was at least 32,768.

Escape closed the window and `Ctrl+T` reopened it.

| Private display | Histogram size in points | Largest center spread in a row | Text contrast | Control outline contrast | Chart contrast | Offset on both openings |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Ubuntu X11, light, 100% | 500 by 370 | 1 point | 8.51 to 1 | 3.42 to 1 | 6.20 to 1 | 0 pixels |
| Ubuntu X11, dark, 150% | 632 by 460 | 0.34 points | 9.59 to 1 | 4.40 to 1 | 9.69 to 1 | 0 pixels |
| Windows, dark, 100% | 632 by 460 | 1 point | 9.59 to 1 | 4.17 to 1 | 9.69 to 1 | 0 pixels |

Measurements use the initials, figures and controls sampled in the red channel and right crop frames.

The compact window opened at its default size before the script resized it.

Separately drawn columns produced hairlines at the minimum width.

Across two 60-point strips inside the peaks, the largest color variation fell from 24 levels to zero on Ubuntu.

Windows varied by one level.

The frame checks cover Windows and X11 only.

### Live AirScan announcements

The original discovery loop indexed endpoints by URL and kept entries after a withdrawal.

The [discovery checks](../crates/scanna/src/scanner/airscan/discovery.rs) feed service events directly into the same handler used during browsing.

| Event | Expected list |
| --- | --- |
| Two names for the same endpoint | One device |
| One name changes its port | Both current addresses |
| The other name withdraws with different letter case | Only the new port |
| The remaining name advertises an invalid resource | Empty |
| Only IPv6 addresses are advertised for HTTP | A stable bracketed address or the host name for link-local scope |
| The HTTP service withdraws while HTTPS remains active | The secure endpoint with its advertised host name |

These cases use synthetic announcements in memory.

The [desktop checks](../apps/scanna/src/desktop/workspace/tests/airscan.rs) cover successive searches.

| Change | Desktop result |
| --- | --- |
| A returned device moves in the list and changes its name | Keep the device by ID, its source and the four-face limit. |
| A saved address stops advertising | Keep one entry for the saved address. |
| A search fails | Retain earlier results and the active request. |
| A device disappears | Clear the selection, sources and preview while keeping the completed page. |
| The first item is chosen explicitly | Start reading sources for that device. |
| A profile points to a missing scanner | Leave acquisition idle and preserve the source and crop areas when filing changes are saved. |

The offscreen selector used the minimum window at 150% and the sample scanner.

It requested the list of sources without contacting the network.

The packaged Ubuntu desktop opened a saved profile pointing to an absent endpoint with a different address still available.

The private X11 server had no access to the network.
The settings file stayed byte-identical.
The dark 1220 by 780 frame showed **No scanner selected** and the complete two-line notice.
Text and arrow centers were within half a pixel of the field center.
The notice measured 9.59 to 1 against the panel.
The field outline measured at least 3.54 to 1 on each side.

Physical multicast discovery and IPv6 transport need hardware checks.

### Packaged histogram records

The portable checks created a grayscale PNG containing every possible 16-bit level once.

The first input belonged to another group.

The second input was a back in the selected group.

The first command measured both halves of the selected image.

The next command turned the original clockwise before framing the left half, then made the resulting crop landscape.

Independent counts used the original column for each half and the original bottom 128 rows for the rotated crop.

Each program returned 786,432 matching bin counts and 48 matching statistics across the three records.

The source digest stayed unchanged.

### Packaged PDF output

Both portable builds include the desktop and console programs.

Each program saved a two-page file with 874 by 820 pixel images and a rotated crop returned to reading orientation at 1188 by 820 pixels.

MuPDF on Windows and Poppler on Ubuntu extracted the expected text on each page.

MuPDF found ink inside all 144 word boxes across the eight PDFs.
The document number appeared once on each page.

### Local checks for 0.2.44

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 644 | 627 |
| Console | 139 | 138 |
| Driver checks | 1 | 10 |
| Total | 784 | 775 |

Each passing case counts once per configuration.
Only affected and pending cases ran after repairs.
The scanner selector checks add three distinct desktop cases on each host.

Formatting, strict Clippy and public and private documentation passed.
macOS ARM64 passed cross-target Clippy only.

The histogram frames preceded the dependency refresh and scanner selection fixes.
The packaged offline frame and portable output checks used the final binaries.

Rust 1.100.1 resolved 48 direct dependencies at the latest stable versions in the refreshed index.
The remaining dependency, `rustls-rustcrypto`, offered only `0.1.0-pre.0`.
Scanna uses `quick-xml` 0.42.0 directly.
The Wayland scanner still requires the 0.41 series.

Both ZIP archives and the unsigned MSIX passed decompression and SHA-256 checks.
The Windows SDK unpacked the MSIX.
All 1314 blocks matched across 11 entries.
No installation or registration took place.

## Local verification for 0.2.43

### Choosing portrait or landscape

[ScanPro](https://github.com/mica-alex/ScanPro#scanpro) offers a one-click direction change on a page.
Scanna 0.2.42 rejected `--rotate portrait` and created no file.
A relative turn in a mixed selection changes both orientations.

The [page checks](../crates/scanna/src/document/page/page_orientation.rs) cover unequal horizontal and vertical resolution, custom paper, square pages and missing page numbers.
A mixed selection changed two sources on the first request and none on the second.
The active area determined which pages to turn.
Group names, sides, focus and area order survived the change.

The first desktop version always turned clockwise.
A portrait page returned to landscape with its text upside down.
Pairing the two directions within each half turn restored the original reading direction.
From each of four starting turns, both crops recovered their exact coordinates and decoded pixels.

The [command checks](../apps/scanna/tests/commands/page_rotation.rs) compare pixels before and after splitting a book spread.
The two processed copies matched the two 820 by 660 pixel pages in the final TIFF.
Overlapping lists, missing pages and invalid targets preserved the existing document and emitted no partial reading.

### Preview controls and keyboard focus

The [interaction check](../apps/scanna/src/desktop/layout/menu/interaction.rs) used a group containing portrait, landscape and square pages.
One page outside the group remained unchanged.
Clicks, menu mnemonics and both accelerators changed one page each.
Choosing the same direction again added no undo step.
One Undo recovered the original group.
Arrow keys moved between the choices.
The focused tab kept focus when the scanner bed hid the choices and when they reappeared.

The [alignment checks](../apps/scanna/src/desktop/layout/tests.rs) initially measured the preview heading three points below the capture tabs.
The shared field height brought the headings within one point at 100%, 125%, 150% and 200% in both themes.
All fourteen **Page** targets remained visible in the minimum window.
The shortcut column retained its 40 point gap.

The [native scenario](../apps/scanna/examples/verify_desktop/orientation.rs) captured two sample pages in a manual series.
It turned the second page, marked both and used the Page menu to set portrait.
After undo it switched to landscape, then undid the change and exported two portrait pages.
MuPDF found an 820 by 1320 pixel image on each 393.6 by 633.6 point sheet.

| Private display | Preview row center spread in points | Lowest sampled text contrast | Lowest sampled radio edge contrast | Export center offset in physical pixels |
| --- | ---: | ---: | ---: | ---: |
| Ubuntu X11, 880 by 580, light, 100% | 1.00 | 6.20 to 1 | 3.15 to 1 | 0 |
| Ubuntu X11, 1220 by 780, dark, 150% | 0.33 | 9.69 to 1 | 4.93 to 1 | 0.5 |
| Windows, 1220 by 780, dark, 100% | 1.00 | 9.69 to 1 | 4.80 to 1 | 0 |

Measurements use the initial capitals and both empty radio outlines in the mixed selection.
The compact frame predates the change to rotation direction.
The two wide runs additionally compared both landscape previews after the correction.
These measurements do not establish window placement on Wayland or macOS.

### Searchable output after a direction change

Both programs in each portable archive processed the sample and a copy turned left.
One path used `--page-rotate 1-2=landscape` before cropping and applied the text review.
Another used `--rotate landscape` on the two final crops.
Both paths produced two 1188 by 820 pixel images with the same four lines on each page.
A portrait and landscape round trip restored the full 1320 by 820 pixel image.

MuPDF on Windows and Poppler on Ubuntu extracted all twelve expected words per page, including `42871`.
Across twelve PDFs, all 240 word boxes stayed inside the page and overlapped ink at 144 DPI.
These documents used the bundled reader.
The Windows OCR package registration test was not repeated.

### Local checks for 0.2.43

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 628 | 611 |
| Console | 137 | 136 |
| Driver checks | 1 | 10 |
| Total | 766 | 757 |

Each passing case counts once per configuration.
Only affected and pending cases ran after repairs.
Formatting, strict Clippy and public and private documentation passed.
macOS ARM64 passed cross-target Clippy only.
Rust 1.100.1 resolved no newer compatible packages.
All 48 stable direct dependencies matched the refreshed index alongside `rustls-rustcrypto` 0.1.0-pre.0.

Both ZIP archives and the unsigned MSIX passed decompression and SHA-256 checks.
The Windows SDK unpacked the MSIX.
All 1306 blocks matched across 11 entries.
No installation or registration took place.

## Local verification for 0.2.42

### Page copies during capture

The Ubuntu console scanned two sample book spreads in a manual flatbed series.
The operator input stream stayed open until the first prompt.
Both runs used a directory containing an existing `Scan 0001/Page 0001.png`.

| Version and option | Images before the second capture | Images after the series | PDF pages |
| --- | ---: | ---: | ---: |
| 0.2.41 with `--also png` | 0 | 4 | 4 |
| 0.2.42 with `--page-folder` | 2 | 4 | 4 |

The first two images in `Scan 0002` retained their SHA-256 digests through the second capture.
Each PNG measured 660 by 820 pixels.
Poppler counted four pages in the final PDF.
The original file kept its contents.
The additional formats requested with `--also` still belong to the finished groups.

The [streaming checks](../crates/scanna/tests/streaming.rs) read the first saved crop while the sample feeder was delivering its third side.
All eight TIFF files matched the corresponding 200 by 125 pixel areas after duplex rotation.
They retained the recorded sides and resolution and omitted the private group name.
A failed second crop left the first file intact.
The Unix check refused a symbolic link substituted for the session folder.

The [console checks](../apps/scanna/tests/commands/page_copies.rs) reopened four 820 by 660 pixel images after a 90 degree turn.
Two duplex batches produced four ordered TIFF files and two separate PDFs.
Moving the copy folder during a pause stopped the series with an error.
The first image survived and the two captured pages went to a recovery PDF.
The original PDF retained its contents.
Incompatible requests left all password bytes unread and started no transfer.

### Page copy window

The [native scenario](../apps/scanna/examples/verify_desktop/page_copies.rs) opened **File** with `Alt+F` and chose **Scan with page copies** with `C`.
It selected TIFF with `Alt+I` and a series with `Alt+S`.
Enter alone left the window open.
`Ctrl+Enter` started the series.
Each pause had a readable 1320 by 820 pixel TIFF and a list of the paths saved so far.
The next ordinary scan added a third document page and left both TIFF files alone.
`Ctrl+Shift+Y` reopened the folder window and Escape closed it.

The [offscreen checks](../apps/scanna/src/desktop/layout/files/browser/copy_tests.rs) covered the flatbed and feeder at 500 by 370 and 760 by 494 points.
Both themes ran at 100, 125, 150 and 200 percent.
A change to the capture limit or document format required another review.
The [failure case](../apps/scanna/src/desktop/workspace/tests/series.rs) retained both areas and canceled the timer and automatic export.

| Private display | Scale | Appearance | Largest center difference | Lowest sampled contrast |
| --- | ---: | --- | ---: | ---: |
| Windows x64 | 100% | Dark | 0 pixels | 8.60 to 1 |
| Ubuntu x64 under WSL with Xvfb | 100% | Light | 0 pixels | 6.09 to 1 |
| Ubuntu x64 under WSL with Xvfb | 150% | Dark | 0.5 pixels | 8.60 to 1 |

Each run compared three initial window centers with the invoking window.
The sampled capital letters aligned within the options, privacy and action rows.
All keyboard events came from the scenario on private displays.

### Window placement on Wayland

The compact [page copy scenario](../apps/scanna/examples/verify_desktop/page_copies.rs) ran under Weston 13.0.0 on a private 1600 by 1000 headless output at scale 1.
The application reported that positions were unavailable on all three openings.
The [Weston scene graph](https://wayland.pages.freedesktop.org/weston/toc/libweston/log.html) provided the actual bounds of the top-level surfaces for the scenario process.
The main window occupied 880 by 580 pixels with its center at (783, 540).
Positive offsets are rightward and downward.

| Opening | Child center in pixels | Horizontal offset | Vertical offset | Matching samples |
| --- | --- | ---: | ---: | ---: |
| Scan with page copies from File | (557, 496) | -226 | -44 | 15 |
| Operation details | (913, 687) | +130 | +147 | 7 |
| Scan with page copies from the shortcut | (726, 453) | -57 | -87 | 4 |

All three openings failed the two-pixel centering criterion.
The scan, file list, keyboard actions and window closing succeeded.
These offsets describe one session of the Weston desktop shell.
They cannot predict placement on other compositors or later openings.
The [winit position API](https://docs.rs/winit/0.30.13/winit/window/struct.Window.html#method.set_outer_position) does not support absolute positioning on Wayland.

To reproduce the measurement, use a temporary runtime directory accessible only to the test account.
Enable the debug protocol only on the private headless compositor.
Run the isolated scenario and sample `weston-debug scene-graph` on that same socket.
Keep only the scenario process and compare the center of each child with its owner in the same sample.
A successful scenario with missing window coordinates provides no centering evidence.

### Local checks and packages

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 620 | 603 |
| Console | 135 | 134 |
| Driver checks | 1 | 10 |
| Total | 756 | 747 |

Each passing case counts once per configuration.
One fixture needed a valid automatic output directory before a transfer could start.
Another could write to a pipe after the rejected command had already exited.
The revised fixture supplies the bytes before launch and verifies that the complete input remains available after exit.
Only affected and pending cases resumed.
Strict Clippy, formatting and public and private documentation passed.
macOS ARM64 passed cross-target Clippy only.
Rust 1.100.1 resolved no newer compatible packages.
All 48 stable direct dependencies matched the refreshed index alongside `rustls-rustcrypto` 0.1.0-pre.0.

Both ZIP archives passed decompression and SHA-256 checks.
The four extracted binaries kept the existing file and wrote a numbered PDF with a 1245 by 125 pixel image.
MuPDF and Poppler recovered the expected text and both 874 by 820 pixel images from the searchable PDFs.
The Windows SDK unpacked the unsigned MSIX.
All 1306 SHA-256 blocks matched across 11 entries.
This check installed and registered no packages.

## Local verification for 0.2.41

### Changes during a series

A manual two-page scan on Ubuntu used a destination with mode `0640`.
After the first side, a second writer changed the contents and restored the original length and modification time.
The packaged console received Enter only after the external write.

| Version | Exit code | Original path | Completed pages |
| --- | ---: | --- | --- |
| 0.2.40 | 0 | The scan overwrote the edit and changed the mode to `0600`. | Both pages went to the original path. |
| 0.2.41 | 1 | The external bytes and mode `0640` remained intact. | Poppler counted two pages in `Series.recovered-1.pdf`. |

The [library tests](../crates/scanna/tests/destinations.rs) check a missing file, an empty file, deletion and edits with unchanged timestamps.
Two simultaneous writers kept the original and took separate numbered names.
The Unix check covered permission changes, successful replacement and refusal to replace a symbolic link.
The final fingerprint comparison and the rename are separate operations.
Only exclusive creation and numbered output avoid replacement altogether.

The [manual series test](../apps/scanna/tests/commands/progress.rs) requires the prompt and the first progress message before the second side.
Either thread can write its line first.
The [console recovery checks](../apps/scanna/tests/commands/recovery.rs) verify the reported path, a password-protected copy and incompatible options.

### Existing file choices

The [native scenario](../apps/scanna/examples/verify_desktop/save_conflict.rs) scanned two sample pages.
The folder contained `Scanna.pdf` and `Scanna (2).pdf`.

- Repeated Enter left the review open without saving.
- `Alt+K` saved both pages to `Scanna (3).pdf` and reported that path.
- `Alt+R` rejected a change made during review and left the two pages open.
- A fresh review allowed replacement of the unchanged file.
- The scenario reopened the replacement and the numbered copy with lopdf.

The [offscreen checks](../apps/scanna/src/desktop/layout/files/browser/group_tests.rs) covered both appearances at 100, 125, 150 and 200 percent.
The TIFF notice, replacement actions and both accelerators stayed visible at 500 by 370 and 760 by 494 points.

| Private display | Scale | Appearance | Largest center difference | Lowest sampled contrast |
| --- | ---: | --- | ---: | ---: |
| Windows x64 | 100% | Dark | 0 pixels | 8.60 to 1 |
| Ubuntu x64 under WSL with Xvfb | 100% | Light | 0 pixels | 7.09 to 1 |
| Ubuntu x64 under WSL with Xvfb | 150% | Dark | 0.5 pixels | 8.60 to 1 |

Each run compared four initial window centers with the invoking window.
The initial capitals of the file name, notice and action labels aligned within their respective rows.
Whole word bounds differed by up to two points in the file name row because of descenders.
No verification window ran on the interactive desktop.

### Local checks and packages

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 611 | 593 |
| Console | 131 | 130 |
| Driver checks | 1 | 10 |
| Total | 743 | 733 |

The totals count each passing case once per configuration.
Checks resumed after adding missing environment bindings and correcting the ordering assumption in the manual series fixture.
Formatting, strict Clippy and public and private documentation passed.
macOS ARM64 passed cross-target Clippy only.
Rust 1.100.1 resolved no newer compatible packages.
All 48 stable direct dependencies matched the refreshed index alongside `rustls-rustcrypto` 0.1.0-pre.0.

Both ZIP archives passed decompression and SHA-256 checks.
The four extracted binaries preserved the original and wrote a numbered PDF with a 1245 by 125 pixel image.
MuPDF and Poppler recovered the expected text and two 874 by 820 pixel images from each searchable PDF.
The Windows SDK unpacked the unsigned MSIX.
All 1307 SHA-256 blocks matched across 11 entries.
No package was registered for this verification.

## Local verification for 0.2.40

Windows x64 used a private desktop and disconnected standard input.
Ubuntu x64 under WSL used headless processes and a private Xvfb server for native frames.
macOS ARM64 passed cross-target Clippy only.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 603 | 584 |
| Console | 129 | 128 |
| Driver checks | 1 | 10 |
| Total | 733 | 722 |

The counts include each passing case once per configuration.
After a failure, the local runs resumed with the affected cases and the remaining checks.
The Windows fixtures use the native path separator and a missing executable with a valid extension to distinguish validation from a post-save failure.

Formatting, strict Clippy and the public and private documentation checks passed.
Rust 1.100.1 resolved no newer compatible packages.
The refreshed index matched all 48 stable direct dependencies and the available `rustls-rustcrypto` prerelease.

### Grouped export reports

A [three-page series](../apps/scanna/examples/verify_desktop/batch_report.rs) kept its first page ungrouped.
Scripted keyboard events changed the next group to Travel and then South.
The first destination contained a preexisting PDF and a regular file named South.

| Stage | Expected and observed result |
| --- | --- |
| First attempt | The report listed `Scanna/Scan 02.pdf` and `Travel/Scan 01.pdf` in order. |
| Blocked group | The failed destination was `South/Scan 01.pdf`. The two existing files kept their original bytes. |
| Retry in a fresh folder | All three groups received a separate `Scan 01.pdf`. |
| Independent read | The scenario reopened all five PDFs with lopdf and found one page in each. |

The [library checks](../crates/scanna/tests/workflow.rs) include interleaved groups, page limits, duplicate formats, a contact sheet and a missing program.
The [console recovery check](../apps/scanna/tests/commands/recovery.rs) opened a protected first group and the full two-page recovery PDF with the original password.
Both rejected a different password.

The packaged converter in 0.2.39 left three files on disk without reporting their names when a later folder was blocked.
In 0.2.40 the same conversion reported the PDF, PNG and contact sheet once each on standard error, followed by the failed destination.
The exit code remained 1 and standard output remained empty.

### File list navigation

The [offscreen interaction check](../apps/scanna/src/desktop/layout/chrome/tests.rs) clicked a row, navigated 240 paths and inspected both copy commands without writing to the system clipboard.
An initial End key press scrolled past the last full viewport and triggered a rebound.
The report, file browser and group finder now bound the offset to the available content.

The native scenarios exercised the output settings, nested folder window and operation report.
Each run compared eight child windows to their actual parents.
The contrast samples cover filenames, folders, shortcuts, links and the failed destination label.

| Display | Largest center difference | Lowest sampled contrast |
| --- | ---: | ---: |
| Windows dark at 100% | 0 px | 7.99 to 1 |
| X11 light at 100% | 0 px | 6.91 to 1 |
| X11 dark at 150% | 0.5 px | 7.99 to 1 |

The difference between the vertical centers of the visible ink in paired labels was at most 1.5 logical points.
Screen reader speech and Wayland placement remain unverified.

### Distribution checks

The Windows SDK extracted the unsigned MSIX.
All 1,302 SHA-256 blocks matched the eleven entries in its block map.
The package was never registered.

All three archives passed decompression and SHA-256 checks.
The two portable builds contained the current manual, MIT license and both notices.
The local workflow check passed without starting a hosted job.

Each of the four packaged executables produced a two-page searchable PDF and a 1245 × 125 host PNG from a sample source.
MuPDF on Windows and Poppler on Ubuntu found the same four printed lines and one 874 × 820 image on each 419.52 × 393.60 point PDF page.
The partial conversion on each host preserved the 1560 × 495 input dimensions in the PDF and PNG and produced a 308 × 163 contact sheet.

## Local verification for 0.2.39

The release checks ran locally with Rust 1.100.1.
Windows ran on a private desktop with no keyboard input from the operator.
Ubuntu under WSL ran without an inherited display or Wayland socket.
The native profile scenario used a private Xvfb display.
Formatting, Clippy and the public and private documentation checks passed.
The macOS ARM64 check covered cross-target Clippy only.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 594 | 575 |
| Console | 128 | 127 |
| Driver checks | 1 | 10 |
| Total | 723 | 712 |

The initial pointer test looked for **Automatic** without the shortcut included in the accessible name.
The revised test checks the full platform label.
Each total counts the corrected case once and includes the remaining checks after resuming the run.
The [console tests](../apps/scanna/tests/commands/ocr_languages.rs) cover language discovery, collision refusal and the Windows package requirement.
The Windows check of the portable reader verified that an unsuccessful strict export left no PDF.

### Windows recognition with package identity

The [Windows packaging API](https://learn.microsoft.com/en-us/windows/win32/api/appxpackaging/nf-appxpackaging-iappxfactory-createpackagewriter) created an unsigned console package.
The Windows SDK extracted it and validated a test copy with a unique package name and console alias.
A single temporary development registration ran the console on a private desktop.
The registration script removed that package in its cleanup block.
The subsequent query returned zero registrations for the test identity and no remaining alias.
No certificate or system setting changed.

The [Windows language query](../crates/scanna/src/document/ocr/windows.rs) returned `en-US` and `fr-FR`.
The strict system reader exported one searchable PDF for each synthetic page.
MuPDF recovered the five English words and the six French words in order.
Each word overlapped the corresponding rectangle in the JSON reading.
An explicit request for the missing `ja-JP` reader reported the tag and the language query.
The portable console reported `package_required`.
This establishes packaged console recognition on this host.
Signed installation and the registered desktop remain unverified.

### Reader menu and language selection

The [native scenario](../apps/scanna/examples/verify_desktop/recognition.rs) used a light 880 × 580 parent at 100% and a dark 1220 × 780 parent at 150%.
The profile window opened within half a physical pixel of the parent center.
The first run showed that Escape could close the entire window while a list was open.
The [shortcut guard](../apps/scanna/src/desktop/layout/mod.rs) now checks the viewport's open list before the drawing pass reaches its controls.
The next run closed the list first and kept the profile window available.
The final captures show six complete choices and four shortcut labels above the footer.
The lowest sampled shortcut contrast was 6.52 to 1 in the light theme and 5.74 to 1 in the dark theme.
The vertical centers of the reader and language text differed from their respective labels by at most 0.34 logical points.

The [interaction checks](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) selected French from a simulated system catalog and restored the default.
They also checked a manual language entry and the fallback message for a portable Windows profile.
The profile window remained independent throughout the scripted keyboard sequence.
Spoken screen reader output remains unverified.

### Windows and Linux distributions

The SDK extracted the final unsigned MSIX with both executables.
All 1,304 SHA-256 blocks matched the eleven entries in its block map.
All seven portable files matched the corresponding files in the Windows ZIP.
The two application entries keep the console alias separate from the desktop entry.
The release archive itself was never registered.

All three archives passed decompression and SHA-256 checks.
The Windows and Linux ZIP archives contained matching executable digests, the manual, the MIT license and both notices.
Both executables in each ZIP ran headless and reported the expected system reader status.
Each produced an 874 × 820 image for each of two simulated duplex faces and a 1245 × 125 host PNG.
MuPDF on Windows and Poppler on Ubuntu found the same four printed lines on each 419.52 × 393.60 point PDF page.
The local workflow check passed without starting a hosted job.
The dependency check found 48 current stable direct libraries.
The selected `rustls-rustcrypto` version was the available `0.1.0-pre.0` prerelease.
The direct Windows dependency uses `quick-xml` 0.42.0.
The dependency of `wayland-scanner` remains on the compatible 0.41.0 release.

## Local verification for 0.2.38

Windows ran on a private desktop with standard input disconnected.
Ubuntu under WSL used the same grouped checks with the display names and inherited Wayland socket removed.
The desktop scenario ran separately on a private Xvfb server.
Counts below cover the initial grouped runs.
After detecting a recognition error in the portable output, the targeted run covered 15 recognition and correction cases on each platform.
Three were new cases.
The desktop and driver runs remained unchanged.
Formatting, Clippy and the public and private documentation checks passed.
The macOS ARM64 check covered cross-target Clippy only.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 583 | 567 |
| Console | 125 | 125 |
| Driver checks | 1 | 10 |
| Total | 709 | 702 |

### Independent scan dimensions

The [geometry tests](../crates/scanna/src/scanner/acquisition/area/tests.rs) covered different horizontal and vertical resolutions, fractional offsets and unknown limits.
An open dimension survives profile storage as `"max"`.
A numeric overflow cannot select the source edge.
The [TIFF test](../crates/scanna/tests/file_scanner.rs) subtracted the same 10 pixel offset from pages of 120, 110 and 30 columns.
It verified the first and last column of each result.

The [command checks](../apps/scanna/tests/commands/scan_area.rs) compared each scan with the corresponding region in the original sample.
A 600 column scan followed by an output height of 410 pixels produced a 300 × 410 image.
The console and host preserved profile settings when changing one dimension.
Oversized requests and invalid units left the existing destination untouched.

| Backend | Evidence |
| --- | --- |
| [SANE](https://sane-project.gitlab.io/standard/api.html) | The [test driver](../apps/scanna/tests/sane.rs) used a 182.5 mm maximum with 0.5 mm increments. The two scans at 254 DPI matched 500 × 1750 and 1800 × 250 pixels within one pixel. |
| [WIA](https://learn.microsoft.com/en-us/windows-hardware/drivers/image/wia-ips-xextent) | [Windows unit checks](../crates/scanna/src/scanner/wia/transfer/settings.rs) exercised stepped and discrete extents after subtracting the origin. A device is still needed for readback. |
| [Image Capture](https://developer.apple.com/documentation/imagecapturecore/icscannerfunctionalunit/physicalsize) | The [adapter](../crates/scanna/src/scanner/image_capture/unit.rs) subtracts the offset in the selected measurement unit. Native checks remain open. |
| [AirScan](../crates/scanna/src/scanner/airscan/capabilities/tests.rs) | A simulated capability document with dimensions of 600 × 300 gave 450 × 225 after offsets of 150 and 75 in protocol units. An unreported maximum prevented an open request on that axis only. |

### Scan area controls

The [offscreen checks](../apps/scanna/src/desktop/layout/peripherals/scan/area/tests.rs) toggled both limits by pointer and keyboard.
Opening the editor again and clearing **Max** restored the original A6 height of 105 mm.
Cancelling kept the automatic setting for the next series.
The controls fitted the minimum height in both themes at 100%, 125%, 150% and 200%.

The [native scenario](../apps/scanna/examples/verify_desktop/scan_area.rs) captured two 874 × 620 pages, then extended the next scan to 874 × 820 with `Alt+H`.
The first frames showed the left **Max** caption crowding the next heading.
Reopening the window also reset the manual height to 75 mm.
The corrected frames showed 105 mm and a 1320 × 620 scan estimate after enabling the maximum width with `Alt+W` and restoring the fixed height with `Alt+H`.

| Rendered measurement | Light at 100% | Dark at 150% |
| --- | ---: | ---: |
| Largest center difference across four openings | 0 px | 0.5 px |
| Clear pixels between the first Max and Height | 29 | 43 |
| Max caption contrast | 16.21:1 | 13.33:1 |
| Edge value and result contrast | 8.51:1 | 9.59:1 |

### Recognition of solid marks

The first Windows archive produced an extra letter on each face.
The PDF boxes overlapped the solid face markers below the printed text.
After the 75 pixel left offset, the first marker spans columns 45 through 120 and rows 656 through 675.
The first predicted letter covered columns 41 through 124 and rows 646 through 685.

The [recognition check](../crates/scanna/src/document/ocr/signal.rs) rejects an isolated ASCII letter prediction over fully enclosed, solid horizontal bars in the model input.
It keeps narrow stems, letter shapes, clipped boundaries, nonuniform edges, digits, punctuation and non-Latin characters.
On Windows the final PDF images had the same decoded SHA-256 values as the originals.
All 12 printed words retained their original coordinates on both faces.
The [duplex regression](../crates/scanna/tests/recognition.rs) compares the entire text from both faces with the four printed lines.
These checks cover the bundled model path.
System OCR and external readers have their own results.

### Packaged output with one open dimension

Both portable archives passed ZIP integrity, SHA-256, license and notice checks.
The two programs from each archive ran with `--headless`.
Each acquired both faces of one sample sheet at 150 DPI with `--scan-area 12.7,0,a6-landscape --scan-height max --ocr`.
MuPDF on Windows and Poppler on Ubuntu found two 874 × 820 images on 419.52 × 393.60 point pages and extracted exactly the four printed lines on each page.
The host command with the same offset, `--scan-width max` and `--scan-height 125px` produced a 1245 × 125 PNG in all four cases.

## Local verification for 0.2.37

Windows ran on a private desktop with standard input disconnected.
Ubuntu under WSL ran without X11, Wayland or the inherited Wayland socket during the grouped checks.
Neither runner requested native windows.
Formatting, Clippy and the public and private documentation checks passed.
The macOS ARM64 check covered cross-target Clippy only.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 572 | 557 |
| Console | 122 | 122 |
| Driver checks | 1 | 8 |
| Total | 695 | 687 |

### Physical scan area

The [sample scanner](../crates/scanna/tests/sample.rs) read a landscape A6 rectangle starting 12.7 mm from the left and 6.35 mm from the top.
The preview at 96 DPI returned 559 × 397 pixels at (48, 24).
The scan at 300 DPI returned 1748 × 1240 pixels at (150, 75).
The sample rejected the taller portrait sheet before acquisition.
Physical devices still need separate checks of their limits and rounding.

The [command checks](../apps/scanna/tests/commands/scan_area.rs) kept the same scan area across a group change.
Every pixel in the two TIFF pages matched the corresponding rectangle of the full scan.
The host returned the same 271 × 125 PNG as the console at 96 DPI.
An override left the saved profile intact.
Invalid bounds preserved the existing PDF.

The [offscreen editor checks](../apps/scanna/src/desktop/layout/peripherals/scan/area/tests.rs) covered typing, clicking, applying, cancelling and changing the source during an edit.
Editing only the width in pixels preserved the exact 105 mm height.
Tests checked row alignment in both themes at heights of 370 and 430 points at 100%, 125%, 150% and 200%.

The [native scenario](../apps/scanna/examples/verify_desktop/scan_area.rs) used a private Xvfb display under WSL.
It opened **Scan area** with `Alt+S` followed by `E`.
An early capture showed focus one row below the selection after a single arrow move.
After correcting the extra move, the focused row and the selected sheet both showed A6.
The editor disabled **Apply** until `Alt+L` switched to landscape.
Reopening with `Ctrl+Shift+C` and cancelling a change kept both pages of a manual series at 874 × 620 pixels and 150 DPI.

| Rendered frame | Light at 100% | Dark at 150% |
| --- | ---: | ---: |
| Main window in physical pixels | 880 × 580 | 1830 × 1170 |
| Area window in physical pixels | 500 × 430 | 750 × 645 |
| Largest center difference across two openings | 0 px | 0.5 px |
| Selected sheet contrast | 12.42:1 | 7.99:1 |
| Field value contrast | 14.96:1 | 10.74:1 |
| Pixel dimensions contrast | 8.51:1 | 9.59:1 |
| Invalid area text contrast | 6.91:1 | 8.51:1 |

### Packaged scan output

Both portable archives passed ZIP integrity, SHA-256, license and notice checks.
The console and desktop programs in each archive ran with `--headless`.
Each scanned two sample duplex faces with `--dpi 150 --scan-area 12.7,0,a6-landscape --ocr`.
MuPDF on Windows and Poppler on Ubuntu found two images of 874 × 620 pixels on pages measuring 419.52 × 297.60 points.
Text extraction returned `42871` on both pages in each file.
The host command with `--dpi 96 --scan-area 7,9,271,125px` produced a 271 × 125 PNG in all four cases.

## Local verification for 0.2.36

Windows checks ran with disconnected input on a private desktop.
The Ubuntu runner used WSL with the display variables and Wayland socket removed.
These counts include each passing case once per configuration.
The first thumbnail assertion looked for a mesh where egui painted a textured rectangle.
The Windows runner repeated only the corrected case before continuing with the remaining tests.
Formatting, Clippy and public and private documentation checks passed.
The macOS ARM64 check covered cross-target Clippy only.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 559 | 544 |
| Console | 118 | 118 |
| Driver checks | 1 | 8 |
| Total | 678 | 670 |

### Manual turns on mixed pages

The [library checks](../crates/scanna/src/document/selection/page_turn.rs) compared the pixels of both areas of a spread after each turn.
They checked asymmetric resolution, paper dimensions, sheet side, group membership and page focus.
A missing final page left every source untouched.

The [command checks](../apps/scanna/tests/commands/page_rotation.rs) covered four inputs, three grouped pages and two crops on a turned page.
The four output TIFF images matched the expected pixels in their new order.
A recognition review changed `42871` to `90210` on a rotated crop.
Reopening the searchable PDF recovered only the corrected number.
An invalid angle, missing page or conflicting rotation left the previous file intact and produced no partial text.

The [menu checks](../apps/scanna/src/desktop/layout/menu/interaction.rs) turned a noncontiguous group by click, mnemonic and accelerator.
Each undo restored the pages and selection.
The [tile checks](../apps/scanna/src/desktop/layout/pages/tests.rs) covered light and dark themes at 100%, 125%, 150% and 200%.
They measured preview proportions and caption positions with a long group name, two areas and recorded sides.

The [native scenario](../apps/scanna/examples/verify_desktop/airscan.rs) used a private Xvfb server and a simulated four-face feeder.
It exercised `Page Down`, `Alt+P` followed by `O`, `Ctrl+2`, `Ctrl+R` and undo.
Each undo restored all four faces and the first back kept focus.
The compact **Page** menu left 10 pixels below its frame.
The following measurements use the visible ink of both caption lines and the selected portrait preview.

| Layout | Scale | Portrait preview | Largest vertical offset | Minimum caption contrast |
| --- | ---: | ---: | ---: | ---: |
| Light at 880 by 580 points | 100% | 20 by 32 px | 0 px | 6.52:1 |
| Dark at 1220 by 780 points | 150% | 30 by 48 px | 1 px | 5.74:1 |

Both extracted programs on each system converted four copies of the [sample](../crates/scanna/assets/sample.png) in headless mode.
They applied clockwise turns of 90, 180 and 270 degrees to pages 2, 3 and 4 and kept the lower half of page 4.
Automatic orientation and searchable text were enabled.
MuPDF on Windows and Poppler on Ubuntu found `42871` on all four pages.
The readers recovered images of 1320 by 820, 820 by 1320, 1320 by 820 and 820 by 660 pixels in order.
The center of the recognized number differed from its predicted position by less than 0.1% of the page size on each axis.

Both portable archives passed ZIP integrity and SHA-256 checks.
The extracted binaries matched their manifest sizes and hashes.
Each archive contained the manual, MIT license, font license and recognition notice.
Physical duplex feeding and native macOS behavior remain unverified for this change.

## Local verification for 0.2.35

The local runners used a private Windows desktop with disconnected input and Ubuntu under WSL with display access disabled.
Neither runner started native window scenarios.
Formatting, Clippy and the public and private documentation checks passed.
The macOS ARM64 result covers cross-target Clippy only.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 550 | 535 |
| Console | 114 | 114 |
| Driver checks | 1 | 8 |
| Total | 665 | 657 |

### AirScan modes and feeder images

The [mode tests](../crates/scanna/src/scanner/airscan/capabilities/tests.rs) check separate [setting profiles](https://pkg.go.dev/github.com/OpenPrinting/go-mfp/proto/escl#SettingProfile) in either order.
They cover [color-specific resolutions](https://pkg.go.dev/github.com/OpenPrinting/go-mfp/proto/escl#SupportedResolutions), format selection and physical size limits.
The [resolution tests](../crates/scanna/src/scanner/airscan/capabilities/resolution.rs) compare 2,304 pairs of [horizontal and vertical ranges](https://pkg.go.dev/github.com/OpenPrinting/go-mfp/proto/escl#ResolutionRange) against enumeration at 40 resolutions.
A separate case checks two large steps with only one common value.

The [loopback checks](../crates/scanna/tests/waiting/documents.rs) covered four faces in two responses, cancellation after the first image and a damaged third image.
A two-face limit avoided the damaged image.
An unrestricted transfer reported the error and kept both completed faces.
Acquisition ignored stale side and group metadata that an ordinary import preserved.

The [CLI checks](../apps/scanna/tests/commands/airscan.rs) inspected one service and selected the grayscale feeder at 600 DPI.
An unsupported RGB request at 600 DPI left the previous file intact.
The [offscreen workspace checks](../apps/scanna/src/desktop/workspace/tests/airscan.rs) restored the source, rectangle and face limit from a saved profile.
They exercised **Turn backs** and the warning for an unavailable mode.

Only the [AirScan scenario](../apps/scanna/examples/verify_desktop/airscan.rs) used a private Xvfb display.
It selected the grayscale feeder and sent `Ctrl+Shift+U` and `Ctrl+N` to Scanna's event loop.
The simulated scanner returned four faces in one TIFF.
Pixel markers confirmed the order and rotation of the two backs.
The measurements cover **Source**, **Resolution** and **Color mode** before and after the transfer.

| Layout | Scale | Largest initial glyph offset from its field center | Minimum text contrast |
| --- | ---: | ---: | ---: |
| Light at 880 by 580 points | 100% | 0.5 px | 14.96:1 |
| Dark at 1220 by 780 points | 150% | 0 px | 10.74:1 |

All four packaged programs ran in headless mode against a second loopback service.
It sent three faces followed by one face and received one release at the four-face limit.
A separate TIFF reader found front, back, front and back in tag 285.
MuPDF on Windows and Poppler on Ubuntu extracted the four 1200 by 900 images in order.
Each PDF page measured 144 by 108 points at 600 DPI.
Only the back markers moved to the opposite corner.
Both ZIP archives passed integrity and SHA-256 checks.
The extracted binaries matched the manifest sizes and digests.
Both archives included the manual, MIT license, font license and recognition notice.
Physical feeding, discovery and the device's actual transfer order remain unverified.

## Local verification for 0.2.34

The Windows runner worked on a private desktop with disconnected input.
The Ubuntu runner used no display.
An offscreen accessibility check found an unnamed file field.
The file and new folder fields now reference their visible labels.
Only the affected Windows file window checks and the remaining tests ran after the correction.
Each result appears once per configuration.
The macOS ARM64 check was limited to cross-target Clippy.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 536 | 521 |
| Console | 111 | 111 |
| Driver checks | 1 | 8 |
| Total | 648 | 640 |

### TIFF groups

The [library checks](../crates/scanna/tests/tiff_groups.rs) cover Unicode labels, numbered areas, unrelated descriptions and the metadata limit.
The [BigTIFF check](../crates/scanna/src/document/export/tiff.rs) preserves the group and the physical side independently.
The [console cases](../apps/scanna/tests/commands/tiff_groups.rs) include sequential flatbed capture, selection, reading, print preview, recovery and folder copies.
An incorrect label count left the previous TIFF intact and preserved the new scan without assigning a partial set of names.

The [file window checks](../apps/scanna/src/desktop/layout/files/browser/group_tests.rs) exercised the checkbox, `Alt+U`, `Alt+G` and Save.
They checked the notice, the file summary and the actions at 500 by 370 and 760 by 494 points.
Both themes passed at 100%, 125%, 150% and 200%.
The notice and shortcut stayed within one point of the checkbox label's vertical center.

Only the [grouped TIFF scenario](../apps/scanna/examples/verify_desktop/tiff_groups.rs) ran with native windows.
A private Xvfb display hosted the compact light layout at 100% and the wide dark layout at 150%.
The three children in each layout opened within half a physical pixel of the parent center.
The first export included the names and the second started unchecked.
Importing both copies restored four pages, two with the original name and two without a group.
All six pages in the workspace had sharing disabled.

The file name, consent and action rows each aligned their capital letters to the same pixel center.
Descenders in the page count added up to three pixels to the difference between the centers of the full ink bounds.
The light and dark consent rows reached minimum measured text contrasts of 8.51:1 and 9.59:1 respectively.
The action labels reached 7.09:1 and 8.60:1.

All four packaged programs ran in headless mode.
A separate directory reader inspected TIFF tags 270 and 285 on six images retained from eight physical test sides.
A copy omitted the group names and kept all six sheet labels, including both blank fronts.
MuPDF on Windows and Poppler on Ubuntu extracted the four 660 by 820 images from the PDF of the selected backs.
Their pixel markers confirmed sides 4 and 8 in order, upright after rotation and splitting.
Both ZIP archives passed integrity and SHA-256 checks.
The executable sizes, digests, licenses, recognition notices and manual matched the extracted contents.

## Local verification for 0.2.33

The [streaming checks](#streaming-completed-pages) ran with the local library and both application configurations.
Windows ran on a private desktop with no interactive input.
Ubuntu under WSL ran without an X11 or Wayland connection.
Neither runner requested a native window.
The layout is unchanged, so the existing [native evidence](#native-evidence) still applies.
The macOS ARM64 check was limited to cross-target Clippy.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 525 | 510 |
| Console | 107 | 107 |
| Driver checks | 1 | 8 |
| Total | 633 | 625 |

The Linux recovery test initially looked for the driver only among the main thread's children.
Linux reports [child tasks by thread](https://man7.org/linux/man-pages/man5/proc_tid_children.5.html).
The [fixture](../apps/scanna/tests/sane.rs) checks every thread of the test application and requires one child.
It verifies the parent, executable, transfer command and private job directory before sending a signal.
Only the failed console case and the remaining driver checks ran after this correction.
Both configurations recovered all completed pages after a timeout and an interrupt.
The original file survived both cases.
These deliberate stops do not establish the cause of the [intermittent SANE stall](#sane-recovery).

Both executables from each archive ran in headless mode.
MuPDF on Windows and Poppler on Linux reopened each PDF.
The readers checked the image dimensions and the position of the printed side markers.
The first Windows check expected three channels even for a blank grayscale image.
The reader now handles both formats.
Only the unfinished archive checks resumed.

| Sample source | Progress | Reopened PDF |
| --- | --- | --- |
| Duplex with a two-side limit and rotated backs | Sides 1 and 2 | Two 1320 by 820 images with the back rotated. |
| Mixed duplex with blank backs removed, rotated backs and a book split | Sides 1 to 8 | Twelve 660 by 820 images from sides 1, 3, 4, 5, 7 and 8, including both blank fronts. |

Both archives include the manual, MIT license, font license and recognition notice.
Executable sizes and SHA-256 digests matched the build records.

## Local verification for 0.2.32

Both local runners completed one pass without requesting native window scenarios.
They started with an invalid inherited `SCANNA_SANE_IDLE_SECONDS` to check environment isolation.

| Configuration | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Workspace with all features | 516 | 502 |
| Console | 107 | 107 |
| Driver checks | 1 | 8 |
| Total | 624 | 617 |

The separate runner tests checked input routing, startup options and desktop isolation.
Under WSL, Xvfb initially chose `:0` inside a private mount while WSLg held the visible socket for that number.
The check stopped before rendering.
The Linux verifier now checks the socket table without connecting to either display.
Only the affected Linux checks were repeated after that change.
A duplicate socket name failed the isolation check.
Xvfb on `:99` and a private headless Weston instance passed without opening windows.
No layout changed, so the existing native frames still supply the visual evidence.
The macOS ARM64 check was limited to cross-target Clippy.

All four extracted executables rejected both an empty headless request and an image without an export path in headless mode.
Each wrote a two-page TIFF using the flag and converted that TIFF to PDF using the environment setting.
MuPDF on Windows and Poppler on Linux recovered both 1320 by 820 images.
The Windows archive checks used a separate desktop.
Linux had no display variables.
The executable digests matched the build records in both archives.

## Native evidence

The following window and rendering results come from 0.2.31.
The separate child input isolation test passed on both hosts.
The Windows wide scenario completed before the runner change.
The compact scenario was stopped because its child windows could take focus.
The Windows desktop check failed closed when desktop creation was denied.
After confirming that the test thread was bound to a different desktop, the compact scenario completed on that private desktop.
The runner also rejected a direct call without the display flag and a request combining console mode with native windows.

The Windows console also passed all 96 command tests in an unoptimized build.

The debug build previously exhausted the Windows stack on startup.
The parser now handles scanning, conversion, reading and model analysis in separate argument types.
The Windows run also passed the SANE library check.
The Linux runner passed three SANE checks and one CUPS check in each build.
Windows and X11 each measured 74 identical window centers across the two window sizes.
Each run reopened two three-page PDFs, six five-page PDFs and two six-page PDFs with the corresponding text exports.
Each host also reopened two pairs of encrypted group PDFs.
With X11 at 150 percent scale, each axis of all 74 comparisons differed by at most half a physical pixel.
The scaled workspace frames measured 1830 by 1170 and 1320 by 870 pixels.
A separate run on a private headless Weston compositor exercised both Wayland layouts, captured 206 application frames and reopened the same fourteen PDFs and two text files.
The Wayland backend provided no window positions for the 74 comparisons.
The compositor controls placement on that backend.
The local macOS ARM64 check was a cross-target Clippy pass.
The Windows and Linux ZIP archives were extracted and checked against both executables, the manual, the MIT license and the Inter license.
Separate SHA-256 calculations matched both executable entries in each archive's build record.
Each extracted program produced two searchable pages from one sample duplex sheet.

MuPDF and Poppler reopened the three-page book and six-page corrected PDF in all eight layouts.

All extracted words matched the corresponding text files.

After accounting for the quarter turn, the word boxes that MuPDF read from the corrected page matched those on the original page within 0.02 PDF points.

| Target | Evidence | Still needed |
| --- | --- | --- |
| Windows x64 | WIA callback and cancellation tests, PDF reopening and text extraction, [historical run](https://github.com/GGLinnk/scanna/actions/runs/48922918443/job/150466249108) with 32 matching centers | Physical WIA flatbed and duplex order, printer output, mixed-scale monitors |
| Linux x64 | Local X11 and [measured Wayland placement](#window-placement-on-wayland), four Tesseract rotations, SANE test driver acquisition and isolated CUPS submission | Physical SANE devices, printed output and centering on Wayland |
| macOS ARM64 | [Historical native run](https://github.com/GGLinnk/scanna/actions/runs/48922918443/job/150466249384) with 32 matching centers, two five-page exports and Apple Vision text recognition | Physical Image Capture devices, driver capabilities and CUPS output |
| AirScan | [Loopback test](../crates/scanna/tests/airscan.rs) for endpoints and [mode and feeder checks](#airscan-modes-and-feeder-images) for multipage jobs | Network discovery, TLS and cancellation on real devices |

## Desktop readability

The [GNOME typography guidelines](https://developer.gnome.org/hig/guidelines/typography.html) inform the type hierarchy.
Scanna uses [Inter 4.1](https://github.com/rsms/inter/releases/tag/v4.1) with regular, medium and semibold weights.
The default sizes are 15 logical points for controls, 14 for captions and 18 for headings.

The [desktop design](../DESIGN.md) records the current type, colors, spacing and interaction rules.

The [Fluent layout](https://fluent2.microsoft.design/layout) and [toolbar guidance](https://fluent2.microsoft.design/components/web/react/core/toolbar/usage) informed the spacing between capture, editing and export.

Short [separators](https://fluent2.microsoft.design/components/web/react/core/divider/usage) mark command groups inside a reserved gap.

The [layout tests](../apps/scanna/src/desktop/layout/tests.rs) check the scanner edge and active tab without drawing a horizontal line across the document.

The [menu checks](../apps/scanna/src/desktop/layout/menu/tests.rs) cover all six [menus](https://fluent2.microsoft.design/components/web/react/core/menu/usage) in both themes at 100, 125, 150 and 200 percent.

| Measurement | Expected result |
| --- | --- |
| Menu content | At least 368 logical points wide with more room for long platform shortcuts. |
| Row | A 36 point target with 2 points between adjacent rows. |
| Text and shortcut | Reserve 40 points between columns with a one point rounding tolerance. |
| Section boundary | Clear 12 points above and below the separator inside the menu. |
| Command and shortcut centers | Differ by at most one logical point. |

The [interaction tests](../apps/scanna/src/desktop/layout/menu/interaction.rs) open **Tools** with a click and `Alt+T`, switch to adjustments and dismiss the menu with Escape.

A second test clicks **Undo** and **Redo** and verifies the page count after each action.

The original history icons depended on a glyph missing from the test font set.

Across eight native layouts the sampled capitals in **Print**, **Undo**, **Redo** and **Export** aligned within half a physical pixel.

The [palette tests](../apps/scanna/src/desktop/theme.rs) compare enabled text against four backgrounds in both themes and check the primary action separately.
They use the WCAG thresholds for [normal text](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) of 4.5 to 1 and [control outlines](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) of 3 to 1.
These checks cover specific color combinations and do not establish accessibility conformance.
The [layout tests](../apps/scanna/src/desktop/layout/tests.rs) compare the vertical centers of text boxes in seven control rows at 100, 125, 150 and 200 percent scale in both themes.
The tolerance is one logical point.
The tests also check compact labels and activate the profile window through the rendered control.
A long document name must stay between the final menu and the window controls with the modified indicator visible.
The [profile recovery tests](../apps/scanna/src/desktop/workspace/profiles/removal/tests.rs) undo a deletion after a failed write and preserve a newer profile from a second writer.

## Profile settings

The profile name keeps its [visible label](https://www.w3.org/WAI/WCAG22/Understanding/labels-or-instructions.html) after typing.
The compression control identifies lossy export before activation and displays the 8-bit limit when active.
The [profile panel tests](../apps/scanna/src/desktop/layout/tools/profiles/tests.rs) measure the profile row at 580 by 464 and 500 by 370 in both themes at four scales.
They check both quality notices at the opening size and compare the centers of the slider label and value.
Pointer input and `Alt+J` toggle the same setting.
The shortcut cannot change a disabled control.

## High-depth adjustments

The 0.2.13 Windows console reduced a 256 by 256 ramp from 65,536 gray values to 256 when given a straight curve.
The [level tables](../crates/scanna/src/document/processing/levels.rs) now use the full range of the input.
The [16-bit hue transform](../crates/scanna/src/document/processing/sample.rs) follows the [W3C hue rotation matrix](https://www.w3.org/TR/filter-effects-1/#feColorMatrixElement).
Gray inputs retain their original values under hue rotation.
[Restoration tests](../crates/scanna/src/document/processing/reduction.rs) check median padding and two adjacent samples on opposite sides of the dust threshold.
The [calibration tests](../crates/scanna/src/document/processing/calibration/) cover maximum gains and scaled offsets.
The [page tests](../crates/scanna/tests/precision.rs) exclude margins from white balance, stretch a narrow range and cover the combined film, rotation and sharpening steps.
The [command tests](../apps/scanna/tests/commands/depth.rs) compare the TIFF result with the original file scan.

The [slider guidance](https://fluent2.microsoft.design/components/web/react/core/slider/usage) and [label guidance](https://www.w3.org/WAI/WCAG22/Understanding/label-in-name.html) informed the use of labeled sliders with a separate editable value.
The [layout tests](../apps/scanna/src/desktop/layout/tests.rs) measure the page depth, extreme values and unit alignment in both themes at four scales.
The [curve editor](../apps/scanna/src/desktop/layout/tools/color/curve.rs) provides numeric alternatives to dragging.
A keyboard insertion bisects the widest gap.
Tests insert every available input on a neutral curve and replace the implicit endpoints.
The [menu tests](../apps/scanna/src/desktop/layout/menu/tests.rs) run both keyboard routes with a noncontiguous selection.
An early compact X11 frame at 150 percent showed the focused action outside the viewport.
The shortcut now reveals the graph without waiting for the normal expansion animation.
The test requires the heading and **Add point** to be visible before using the pointer to add and remove a point.
The final captures show the neutral curve in both layouts on Windows, X11, X11 at 150 percent and Wayland.
Links on the white panel reached a contrast ratio of 7.09 to 1, up from 2.94 to 1.
The dark panel and link colors give a ratio of 8.66 to 1.

The [desktop scenario](../apps/scanna/examples/verify_desktop.rs) imports the grayscale ramp and opens the curve from the keyboard.
It adds a point at 128, applies the change, compares all 65,536 samples and restores the original snapshot with Undo.
The same input retained all gray values after a straight curve, a hue rotation or light dust removal.
Separate PNG checks compared every value after automatic levels, white balance and a one-step brightness increase against the expected mapping.
These corrections intentionally clip some samples.
ImageMagick reopened the TIFF from file acquisition and recovered all 131,072 bytes.
MuPDF on Windows and zlib with Poppler object IDs on Ubuntu recovered the same bytes from the grayscale PDF.
The color PDF contained all 393,216 expected bytes after channel offsets and a brightness change.
The checks used both executables in each extracted archive.
Thirteen 8-bit Windows corrections produced byte-identical PNGs on the same RGB fixture before and after the change.

## PDF image precision

The [PDF image sample rules](https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf#page=212) define high-bit-first samples and byte-aligned rows.
The [PDF tests](../crates/scanna/tests/pdf_samples.rs) decode the image streams and compare the samples with the visible page.
They check binary widths of 1, 7, 8, 9 and 17 pixels, including zero padding at the right edge.
They also cover transparent pixels, neutral RGB, a single color pixel and explicit JPEG recompression.
A password-protected searchable page excludes the colored margins outside a rotated crop.
The [precision tests](../crates/scanna/tests/precision.rs) check 16-bit grayscale conversion, reflection, inversion, resizing and blank removal.
The [command tests](../apps/scanna/tests/commands.rs) reset a saved quality for one job and verify that the stored profile stays byte-identical.

The 0.2.11 Windows console changed 9,784 of 12,079 pixels in a 257 by 47 grayscale ramp.
The largest difference was nine levels.
Both extracted consoles now reproduce every sample of that page.
A mixed PDF contained a binary page, 8-bit and 16-bit grayscale pages, a 16-bit RGB page and a neutral 8-bit RGB page.
MuPDF on Windows and a separate zlib decoder using Poppler object IDs on Ubuntu recovered the exact samples on all five pages.
The mirrored 16-bit grayscale page retained all 24,158 bytes in reversed column order.
Both consoles also exported a searchable, protected pair with a 241 by 43 crop rotated clockwise.
MuPDF and Poppler recovered the expected 43 by 241 pixels on each page after decryption.
A separate export at quality 100 used 8-bit JPEG for all five images.

## Page selection

The [page list syntax](https://support.microsoft.com/en-us/word/print-a-document-in-word) accepts individual page numbers and inclusive ranges.
The [text field](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/text-box) keeps its label visible while editing.
The [selection tests](../apps/scanna/src/desktop/layout/pages/selection/tests.rs) measure the header, inline feedback and actions in both themes at four scales.
A pointer test removes the final page while a list is pending and confirms that invalid numbers preserve the original marks.
The next click applies a corrected list once the enabled action is visible.
The [library tests](../crates/scanna/src/document/selection/) cover overlapping ranges, malformed entries, integer overflow and document changes.
The [console tests](../apps/scanna/tests/commands.rs) reopen an ordered subset across several inputs and check the dimensions after rotation and grouping.
Both extracted consoles converted `3,2-3,2` from a three-page TIFF to an encrypted PDF.
MuPDF on Windows and Poppler on Ubuntu found one portrait page followed by one landscape page and extracted `42871` from both.
An out-of-range request left the original PDF digest intact.

### Range navigation

The [horizontal list guidance](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) informed the arrow key choices.
The [range tests](../apps/scanna/src/desktop/layout/pages/tests.rs) reproduce an extension from page 2 to page 4 and then to page 5.
The previous implementation selected only pages 4 and 5.
The corrected selection covers pages 2 through 5, can shrink to page 2 and can cross the starting point.
The [keyboard tests](../apps/scanna/src/desktop/layout/menu/tests.rs) exercise the Edit menu, arrow keys and text field focus.
Removing the reversed range in the native scenario leaves only the original third scan.
Undo returns all three scans, their marks and the starting point.

### Named group selection

The [group list](../apps/scanna/src/desktop/layout/pages/finder.rs) keeps the main menu short following the [GNOME menu guidance](https://developer.gnome.org/hig/patterns/controls/menus.html).
The quick menu shows individual names for up to four groups.
The separate search window displays a scrollable list with page counts.
The [window tests](../apps/scanna/src/desktop/layout/pages/finder/tests.rs) exercise names that differ only by case, a missing group, pointer selection, keyboard input and visible alignment at four scales.
Eight native frames show the selected group name and page count with vertical text centers within half a physical pixel.
The [thumbnail test](../apps/scanna/src/desktop/layout/pages/tests.rs) checks that a long group name still leaves a full line for the source name in both themes.

The [library tests](../crates/scanna/tests/selection_api.rs) verify group counts, first appearance and exact membership after a move.
The [conversion tests](../apps/scanna/tests/commands/group_selection.rs) label a multipage TIFF and another image before selection.
They verify page order, two regions per selected page and names that contain commas.
An unknown name, missing labels or an empty intersection with the page list leaves the original intact.

Both extracted consoles assigned six labels to a TIFF with widths from 201 through 206 pixels.
The test restricted the input to pages 1 through 5, chose `Travel, Lyon` and moved the last retained page to the front.
MuPDF on Windows and Poppler on Ubuntu found three images in the encrypted output with widths of 205, 201 and 203 pixels in that order.
The second page belonged to `travel, lyon` and the page number filter excluded the sixth page.
A second invocation targeted the original TIFF with a nonexistent group and left its SHA-256 digest unchanged.

## Book spreads and numbered crops

The [page tests](../crates/scanna/tests/regions.rs) start with a cropped 81 by 65 pixel image, unequal axis resolutions, custom paper and a group name.
They compare each rotated region with the corresponding crop turned independently in both directions from every starting orientation.
The four areas include a single-pixel crop.
The first half of the spread contains 41 columns and the second contains 40.
A nonfinite bound, an empty area or a region outside the image rejects the entire list.

The [workspace tests](../apps/scanna/src/desktop/workspace/tests/areas.rs) reproduce earlier losses of areas on a page turn, a paper change or a new import.
An export before splitting used the full 80 by 60 source instead of the two selected crops of 20 by 60 and 40 by 60 pixels.
The [output tests](../crates/scanna/tests/output_areas.rs) compare decoded PNG pixels across direct, batch and recovery paths.
Two copies of the same source can have different crops, groups, paper, resolution and orientation.
An invalid frame leaves the last valid output unchanged.
A cleanup failure on the second area leaves the first area and history untouched.
The tests check exact pixels after a turn, the active area after undo and redo, and the next scan after a paper change.
Dragging an area uses one undo step.
Selecting another area leaves the history untouched.
Framing a captured page updates the retained page count without consuming another scan.
An explicit split leaves that count and the next bed capture unchanged.

The [menu tests](../apps/scanna/src/desktop/layout/menu/tests.rs) exercise access keys and shortcuts on grouped pages.
The commands follow [GNOME keyboard guidance](https://developer.gnome.org/hig/guidelines/keyboard.html) and expose the [accelerators](https://learn.microsoft.com/en-us/windows/apps/design/input/keyboard-accelerators) in the Page menu.
Clicking another area or its marker keeps the zoom and the area order.
The [mask test](../apps/scanna/src/desktop/layout/preview/crop.rs) counts the overlays on a 100 by 100 grid of two overlapping areas.
Every included pixel remains unobscured and every excluded pixel is shaded once.

The [native script](../apps/scanna/examples/verify_desktop.rs) opens Export before framing the second page.
Enter in the outdated window writes nothing.
The script visits the first page, returns to the spread, selects the second area and turns the page clockwise.
`Alt+U` updates the file window without saving.
Enter saves a three-page PDF while the document still has two sources.
MuPDF and Poppler opened the files from all eight layouts.
The 1320 by 820 image and the two 820 by 660 views have identical decoded pixels across all layouts.
The rotated views measure 393.6 by 316.8 points at 150 dpi.
Only the left crop contains the blue marker.
The right crop is white.

The page strip follows [guidance on visible system status](https://www.nngroup.com/articles/visibility-system-status/).
The file window [explains the required update beside its action](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage).
The [page strip test](../apps/scanna/src/desktop/layout/pages/tests.rs) checks one-line and two-line captions in both themes at 100, 125, 150 and 200 percent.
Across eight native layouts, the page count and Groups label shared the same vertical ink center.
The digits on the single-line and two-line thumbnails differed by half a physical pixel.
The minimum measured contrast was 8.51:1 for the output count and 7.99:1 for the selected thumbnail digits.
The initial capitals of the file window guidance and Cancel shared a vertical center.
The same held for the PDF label and the file name.

The script splits the page, undoes the split and repeats it using the restored frames.
Both attempts create two 820 by 660 views and leave the other 1320 by 820 page unchanged.
Undoing all three edits restores both original pages.
The 16 before and after frames show both halves at full brightness and the active marker moving from the first to the second area.
The Frame book spread label and shortcut had equal vertical ink centers in both themes on Windows, X11 at 100 and 150 percent and Wayland.

The [conversion checks](../apps/scanna/tests/commands/group_selection.rs) combine per-page areas, input groups, moves and a default book split.
A missing source, malformed edges or a nonfinite coordinate cannot replace the existing destination.
Both extracted consoles moved the second original to the front and turned the output 90 degrees.
The reopened PDF contained an 820 by 330 blank area, an 820 by 660 text area and an 820 by 1320 full image.
Only pages 2 and 3 matched a search for Scanna.
An out-of-range override preserved both source and output digests.

The two extracted console programs each scanned two sample spreads at 150 dpi and turned the halves 270 degrees.
MuPDF and Poppler checked two encrypted groups with two pages each.
The 820 by 660 images occupied 393.6 by 316.8 PDF points.
Both left pages contained the blue marker and searchable text.
The right pages contained no text and all 541,200 pixels on each page were white.
The Poppler check counts the 820 visible bits per PBM row separately from its four trailing padding bits.

Both Linux programs also scanned two batches of two spreads with the virtual SANE feeder.
Each program produced four protected group files with eight rotated 590 by 236 pixel views in total.

## Scan insertion and replacement

The [scan target](../crates/scanna/src/document/scan_target/mod.rs) retains the page view and one-based position before the device starts.
The [profile preparation](../crates/scanna/src/workflow/placement.rs) chooses one area and limits a one-sided feeder to one face for replacement.
The [library tests](../crates/scanna/tests/placement.rs) change the focus, group and destination and exercise all three sample sources.
A new scan can replace the original only after framing and cleanup succeed.

The [workspace tests](../apps/scanna/src/desktop/workspace/tests/placement.rs) reproduce two failures from 0.2.16.
Blank removal reduced a three-page document to two during a rescan.
Automatic filing used the incoming group even though the document showed the original group.
The corrected paths retain all three pages on a blank rescan and reopen the replacement under its original group.
The tests also recover the visible crop after failed cleanup, interrupt the worker and insert four regions from two faces with a single undo step.
The [menu checks](../apps/scanna/src/desktop/layout/menu/tests.rs) select the second of two areas and verify both stored regions after a rescan.
The [accelerators](https://learn.microsoft.com/en-us/windows/apps/develop/input/keyboard-accelerators) appear beside the menu items.
Eight menu frames covered both themes on Windows, X11, X11 at 150 percent and Wayland.
The vertical centers of the first word of each new command and its shortcut differed by at most half a physical pixel, excluding the mnemonic underline.
The replacement shortcut leaves the system [VoiceOver shortcut](https://support.apple.com/en-mide/guide/voiceover/vo2682/mac) available.

The [console tests](../apps/scanna/tests/commands/placement.rs) reopen files from flatbed, simplex and duplex jobs.
They check early termination and two feeder batches that each start from the same input document.
A multipage file used for a single rescan cannot replace a page.
The test reopens all three candidates in a password-protected recovery PDF and compares the original TIFF byte for byte.

The extracted consoles on Windows and Linux each opened a six-page TIFF with widths from 201 through 206 pixels.
They replaced page 3 with the second of two areas and rotated only the replacement.
MuPDF and Poppler found a single 820 by 990 pixel replacement and the original widths on the other five pages in the encrypted PDF.
A separate duplex insertion after page 2 added four images with widths of 330, 990, 330 and 990 pixels in that order.
Both consoles refused to overwrite the input TIFF and its SHA-256 digest stayed unchanged.

Both extracted Linux programs also scanned with the SANE test driver.
They replaced the last page of a two-page TIFF with one 472 by 590 pixel image.
A separate insertion placed three images of that size between the two originals.
Poppler confirmed both results and the source digest stayed unchanged.

## Moving pages

The [dragging guidance](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements.html) calls for an alternative that works with individual clicks.
The [rearrangeable list example](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/examples/listbox-rearrangeable/) keeps focus on a moved item.
Scanna supports pointer drops, one-step moves and a numbered destination with a position preview.
The [library test](../crates/scanna/tests/reordering.rs) compares 63 nonempty selections, 14 destinations and six focus positions against an independent ordering algorithm.
It checks both partitions, the predicted positions, group membership and page identity.
The [menu tests](../apps/scanna/src/desktop/layout/menu/tests.rs) move a selection whose focused page is already at the boundary.
The [pointer tests](../apps/scanna/src/desktop/layout/pages/tests.rs) drop on both sides of a thumbnail in two themes at four scales.
They also scroll through ten thumbnails, cancel with Escape and check that invalid drops add no undo step.
The [destination tests](../apps/scanna/src/desktop/layout/pages/placement/tests.rs) reorder two unmarked pages while the window is open.
The old target cannot be submitted.
Updating the draft clears the page number and keeps the selected side.
In both themes at 100, 125, 150 and 200 percent, the number and radio labels shared a vertical center within one logical point.
Eight native frames covered Windows, X11, X11 at 150 percent and Wayland in both layouts.
The vertical centers of the visible text in **Before**, **After**, the page field and the page count differed by at most half a physical pixel.
The measurement uses the first and last rows of dark text in the light theme and light text in the dark theme.
The [command tests](../apps/scanna/tests/commands/reordering.rs) check both step directions and both drop sides after filtering a multipage input.
Eleven incomplete, malformed or out-of-range commands preserve the bytes of an existing document.

Both extracted consoles built a six-page TIFF from images 201 through 206 pixels wide.
The command `convert book.tiff --move-pages "3-4,1,3" --move-to after:5 --rotate 90 --password-stdin -o order.pdf` produced an encrypted PDF.
MuPDF on Windows and Poppler on Ubuntu found heights of 202, 205, 201, 203, 204 and 206 pixels in order.
Repeating the move with `--groups A,B,A,B,A,B --folder groups --name "{group}"` in place of `-o order.pdf` produced two encrypted groups.
The readers confirmed original pages 2, 1, 4 in A and 5, 3, 6 in B.
A subsequent move to `before:7` failed and left the SHA-256 digest of the first PDF unchanged.

## Group assignment

The [group window](../apps/scanna/src/desktop/layout/pages/grouping.rs) keeps the field label and original page numbers visible while typing.
This follows the [W3C guidance on labels](https://www.w3.org/WAI/WCAG22/Understanding/labels-or-instructions.html).
The [layout tests](../apps/scanna/src/desktop/layout/pages/grouping/tests.rs) compare label and action centers in both themes at four scales.
A pointer test changes the selection and checks that a blocked click adds no undo entry.
The next click adopts the new target without submitting it.
The [library tests](../crates/scanna/src/document/group_target.rs) distinguish two regions of the same snapshot and reject a changed view or an intervening group edit.
An edit elsewhere in the document leaves an unchanged target available.
A pending group edit returns `GroupTargetChanged` if its target no longer matches.
The [selection client](../crates/scanna/tests/selection_api.rs) handles all four page list errors without a catch-all.
The same client source compiled and passed on Windows against the 0.2.10 sources from `c093f26` and the 0.2.11 library.

An early stop with two regions and one group name previously left no file for either page.
The [recovery test](../crates/scanna/tests/workflow.rs) now reopens an ungrouped TIFF batch in capture order across a two-page file limit.
An unavailable post-save program and an extra image format stay unused during recovery.
The [command tests](../apps/scanna/tests/commands.rs) preserve the earlier file and verify that the password still protects the recovered pages.
A group count error stops further feeder batches.
The same input error during conversion produces no output.

Both programs in each Windows and Linux package processed an early stop with two unequal regions and one group name.
They reported failure and preserved the first recovery file.
MuPDF and Poppler opened the second file with the supplied password and rejected an incorrect password.
Both reported page widths of 158.4 and 475.2 points in that order.
A shared group name produced the same two widths in the requested subfolder.
The Linux virtual feeder returned three pages for two names.
With a two-page file limit, both Linux programs recovered one encrypted two-page PDF and one encrypted single-page PDF.
A separate Unix test interrupted a two-region scan and verified exit status 130 and both recovered pages.

## Failed scan exports

A two-sided scan to a single PNG previously left no file for either face.
A failed text reader or a blocked naming subfolder also left completed pages without a file.
The [library tests](../crates/scanna/tests/scan_recovery.rs) check ordered recovery, password enforcement and the boundary of the last successful crop.
The [console tests](../apps/scanna/tests/commands/recovery.rs) exercise inaccessible destinations, protected reader failure and a repeated feeder job.
A blocked parent can return a missing path on Windows and a non-directory error on Linux.
Both paths identify the obstructing file before scanner discovery.
A finished file with a failed post-save program needs no second copy when it contains the whole job.
A failed conversion leaves the input available and creates no scan recovery files.

Both executables extracted from each Windows and Linux package recovered two encrypted faces after a missing reader failed.
MuPDF and Poppler rejected the wrong password and opened the recovery copy with the original password.
Both previous files stayed byte-identical.
A second process created a document between the first and second captures of a two-page series.
With `--no-clobber`, the new document stayed intact and both scans went to a protected sibling.
A blocked subfolder stopped a repeated feed after the first batch.
On Linux, the SANE test driver returned three pages and the two-page limit produced encrypted files of two pages and one page.
A single-image request for two regions recovered PNGs of 990 by 820 and 330 by 820 pixels in that order.
An invalid second crop retained only the first 500 by 500 view.

The [workspace tests](../apps/scanna/src/desktop/workspace/tests.rs) check that failed exports leave the pages open and preserve the close guard.
The desktop follows [W3C error suggestion guidance](https://www.w3.org/WAI/WCAG22/Understanding/error-suggestion.html) when a correction is known.
The [operation details tests](../apps/scanna/src/desktop/layout/chrome/tests.rs) verify that a later operation does not replace the report under review.
They check the reading order of the heading, suggested correction and long technical message at four scales in both themes.

## Streaming completed pages

The [streaming tests](../crates/scanna/tests/streaming.rs) check that a caller can release each snapshot during the callback.
They check the temporary file immediately after dropping the page, including every page of a 64-page TIFF.
The consumer borrows local state, runs on the calling thread and sees the matching progress event first.
Canceling after two sides keeps four grouped half-page views with the back rotated.
A narrower second page reports an area error without losing the first crop.
Other cases cover a rejected duplex limit and a consumer that unwinds.

The [AirScan fixture](../crates/scanna/tests/airscan.rs) ends after a complete pair or a single front.
Both the page limit and the missing back depend on delivered sides.
The [WIA fixture](../crates/scanna/src/scanner/wia/transfer/callback.rs) holds the third stream locked until the fourth side arrives.
The deferred pair must follow the first pair without a second copy in the result.
The [SANE worker](../crates/scanna/src/scanner/sane/worker/mod.rs) waits for the parent to remove each confirmed packet before requesting another page.
These checks do not establish physical driver buffering limits.

The [TIFF reader](../crates/scanna/src/document/decode/tiff.rs) delivers a page before decoding the next image.
The [page snapshot](../crates/scanna/src/document/page.rs) stores the full source in a temporary file.
Views of the same source share its preview.
In 0.2.45 a square RGBA preview at the [960-pixel edge limit](../crates/scanna/src/document/page/defaults.rs) used 3,686,400 bytes for pixels.
Keeping 100 such previews took about 352 MiB for pixels alone.
See [memory between manual scans](#memory-between-manual-scans) for measured process sizes with the current preview storage.
A streaming caller can release each page in the callback.
The [background handle](../crates/scanna/src/scanner/acquisition/handle.rs) retains the completed snapshots for the final report.

| Transfer path | Windows x64 | Ubuntu x64 under WSL | macOS ARM64 |
| --- | --- | --- | --- |
| Sample source and TIFF | Local tests | Local tests | Cross-target lint |
| AirScan | Local HTTP fixture | Local HTTP fixture | Cross-target lint |
| WIA | COM fixture with a locked stream | Not applicable | Not applicable |
| SANE | Library loading with no backends | Virtual feeder, timeout and interrupt | Cross-target lint |
| Image Capture | Not applicable | Not applicable | Cross-target lint |

## Background acquisition

The [callback tests](../crates/scanna/tests/background.rs) hold the first duplex face until every handle has been dropped.
All four snapshots reach the client in order and one report follows.
A separate test keeps the last callback open after delivery.
A short wait expires without cancellation and all four waiting threads resume when the callback exits.
Other cases cover a callback that unwinds, a stop from inside a callback and refusal to wait for that callback.
Dropping the [polling task](../crates/scanna/src/scanner/acquisition/task.rs) still requests cancellation even if an observer survives.

The [AirScan test](../crates/scanna/tests/airscan.rs) holds the second HTTP response open after the first face arrives.
The surviving handle requests a stop.
The simulated scanner receives the release request and the report contains exactly one front.
An independent Rust client used the Ubuntu SANE test driver through each executable from the Linux archive.
The client dropped the first handle and waited five milliseconds on the remaining copy at each of three page callbacks.
All three waits timed out without stopping the job.
The snapshots matched the final pages in order.
Poppler counted six views after splitting the three 150 DPI scans.

### Visible transfer progress

The [status message guidance](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) informs the live region.
A feeder limit does not give the total number of sides in the tray.
The status reports the confirmed number without estimating a percentage.
The [accessibility tests](../apps/scanna/src/desktop/layout/chrome/tests.rs) check a single polite status node with a stable identifier and unchanged keyboard focus.
A duplex job reports two sides before the two crops per side produce four views.
A bed preview reports no sides.
The tests inspect the accessibility tree.
Speech output still needs testing with screen readers.

The first compact capture showed a clipped instruction, missing actions and part of the first thumbnail.
The bottom panels still used their previous heights.
The [layout](../apps/scanna/src/desktop/layout/mod.rs) requests [one more layout pass](https://docs.rs/egui/latest/egui/struct.Context.html#method.request_discard) when a bottom panel changes height.
It samples pending previews and thumbnails before painting, including a transfer started by a shortcut.
The [regression test](../apps/scanna/src/desktop/layout/tests.rs) compares the first visible frame with the next one in both themes at 100, 125, 150 and 200 percent scale.

The [desktop script](../apps/scanna/examples/verify_desktop.rs) briefly holds the completed sample report to capture the incoming side and the transition to the document.
This pause belongs to the test and cannot measure driver latency.
The two layouts on Windows, X11, X11 at 150 percent and Wayland yielded 16 frames.
The first capital of **Scanning** aligned with the side count and the first capital of **Pages** aligned with **Incoming**.
The thumbnail number and the first capital of its caption also aligned.
The first capitals of **Scan now** and **Finish series** were within half a physical pixel of their button centers.
The lowest sampled text contrast was 6.16 to 1 in the light layout and 7.99 to 1 in the dark layout.

### Console progress and recovery

The [command tests](../apps/scanna/tests/commands/progress.rs) check the opt-in flag, environment setting, original dimensions and separate output streams.
Closing the error pipe previously interrupted a manual series at the next prompt.
The fixed command saves both pages and can also recover an early stop beside the original file.
The [Linux interruption tests](../apps/scanna/tests/sane.rs) match each reported number to the completed scans after a timeout or interrupt.

Both executables from each archive reported a side before the script supplied the next manual command.
After two spreads, the script sent `q` and recovered four pages without changing the existing file.
Two duplex batches produced four side messages and two four-page PDFs.
Closing the diagnostic pipe still produced a two-page file.
MuPDF on Windows and Poppler on Ubuntu checked the page counts.

## Sequential capture

The [timing guidance](https://www.w3.org/WAI/WCAG22/Understanding/timing-adjustable.html) informed the manual default and explicit pause control.
The [Fluent progress guidelines](https://fluent2.microsoft.design/components/web/react/core/progressbar/usage) informed the separate counts for completed scans and retained pages.
The compact workspace replaces locked controls with a readable summary of the source and settings.
[Layout tests](../apps/scanna/src/desktop/layout/tests.rs) activate Pause and Resume in both themes.
[Menu tests](../apps/scanna/src/desktop/layout/menu/tests.rs) cover the accelerator and the access key.

The [series tests](../crates/scanna/tests/series.rs) advance a deterministic clock through a pause with 3.75 seconds remaining.
They distinguish empty feeder polls, dropped blank pages and multiple pages per scan.
The [workspace tests](../apps/scanna/src/desktop/workspace/tests.rs) file four regions from two book scans while excluding a page outside the series.
The [command tests](../apps/scanna/tests/commands.rs) cover early group completion, invalid commands, input errors, encrypted recovery and end of input.
The Unix interrupt test signals only its own child process and expects status 130 with one completed flatbed scan or feeder batch.
The extracted Windows console held a one-second countdown paused for 2.2 seconds.
It remained paused for another 1.3 seconds after an explicit advance.
Resuming completed three two-region scans and MuPDF reopened the six-page document.
A separate invalid-input check preserved the original file and an earlier recovery copy while producing a password-protected recovery PDF.

### Changing the next group

The [GNOME text field guidance](https://developer.gnome.org/hig/patterns/controls/text-fields.html) informed the persistent group label.
The separate window shows the pause state while the name is being edited.
In an early Windows run, the field took focus again before the window handled Enter.
The [interaction tests](../apps/scanna/src/desktop/layout/peripherals/scan/next_group/tests.rs) confirm that Enter applies the name and Cancel preserves the previous group.
They scroll to the tenth entry and recover the full name from a truncated label.
Closing the series discards its draft.

The [native script](../apps/scanna/examples/verify_desktop.rs) opened the window with `Alt+S` followed by `G` and with `Ctrl+Shift+J`.
It applied a name, canceled another edit and cleared the name during four flatbed scans.
Only the second and third pages joined the named group.
The script then changed the group between two duplex batches and checked the four side labels in each batch.
The timer stayed paused through the group changes and manual advances.
All eight runs used the sample scanner.

At 880 by 580 the original instruction below the series settings was clipped.
The [compact tests](../apps/scanna/src/desktop/layout/tests.rs) check its replacement, the group action, the timer controls and the feeder settings.
The eight 0.2.28 layouts produced 672 frames in total.
In the group and feeder views, sampled capitals in paired labels had identical vertical centers.
The lowest sampled foreground contrast on these controls was 6.99 to 1 in the light theme and 8.66 to 1 in the dark theme.

The [workspace tests](../apps/scanna/src/desktop/workspace/tests/series.rs) reopen four TIFF pages for one group and two for another in capture order.
A separate case preserves both groups after an empty feeder poll and an interrupted batch.
The [console tests](../apps/scanna/tests/commands/series_groups.rs) include a group name with a comma, a fixed list and an incompatible destination.
Both programs from each ZIP produced three encrypted documents with four, two and two crops after an early stop.
MuPDF on Windows and Poppler on Linux rejected a wrong password and recovered eight images of 660 by 820 pixels with the correct password.
Each program also produced two separately named duplex batches and left the settings file unchanged.

### Turning duplex backs

The [GNOME checkbox guidelines](https://developer.gnome.org/hig/patterns/controls/checkboxes.html) and [Windows checkbox guidance](https://learn.microsoft.com/en-us/windows/apps/design/controls/checkbox) informed the independent **Turn backs** option.
Changing it leaves the physical scan area unchanged.
The [interaction test](../apps/scanna/src/desktop/layout/menu/interaction.rs) clicks the checkbox and both Scan menu actions at 150 percent scale.
Switching to a one-sided feeder clears the option.
The [Page menu tests](../apps/scanna/src/desktop/layout/menu/tests.rs) mark pages 2, 4 and 5 and check the two areas of page 4 through undo and redo.

The eight 0.2.29 layouts produced 704 frames.
The [desktop scenario](../apps/scanna/examples/verify_desktop.rs) enabled correction before two sample feeder batches and changed groups between them.
It checked the position and number of colored stripes on all eight faces.
Changing the feeder setting afterwards left the document unchanged.
The script marked all eight pages and turned the four backs from the Page menu.
It undid the edit and repeated it with the keyboard shortcut.
The sampled capitals in each new menu command and its shortcut shared the same vertical center.
Their lowest measured contrast was 8.38 to 1 in the light theme and 9.59 to 1 in the dark theme.

The [Windows transfer test](../crates/scanna/src/scanner/wia/transfer/callback.rs) kept the third of four synthetic streams locked through the fourth callback.
The callback delivered the first pair immediately and the last pair in order after the lock was released.
The [AirScan loopback test](../crates/scanna/tests/airscan.rs) checked the second and fourth faces of one job.
The [library tests](../crates/scanna/tests/duplex_back.rs) cover blank fronts, unmatched fronts, multiple areas and interruption after a completed pair.
These checks use controlled inputs.
Physical feeder order remains unverified.

The [CLI tests](../apps/scanna/tests/commands/duplex_back.rs) check grouped TIFF output, the host command, page movement, recognition and invalid requests.
Each of the four extracted executables produced searchable color and grayscale PDFs from the same four sample faces.
MuPDF and Poppler recovered the number 42871 from all 96 pages across the original, corrected and selected outputs.
Whole-stack correction turned pages 2 and 4.
Selecting pages 2 through 4 turned only page 3.
The lossless grayscale samples matched the exact reversed sequence on each turned face.
For color, rotating before JPEG encoding can change the decoded samples.
The decoded RGB values matched independently exported references in the same orientation.
The colored markers also moved to the opposite corners on exactly the expected pages.

## Skipping blank backs

[ScanPro](https://github.com/mica-alex/ScanPro#scanpro) describes discarding blank backs of one-sided originals during duplex acquisition.
Scanna offers [a source setting and a separate review command](../README.md#skip-blank-backs).
The default keeps all sides.
A blank front stays in its position even when both sides of the sheet are blank.
This check does not separate documents at blank sheets.

The [mixed sample](../crates/scanna/src/scanner/sample.rs) supplies eight sides with four blank images.
Sides 2 and 6 are blank backs.
Sides 3 and 5 are blank fronts.
The filter keeps sides 1, 3, 4, 5, 7 and 8.

The [library tests](../crates/scanna/tests/blank_backs.rs) check transparent and 16-bit originals, empty crops of printed backs and incomplete transfers.
The [console tests](../apps/scanna/tests/commands/blank_backs.rs) report sixteen sides across two batches.
Each group contains twelve ordered half-page views.
The same tests check original numbering after moves, host overrides, conflicting options and existing output files.

The [desktop scenario](../apps/scanna/examples/verify_desktop.rs) enables the filter from the Scan menu and finishes a feeder series early.
Undo restores the eight original sides.
The Tools command marks two backs and focuses the first match.
Deletion, undo and the keyboard commands reproduce the same six sides.
[Insertion tests](../apps/scanna/src/desktop/workspace/tests/placement.rs) cover recovery before undoing the insertion.
[Series tests](../apps/scanna/src/desktop/workspace/tests/series.rs) check recounting, crop failures and interruptions.
The [pointer test](../apps/scanna/src/desktop/layout/menu/interaction.rs) changes the source and checks the conflict with general blank removal.

The [layout test](../apps/scanna/src/desktop/layout/tests.rs) checks the full bounds of the three feeder fields against the clip rectangle at 580, 719, 720, 755, 756 and 780 points.
It runs in both themes at 100, 125, 150 and 200 percent scale.
At 720 points, an extra heading originally pushed the controls below the visible panel.
The group boundary now stays in place and the heading returns at 756 points.

The eight 0.2.30 layouts produced 768 frames.
Each included native resizes to 720 and 756 points.
The top and bottom edges of all three fields were visible after both resizes.
The sampled capitals of the new menu labels and shortcuts shared a vertical center.
Their minimum measured contrast was 8.38 to 1 in the light theme and 9.59 to 1 in the dark theme.

MuPDF on Windows and Poppler on Ubuntu reopened the filtered and original searchable PDFs from both programs in each archive.
All six retained grayscale images matched their counterparts byte for byte after correcting back orientation.
The four printed sides kept the searchable number 42871.
Neither retained blank front produced text.
These results use the sample feeder.
Physical feed order, paper tint and faint printing still require a device check.

## Recorded sheet sides

The mixed feeder reproduced a loss of two blank fronts in 0.2.30.
A second filter on the saved six-page TIFF treated pages 2 and 4 as backs.
Poppler found only four pages after conversion.
The recorded backs in that filtered stack actually occupy pages 3 and 6.

[Sheet sides](../crates/scanna/src/document/page/sheet_side.rs) now follow the completed face through callback delivery, splitting, movement, cleanup and replacement.
The [selection tests](../crates/scanna/tests/blank_backs.rs) check a stack with an unrelated insert, a replacement and two views per face.
The four back views in the twelve-page output have zero-based indices 4, 5, 10 and 11.
A missing page invalidates the whole edit before any side changes.

Scanna writes its own names in the standard TIFF [PageName field](https://www.loc.gov/preservation/digital/formats/content/tiff_tags.shtml).
The field identifies each view's side and whether the source passed the blank check.
The [decoder](../crates/scanna/src/document/page/tiff_side.rs) recognizes only the exact Scanna names.
Pixels still have to pass the blank check on import.
[TIFF tests](../crates/scanna/src/document/export/tiff.rs) cover an unknown name, ink under a false blank label and two BigTIFF pages with different sides and resolutions.

The [desktop checks](../apps/scanna/src/desktop/layout/pages/selection/tests.rs) cover mouse input, arrow keys, Alt shortcuts and Enter after correcting an invalid list.
The count, page numbers and action labels fit at 100, 125, 150 and 200 percent scale in both themes.
Across eight layouts, 103 frames per layout gave 824 native frames.
The sampled capitals of the side choices, the count and page digits, and the two action labels shared vertical centers in each row.
Sampled text in these rows reached at least 7.09 to 1 contrast in light mode and 8.60 to 1 in dark mode.
The no-match error reached at least 6.91 to 1 and 8.51 to 1 respectively.

Each native scenario selected the two remaining backs and checked the orientation of all six images after rotation.
Removing the four fronts left exactly two printed backs.
Undo restored all six pages.
Two independent flatbed captures started without recorded sides.
An invalid selection left both untouched.
Correcting the range paired the two scans and focused the second page.
Undo removed the pairing.

Both programs in both archives saved the mixed stack as TIFF and filtered it again into a second TIFF.
MuPDF on Windows and Poppler on Linux reopened searchable outputs from the second file.
The full stack had six pages, the fronts had four, the backs had two and the range from 2 through 5 had one back.
The pixels and recognized words matched the corresponding source views in every output.

## Interrupted scans and retained pages

The [file scanner tests](../crates/scanna/tests/file_scanner.rs) use a three-page TIFF at 254 DPI.
A 9 by 6 mm rectangle starts 1 mm from the left.
The first two images yield 90 by 60 pixels each, from column 10 through column 99.
The last image is too narrow.
Both completed pages match the snapshots delivered to the observer.
A request outside the first page returns an area error without exposing any scan.

A second fixture truncates the last TIFF directory.
A normal import returns two pages and one failure.
Preview and cancellation after the first page leave the damaged directory unread.
The file scanner and regular imports share [the same decoder](../crates/scanna/src/document/batch.rs).

The observer test interrupts a running acquisition thread at the second callback.
The [desktop worker tests](../apps/scanna/src/desktop/worker/tests.rs) disconnect the result channel with five completed pages and one more in transit.
All six survive in order despite the four-thumbnail limit.
An ordinary result supersedes the backup.
Neither test simulates process loss or a power failure.

The [series editing tests](../apps/scanna/src/desktop/workspace/tests/series.rs) remove an unrelated page, remove a tagged page, undo and redo.
The physical count and paused delay stay fixed.
A later partial capture retains the original group and the two new crops.
The error report distinguishes those two pages from all three still in the series.
Cleanup failure leaves the pages open for review and stops automatic filing.

The [W3C guidance on status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) and [Fluent message bar guidance](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage) informed the status area.
The [AccessKit test](../apps/scanna/src/desktop/layout/chrome/tests.rs) checks one stable, polite live region and uninterrupted typing focus.
The compact layout keeps the recovery message beside **Details** under both themes at 100, 125, 150 and 200 percent scale.
These checks inspect the accessibility tree and layout.
Spoken announcements still need a native screen reader.

Eight frames cover the two window sizes on Windows, X11, X11 at 150 percent and Wayland.
The ink centers of the paused countdown and **Resume** matched in each frame.
The centers of **Undo removal** and the adjacent status matched in seven frames.
The difference was half a physical pixel in the wide X11 frame at 150 percent.

The [command test](../apps/scanna/tests/commands/recovery.rs) requires the four encrypted crops to survive a late physical area error.
The extracted binaries also received two full sheets followed by a narrower page.
The destination and the first recovery name were occupied.
Both binaries reported the original error, returned status 1 and created `book.recovered-2.pdf`.
MuPDF on Windows and Poppler on Linux refused a wrong password.
Each reader recovered 75 by 150 and 225 by 150 pixels for each sheet with the right password.
The second crop of each sheet had a distinct pixel at (155, 62), white then blue.
All three preexisting files kept their SHA-256 digests.

## Functional comparison

These references describe the public feature sets used for assessment.
Coverage is tracked per behavior and does not imply compatibility with another application's settings files.

| Reference | Scanna behavior | Verification or gap |
| --- | --- | --- |
| [ScanPro acquisition](https://github.com/mica-alex/ScanPro#scanpro) | Per-page callbacks, preview bands, blank removal, duplex, repeated jobs and concurrent recognition | [Sample tests](../crates/scanna/tests/sample.rs) cover order and polling. [Finishing an active transfer](#finishing-an-active-transfer) covers waiting for the final batch and interrupting it safely. [Inspection during capture](#inspecting-sides-during-capture) covers physical sides while the transfer is open. [File groups](#file-groups-during-a-series) and [group changes](#changing-the-next-group) cover future scans. [Duplex groups](#duplex-groups) verify face order after blank removal. [Back rotation](#turning-duplex-backs) covers separate feeder batches and marked pages. [Blank backs](#skipping-blank-backs) checks filtering and review while preserving fronts. [Recorded sides](#recorded-sheet-sides) covers edited stacks and repeated TIFF filtering. [Interruption checks](#interrupted-scan-feedback) verify the last received regions. |
| [ScanPro editing](https://github.com/mica-alex/ScanPro#scanpro) | Insert, rescan, rotate, group, rearrange, remove, undo and redo | [Book spreads](#book-spreads-and-numbered-crops), [scan placement](#scan-insertion-and-replacement) and [selection moves](#moving-pages) exercise edits and retained pages. [Group assignments](#reusing-groups-on-selected-pages) cover reusing a name without retyping it. |
| [ScanPro orientation](https://github.com/mica-alex/ScanPro#scanpro) | Combine portrait and landscape pages and respect manual corrections during automatic orientation | [Target directions](#choosing-portrait-or-landscape) cover one-click changes and reversible orientation. [Mixed orientation checks](#manual-turns-on-mixed-pages) cover rotation, crop order, accessible captions and independent checks of searchable PDF output. |
| [ScanPro output](https://github.com/mica-alex/ScanPro#scanpro) | Direct and automatic filing, field insertion, filename preview, formatted dates, group limits and extra formats | [Filename editing](#local-verification-for-0269) covers insertion, corrections and layout stability. [Workflow tests](../crates/scanna/tests/workflow.rs) check traversal, collisions, grouping, date extraction and preview accuracy. [Command tests](../apps/scanna/tests/commands.rs) verify refusal to overwrite before acquisition. [Grouped export reports](#grouped-export-reports) cover filenames after a collision. [Status and recovery](#status-and-recovery-after-a-partial-save) covers the report during a partial save and retry. |
| [ScanPro PDF](https://github.com/mica-alex/ScanPro#scanpro) | Searchable PDF and original JPEG reuse for eligible unedited pages | [JPEG tests](../crates/scanna/tests/jpeg.rs) verify byte identity and cropped image replacement. |
| [ScanPro integrations](https://github.com/mica-alex/ScanPro#scanpro) | Bundled recognition, Windows OCR, Apple Vision and deterministic document naming | Automatic fallback passed on unpackaged Windows. Native Apple Vision read the sample on macOS. [Windows recognition with package identity](#windows-recognition-with-package-identity) passed on two synthetic pages using the console. The macOS SANE path needs hardware validation. |
| [ScanPro post-save action](https://github.com/mica-alex/ScanPro#scanpro) | Optional trusted program after each committed file | [Workflow tests](../crates/scanna/tests/workflow.rs) check successful execution, the single filename argument and recovery after a failed program. |
| [ScanPro naming](https://github.com/mica-alex/ScanPro#scanpro) | Per-group text, rendered image or both through a loopback service | [Protocol tests](../crates/scanna/tests/models.rs) cover Ollama and LM Studio listing and loading, compatible chat, filtering, redirect rejection and filename isolation. A local Ollama model produced the same name for all three input modes. The compatible route passed against the local Ollama server. LM Studio still needs a live check. |
| [Open Scanline sources](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | WIA on Windows, Image Capture on macOS and SANE on all three systems | [Backend tests](../crates/scanna/src/scanner/mod.rs) check distinct device IDs and discovery after one driver fails. Linux exercised [one-pass and three-pass color](#sane-color-transfers). Windows exercised SANE initialization and enumeration. |
| [Open Scanline scan area](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#scan-area) | Choose a sheet, orientation or rectangle in millimeters or pixels before scanning | [Physical scan area](#physical-scan-area) covers complete rectangles, profiles and series. [Independent scan dimensions](#independent-scan-dimensions) covers either axis, sheet overrides and limits from the source. |
| [Open Scanline file sources](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#scan-area) | Reopen a local image or a TIFF for each acquisition | [Source tests](../crates/scanna/tests/sample.rs) cover TIFF preview, multiple pages and paths containing reserved characters. [Interruption tests](#interrupted-scans-and-retained-pages) verify partial recovery and early termination. |
| [Open Scanline portable packaging](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#portable-package) | Native ZIP containing one or both builds, the manual and notices | [Command tests](../apps/scanna/tests/commands.rs) check the MIT text, binary length, SHA-256 digest and refusal to replace existing output. |
| [Open Scanline host integration](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#desktop-and-host-modes) | Versioned JSON status and single-job acquisition for a local host | [Command tests](../apps/scanna/tests/commands.rs) cover isolated settings, invalid input, capture, quiet mode and collisions. A TWAIN-capable host remains external. |
| [Open Scanline maintenance](https://github.com/sebastianspicker/open-scanline#what-you-can-do) | Inspect device actions, calibrate and focus when advertised by SANE | Library and CLI tests cover simulated actions, invalid requests and devices with no reported support. Real cycles are pending. |
| [Open Scanline processing](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Regions, curves, balance, film, dust, grain, sharpening, descreening, orientation and cleanup | RGB dust filtering needs a physical film comparison. |
| [Open Scanline histogram](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#desktop-and-host-modes) | Inspect the distribution of image levels | [Pixel checks](#image-histogram) cover full-depth counts. [Interaction checks](#histogram-interaction) cover live changes to the focused crop. |
| [Open Scanline tone controls](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Apply tone and restoration settings to high-depth scans and edit curve points by keyboard | [Channel tests](#high-depth-adjustments) compare 16-bit pixel data and verify the keyboard path through Undo. Physical scanner depth still depends on the driver. |
| [Open Scanline scanner profiles](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#pdf-and-scanner-profile-export) | Fit or load an affine RGB transform shared across the desktop, library and CLI | [Calibration tests](../crates/scanna/src/document/processing/calibration/) cover channel mixing, offsets and singular inputs. An executable test verifies pixels and preservation of the destination. A physical reference chart is pending. |
| [Open Scanline batch output](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Numbered contact sheets, TIFF compression and automatic BigTIFF | [Batch tests](../crates/scanna/tests/workflow.rs) cover group order and collisions. [TIFF groups](#tiff-groups) cover selected metadata on export and import. [Sheet tests](../crates/scanna/src/document/contact.rs) exclude hidden crop pixels. [TIFF tests](../crates/scanna/src/document/export/tiff.rs) verify offset selection, page order and resolution. |
| [Open Scanline page files](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#batch-output) | Save single images as the scanner delivers pages | [Live file reports](#live-file-reports) checks file availability before the transfer ends. [Page copies during capture](#page-copies-during-capture) checks the first files before the next physical side. [Page copy window](#page-copy-window) checks the native series and its file report. [Capture groups in TIFF page copies](#capture-groups-in-tiff-page-copies) checks named crops after cancellation. |
| [Open Scanline batch recovery](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#batch-output) | Keep completed pages when a later crop, reader or export fails | [Scan recovery](#failed-scan-exports) checks ordered files and protected fallback after acquisition. [Grouped export reports](#grouped-export-reports) distinguish saved and failed destinations. A full or inaccessible destination can still prevent recovery. |
| [Open Scanline JPEG XL quality](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Set quality for JPEG and JPEG XL | [JPEG XL quality](#jpeg-xl-quality) covers the shared level, independent overrides, old profiles and transparency. The [desktop checks](#export-quality-controls) exercise the same settings. |
| [Open Scanline PDF compression](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#batch-output) | Automatic lossless grayscale, packed monochrome and 16-bit image streams | [Sample comparisons](#pdf-image-precision) cover automatic selection and an explicit JPEG override. |
| [Open Scanline existing files](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#existing-files-and-permissions) | Protect existing files and retain Unix access bits on replacement | [Changes during a series](#changes-during-a-series) cover external edits and recovery. [Existing file choices](#existing-file-choices) cover keyboard actions and numbered copies. |
| [Open Scanline export](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Multipage PDF and TIFF, raster formats, batch conversion, piped and file-based PDF passwords | [Protection tests](../crates/scanna/tests/protected.rs) verify decryption, Unicode handling, group limits and rejection of unprotected companion files. |
| [Open Scanline OCR models](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#ocr) | Install a local OCR pair, inspect it and pin its hashes in a profile | [Command tests](../apps/scanna/tests/commands.rs) cover first use, invalid updates, two-sided PDF export, damage detection and repair. [Profile tests](../crates/scanna/tests/recognition.rs) verify a saved pair after the current selection changes. |
| [Open Scanline offline OCR](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md#ocr) | Separate 5 by 7 capitals and digits, word positions and searchable output | A rotated label reads as two words in JSON and PDF. Fonts outside the [fixed alphabet](../crates/scanna/src/document/glyph.rs) require another reader. |
| [Open Scanline network scanning](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | eSCL status polling, cancellation during a blocked transfer and a private CA list | HTTP tests cover [withdrawn scan modes](#when-an-airscan-mode-disappears), delays and interrupted duplex capture, including a [change of sample depth](#portable-airscan-exports). HTTPS tests use a private authority for a single origin. Pinning a device certificate with an invalid hostname is unsupported. |
| [Open Scanline network timeouts](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Set separate header and whole page limits | [Deadline checks](#airscan-response-and-page-deadlines) cover the process settings, CLI precedence and in-flight changes. [Native controls](#airscan-timing-controls) cover keyboard editing. [Private HTTPS](#airscan-over-private-https) covers waiting for the body after a retry. |
| [Open Scanline model workers](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Application-managed child processes for local ONNX files, OCR pair installation and recognition | [Worker tests](../apps/scanna/tests/worker.rs) check crop isolation, text direction, malformed requests, model rejection and recovery. The worker runs with the operator's permissions. |
| [Open Scanline extensions](https://github.com/sebastianspicker/open-scanline/blob/main/docs/usage.md) | Local printed-text recognition with bundled ONNX models | [Inference tests](../crates/scanna/tests/inference.rs) cover user-selected models and numeric samples. JPEG XL round trips through a separate decoder. The optional Tesseract interface read the sample on Ubuntu with French and English data. |
| [pagescan acquisition](https://docs.rs/pagescan/latest/pagescan/) | Discovery, capability checks, synchronous acquisition, background task, cancellation and device reservations | [Legacy WIA](../crates/scanna/src/scanner/wia/legacy/) tests cover source capabilities, memory bitmaps, rewritten bands and cancellation. Physical drivers still need testing. |
| [pagescan background handles](https://docs.rs/pagescan/latest/pagescan/struct.ScanHandle.html) | [ScanHandle](../crates/scanna/src/scanner/acquisition/handle.rs) shares progress, cancellation and timed waits through the end of one callback. The polling owner retains its separate stop behavior. | [Background acquisition](#background-acquisition) covers dropping every handle, concurrent waits, staged cancellation, network interruption and a virtual feeder. Native macOS event delivery still needs testing. |
| [pagescan stalled driver calls](https://docs.rs/pagescan/latest/pagescan/) | Bound waits for WIA and SANE, count outstanding calls and keep delivered pages. | [Source recovery](#keeping-the-capture-panel-stable-through-a-source-change) verifies the return of a configured mode. [SANE lookup recovery](#recovering-a-sane-lookup) covers retries after a timeout. [Driver recovery](#recovery-from-stalled-local-drivers) covers simulated SANE and the Windows bitmap callback. [Partial SANE input](#sane-input-before-the-first-preview-row) covers slow reads, empty reads and a blocked second side. Image Capture uses its own event loop. |
| [pagescan side count](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_PAGES.html) and [total size](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_SCAN_BYTES.html) | Limit pages and total size per acquisition. | [Acquisition checks](#limits-during-acquisition) account for completed pages and [header checks](#checking-the-next-side-before-decoding) enforce the remaining allowance. The defaults are 500 sides and 4,096 MiB. The [pagescan total](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_SCAN_BYTES.html) is 4,000,000,000 bytes. |
| [pagescan input bytes](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_PAGE_BYTES.html) and [pixels](https://docs.rs/pagescan/latest/pagescan/constant.MAXIMUM_PAGE_PIXELS.html) | Limit each stream to 1,000,000,000 bytes and each decoded side to 250,000,000 pixels by default. | [Page limits](#input-bytes-and-pixels-per-side) apply across acquisition sources alongside [SANE limits](#sane-size-limits-and-interrupted-transfers). Physical driver behavior and native Image Capture remain unverified. |
| [pagescan streaming](https://docs.rs/pagescan/latest/pagescan/fn.scan_with_pages.html) | Deliver one-based physical pages by value on the calling thread and report the count separately. | [Streaming completed pages](#streaming-completed-pages) covers snapshot lifetime, cancellation, observer order, incomplete pairs and late crop errors. Physical driver staging still needs measurement. |
| [pagescan output](https://docs.rs/pagescan/latest/pagescan/output/) | Ordered snapshots, folder output and multipage PDF | [Executable tests](../apps/scanna/tests/commands.rs) run the compiled binary on synthetic images. |

The custom title bar keeps acquisition in the main window.
The menu uses [Windows access key guidance](https://learn.microsoft.com/en-us/windows/apps/design/input/access-keys).
Window controls and file actions draw on [GNOME header bars](https://developer.gnome.org/hig/patterns/containers/header-bars.html) and [Apple file management guidance](https://developer.apple.com/design/human-interface-guidelines/file-management).
File windows use native viewports and asynchronous directory reads to keep other windows usable.

The [Microsoft transfer reference](https://learn.microsoft.com/en-us/windows-hardware/drivers/image/data-transfer-between-windows-vista-application-and-legacy-driver) describes the memory bitmap format and repeated feeder calls.
[WIA 1](https://learn.microsoft.com/en-us/windows-hardware/drivers/image/wia-dps-pages) and [WIA 2](https://learn.microsoft.com/en-us/windows-hardware/drivers/image/wia-ips-pages) count each side of a duplex sheet as a page.
The legacy backend requests one sheet per call, with two faces requested in duplex mode.
Both Windows backends read back the negotiated limit before transferring a limited batch.
A native Linux run with the virtual flatbed produced two 944 by 1181 RGB images at the 300 dpi fallback resolution.
Ten feeder pages were grouped into two PDFs with five pages each.
An acquisition limited to three faces on the same virtual feeder returned a three-page PDF.
Combining `--pages 3` with `--max-pages 2` produced a two-page file followed by a single-page file.
The [AirScan tests](../crates/scanna/tests/airscan.rs) check that a two-face limit releases the job before the next request and that a missing back side leaves the front available.
Image Capture requests a stop after receiving the selected count.
The device may have advanced paper by then.
The [SANE test backend](https://www.sane-project.org/man/sane-test.5.html) is a software driver.
Its output exercises the system scanning interface without operating a physical device.

### AirScan connection tests

See [AirScan color negotiation](#airscan-color-negotiation) for RGB48 and Grayscale16.
The [portable checks](#portable-airscan-exports) cover recovery after a change of precision.
See [saved profiles in the portable packages](#saved-profiles-in-the-portable-packages) for jobs blocked before paper moves.

The [loopback scanner](../crates/scanna/tests/airscan.rs) accepts one job and controls when each page becomes available.
The client handles status 202, 429 and 503 with [Retry-After](https://www.rfc-editor.org/rfc/rfc9110.html#section-10.2.3) in seconds or HTTP date form.
Without a valid header the delay grows from 250 milliseconds to two seconds.
The [configured limits](#airscan-response-and-page-deadlines) reset for each new page response.
The server can withhold the second side until it receives a cancellation.
The test checks that the release request arrives once and the first side survives.

An independent loopback HTTPS fixture created a temporary issuer and a server certificate for the IPv4 loopback address.
The CLI rejected an unknown issuer, a mismatched port, a modified authority fingerprint and the wrong server name before any HTTP request reached the scanner.
With the expected authority the fixture recorded capabilities, creation, transfer and release and checked the exported image dimensions.
The [authority loader](../crates/scanna/src/scanner/airscan/trust.rs) checks the PEM digest before selecting a [custom root](https://docs.rs/ureq/latest/ureq/tls/enum.RootCerts.html).
The provider is `rustls-rustcrypto 0.1.0-pre.0`, a prerelease dependency.
Physical HTTPS devices and multicast discovery still need a live network test.

### Physical scan bounds

| Backend | Representation | Evidence |
| --- | --- | --- |
| [SANE](https://sane-project.gitlab.io/standard/api.html) | Four edge coordinates in millimeters or device pixels | Ubuntu test driver returned 590 by 295 pixels for 50 by 25 mm at 300 dpi and rejected an out-of-range rectangle. |
| [WIA](https://learn.microsoft.com/en-us/windows-hardware/drivers/image/wia-ips-xextent) | Origin and size in pixels at the two negotiated resolutions | Settings are read back before transfer. Hardware verification is pending. |
| [Image Capture](https://developer.apple.com/documentation/imagecapturecore/icscannerfunctionalunit/scanarea) | Rectangle converted to the current measurement unit | Target checks pass. An actual device is needed to verify the accepted rectangle. |
| [AirScan](https://mopria.org/mopria-escl-specification) | Offsets and size in units of one three-hundredth of an inch | The local server checks all four coordinates. |

## Large image sets

The [contact sheet renderer](../crates/scanna/src/document/contact.rs) processes one cropped page at a time.
Each row adapts to the tallest thumbnail and keeps numbering within the current group.
A separate grid limit allows several overviews for a single multipage document.

The [TIFF encoder](../crates/scanna/src/document/export/tiff.rs) estimates the data size from the visible dimensions, number of channels and bit depth.
It reserves extra space for image directories, strip tables and compression overhead.
Small documents keep 32-bit offsets.
Large documents use the [64-bit BigTIFF layout](https://libtiff.gitlab.io/libtiff/specification/bigtiff.html).
The [large-file test](../crates/scanna/tests/large_tiff.rs) checks that the final directory actually lies above the 32-bit range and compares every decoded byte of the last image with the source.
Separate Windows and Ubuntu tests each wrote 344 pages in 4,330,062,861 bytes and verified the last directory at byte 4,330,062,565.
The file used synthetic noise and was removed when the test finished.
On Linux, five pages from the virtual SANE feeder produced one TIFF and two contact sheets with a two-by-two grid.

## SANE color transfers

The [SANE image format](https://sane-project.gitlab.io/standard/environment.html#image-transmission) packs eight one-bit samples of one channel into each byte.
A group of eight RGB pixels uses three bytes.
The [decoder](../crates/scanna/src/scanner/sane/raster.rs) uses the same byte and bit offsets for live previews and finished pages.
Only one-bit grayscale reverses the polarity.
Tests cover the first pixel past a byte boundary, unused bits in a partial group and a padded row.

The [header checks](../crates/scanna/src/scanner/sane/raster/transmission.rs) compare the declared width and row length before reading any image data.
A three-pass scan accepts channels in any order and allows an initially unknown height.
A repeated channel, extra plane, inconsistent size or truncated row rejects the page.
An empty tray can finish a batch only between pages.

The [Linux driver test](../apps/scanna/tests/sane.rs) compares one-pass color with separate green, blue and red planes from the same virtual scanner.
The initial 0.2.14 PNG differed from the [SANE test pattern](https://gitlab.com/sane-project/backends/-/blob/1.2.1/backend/test-picture.c#L336) at 21,364 of 30,772 pixels.
Its three-pass counterpart matched every pixel.
An independent check decoded each corrected file with ImageMagick and calculated the expected color from the pixel coordinates.
The single pass and all six channel orders matched the 157 by 196 pattern.
Both extracted Linux executables also scanned four pages into a multipage TIFF.
All 676,984 pixels matched across the 22 PNG and TIFF views.
These checks use the virtual test backend.

## Interrupted scan feedback

The [workspace tests](../apps/scanna/src/desktop/workspace/tests.rs) interrupt the second batch after changing the pending profile.
The two completed sheets retain all four regions and their original group.
The status reports two pages from the interrupted batch.
A cancellation also counts the split pages.
The feeder stays stopped and the retained pages remain unsaved.

Following [Fluent message guidance](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage), the status summarizes the result and **Details** explains how to check the last sheet.
The [layout tests](../apps/scanna/src/desktop/layout/chrome/tests.rs) measure the recovery instructions before the technical cause in both themes at 100, 125, 150 and 200 percent.
They check the standard window and its minimum width with single-sided and duplex advice.

## SANE recovery

An unrestricted virtual feeder run on Ubuntu stopped after page one with libsane 1.2.1.
The captured call stack showed the [test backend](https://gitlab.com/sane-project/backends/-/blob/1.2.1/backend/test.c) waiting inside thread creation during the next start.
A separate flatbed test produced a complete page before blocking in `_dl_close` inside `sane_dll_exit`.
The original timeout recovered that page after 300 seconds but reported an incomplete transfer.
[Debian bug 1145428](https://www.mail-archive.com/debian-bugs-dist%40lists.debian.org/msg2118243.html) describes a similar intermittent hang in the SANE reader thread during cancellation.
The observations here do not identify the exact trigger.

One 0.2.14 run with Ubuntu's libsane 1.2.1 stopped after the first page of a three-page test feed at 150 dpi.
Scanna reported the incomplete transfer and recovered the first page.
Three repetitions in each build passed the normal and stalled-driver tests with unchanged deadlines.
The independent `scanimage` program completed 300 three-page batches and 2,500 two-page batches without reproducing the stall.
A separate check of the extracted desktop program reported another interrupted three-page job in the seventh batch.
Scanna again recovered the first page.
A diagnostic run checked 300 three-page batches in sequence and another 800 with four concurrent clients.
A final run of the original 300-batch check also completed.
Poppler confirmed all 4,200 pages across the 1,400 successful batches.
These passes cannot rule out another intermittent stop.

The 0.2.15 desktop executable stopped on batch 275 in a separate three-page run.
It reported the interruption and one recovered page.
A direct client of Ubuntu's libsane 1.2.1 completed 4,000 three-page transfers.
In four independent streams of `scanimage` jobs, 4,064 jobs finished and two stalled when starting page two.
Both stalled processes were waiting on a futex without any Scanna process handling their scans.
The symptom can occur outside Scanna.
The exact cancellation or locking sequence remains unknown.

The extracted Scanna program subsequently completed 800 three-page batches across four clients.
The original 300-batch run also completed with the same ten-second inactivity limit.
Poppler confirmed 3,300 pages across those two checks.
Neither run proves that the underlying driver issue is resolved.

Both extracted Linux executables were also tested with the private SANE process suspended after one completed sheet.
The test exercised a two-second inactivity timeout and an explicit interrupt separately.
Each run preserved the original file and recovered the two regions in a separate password-protected PDF.
Poppler rejected access without the password and measured the page widths as 56.64 and 169.92 points.
The timeout returned status 1 and the interrupt returned 130.
No transfer directory remained.

Scanna isolates each SANE transfer and accepts only complete page files from its private directory.
The [packet tests](../crates/scanna/src/scanner/sane/worker/packets.rs) check 16-bit samples, resolution, interrupted writes and invalid preview dimensions.
The [Unix tests](../crates/scanna/src/scanner/sane/worker/job.rs) check cancellation, inactivity and recovery of two completed pages when a child ignores its control pipe.
After the device closes, the child publishes the page count and transfer result before calling `sane_exit`.
The parent allows two seconds for library shutdown, even with no transfer deadline.
A stalled shutdown test confirms the page survives that deadline without a false interruption.
The [report tests](../crates/scanna/src/scanner/sane/worker/outcome.rs) reject missing, damaged and inconsistent reports and preserve a driver error.
The [Linux test](../apps/scanna/tests/sane.rs) suspends only the test job's own SANE process.
It starts the timeout check after the first snapshot and the interrupt check after the second.
The driver can publish another page before the stop takes effect.
A controlled delay reproduced this with two published pages and just one snapshot in the parent.
Both pages appeared in the recovered PDF.
The test now waits for the stopped state and checks the highest published page number before counting snapshots.
It compares the exact total with the recovered PDF, checks the exit status and original bytes, and verifies that the transfer directory is gone.
Two more runs in each configuration repeated both stops with the same deadlines.
The [desktop test](../apps/scanna/src/desktop/workspace/tests.rs) keeps the completed batch and the partial transfer without scheduling a new feed.
A separate run of both extracted Linux programs used four concurrent clients.
It checked 72 flatbed areas and 24 ten-page virtual feeder jobs.
All 312 pages passed the dimension or page count check.
No transfer directory remained in any job folder.
It does not establish that a physical device will release its paper after an interruption.

## Windows SANE

The [optional loader](../crates/scanna/src/scanner/sane/windows.rs) accepts an absolute drive path to a trusted DLL.
Relative names, UNC paths and directories fail before loading.
The [loader flags](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryexw) restrict dependency lookup to the library directory and System32.
The [MSYS2 UCRT64 build](https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-sane) of SANE 1.4.0-4 initialized, enumerated an empty backend list and shut down twice in one process.
A separate process reproduced a crash inside `sane_init` with `SANE_DEBUG_DLL=3`.
Scanna now rejects Windows SANE debug settings before calling the driver.
The [host test](../apps/scanna/tests/commands.rs) verifies a recoverable error without file output or WIA fallback.
This build has no virtual test backend.
Image transfer on Windows still needs a compatible device.

## Duplex groups

The [group test](../apps/scanna/tests/commands/group_selection.rs) takes two regions from each face of two simulated sheets at 150 dpi.
The right-hand region contains only white pixels.
After blank removal, the test assigns `Front,Back,Front,Back` and reopens the two TIFFs.
It checks each 660 by 820 pixel image against four possible positions of the blue sheet markers.

The extracted Windows and Linux executables repeated the scan with password-protected PDF output.
MuPDF and Poppler both rejected a wrong password and decoded the four images with the supplied password.
The front file held faces 1 and 3.
The back file held faces 2 and 4.
Both readers reported the same dimensions and marker order as the TIFF test.
This verifies document processing after the source supplies face order.
Physical feeder order still requires the device tests.

## Print preview

The [preview tests](../crates/scanna/tests/print_preview.rs) compare source page numbers, area order and dimensions for one copy before the printer applies its settings.

The [review step](https://www.w3.org/WAI/WCAG22/Understanding/error-prevention-all.html) lets the operator check the chosen content before [submitting the job](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/print-from-your-app).

| Case | Expected result |
| --- | --- |
| Single column | Preserve the red column at x = 1000 in a blue 2001 by 21 image through four orientations. |
| Book spread | Keep both halves free of pixels from the other half after resizing. |
| Repeated page numbers | Show each source once in document order with one view per area. |
| Empty or invalid selection | Remove the previous preview and prevent submission. |
| Multiple copies | Show one copy and display the copy count separately. |

The print preview crops the full source before reducing the image.

The [interaction test](../apps/scanna/src/desktop/layout/peripherals/print/interaction.rs) corrects a range, changes pages and returns from the enlarged preview at 150 percent scale.

The [desktop scenario](../apps/scanna/examples/verify_desktop.rs) also exercises `Alt+Right`, `Alt+V`, Page Down and the current page option.

The sample portrait grew from about 178 to 716 logical points wide and remained centered to within one physical pixel across all eight layouts.

The [command tests](../apps/scanna/tests/commands/print_preview.rs) reject conflicting options and existing destinations before acquisition.

Both programs in each extracted archive produced four rotated 820 by 660 views from a duplex sample with two areas per side.

Stopping a manual series early preserved two 660 by 820 views in an encrypted PDF without running the saved profile's program.

MuPDF on Windows and Poppler on Ubuntu rejected an incorrect password and found no text layer in the previews.

The [private CUPS test](../apps/scanna/tests/cups.rs) verified an empty queue after preview and identical PDF bytes in the subsequent held job.

Printer margins, physical output and driver scaling require separate checks.

## Print submission

The [Linux print test](../apps/scanna/tests/cups.rs) starts a separate [CUPS scheduler](https://openprinting.github.io/cups/doc/man-cupsd.html) on a private Unix socket.
The test requires the client to confirm that socket before it creates a stopped queue.
The test temporarily refuses new jobs and checks that Scanna reports rejection before reading a missing scan source.
The scheduler must still have no jobs.
The private queue stays empty after a failed second crop, an interrupted series and a queue rejection between sheets.
Scanna reported one, two and four recovered pages respectively.
The first job requested three copies, but its recovery PDF held only one completed 300 by 500 pixel view.
The canceled command returned status 130.
Each recovery directory was private to its owner.
The [library test](../crates/scanna/tests/scan_recovery.rs) verifies two distinct recovery paths, unchanged bytes in the first file and page order in both.
The [CLI test](../apps/scanna/tests/commands/recovery.rs) verifies that an invalid series command skips the configured program and leaves the expected encrypted single or grouped files.

It then accepts jobs on the stopped queue without running a printer backend.
On Ubuntu the test reopened the two-page spool PDF and verified two copies, landscape orientation and fit scaling in the job attributes.
An out-of-range page leaves the queue unchanged.
Requesting page 2 twice from the same two-page TIFF produces one page in the second spool file.
The third job selects `Travel, Lyon` and skips blank pages.
The spool PDF contains only the first and fourth images, 120 and 108 pixels wide, in that order.
The test excludes the third image from `travel, lyon`, checks that a missing or blank-only choice produces no job and compares the source TIFF byte for byte.
The [CUPS destination options](https://openprinting.github.io/cups/doc/cupspm.html) and [IPP queue acceptance](https://www.rfc-editor.org/rfc/rfc8011.html#section-5.4.23) distinguish a stopped queue from a refusal.

Windows uses the [printer information record](https://learn.microsoft.com/en-us/windows/win32/printdocs/printer-info-2) and the [work-offline attribute](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-printer).
A USB queue with normal status and offline mode set appeared as **Offline mode** in both themes and the console.
Its name stayed unchanged in the plain printer list.
The [selection tests](../apps/scanna/src/desktop/workspace/peripherals/print_panel.rs) preserve the requested destination when a queue disappears or the default changes.
The [print window tests](../apps/scanna/src/desktop/layout/peripherals/print/tests.rs) check both window sizes, two themes and four scales.
The [GNOME printing guide](https://help.gnome.org/gnome-help/printing-select.html) describes lists of page numbers and inclusive ranges.
The range field keeps its [label and validation message](https://fluent2.microsoft.design/components/web/react/core/field/usage) visible beside the input.
The [group list](https://fluent2.microsoft.design/components/web/react/core/dropdown/usage) shows a single choice with a separate label.
The test checks the centers of the range controls, field text, orientation, copies and footer within one logical pixel.
It also uses successive arrow presses after `Alt+G` to distinguish `Café` from `CAFÉ` while keeping the main selection intact.
The native script checks `Alt+R` on a five-page document.
Entering `1, 6` gives zero printable pages and keeps the error next to the field.
Replacing it with `5, 1, 3-5` gives four distinct pages.
Switching to the Book group gives two.
The script closes the window with Escape before submitting anything.

The two themes on Windows, X11, X11 at 150 percent and Wayland yielded eight range frames and eight group frames.
The first capital in the field label and the first digit or capital in the field had matching vertical ink centers in all 16 frames.
The strongest error text pixels measured 6.91 to 6.96 against the light background and 8.51 against the dark background.
These ratios use the [relative luminance formula](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) and exclude the partially blended glyph edges.
These checks cover Windows discovery and CUPS submission.
They leave physical output and Windows job submission for separate verification.

## Local model checks

The [model protocol tests](../crates/scanna/src/inference/worker/protocol.rs) reject oversized or malformed headers and verify that the transmitted image excludes hidden pixels and the page name.
An independent client process compares a rotated crop against a direct inference result.
The test rejects a non-model before running the valid detector and checks that the OCR result excludes the cropped document number.
The [client settings tests](../apps/scanna/tests/settings.rs) check environment defaults, explicit command-line overrides, hidden values in help and rejection of a relative authority path.

An isolated [Ollama server](https://docs.ollama.com/faq) ran on loopback with cloud access disabled.
The console listed an installed vision model, loaded it and confirmed the change in status.
The original unconstrained request exceeded 90 seconds.
The updated request uses [structured output](https://docs.ollama.com/capabilities/structured-outputs), zero temperature and [disabled thinking where available](https://docs.ollama.com/capabilities/thinking).
The test used the synthetic sample with image only, text only and both inputs.
All three requests returned successfully and produced `Document Paper and light 0001.pdf` in separate directories.
MuPDF reopened all three one-page files and a byte comparison found identical content.
This checks the integration with one local model.
The same server exposed its [compatible chat interface](https://docs.ollama.com/api/openai-compatibility) over loopback.
An unconstrained text-only reply failed JSON decoding.
With the filing schema and zero temperature, all three input modes produced `Scanna Library Document 0001.pdf`.
MuPDF reopened the three single-page documents and their SHA-256 digests matched.
The protocol tests also cover one retry when a server explicitly declines the schema, unrelated errors and a second refusal.
The [LM Studio format](https://lmstudio.ai/docs/developer/openai-compat/structured-output) is exercised with a local test server.
Filing accuracy and response time depend on the document, model and host.

## Searchable text

The [reader tests](../crates/scanna/tests/recognition.rs) check a separate layer for each crop, including empty areas.
The [console tests](../apps/scanna/tests/commands/group_selection.rs) read two selected scans from three inputs.
The first retained scan has two custom areas.
The second uses both sides of the spread.
After a 90 degree turn, the four records contain an empty layer, the heading, the full text and another empty layer.
The two populated layers report three clockwise quarter turns and word coordinates within the upright crop.
Invalid page numbers, conflicting options and invalid rectangles produce no partial output.

Both executables from each Windows and Linux archive reproduced those four records.
The [model test](../apps/scanna/tests/commands.rs) compares the model output for the rotated left half against a separate image cropped to 660 by 820 pixels and turned 270 degrees.
The samples matched the prepared image and differed from those for the rotated whole page.
The four packaged executables repeated the comparison with a PNG from `convert`.
The original image digest stayed unchanged.

### Reading window

The [GNOME guidance on destructive actions](https://developer.gnome.org/hig/patterns/feedback/dialogs.html) informed the choice between undo and confirmation.
The main window lets the operator undo a page removal.
The reading window asks before replacing edited text and emphasizes **Keep edits**.
The [Fluent guidance on message content](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage) informed the short explanation next to the copy controls when the document is empty.

The [desktop scenario](../apps/scanna/examples/verify_desktop.rs) corrects the first page of five and visits the second.
It returns to the first, frames a spread in the main window and closes the reading window.
It removes every page and uses `Ctrl+Shift+T` to reopen the edited text.
The second opening checks the child center against the main window again.
A refresh attempt with an empty document leaves the correction intact.
The script restores all six output pages with undo and issues the reading command again.
Both the command and **Keep edits** preserve the correction.
After **Replace edits**, the scenario checks the new reading, reaches page six and undoes the crop in the main window.
The [workspace test](../apps/scanna/src/desktop/workspace/reading.rs) also checks reopening edited text and retaining it after a failed reading.
The [menu test](../apps/scanna/src/desktop/layout/menu/tests.rs) checks the accelerator and the Page menu after removing the last source.
The [window tests](../apps/scanna/src/desktop/layout/tools/reading/tests.rs) intercept the copy commands before they reach the system clipboard.
An empty document cancels a pending replacement and leaves copying enabled.
Copying uses the current draft.
Exporting uses the last applied correction or the original reading.

The layout checks cover 500 by 370 and 580 by 460 in both themes at 100, 125, 150 and 200 percent.
Across eight native layouts, the first capitals in **Page**, **Book** and **Next** shared the same vertical center.
The initial capitals in **Copy page** and **Read again** also aligned.
The header, guidance and secondary actions measured at least 8.51 to 1 in the light theme and 9.59 to 1 in the dark theme.
A second check sampled the primary and secondary actions in ten states across the eight layouts.
The initial capitals aligned in all 80 frames, including **Apply edits** after a failed correction and **Restore OCR** after success.
Including the primary action, the lowest measured ratios were 7.09 to 1 in light mode and 8.60 to 1 in dark mode.
Unselected text in the editor measured 14.17 and 14.93 to 1 respectively.
The error message and **Reset line** had the same vertical center in all eight layouts.
The message measured 6.91 to 1 in the light theme and 8.51 to 1 in the dark theme.
The link measured 7.09 and 8.66 to 1.
The selected text measured at least 5.43 and 5.18 to 1.
The sampled selection background disappeared completely after the reset.

In the File menu, the two export labels were 38 logical points apart at both tested scales.
The first capital in **Export searchable PDF** aligned with the initial P in PDF.
The initial capitals in **Export** and its keyboard shortcut also aligned.
The minimum contrast among those menu samples was 8.51 to 1 in the light theme and 9.59 to 1 in the dark theme.

### Applying and restoring corrections

The [correction tests](../crates/scanna/tests/corrections.rs) replace the number on one half of a spread and reopen the output at four orientations.
They compare the original word bounds and the rendered pixels, including a separate copy of the input.
Moving an unchanged crop retains its correction.
Changing that crop clears it without clearing its neighbors.
A fingerprint covers the rendered crop, orientation, reading and word positions.
A pixel outside the crop has no effect on the fingerprint.

The [workspace tests](../apps/scanna/src/desktop/workspace/reading/apply/tests.rs) edit the first two views and reject an incompatible final view.
The document, groups and history remain unchanged until every edit passes.
Changing the selection during restoration keeps the applied corrections.
Saving only the pixels or only the text leaves the unsaved indicator visible.
A full searchable PDF clears it.

Two Ubuntu workspace tests exceeded their eight-second limit while the large TIFF checks ran on both hosts.
The same pair passed in 3.35 to 3.42 seconds across three isolated runs.
They also passed in the full workspace with the large TIFF checks scheduled separately.
The input image, reader and deadline stayed unchanged.

The desktop scenario opens a searchable PDF destination before applying a correction.
Saving fails until the operator updates the destination with `Alt+U`.
The scenario reopens the PDF and the text export, restores automatic recognition and undoes both changes separately.
MuPDF and Poppler matched the words in the text export on all six pages in each of the eight layouts.
Only page one contained `90210`.
Selecting the number and then the full line in MuPDF returned the exact text for each of the first two pages.
After accounting for the quarter turn, the corrected number matched the original box on the second scan to within 0.001 PDF point on each edge.
The decoded page images matched across layouts.

### Splitting and joining words

The [spacing tests](../crates/scanna/src/document/page/review/spacing.rs) keep a combining accent with its base letter and split a Hebrew word from right to left.
A split estimates positions by grapheme count within each word box.
A join spans the original boxes.
When a letter moves across a column gap, the remaining letters stay inside their original box.
Moving a boundary twice uses the original positions when the letters stay the same.
Restoring a phrase can recover its original boxes even when another word on the line has changed.

The [rotated crop test](../crates/scanna/tests/corrections.rs) splits `Scanna`, joins `Document number` and moves the space in `quick brown`.
A second edit changes `quickb` to `quickB` after rotation.
Previously, that spelling edit moved the right edge of the word back to its original position.
The test now checks both adjusted words before restoring the original reading and comparing every word box.

A separate Rust client wrote the original, shifted, respelled and restored readings at four orientations.
MuPDF and Poppler opened the sixteen two-page PDFs and measured a maximum movement of zero points during the case change.
Both readers found the original positions again after restoration.
MuPDF also confirmed that the rendered images stayed identical across all four readings at each orientation.
The second crop remained empty.

### Correcting an incompatible line

The reading window follows the W3C guidance on [identifying errors](https://www.w3.org/WAI/WCAG22/Understanding/error-identification.html), [suggesting corrections](https://www.w3.org/WAI/WCAG22/Understanding/error-suggestion.html) and [focusing the first error](https://www.w3.org/WAI/tutorials/forms/notifications/).
The [editor tests](../apps/scanna/src/desktop/layout/tools/reading/tests.rs) check a line after `Été 東京` and a CRLF break.
The editor focuses the first incompatible line once and keeps the message on its own page.
A second test reads 80 lines of dot-matrix labels and scrolls to the error on line 73.
Clicking **Reset line** keeps the correction on line one and places the caret at the end of the restored line with no selection.

The desktop scenario uses `Alt+L` to recover line four while keeping `90210` on line two.
It also changes `42871` to `42 871` on the rotated first page.
Undo removes that correction and keeps all six output views.

### Exchanging corrections

The [command tests](../apps/scanna/tests/commands/corrections.rs) round-trip UTF-8 records with a byte order mark and CRLF.
Missing, additional, reordered and stale records leave the previous document untouched.
The checks reject a changed rotation, incompatible line breaks and image-only output.

MuPDF previously extracted `cœu ur` from the word `cœur` while Poppler extracted the original word.
Each invisible character in a non-ASCII word now has a matching entry in a page-specific `ToUnicode` map alongside the word's `ActualText`.
The library test checks a word that spans two maps and includes a supplementary Unicode character.
Each executable in both archives exported `École`, `cœur`, `東京`, `Δοκιμή` and `90210` in text and searchable PDF at four orientations.
The same edits split `Library` into `Libr ary`, joined `Document number` and moved the space in `quick brown`.
MuPDF returned the exact text of each of six individual word selections in the Windows PDFs.
Poppler found all expected words with positive width and height in the Linux PDFs.
Both readers found no text in the second crop.
The 270-degree check also rejected a wrong password and extracted the corrected words from a protected PDF.
Each executable rejected an incompatible word count on the first crop, an invalid edit on the second crop and an incorrect fingerprint at all four orientations.
The previous PDF and the source retained their SHA-256 digests.

### Recognition engines

The [model installer](../crates/scanna/src/document/ocr/pack.rs) checks regular files, limits their sizes and validates the copied bytes before changing the current pair.
The [workspace test](../apps/scanna/src/desktop/workspace/tests.rs) installs the sample models on a background worker, reselects them and checks that a damaged record leaves the current reader intact.

The [feeder reader](../crates/scanna/src/workflow/acquire.rs) receives snapshots through a bounded queue.
Tests cover the original preview callback, crop isolation and reuse on the processed page.
A [PDF regression test](../crates/scanna/tests/recognition.rs) reads the full page, crops the document number away and reopens the PDF to verify that only the heading remains searchable.

The [word geometry check](../crates/scanna/src/document/ocr/layer.rs) breaks recognition ties using the displayed word dimensions in pixels.
The test document was exported with Tesseract at 0, 90, 180 and 270 degrees.
MuPDF found the full document number and extracted the same four lines at each angle.
Poppler preserved all words in content order with `pdftotext -raw`.
Its default geometric sorting reverses the order of the four lines at 270 degrees.
Use the reading order in the PDF stream for automated extraction when the displayed page is sideways.

## Protected batches

The [command tests](../apps/scanna/tests/commands.rs) run two duplex sample batches with a two-page file limit.
Every file requires the supplied password and all eight faces retain searchable text.
The manual series test sends a password, a page advance and a stop request through one pipe.
It reopens the resulting two-page PDF.
Malformed password files, a password file used as its own destination, contact sheets and extra formats fail before publication.
The [library tests](../crates/scanna/tests/protected.rs) cover input that becomes empty or expands beyond 127 bytes under [SASLprep](https://docs.rs/stringprep/latest/stringprep/fn.saslprep.html).
They also reopen a PDF with the normalized form of its password.

## Hardware acceptance

Record the OS, model, driver, source, requested and observed resolution, orientation and resulting page count for each run.

1. Preview a numbered sheet on the flatbed and set two crop regions.
2. Scan three sheets manually, repeat on a timer and cancel during the next transfer.
3. Reopen the output and verify the completed regions, orientation and physical dimensions.
4. Feed two sheets marked 1F, 1B, 2F and 2B with blank removal off.
5. Check every face in order, repeat with a one-sheet limit, then switch to simplex and check that back sides disappear.
6. Empty the feeder during repeated acquisition, refill it and confirm exactly one new document.
7. Test a real AirScan service via discovery and a configured URL.
8. Interrupt a transfer and verify that the device releases the job and keeps completed pages.
9. Crop and rotate a printed text sheet, then search for and select a known line in an independent PDF viewer.
10. Print a selected group, check page order and measure the output against the requested paper size.
11. Feed four sheets with a mark on the front of sheet 1, the back of sheet 2 and both sides of sheet 4.
12. Compare the full stack against **Skip blank backs** and verify that both blank fronts survive.
13. Restore the original sides with Undo and review the two blank backs before deletion.
14. Repeat on tinted paper with light handwriting and record any false matches.
