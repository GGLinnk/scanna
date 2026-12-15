# Scanna

Scanna turns paper and local images into ordered, searchable documents on Windows, Linux and macOS.
Use the desktop, the command line or the Rust library.
Scanna's source code is available under the [MIT License](LICENSE).

- Scan a flatbed, a feeder or both sides of a sheet on supported devices.
- Discover network scanners or connect directly to an AirScan service.
- Use a local image or a multipage TIFF as a repeatable scan source.
- Capture a book with one key per page or a timed delay.
- Wait for another stack after a feeder batch.
- Split one scan into several crop areas.
- Group, insert, replace, rotate, reorder and remove pages.
- Save device settings, adjustments and output rules in named profiles.
- Inspect [brightness and color counts](#inspect-a-crop) for each crop.
- Correct levels, curves, color, skew, grain, dust and film negatives.
- Recognize printed text locally and export a searchable or password-protected PDF.
- Save multipage TIFF, text, PNG, JPEG, WebP, BMP, GIF and JPEG XL files.
- Run trusted local ONNX image models and inspect their numeric output.
- Organize output by group, page count, document date and sender.
- Create numbered contact sheets for each group.
- Keep both versions of a document when a name is taken.
- Review the files saved before an export stopped.
- Preview and print the document, marked pages, one page, a range or a named group.

## Start

Use [rustup](https://rustup.rs/) to install the toolchain selected by [rust-toolchain.toml](rust-toolchain.toml).
Run commands from the workspace root.

| Command | Result |
| --- | --- |
| `cargo run --locked --release -p scanna-app` | Open the desktop. |
| `cargo build --locked --release -p scanna-app` | Build the desktop and command line together. |
| `cargo build --locked --release -p scanna-app --no-default-features` | Build a console executable without the desktop. |
| `cargo doc --locked --no-deps -p scanna` | Generate the library reference. |
| `cargo run --locked --release -p scanna-app --example verify_local` | Run local checks and offscreen UI tests without opening application windows. |

Both application builds write to `target/release/scanna` or `target/release/scanna.exe`.
Keep a copy under a different name if you need both.
On Windows, use the console build for interactive terminal sessions.

| Platform | Local scans | Printing | Desktop |
| --- | --- | --- | --- |
| Windows | WIA 2.0, legacy WIA 1 or [optional SANE](#windows-scanner-compatibility) | Windows print queue | DirectX-capable graphics driver |
| Linux | SANE shared library and a configured backend | CUPS | Wayland or X11 with XKB and a graphics driver |
| macOS | Image Capture or [Homebrew SANE](https://formulae.brew.sh/formula/sane-backends) device | CUPS | Metal |

AirScan uses the scanner's HTTP or HTTPS service on all three systems.
Discovery sends local multicast queries when requested.

If a service changes its address or port during discovery, the list keeps its latest announcement.

A withdrawn service disappears unless another active name still points to the same address.

Each successful desktop search replaces earlier discoveries and keeps addresses you saved.
A failed search leaves the previous list in place.

If the selected scanner or the one named in a profile is missing, choose another scanner or refresh when it returns.
Scanna keeps completed pages and waits for your choice.
Updating a loaded profile while its scanner is offline preserves its source and crop areas.

During a refresh, the last confirmed settings stay in place.
The scanner must confirm the mode before you can preview, scan or start a series.
Hover over the **i** beside **Scanner** or focus it with Tab to find out which setting is missing.
Press Escape to dismiss the explanation.

When the original mode returns, choose **Refresh** to recover the scan area, active crop region and sheet limit.
The duplex choices and the other crop regions return with it.
You can change the filing group and paper size while waiting.
Scanna keeps these edits when the scanner responds.

If other modes are available, **Source** shows **Choose a source**.
Choosing a replacement starts with its defaults and clears the old framing.
The saved profile changes only when you update it.

HTTP prefers a reported IPv4 address, then an IPv6 address that works without an interface identifier.

HTTPS and link-local IPv6 use the advertised host name.

An explicit URL can be used without discovery.
The sample scanner runs offline without a scanner driver.

### Choose an AirScan mode

Use **Source** to choose the input and scan mode together.
For example, one feeder may offer **Duplex · RGB · 300 DPI** and **Duplex · Gray · 600 DPI**.
Each choice shows only its supported resolution and color controls.
A fixed resolution appears in the source name.
Scanna checks the settings again before asking the scanner to feed paper.

Use `scanna devices --airscan https://scanner.local` to inspect just that service.
The output lists the source ID, label, resolutions and colors in separate columns.
The environment variable is `SCANNA_DEVICES_AIRSCAN`.
This mode skips native discovery and multicast.

| Command | Result |
| --- | --- |
| `scanna scan --device https://scanner.local --source duplex --color gray --dpi 600 -o pages.tiff` | Choose the first compatible mode for the duplex feeder. |
| `scanna scan --device https://scanner.local --source duplex-2 --pages 4 -o pages.pdf` | Use that exact mode if listed and stop after four faces. |
| `scanna scan --device https://scanner.local --source duplex --color gray16 --pages 4 -o archive.tiff` | Retain sixteen bits for each grayscale sample on two sheets. |
| `scanna scan --device https://scanner.local --source platen --color rgb48 -o photo.png` | Keep sixteen bits in each red, green and blue sample. |

For a high-depth scan, choose **Grayscale (16-bit)** or **RGB (16-bit)** under **Color mode**.
The compact field shows **Gray 16-bit** or **RGB 16-bit**.
The profile keeps this choice.
Use PNG for a single image or TIFF for a stack to retain the sample depth.
The screen preview uses eight bits per channel.

AirScan offers these choices only for compatible PNG or TIFF profiles.
The CLI accepts `--color gray16` and `--color rgb48`, or the same values through `SCANNA_COLOR`.
If the scanner returns fewer bits or the wrong channels, Scanna stops the job and reports the affected page.
Check the received pages before feeding the rest of the stack.
The [recovery rules](#failed-scan-exports) apply to interrupted console exports.

The base IDs are `platen`, `adf` and `duplex`.
Use a numbered ID only with the scanner that advertised it.
The two resolution axes must support the same DPI.
A physical scan rectangle must fit the scanner's limits, including any minimum width and height.

A single network response can contain several feeder images.
Scanna counts each one, even across TIFF directories and consecutive responses.
An interruption leaves the completed images available.
The face limit stops decoding before the next image, but the scanner may already have fed those sheets.
Transfer order determines the side and your active job determines the group.
An ordinary TIFF import still restores its saved sides and group names.

Each AirScan image response must fit both the 512 MiB transfer limit and the [input byte limit](#page-limits), even if the scanner sends it in chunks.

### AirScan timeouts

Open **Profiles and devices > Devices** and enter a service URL or choose **Discover**.
The default path is `/eSCL`.
Press `Alt+W` in the profile window to edit the waiting times in seconds.
Use Tab to move to **Full page (s)** and Enter to finish editing.
Changes apply to subsequent AirScan jobs for this session.
They stay out of saved profiles.

| Field | Default | Command-line option | Environment variable |
| --- | ---: | --- | --- |
| Response (s) | 60 | `--airscan-header-seconds` | `SCANNA_AIRSCAN_HEADER_SECONDS` |
| Full page (s) | 90 | `--airscan-page-seconds` | `SCANNA_AIRSCAN_PAGE_SECONDS` |

Increase **Response** if the scanner needs longer to prepare a sheet.
Increase **Full page** for a large image that starts promptly but takes longer to arrive.
The response limit applies to HTTP headers, including device queries.
The full page limit covers the wait for headers and the entire transfer.
Both count retries and [Retry-After](https://www.rfc-editor.org/rfc/rfc9110.html#section-10.2.3) delays.
A delay that cannot fit ends the wait without another request.
Each new page response starts both timers again.
A TIFF containing several sides shares one transfer limit.

Use positive whole seconds from 1 to 4294967295.
The command-line option overrides the corresponding environment variable at startup.
For example, `scanna scan --device http://scanner.local --airscan-header-seconds 75 --airscan-page-seconds 135 -o scan.pdf` allows 135 seconds in total per page.
In Rust, adjust the fields of [`AirScanTimeouts::current()`](crates/scanna/src/scanner/airscan/timeouts.rs) and call `apply()` before starting a job.

Canceling a job closes its data connection and sends one release request.
Name resolution, connection setup and the release request each have an eight-second limit.
Check the last sheet and both faces before resuming.
Already received pages stay available.

### AirScan and private HTTPS authorities

For a scanner with a private certificate authority, obtain its PEM certificate and confirm the SHA-256 fingerprint with the administrator.
Place the PEM file beside a JSON file such as `scanners.json`.
Replace the example fingerprint with the digest of the authority certificate in DER form.

```json
[
  {
    "origin": "https://scanner.local:8443",
    "certificate": "office-ca.pem",
    "sha256": "<64 hexadecimal digits>"
  }
]
```

Choose **Load HTTPS authorities** in the devices tab or press `Alt+H` in the profile window.
The independent file window accepts a JSON list for this session.
Use **Clear** to restore the usual trust settings.
For unattended use, supply the absolute path with `--airscan-trust` or `SCANNA_AIRSCAN_TRUST` at startup.
The library provides `Scanner::set_airscan_trust` and `Scanner::clear_airscan_trust`.

The list accepts up to 64 distinct HTTPS origins without a service path.
Each PEM filename can contain letters, digits, dots, underscores and hyphens and must end in `.pem`.
Scanna loads the first certificate from each file and checks every digest before replacing the list.
Reload the list to apply file changes.
Each private root applies only to its exact HTTPS host and port.
Other hosts keep the default roots.
The [TLS verifier](https://docs.rs/rustls/latest/rustls/client/struct.WebPkiServerVerifier.html) still checks the device name and certificate validity.
Scanna does not override invalid certificates or pin individual server certificates.

## Portable build

Build the release executable on the target operating system.
Run `scanna package -o Scanna.zip` to package the running build.
Include the other executable with `--companion` when you have built and retained both variants.
Supply the same version for the same operating system and architecture.
The packager copies this file without executing it or checking its build metadata.
It records the byte length and SHA-256 digest of each executable in `Scanna/build.json`.
It reopens the ZIP and compares both values before publishing it.
Use a fresh destination for each archive.

The `Scanna` folder contains the executable, manual, build information, MIT license, font license and model notice.
The desktop executable uses the name `scanna` and the console executable uses `scanna-cli`.
Extract the entire folder before running the application.
Scanner drivers and platform services still come from the target system.
To keep settings alongside a portable build, run it with `--config` pointing to a writable profile file.

## Windows package identity

Build the release desktop and console on Windows and keep both executables.
Use a certificate subject that matches the intended signing identity.

```powershell
.\scanna-cli.exe --headless package --companion .\scanna.exe --publisher "CN=Example" -o Scanna.msix
```

The [Windows packager](crates/scanna/src/package/mod.rs) creates an unsigned MSIX for the current processor.
It checks the Windows architecture and subsystem of each executable.
The console entry supplies the [application execution alias](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-uap5-appexecutionalias) `scanna-cli.exe`.
Only the desktop entry appears in the application list.
Omit `--companion` to include only the running build.
The [package writer](crates/scanna/src/package/writer.rs) uses the Windows packaging API and a SHA-256 block map.
The command compares every portable file with its packaged bytes before publishing the archive.
It never signs, installs or registers the package.
An ordinary installation needs [a trusted signature](https://learn.microsoft.com/en-us/windows/msix/package/sign-app-package-using-signtool).
Starting a copy extracted from the archive does not give the process package identity.
Use `scanna-cli.exe --headless ocr-languages` from the installed alias to check the running process.

## First document

1. Choose **Tools > Use sample scanner**.
2. Select **Flatbed** and start **Scan series**.
3. Press **Enter** for each additional page.
4. Choose **Finish series**.
5. Select **More > PDF + OCR** and choose **Export**.
6. Open the saved file in a PDF reader and search for `Scanna`.

For a real scanner, select the device and source on the left.
Open **Scan > Scan area** or click the current area in the **Capture** panel.
Choose **Full bed**, a sheet size or **Custom** in the independent window.
Use the arrow keys to select a size and **Alt+L** or **Alt+P** to choose landscape or portrait.
Set the offsets from the top left in millimeters or switch to pixels at the selected resolution.
Check **Max** beside **Width** or **Height** to use all space after the offset on that axis.
Press **Alt+W** or **Alt+H** in the editor to toggle the corresponding limit.
Clear **Max** to restore the previous fixed measurement for the current source.
Choose **Custom** to start with editable dimensions when the full bed is selected.
Check the resulting dimensions and choose **Apply** or press **Ctrl+Enter**.
Press **Esc** to discard changes.
Reopen the window if the device, source, resolution or saved area changed while editing.
Driver increments can round the edges.
A saved rectangle applies to every preview and capture in a series.
The numbered crop areas are relative to the captured rectangle.
File sources need embedded resolution metadata to use a physical rectangle.
A preview of the scanner bed sets the frame for the next scan.
Use **Areas** to set multiple regions in reading order.
**Frame book spread** divides the preview into left and right halves.
Only pixels outside all numbered areas are shaded.
Click another frame or its number to edit it without changing the order or zoom.
Choose **Tools > Next area** to cycle through the frames with the keyboard.

On the scanner bed, set up the areas before starting a series.
Changing paper size keeps the numbered areas.
Each document page keeps its own numbered areas as you navigate, group, move or rotate it.
The thumbnail shows how many areas belong to that page.
When a source produces several pages, the page strip also shows the export count.
Export, print and text recognition use each numbered crop in order.
A print range uses the source page numbers shown in the strip.
Image analysis uses the active area.
**Clear areas** returns to the underlying single crop.

Choose **Split** to edit the numbered crops as separate pages.
Applying adjustments also replaces framed pages with their processed areas.
If an adjustment fails, the original pages and their frames remain available.
Undo restores the source, the numbered areas and the active number.

If a scan stops, the desktop counts the pages it kept after splitting each captured sheet.
A sheet with two regions contributes two pages.
The series counter shows completed scans or feeder batches separately from retained output pages.
Splitting, removing or restoring pages changes only the page total.
A partial transfer or a cleanup failure stops automatic saving of the affected series or feeder batch.
Review the retained pages before exporting them manually.
Earlier files stay in place.
Open **Details** to review the error and the suggested recovery steps.
Check both faces of the last duplex sheet before reloading the feeder.
Open the pixel dimensions under the preview to enter the crop origin and size.
Switch to millimeters when the source provides a resolution.
Click the empty preview to import an image.
Adjustments on the current page affect future scans when retained in the profile.
Apply them to the selection or the whole document to change existing pages.

| Action | Behavior |
| --- | --- |
| Scan series | Keep the flatbed settings and crop areas fixed until the series ends. |
| Delay | Use **Manual** on the flatbed or set a delay in seconds. The feeder waits at least one second. |
| Scans | Enter the number of flatbed scans or use zero for **Any** to finish manually. |
| Pause | Freeze the remaining time before the next scan or feeder batch. |
| Scan now | Advance once while paused and keep the timer paused. |
| Resume | Continue the countdown with the remaining time. |
| Repeat | Wait for paper between feeder batches. |
| Sheets | Set the number of sheets per batch or enter zero for **All**. Both sides of a duplex sheet count as one sheet. |
| Batches | Set a limit or enter zero for **Any** to keep going until you finish. |
| Finish series | End the series between scans. |
| Finish after scan | Complete the current flatbed scan and end the series. |
| Finish after batch | Complete the current feeder batch and stop before the next request. |
| Cancel scan | Interrupt the transfer and keep completed sides for review. |
| Group selection | Assign a name to marked pages or the current page. |
| Export by group | Save each group separately, retaining the relative order of its pages. |
| Protect PDF | Enter a password twice and optionally include searchable text. |
| Save to profile folder | Apply the current output settings without opening another window. |

Watch the left side of the status bar for the number of sides received in the current transfer.

The right end keeps **View copies**, **Saved files** or **Details** within reach as the count changes.

A stalled scanner request has its own notice so you can still read the last operation result.

The **Side** strip offers up to four completed sides during capture.
Click a number or thumbnail to inspect that original side in the main preview.
The strip keeps **Live preview** within reach at the smallest window size.
The number counts physical sides before blank removal and splitting.
**Front** and **Back** appear only when the scanner reports a face.

Press `F6`, enter a received side number and press Enter to inspect a side outside the strip.
Use Page Up and Page Down to move between sides or `Ctrl+Home` and `Ctrl+End` for the first and last.
Use the zoom controls or scroll to inspect details and drag to pan.
New arrivals leave the inspected side and its zoom in place.

Choose **Live preview** or press `Ctrl+B` to follow the scanner again.
If the document already has a page, `Ctrl+L` shows that page without ending the transfer.
The scan and any page copies continue during inspection.
When the transfer ends, navigation returns to the document.
A scanner bed preview adds no pages.
The series counter tracks scans and retained pages separately.
One scanned spread can add two pages and one blank side can leave no pages after cleanup.
### Finish or interrupt a series

Press `Ctrl+Enter` in the main window to finish.

During a transfer, **Last scan** or **Last batch** confirms that Scanna will stop after this request.

An empty feeder ends the series without adding a batch.

Automatic saving still applies to a completed flatbed series or feeder batch.

Choose **Cancel scan** to interrupt the transfer immediately.

Escape also interrupts a scan when no menu, explanation or active field needs it.

You can still cancel after asking to finish.

Scanna keeps completed sides for review and skips automatic saving of the interrupted work.

If the flatbed reports that it is busy, the timer pauses.

After the scanner becomes available, **Scan now** retries once and leaves the timer paused.

Choose **Resume** to restart the countdown.

### Go to a page

With two or more pages, the strip shows the current source page and the total.

1. Click the number or press `F6` to select it.
2. Enter a source page number.
3. Press Enter to show that page and clear any marks.

Press Escape or leave the field to keep your current page and marks.

If the number is invalid, the number stays selected for correction.
Hover over the **i** beside the total or focus it with Tab to see the valid range.

For example, five scans with two crops on one scan give six output pages.

Enter `5` to visit the last scan because both crops share a source number until you split them into separate pages.

### Mark pages

Use Ctrl-click to toggle pages.
Click a starting page, then Shift-click an endpoint or press Shift+Left or Shift+Right.
The starting page stays fixed when you extend, shorten or reverse the range.
Returning to the starting page keeps just that page selected.
A plain click or a new selection resets the starting page.

Choose **Edit > Select pages** to enter numbers or ranges in a separate window.
For example, `5, 1, 3-5` marks pages 1, 3, 4 and 5 once each.
The count updates as you type.
Press Enter to apply the list or Escape to keep the previous selection.
If you remove a page while the window is open, Scanna checks the numbers against the current document.
The initial print range and export use the selected pages in document order.
Without a selection, a single-image export uses the current page and a multipage export uses the whole document.
An export window keeps a snapshot of the pages that were selected when it opened.
A thumbnail shows the group or page name above its recorded side and crop count.
Hover over a shortened title or thumbnail to read the full text.

### Save images during a scan

Choose **File > Scan with page copies** or press `Ctrl+Shift+Y`.
The folder window opens independently so you can still adjust the scanner.

1. Choose a folder you can write to.
2. Select an image format or press `Alt+I` to cycle through the list.
3. For more than one capture, check **Scan series** on the flatbed or **Repeat batches** on the feeder with `Alt+S`.
4. For TIFF, check **Include group names** with `Alt+G` if you want to recover groups from the copies.
5. Check the destination and press `Ctrl+Enter` to start.

If you change the scanner settings, press `Alt+U` to review them and choose the series and group options again.
Switching away from TIFF clears **Include group names**.
A single scan uses **Scan now**.
A series uses the delay and limits on the main screen.

Scanna creates a numbered folder such as `Scan 0001` when the first image is ready.
Each processed area gets a file such as `Page 0001.png`.
The numbers continue across feeder batches in the same session.
During capture, the status bar counts physical sides and saved images separately.
For example, one book spread can produce two images.
Select **View copies** or press `Ctrl+Shift+D` to see each file as it becomes available.
Use the arrow keys, Home or End to select a file.
Press `Alt+P` to copy its path or `Alt+C` to copy all listed paths when there are several.
The window keeps your selection as the series grows.
After capture, press `Ctrl+Shift+D` to reopen the latest report.
If a copy fails, the desktop stops automatic advancement and keeps the captured pages open.
Review those pages before exporting the document.

**The images are unencrypted.**
They include any backs later removed by **Skip blank backs**.
Later edits and PDF protection leave the image files unchanged.
TIFF copies omit names by default.
Anyone with a named copy can read the group assigned at capture, including a name from the source file.
Use `Ctrl+Shift+J` between scans to change the group for future copies.
Choose separately whether the finished TIFF includes names.
Scanna skips post-save commands for page copies.
The next ordinary scan starts without copies.

### Set a page orientation

Select a page or mark a group.
Choose **Portrait** or **Landscape** beside **Preview**.
**Mixed** means the selection contains both directions.
Scanna turns only pages facing the other way by 90 degrees.
Switching back restores the original reading direction of each page you turned.
One Undo restores the whole selection.

Scanna measures the current crop using both resolution values.
A custom sheet uses its specified width and height.
A square keeps its direction.
Use a relative turn to rotate a square or correct upside-down text.

On a page with several areas, the active area determines the direction of the whole page.
Choose **Tools > Split into pages** first to set the direction of each area independently.

### Rotate individual pages

Click a page or mark several pages and choose **Rotate left**, **Rotate right** or **Rotate 180°** in **Page**.
Use **Rotate 180°** for any upside-down page, including a front.
Use **Turn selected backs 180°** to turn only the backs in a marked stack.
One Undo restores the whole edit.

A PDF can contain portrait and landscape pages together.
A manual turn moves the numbered areas with the image and keeps the group and recorded side.
Automatic text orientation respects that turn.

### Select fronts or backs

Open **Edit > Select pages** and choose **Fronts** or **Backs**.
Leave the numbers empty to check the whole document or type the range to check.
Review the count and page numbers before confirming.
A range with no matching sides leaves the previous marks intact.

Scanna records each side as it arrives from a duplex feeder.
Moving a page, making several crops, replacing a scan or deleting a blank back preserves the other sides.
When a range contains recorded sides, the filter skips pages without a side.
For example, the six pages left after filtering the mixed sample have backs on pages 3 and 6.

For a stack without this information, list both sides of each sheet in front-first order.
**Pair and select** records the sides in that range and marks the requested ones.
Press `Ctrl+Z` to undo pairing.
Use **All** with a list of numbers to mark pages without recording sides.

Save as TIFF to retain side information for another session.
Scanna uses the TIFF page name for this purpose.
Older files and files rewritten by software that discards page names may have no side information.
For a stack with missing pages and no recorded sides, mark individual page numbers after checking the originals.

### Turn upside-down backs

Choose a duplex feeder and select **Turn backs** when every second side arrives upside down.
Use **Scan > Keep original backs** to turn the correction off.
The choice stays fixed during a series and resets when you switch sources.
Saved profiles stay unchanged.

The feeder sends a front, then a back for each sheet.
Scanna turns each completed back by 180 degrees before framing, blank removal and recognition.
A blank front still counts when matching the pair.
Live strips show the image as it arrives from the scanner.

For an existing document, mark pages and choose **Page > Turn selected backs 180°**.
Use `Ctrl+A` for the whole stack or `Ctrl+J` for one group.
Scanna turns the recorded backs, even when only one back is marked.
If none of the marked pages have a recorded side, Scanna pairs them in document order.
In that case, marking pages 2, 4 and 5 turns only page 4.
Press `Ctrl+Z` once to undo the whole edit.

### Skip blank backs

Choose a duplex source and check **Skip blank backs** to keep every front.
Scanna checks the entire side received from the scanner, before software crops.
A blank crop on a printed back stays in the document.
A physical scan area limits what the scanner sends.

The setting stays fixed during a series.
Switching sources or applying a profile resets it.
Saved profiles stay unchanged.
To use the setting, turn off **Adjust > Remove blank pages**, which removes blank fronts as well.

The progress counter includes every received side.
Scanna skips backs only after a complete transfer with an even number of sides.
Canceled or failed transfers keep all completed sides.
Use **Undo** to restore the missing backs before undoing the scan or insertion.
If cleanup produced a separate edit, undo that edit first.
Undo changes the open document and leaves saved files alone.

### Review blank backs

Use **Tools > Select blank backs** to review the recorded backs in the document.
For a stack within the document, mark its pages or select its group first.
If the range has no recorded sides, Scanna checks every second page of the range.
Use [Pair and select](#select-fronts-or-backs) before editing a complete unmarked stack to preserve its pairing.

Check the highlighted pages before pressing Delete.
If Scanna finds no matches, it leaves the previous selection unchanged.
Use this review for faint originals or small handwritten marks.
Scanna treats a side as blank when fewer than 0.01 percent of pixels have a color channel below 225 out of 255.

### Select a group

1. Open **Edit > Select group** with `Ctrl+J`.
2. Type part of a name to narrow the list.
3. Use the up and down arrows to choose a group by name and page count.
4. Press Enter or double-click the group.

The search ignores case and keeps differently capitalized names separate.
The document stays available while you search.
If the chosen group disappears, choose another or press Escape to cancel.
The **Groups** menu also lists names directly for documents with up to four groups.
Choose **Edit > Ungroup** to remove the group assignment from the selected pages.
Undo restores the names.

### Reopen a TIFF with its groups

1. Select **TIFF** and press `Ctrl+S`.
2. Check **Include group names in TIFF** or press `Alt+G`.
3. Save the document.
4. Import the TIFF and use `Ctrl+J` to select a group.

Anyone with the file can read the names.
Leave the box unchecked for a copy without group metadata.
Check the destination name separately if your filing template uses `{group}`.

The option appears for named pages when the export includes a TIFF, even as a second format.
Each new export starts unchecked.
Updating the pages with `Alt+U` clears the choice.
Automatic saves and direct saves to the profile folder omit group metadata.
Scanna keeps the group on each exported crop and records sheet sides independently.

### Insert a scan or replace a page

1. Select the page to replace or the page that should precede the new scans.
2. Check the source, adjustments and the active crop area.
3. Choose **Page > Rescan page** or **Page > Insert scan after**.

**Rescan page** uses one flatbed capture or the first face from a one-sided feeder.
With several areas, the menu shows the active area number.
The other areas stay available for the next scan.
A replacement keeps the original group if one exists, including for automatic filing.
A blank discarded by cleanup leaves the original in place.

**Insert scan after** keeps the order of retained faces and crop areas, including both sides of a duplex sheet.
The first new page receives focus.
Use `Ctrl+Z` once to undo the insertion or replacement, including its adjustments.
Undo affects the open document.
Files already written by automatic filing stay on disk.

On interruption, Scanna leaves the target page intact and adds any completed pages at the end.
If cleanup fails, the original framed scans remain available there for review.

### Move pages

Choose **Page > Move pages** or press `Ctrl+Shift+M`.
Choose **Before** or **After** and enter the current number of an unselected page.
Check **New positions** and press Enter to move the selection in one step.
For example, placing pages 1 and 3 after page 2 produces the order 2, 1, 3.
If the document or selection changes, choose **Use current** and enter the destination again.
Escape closes the window without moving anything.

Drag a marked thumbnail to move all marked pages in document order.
Drag an unmarked thumbnail to move it alone.
Hold near either edge of the strip to scroll.
Drop on the left half of a destination to insert before it or on the right half to insert after it.
Dropping on the selection or outside the thumbnails leaves the order unchanged.
Press Escape to cancel a drag.

**Move earlier** and **Move later** shift each consecutive run of marked pages by one position.
A run at the edge stays in place while other runs can still move.
With no marks, the command moves the current page.
The focused page and group names follow the move.
Undo restores the order, focus and selection together.

### Group the next scans

Set **Group** before the first scan to name the first set of pages.
Between scans or feeder batches, select **Change…** beside **Next group**.
You can also press `Ctrl+Shift+J` or choose **Scan > Change next group**.
Opening the window pauses a running timer.

While you edit the group, the main window keeps the document available and prevents a scan under the previous name.


Type a name or press `Alt+G` to open **Existing groups**.
Use the arrow keys to highlight a name and Enter to copy it into the field.
Escape dismisses the list without changing the draft.
Clear the field to leave future pages ungrouped.
Press Enter to apply the change or Escape to cancel.
Both actions leave the timer paused.
Choose **Scan now** to advance once or **Resume** to continue automatically.

When an image file is the scanner, **Use file groups** keeps each page's original group.
A physical scan area and a book spread keep the group on every crop.

| For the next scans | Use file groups | Group name |
| --- | --- | --- |
| Keep the names stored in the file | On | Read from each page |
| Remove all incoming names | Off | Leave blank |
| Assign one name to every page | Off | Enter or choose a name |

In **Group for next scans**, press `Alt+F` to toggle file groups and `Alt+A` to apply the choice.
The timer stays paused until you resume it.
Saving names in a new TIFF still requires [explicit permission for that export](#reopen-a-tiff-with-its-groups).

The group applies to every side and crop until you change it or finish the series.
Existing pages and the saved profile keep their groups.
Use **File > Export by group** to save the results separately.
For automatic filing, select **Separate document for each group** in the profile.
A flatbed series files its retained pages together when it ends.
The feeder files each completed batch separately.

### Group pages

Press `Ctrl+G` to name the marked pages or the current page.
Check the page numbers beside **Group name**.
Type a new name or choose **Existing groups** with `Alt+G`.
The list shows each name once with its page count, in order of first appearance.
Click a name or use the arrow keys and press Enter to fill the field.
Press Escape in the list to keep your draft.
Choose **Group** or press Enter in the field to confirm.
Escape in the window cancels the edit.

If the selection changes, the window keeps the name you typed.
Check the new pages and choose **Use selection** or press `Alt+U`.
Press Enter to apply the group.
A single `Ctrl+Z` in the main window undoes the assignment.

### Saved profiles

Open **Profiles and devices** with `Ctrl+,`.
Enter a name and choose **Save profile** to keep your capture and output settings.
Use **Load profile** to apply saved settings or **Update** to replace the named profile with the current settings.
After **Delete**, use **Undo deletion** to recover the last deleted profile during this session.
Deleting a second profile or reusing the deleted name ends that recovery option.
If the settings file changes elsewhere, **Reload list** refreshes the saved profiles while preserving your working settings.
Load the updated profile before making changes to it.

## Keyboard

Use Command in place of Ctrl on macOS.
Alt or F10 activates the menu bar.
Use the underlined letters, arrows, Enter and Escape to navigate.

Unavailable commands stay in their usual positions without a shortcut next to them.

In **File**, press `Ctrl+S` to choose an export destination.

Use the underlined **S** on its own to save directly to the configured profile folder.

An unavailable key combination leaves the menu open.

Hold Alt in a tool window to reveal the letters for its available actions.
For example, the underlined **I** in **Image** selects the next format in **Scan with page copies**.
An **i** beside an invalid entry reveals the explanation on hover or keyboard focus.
Move the pointer onto the explanation to read or select its text.

Press Escape to hide the explanation and keep the window, draft and active transfer open.

To read it again, leave the **i** and return to it.

Press Enter on a field indicator to reopen its explanation.

Use **Details** for the full operation report or activate the **i** beside **Scanner** for the device report.
Press the up arrow on a closed menu to reach its last available command.
Use **Page** to rotate, move or replace a page.
Use **Tools** for image adjustments, page areas, analysis and virtual scanners.
The previous **Page** keys for image tools and **Scan** keys for virtual scanners still work.

| Keys | Action |
| --- | --- |
| `Alt+F`, `Alt+E`, `Alt+S`, `Alt+P`, `Alt+T`, `Alt+V` | Open File, Edit, Scan, Page, Tools or View. |
| `Ctrl+O` | Import local images. |
| `Ctrl+Shift+O` | Choose an image to use as the scanner. |
| `Ctrl+S` | Export. |
| `Alt+G` in the TIFF export window | Include or omit group names for this export. |
| `Ctrl+Shift+F` or `Alt+F`, then `S` | Save directly to the configured folder. |
| `Ctrl+Shift+S` | Protect a PDF. |
| `Ctrl+Shift+G` | Export by group. |
| `Ctrl+P` | Review the print range and printer settings. |
| `Ctrl+,` | Open profiles and devices. |
| `Ctrl+N` | Start a scan. |
| `Ctrl+Shift+P` | Preview the flatbed. |
| `Ctrl+Shift+C` | Set the physical scan area. |
| `Ctrl+Shift+U` or `Alt+S`, then `B` | Toggle back rotation for the next duplex scans. |
| `Ctrl+Shift+H` or `Alt+S`, then `K` | Toggle **Skip blank backs** for future duplex scans. |
| `Ctrl+Shift+N` | Start a series or repeat feeder batches. |
| `Ctrl+Shift+Y` | Choose where to save an image of each area during a scan. |
| `Ctrl+Shift+J` | Change the next group with the timer paused, also available through `Alt+S` then `G`. |
| `Ctrl+Shift+L` | Pause or resume the timer, also available through `Alt+S` then `T`. |
| `Enter` | Advance the series once. |
| `Ctrl+Enter` | Finish the series after any scan or batch in progress. |
| `F5` | Refresh devices. |
| `Ctrl+A` | Select all pages. |
| `Ctrl+Shift+A` | Select pages by number or side, also available through `Alt+E` then `P`. |
| `Alt+A`, `Alt+F`, `Alt+B` in Select pages | Choose all sides, fronts or backs. |
| Arrow keys on a side choice | Change sides without moving the caret in the page field. |
| `Shift+Left`, `Shift+Right` | Adjust the range endpoint, also available through `Alt+E` then `B` or `F`. |
| `Ctrl+J` or `Alt+E`, then `S` | Find and select a group. |
| `Alt+E`, then `N` | Ungroup the selection. |
| `Ctrl+K` or `Alt+T`, then `K` | Select blank backs in the marked stack or the whole document for review. |
| `Ctrl+D` | Clear the selection. |
| `Ctrl+G` | Group selected pages. |
| `Alt+G` in Group pages or Group for next scans | Pick a name from the current document. |
| `Alt+U` in Group pages | Use the revised selection without losing the draft name. |
| `Delete` | Remove marked pages or the current page. |
| `Ctrl+Z` | Undo. |
| `Ctrl+Shift+Z` | Redo. |
| `Ctrl+R` | Rotate right. |
| `Ctrl+Shift+1` or `Alt+P`, then `U` | Use portrait for the marked pages or the current page. |
| `Ctrl+Shift+2` or `Alt+P`, then `D` | Use landscape for the marked pages or the current page. |
| `Ctrl+2` or `Alt+P`, then `O` | Rotate the marked pages or the current page by 180 degrees. |
| `Ctrl+U` or `Alt+P`, then `K` | Turn marked backs by 180 degrees. |
| `Ctrl+Shift+R` | Rotate left. |
| `Alt+T`, then `I` or `U` | Choose an image as a scanner or use the sample scanner. |
| `Ctrl+Shift+B` or `Alt+T`, then `B` | Frame a book spread on the current page or scanner bed. |
| `Alt+T`, then `N` | Select the next numbered area. |
| `Ctrl+Shift+X` or `Alt+T`, then `G` | Split the current document page into the numbered areas. |
| `Ctrl+I` or `Alt+P`, then `I` | Insert a scan after the current page. |
| `Ctrl+Shift+K` or `Alt+P`, then `S` | Rescan the current page using the active area. |
| `Ctrl+Left`, `Ctrl+Right` | Move each selected run or the current page one position. |
| `Ctrl+Shift+M` or `Alt+P`, then `P` | Move the selection beside a numbered page. |
| `Alt+B`, `Alt+A` in Move pages | Place the selection before or after the destination. |
| `Alt+U` in Move pages | Review the current document and clear a stale destination. |
| `F6` or `Alt+V`, then `G` | Select the current page number for editing. |
| `Ctrl+Home`, `Ctrl+End` | Show the first or last source page outside a text field. |
| `Page Up`, `Page Down` | Show the previous or next source page. |
| `Ctrl+E` | Switch between capture and adjustments. |
| `Ctrl+T` or `Alt+T`, then `H` | Open the [histogram](#inspect-a-crop) for the active crop. |
| `Ctrl+Shift+E` or `Alt+T`, then `C` | Open the tone curve and focus **Add point** when a free input remains. |
| `Ctrl+Shift+Enter` or `Alt+T`, then `Y` | Apply adjustments to the marked pages or the current page. |
| `Ctrl+Shift+I` | Analyze the current page with a local model. |
| `Ctrl+Shift+D` | Open the current operation report or return to the last saved files. |
| `Alt+N` in Output | Edit the filename template. |
| `Alt+F` in Output | Open **Insert field** at the current position in the filename template. |
| `Alt+G` in Output | Toggle **Separate document for each group**. |
| `Ctrl+Shift+T` | Read the selection or reopen the recognized text window. |
| `Ctrl+0` | Fit to view. |
| `Ctrl+B` | Show the scanner bed. |
| `Ctrl+L` | Show the current page. |
| `Escape` | Dismiss the open menu or explanation first. Otherwise, leave the current edit, close a tool or cancel a scan. |
| `Ctrl+Q` | Request to quit. |

Use **View** to follow the system appearance or choose a light or dark theme.
Tool windows and file windows are independent.
Different file operations can remain open together.
Repeating a command brings its existing window to the front.
If the selection or crops change while an export window is open, check the selection and press `Alt+U`.
This updates the page list and cancels any pending replacement.
Press Enter separately to save.
If one image becomes several, cancel the single-file window and choose **Export** again to select a folder.
Enter moves from the opening password to confirmation and then to a separate destination window.
In **Password-protected PDF**, press `Alt+G` to toggle **Split by group** or set **Pages per PDF** to limit the size of each file.
Leave the limit at zero for all pages in a group.
When splitting, Scanna opens a separate folder window and protects every PDF with the same opening password.
The desktop excludes companion formats and contact sheets from that export.
File and directory names remain visible.
A new window opens centered on the window that launched it when the desktop provides position information.
Moving a window after opening it overrides that initial position.
Some compositors, including Wayland, control placement themselves.

### Use a screen reader on Linux

Scanna exposes each open tool as a separate window through AT-SPI.

Open **Profiles and devices** with `Ctrl+,` and select **Output**.

Press `Alt+N` to edit the filename template.

If the name is invalid, press Tab to hear the correction and Escape to dismiss the explanation.

Press `Alt+F` in **Output** to hear the available filename fields.

Use the arrow keys to choose a field and Enter to insert it.

Press `Ctrl+W` to close the tool and leave the document open.

### Choose or create a folder

Press `Ctrl+L` or `Alt+D` to select the current path.

Type an absolute path or a path relative to the last folder you opened.

Press Enter or choose **Go** to read that folder.

Editing the path clears the previous selection and any pending replacement.

Opening, saving and starting a scan with page copies stay unavailable until the folder opens.

If the folder is unavailable, the path and file name stay in their fields.

Hover over the **i** next to the path or focus it with Tab to read the explanation.

Edit the path or use `F5` to retry it.

Choose **New folder** or press `Ctrl+Shift+N` to enter a folder name.

Press Enter to create the folder and open it.

If creation fails, correct the name in the same field and try again.

### Save when a file already exists

Choose **Save** or press Enter to check the destination.
When the name already appears in the folder, the export window offers two choices.

- Choose **Keep both** to save a numbered copy such as `Scanna (2).pdf`.
- Choose **Replace file** only if you intend to overwrite the checked file.

Repeating Enter on **Save** cannot approve replacement.
You can keep working while Scanna checks the file.
Use **Cancel** to return to the name field or edit the name directly.
Changing the destination, the reviewed pages or the inclusion of TIFF group names cancels the pending choice.

If a different program changes the destination during export, Scanna leaves the pages open.
Read **Operation details** and reopen **Export** to choose a new name or keep both files.
Use `F5` to refresh a folder after another program adds a file.

| In a file window | Action |
| --- | --- |
| `Alt+U` | Refresh changed pages in an export window. |
| `Alt+K` | Keep both files when a name is taken. |
| `Alt+R` | Replace the checked file if it is still unchanged. |
| `Ctrl+L` or `Alt+D` | Select the folder path. |
| `Ctrl+Shift+N` | Create a folder in the open directory. |
| `Ctrl+F` | Filter items by name. |
| `Alt+Up` | Navigate to the parent folder. |
| `F5` | Read the displayed path again. |
| `Ctrl+A` | Select all visible images during import. |
| `Ctrl+W` | Close this window. |

## Command line

The examples use `scanna` for the executable.
Run `scanna scan --help` or `scanna convert --help` for input ranges and accepted values.
Each client option lists its `SCANNA_` environment variable in the help text.
Explicit command-line values take priority over environment values.
For example, set `SCANNA_DEVICE` to `sample`, `SCANNA_SOURCE` to `duplex` and `SCANNA_PAGES` to `2` for a test session.
Run `scanna scan --ocr -o test.pdf` in that session to create a two-page searchable document.
Keep deployment variables scoped to the process that needs them, especially output folders, programs and model services.

For unattended jobs, pass `--headless` or set `SCANNA_HEADLESS=true` on the child process.
Without a command or an export destination, Scanna then exits with an error even if the script passed image paths.
This option controls the Scanna desktop.
A configured external program can still open its own windows.

| Command | Result |
| --- | --- |
| `scanna front.png back.jpg` | Open images in the desktop. |
| `scanna --headless --export book.tif front.png back.jpg` | Write one TIFF in input order and refuse desktop startup if the export option is missing. |
| `scanna --headless info --no-probe` | Report the host, build and configured profile without opening a window or enumerating devices. |
| `scanna devices` | List local IDs, sources, resolutions and colors. |
| `scanna devices --network` | Include discovered AirScan services. |
| `scanna --config studio.json config --init` | Create a separate store without replacing an existing file. |
| `scanna --config studio.json config --show` | Check and display that store as JSON. |
| `scanna --config studio.json` | Open the desktop with that store for both reading and saving. |
| `scanna plugin --device sample --out job.pdf` | Capture one document and report its page count and size as JSON. |
| `scanna config-path` | Show the per-user settings path. |
| `scanna profiles` | List saved profiles. |
| `scanna profiles --show Book` | Print one profile as JSON. |
| `scanna scan --device sample --document book.tiff --rescan-page 2 -o fixed.tiff` | Replace page 2 and keep the original file. |
| `scanna scan --profile Book --document book.tiff --rescan-page 3 --rescan-region 2 -o corrected.pdf` | Use only the second area of the saved spread. |
| `scanna scan --device sample --source duplex --pages 2 --document book.tiff --insert-after 1 -o extended.pdf` | Insert both faces of one sheet after the first page. |
| `scanna scan --profile Book --series 10 -o chapter.pdf` | Make up to ten flatbed scans with the saved settings. |
| `scanna scan --profile Book --dpi 300 -o chapter.tiff` | Choose 300 dpi for this job if the saved resolution is unavailable. Leave the stored profile unchanged. |
| `scanna scan --device sample --series 0 --region 0,0,0.5,1 --region 0.5,0,1,1 -o book.pdf` | Keep two pages per scan until the series ends. |
| `scanna scan --device file:/absolute/path/book.tif -o book.pdf` | Read all TIFF pages as a scan source. |
| `scanna scan --device sample --scan-area 5,7,50,25 -o label.png` | Read a 50 by 25 mm area starting 5 mm from the left and 7 mm from the top. |
| `scanna scan --profile Book --full-bed -o sheet.pdf` | Ignore the profile's acquisition rectangle for one job. |
| `scanna scan --device sample --series 0 --folder out --split-by-group --name "{group}" --group Book` | Type `group Appendix` and press Enter, press Enter again to scan, then type `q` and press Enter to save both groups. |
| `scanna scan --device sample --series 2 --interval 1 -o test.pdf` | Capture two test sheets automatically. |
| `scanna scan --device sample -o scan.pdf --no-clobber` | Refuse an existing file before capture and check again when publishing. |
| `scanna scan --device sample -o scan.pdf --keep-both` | Save a numbered copy if needed and print the final path. |
| `scanna scan --device sample --source duplex --pages 2 -o pair.pdf` | Acquire both sides of one sheet. |
| `scanna scan --device sample --source duplex --pages 2 --side-details -o sides.tiff` | Report the size, face and bit depth of each received side. |
| `scanna scan --device sample --source duplex --pages 2 --progress --book-spread -o views.pdf` | Report two sides and export four pages. |
| `scanna scan --device sample --series 2 --book-spread -o book.pdf` | Capture two spreads as four pages. Press Enter for the second spread. |
| `scanna scan --device sample --series 2 --book-spread --page-folder . --page-format tiff --progress -o book.pdf` | Report two TIFF files per spread as each one is saved and finish with a four-page PDF. |
| `scanna scan --device sample --series 0 --page-folder . --page-format tiff --keep-page-groups --group Orders -o desk.tiff` | Save named copies as you scan. Type `q` and press Enter to finish a TIFF without names. |
| `scanna convert spread.tiff --book-spread --rotate 270 -o halves.tiff` | Turn each half left and keep both pages in reading order. |
| `scanna scan --device sample --source duplex --batches 2 --folder scans` | Save two four-page sample documents. |
| `scanna scan --profile Feeder --repeat --folder archive` | Keep saving feeder batches until interrupted. |
| `scanna scan --device https://scanner.local/eSCL --folder scans` | Acquire from an explicit endpoint. |
| `scanna convert sheet.png --region 0,0,0.5,1 --region 0.5,0,1,1 -o spread.pdf` | Split one sheet into left and right pages. |
| `scanna maintenance --device sample` | List simulated calibration and focus operations. |
| `scanna maintenance --device sample focus` | Exercise one action on the sample scanner. |
| `scanna convert page.png --crop 10,20,800,400 --width 400 -o detail.png` | Crop the visible area in pixels and fit it to 400 by 200 pixels. |
| `scanna convert sheet.png --profile Book --skip-blank=false --sharpen=3 -o page.png` | Override selected adjustments for one job. |
| `scanna convert book.tiff --select-pages "1, 3-5" -o sample.pdf` | Save four pages in document order. |
| `scanna convert book.tiff --move-pages "1, 3-4" --move-to after:5 -o sorted.pdf` | Place pages 1, 3 and 4 after the original fifth page. |
| `scanna convert cover.png spread.png --page-region 2=0,0,0.5,1 --page-region 2=0.5,0,1,1 -o book.pdf` | Keep the cover and split only the second image. |
| `scanna convert cover.png book.tiff --select-pages 1,3 --print-to Office` | Print the cover and the second page of the TIFF. |
| `scanna convert pair.tiff --input-group Front --input-group Back --select-group Back --print-to Office` | Print only the back of a two-page TIFF. |
| `scanna convert book.tiff --input-group A --input-group B --input-group A --select-group A -o receipts.pdf` | Export pages 1 and 3 of a three-page TIFF. |
| `scanna convert a.png b.png --groups A,B --folder out --name "{group}/Scan {counter:02}" --also png` | Write PDFs and individual PNGs in two folders. |
| `scanna scan --device sample --source duplex --folder scans --contact-sheet=2x2` | Save the PDF and a numbered overview of four faces. |
| `scanna read scan.png --json` | Print word coordinates and rotation for each output page, including empty ones. |
| `scanna read book.tiff --select-pages 1,3 --book-spread --page-region 1=0,0,1,1 --rotate 90 --json` | Read the cover and both sides of the third scan after a clockwise quarter turn. |
| `scanna read label.png --engine block` | Read a label in separated 5 by 7 capitals and digits. |
| `scanna read scan.png --engine auto --lang fr-FR` | Try a system language before falling back to bundled models. |
| `scanna convert scan.png --quality 82 -o copy.jxl` | Save a lossy JPEG XL copy. |
| `scanna convert scan.png --jxl-quality auto -o archive.jxl` | Keep all samples regardless of the saved quality. |
| `scanna convert scan.png --ocr --ocr-engine auto --ocr-lang fr-FR --quality 90 -o book.pdf` | Recompress a searchable document at the selected JPEG quality. |
| `scanna convert pages.tiff --profile Book --quality auto -o copy.pdf` | Restore per-page compression without changing the saved profile. |
| `scanna convert paper.png --tone document --quality auto -o ink.pdf` | Convert the scan to black and white and store one bit per pixel. |
| `scanna read scan.png --tesseract /usr/bin/tesseract --lang fra+eng` | Read French and English using a separate installation. |
| `scanna convert scan.png --tesseract /usr/bin/tesseract --ocr-lang fra+eng --ocr -o archive.pdf` | Create a searchable PDF with that reader. |
| `scanna read scan.png --detection detect.onnx --recognition read.onnx` | Use a compatible local pair of OCR models. |
| `scanna onnx scan.png --model classifier.onnx --width 224 --height 224 --limit 8` | Return tensor names, shapes, counts and numeric samples as JSON. |
| `scanna onnx scan.png --region 0,0,0.5,1 --rotate 270 --model classifier.onnx` | Send only the left half to the model after a quarter turn to the left. |
| `scanna convert scan.png --deskew --trim --ocr -o text.pdf` | Straighten, trim and recognize a page. |
| `scanna convert scan.png --password-stdin -o locked.pdf` | Read a password from the first line of piped input. |
| `scanna scan --device sample --source duplex --batches 2 --folder private --max-pages 2 --ocr --password-file -` | Split two sample batches into four separate searchable PDFs protected by the piped password. |
| `scanna printers` | List direct print queues and mark the default. |
| `scanna printers --status` | Include the queue condition and the reported job count. |
| `scanna convert book.tiff --select-pages 1,3 --print-preview -o proof.pdf` | Check two pages in a new PDF without contacting a printer. |
| `scanna scan --device sample --book-spread --print-preview -o spread.pdf` | Preview each half of a spread on a separate page. |
| `scanna convert page.png --print-to Office` | Submit a job to the named queue. |
| `scanna scan --profile Book --print-to Office --copies 2 --orientation landscape` | Print two copies of the scan in landscape orientation. |

**Tools > Use image as scanner** sets a repeatable source for preview, scan and series operations.
Each acquisition reads the current contents of the selected file.
A TIFF preview stops after the first page.
A full scan reads one page at a time in file order.
If a later page is unreadable or cannot fit the requested physical scan area, Scanna keeps the completed crops.
The console [recovers those pages](#failed-scan-exports) and returns an error.
Saved profiles store the local file URL, including its path.

### Choose the physical scan area

Use `--scan-area` on `scan` or `plugin` to limit what the scanner reads.
Offsets start at the top left.
Each request covers a single rectangle.
Use page regions to split that rectangle after capture.
Use `--paper` to change the output sheet independently.

| Area | Result |
| --- | --- |
| `a6` | Read a 105 × 148 mm sheet starting at the origin. |
| `12.7,0,a6-landscape` | Read 148 × 105 mm with a 12.7 mm left margin. |
| `148x105` | Set a custom width and height in millimeters. |
| `5,10,148,105` | Set the left and top offsets, width and height in millimeters. |
| `7,9,271,125px` | Start at pixel (7, 9) and read 271 columns and 125 rows. |
| `full` | Use the entire source for this acquisition even if a profile limits the area. |

Choose `a3`, `a4`, `a5`, `a6`, `letter` or `legal` for standard dimensions.
Append `-landscape` to place the longer side horizontally.
For example, `scanna scan --device sample --dpi 150 --scan-area 12.7,0,a6-landscape -o card.png` saves 874 × 620 pixels.
The sample scanner is too short for A6 in portrait.

Pixel coordinates require a known resolution.
Use `--dpi` to select a supported resolution or give dimensions in millimeters when the source reports its resolution only during capture.
A change of resolution scales a saved physical area.
A command override leaves the profile intact.
On `scan`, `--full-bed` is an alternative to `--scan-area full`.

Set `SCANNA_SCAN_AREA` and `SCANNA_DPI` for `scan`.
Set `SCANNA_PLUGIN_SCAN_AREA` and `SCANNA_PLUGIN_DPI` for `plugin`.

### Limit one scan dimension

Use `--scan-width` and `--scan-height` on `scan` or `plugin` to change one dimension or both.
An integer such as `600` or `600px` counts pixels at the chosen resolution.
A measurement such as `80mm` stays the same physical size when the resolution changes.
Use `max` to reach the right or bottom edge from the current offset.

An omitted dimension keeps the sheet size or saved profile value.
Without a rectangle, the other dimension reaches the source edge.
Scanna checks the remaining space after applying the offsets.
A fixed dimension must fit in full.
A device that cannot report a required limit cannot resolve that edge.
A TIFF file source uses each page's own dimensions and embedded resolution.

| Command | Result |
| --- | --- |
| `scanna scan --device sample --scan-width 600 -o column.png` | Read the first 600 columns at the full height of 820 pixels. |
| `scanna scan --device sample --scan-area 12.7,0,a6-landscape --scan-height max -o strip.png` | Keep the 874 pixel width and 75 pixel left offset and extend to the bottom. |
| `scanna scan --device sample --scan-area 12.7,25.4,max,25.4 -o row.png` | Read a 25.4 mm band reaching the right edge. |
| `scanna scan --device sample --scan-width 600 --height 410 -o scaled.png` | Read 600 × 820 pixels, then resize to 300 × 410. |
| `scanna plugin --no-probe --device sample --scan-height 25.4mm -o row.png` | Send a 1320 × 150 image to a host. |

The image resizing options `--width` and `--height` still apply after acquisition.
Set `SCANNA_SCAN_WIDTH` and `SCANNA_SCAN_HEIGHT` for `scan`.
Set `SCANNA_PLUGIN_SCAN_WIDTH` and `SCANNA_PLUGIN_SCAN_HEIGHT` for `plugin`.

### Keep and select TIFF groups

| Command | Result |
| --- | --- |
| `scanna scan --device sample --series 2 --group Orders --keep-tiff-groups -o book.tiff` | Type `group Receipts`, press Enter and press Enter again to scan the second page. |
| `scanna scan --device file:/absolute/path/book.tiff --series 3 --keep-tiff-groups -o review.tiff` | Read the original groups, send `ungroup` and an empty line, then `source` and an empty line to restore the groups on scan three. |
| `scanna groups book.tiff` | Print `["Orders","Receipts"]` in page order. |
| `scanna read book.tiff --select-group Orders --json` | Recognize the first group. |
| `scanna convert book.tiff --select-group Receipts --print-preview -o proof.pdf` | Preview the second group without sending a print job. |
| `scanna convert book.tiff --groups A,B --keep-tiff-groups -o filed.tiff` | Save both pages under new group names. |
| `scanna convert book.tiff -o copy.tiff` | Omit group metadata from the copy. |

The `groups` command accepts several inputs and prints `null` for each ungrouped page.
An unreadable input stops the command before it prints the list.

| Option | Files that include readable names |
| --- | --- |
| `--keep-tiff-groups` | Final TIFF documents, including TIFF copies of finished groups in a folder. |
| `--keep-page-groups` | Individual TIFF images saved during capture with `--page-folder` and `--page-format tiff`. |

Names are omitted by default.
Set both options to include names in both places.
Use `--keep-tiff-groups=false` or `--keep-page-groups=false` to override the corresponding environment setting.

| Command | Environment settings |
| --- | --- |
| `groups` | `SCANNA_GROUP_IMAGES` |
| `scan` and `convert` | `SCANNA_KEEP_TIFF_GROUPS`, `SCANNA_GROUP`, `SCANNA_GROUPS` |
| `scan` | `SCANNA_KEEP_PAGE_GROUPS` |
| `convert` | `SCANNA_INPUT_GROUP`, `SCANNA_SELECT_GROUP` |
| `read` | `SCANNA_READ_INPUT_GROUP`, `SCANNA_READ_SELECT_GROUP` |

### Reuse a group without retyping its name

First run `scanna groups book.tiff` to see the names in page order.
Use the page numbers from the original files, starting at 1.
The examples below start with `["Orders","Receipts"]`.

| Command | Result |
| --- | --- |
| `scanna convert book.tiff --group-like 2=1 --keep-tiff-groups -o orders.tiff` | Give page 2 the name from page 1. Both pages belong to Orders. |
| `scanna convert book.tiff --group-like 1=2 --group-like 2=1 --keep-tiff-groups -o swapped.tiff` | Exchange the names without moving the pages. |
| `scanna convert book.tiff --page-group "1=Café, Lyon" --page-group 2= --keep-tiff-groups -o filed.tiff` | Rename the first page and remove the second from its group. |
| `scanna read book.tiff --group-like 2=1 --select-group Orders --json` | Read both pages under Orders without changing the source. |
| `scanna histogram book.tiff --page-group 1-2=March --select-group March` | Measure both pages under March. |

Use `--page-group LIST=NAME` for a new or existing name.
A blank name clears the group.
Spaces, commas and additional equals signs inside the name are preserved.
Use `--group-like LIST=PAGE` to copy a name from a page.
For example, `--group-like 2,4-6=1` assigns the first page's name to four other pages.

Scanna reads all references after applying any `--input-group` list and before changing individual names.
Repeat either option with disjoint target lists.
An absent page, an ungrouped reference or overlapping targets stop the job before output.
Selection and side filters see the edited groups.
Every crop inherits its page's group.

In `convert`, individual edits override the saved profile's group for this job.
Use `--split-by-group` to file each group separately in a folder.
Use `--keep-tiff-groups` to include readable names in TIFF files.
Omit `--group`, `--groups` and `--source-groups clear` when editing individual pages.

| Command | Environment settings |
| --- | --- |
| `convert` | `SCANNA_PAGE_GROUP`, `SCANNA_GROUP_LIKE` |
| `read` | `SCANNA_READ_PAGE_GROUP`, `SCANNA_READ_GROUP_LIKE` |
| `histogram` | `SCANNA_HISTOGRAM_PAGE_GROUP`, `SCANNA_HISTOGRAM_GROUP_LIKE` |

### Select a side from the command line

Use `--select-side front` or `--select-side back` with `convert` or `read`.
Use `--select-pages LIST` to restrict the range first.
Scanna uses the recorded sides in that range and ignores unrelated inserts.
If the range has no recorded sides, it pairs the listed pages in document order, starting with a front.
A request with no matching pages fails before writing the destination.

| Command | Result |
| --- | --- |
| `scanna scan --device sample --source duplex-mixed --skip-blank-backs -o stack.tiff` | Keep all four fronts and two printed backs. |
| `scanna convert stack.tiff --select-side front -o fronts.pdf` | Save pages 1, 2, 4 and 5, including both blank fronts. |
| `scanna read stack.tiff --select-pages 2-5 --select-side back --json` | Recognize the back on page 3. |

Set `SCANNA_SELECT_SIDE` for conversion or `SCANNA_READ_SELECT_SIDE` for recognition.
Both accept `front` and `back`.

### Turn specific input pages

Use `--page-rotate LIST=TARGET` in `convert`, `read` and `histogram` for a mixed stack.
The numbers refer to the original input across all files.
Set the target to `portrait`, `landscape` or a clockwise turn of 90, 180 or 270 degrees.
A repeated number in one list turns once.
Use separate lists for different turns.
A missing page or a page shared between options rejects the command before output.

Scanna corrects duplex backs first, then turns the listed pages.
Specify regions on the corrected image before selecting, moving or splitting pages.
Automatic orientation leaves manually turned pages alone.
Use `--rotate` to apply a target to each finished crop separately.
It also sets the direction of the individual images saved with `--page-folder`.

| Command | Result |
| --- | --- |
| `scanna convert input.tiff --page-rotate 1,3-5=portrait -o forms.pdf` | Turn only landscape originals in the list before cropping. |
| `scanna convert spread.tiff --book-spread --rotate landscape -o halves.tiff` | Turn each portrait half after the split. |
| `scanna convert input.tiff --page-rotate 2,5=90 --page-rotate 3=180 -o mixed.pdf` | Turn pages 2 and 5 right and turn page 3 upside down. |
| `scanna read input.tiff --page-rotate 2=270 --select-pages 2 --review` | Turn page 2 left and review its recognized text. |
| `scanna convert input.tiff --page-rotate 2=270 --page-region 2=0,0.5,1,1 -o cropped.tiff` | Keep the lower half of page 2 after turning it left. |

Use `SCANNA_PAGE_ROTATE` for conversion or `SCANNA_READ_PAGE_ROTATE` for recognition.
Repeat the same turns and crops when applying a text review.

### Correct duplex orientation

Use `--rotate-backs` with a duplex feeder in `scan` or `plugin`.
A flatbed or single-sided source rejects this option before acquisition.
The scanner applies `--scan-area` first.
Each new batch starts with a front.
When inserting scans into a document, only the new backs turn.

With `convert` and `read`, the same option turns recorded backs.
Without recorded sides it turns input pages 2, 4, 6 and so on across all files.
To override the pairing for this turn only, use `--rotate-selected-backs LIST`.
List both faces of each sheet, starting with a front.
The numbers refer to the original input before selection, moves or software crops.
Use `--select-pages` separately to restrict output.
The ordinary `--rotate` option turns each resulting crop afterwards.

| Command | Result |
| --- | --- |
| `scanna scan --device sample --source duplex --rotate-backs -o stack.tiff` | Turn the back of each of two sample sheets. |
| `scanna convert input.tiff --rotate-selected-backs 2-5 -o fixed.tiff` | Keep the cover and turn pages 3 and 5. |
| `scanna read input.tiff --rotate-backs --select-pages 2 --json` | Read the first back in its corrected orientation. |

| Command | Whole stack | Selected pairs |
| --- | --- | --- |
| `scan` | `SCANNA_ROTATE_BACKS=true` | Use a duplex feeder for the complete batch. |
| `plugin` | `SCANNA_PLUGIN_ROTATE_BACKS=true` | Use a duplex feeder for the complete batch. |
| `convert` | `SCANNA_ROTATE_BACKS=true` | `SCANNA_ROTATE_SELECTED_BACKS=2-5` |
| `read` | `SCANNA_READ_ROTATE_BACKS=true` | `SCANNA_READ_ROTATE_SELECTED_BACKS=2-5` |

### Filter blank backs from the command line

Use `--skip-blank-backs` with a duplex feeder in `scan` or `plugin`.
Each batch starts with a front.
With `--progress`, the reported count includes the skipped backs.
To retain blank fronts, disable any saved all-page filter with `--skip-blank=false`.
For a host application, set `SCANNA_PLUGIN_SKIP_BLANK=false` to override the profile for one call.
Scanna rejects conflicting filters before starting the scan.

With `convert` or `read`, check the whole stack or restrict the check with `--skip-selected-blank-backs LIST`.
Scanna uses recorded sides when available.
For an unmarked stack, include both faces in the list, starting with a front.
Filtering records this pairing before removing pages, so the next pass on the resulting TIFF preserves the fronts.
The numbers start at 1 across all input files, before selection, moves or software crops.
If only skipped backs remain in the output selection, the command fails without changing the destination.

| Command | Result |
| --- | --- |
| `scanna scan --device sample --source duplex-mixed --skip-blank-backs --progress -o kept.pdf` | Report eight sides and save sides 1, 3, 4, 5, 7 and 8. |
| `scanna convert input.tiff --skip-selected-blank-backs 2-5 -o kept.tiff` | Check pages 3 and 5 of an unmarked stack while keeping the cover. |
| `scanna read input.tiff --skip-blank-backs --select-pages 2-4 --json` | Check backs 2 and 4 of an unmarked stack and keep front 3. |

| Command | Whole stack | Selected pairs |
| --- | --- | --- |
| `scan` | `SCANNA_SKIP_BLANK_BACKS=true` | Use a duplex feeder for the complete batch. |
| `plugin` | `SCANNA_PLUGIN_SKIP_BLANK_BACKS=true` | Use a duplex feeder for the complete batch. |
| `convert` | `SCANNA_SKIP_BLANK_BACKS=true` | `SCANNA_SKIP_SELECTED_BLANK_BACKS=2-5` |
| `read` | `SCANNA_READ_SKIP_BLANK_BACKS=true` | `SCANNA_READ_SKIP_SELECTED_BLANK_BACKS=2-5` |

### Scan into an existing document

Use `--document FILE` with either `--insert-after PAGE` or `--rescan-page PAGE`.
Repeat `--document` for several images or multipage TIFF files in reading order.
Page numbers start at 1 across all inputs.
The scanner receives a request only after the input pages and target have been checked.
Choose a new path for `-o`.
This mode refuses to replace an existing file even without `--no-clobber`.

Only new scans receive the capture profile's regions, cleanup and `--rotate`.
The final encoding and output groups apply to the assembled document.
A rescan takes one face and requires a one-sided source.
Use `--rescan-region N` to choose one of several areas, numbered from 1.
An empty rescan leaves the original document unchanged.
For an ambiguous replacement, check the recovery files for the captured pages.

An insertion accepts a flatbed series or the ordered pages of a feeder job.
An early finish with `q` inserts the completed scans.
For separate feeder batches each output starts with the same original document.
An interrupted acquisition recovers only completed scans without assembling a partial replacement.

### Sequential capture

The first scan starts immediately.
The flatbed limit counts completed scans, including a scan that produces no pages after blank removal.
Two crop regions can produce four pages from two scans.
Use `--book-spread` for left and right halves or repeat `--region` for custom areas.
Either option replaces the saved regions for this invocation.
For an odd image width, the center column belongs to the left half.
The split follows `--skip-blank-backs` and precedes per-page cleanup, `--skip-blank` and `--rotate`.
The desktop keeps the scan count separate from saved profiles.
An empty feeder check consumes no batch.

| Input between scans | Result |
| --- | --- |
| Enter | Advance once and keep any pause in effect. |
| `p` then Enter | Freeze the timer. |
| `r` then Enter | Resume with the remaining time. |
| `group NAME` then Enter | Assign one name to every future page and pause the timer. |
| `ungroup` then Enter | Clear incoming names on all future pages and pause the timer. |
| `source` then Enter | Keep each future page's own group and pause the timer. |
| `q` then Enter | Finish after the current scan or batch and save completed pages. |
| Ctrl+C | Interrupt the job and return status 130 after recovery. |

If you send `q` during a transfer, Scanna reads it between acquisitions.

A completed feeder batch keeps its groups and output settings.

Use Ctrl+C for immediate interruption and recovery.

Use `scan --progress` or set `SCANNA_PROGRESS=true` to follow a job on standard error.
For example, the first message from the sample scanner reads `Received side 1 (1320 x 820 px).`
The dimensions include the scanner's physical bounds and precede software cropping.
Use `--side-details` or `SCANNA_SIDE_DETAILS=true` to include progress with the recorded face and bits per channel.
Scanna prints `face unreported` when the source provides no face.
This option creates no extra images.
The count starts at one and continues across flatbed scans and feeder batches in the same command.
An empty feeder check adds no side.
Side counts omit source filenames and leave standard output unchanged.
If you also request page copies, the diagnostic stream includes their output paths.
Keep the log private if the folder names are sensitive.
Read both streams when redirecting output.
Closing the diagnostic pipe leaves capture and recovery active.
Check the exit status and the saved document to confirm the export.

To [save images during a scan](#save-images-during-a-scan), choose an existing directory.
The directory and the numbered session folder must be real directories.

| Option | Environment setting | Effect |
| --- | --- | --- |
| `--page-folder` | `SCANNA_PAGE_FOLDER` | Save each processed area in a numbered subfolder. |
| `--page-format` | `SCANNA_PAGE_FORMAT` | Choose `png` (default), `tiff`, `jpeg`, `webp`, `jxl`, `bmp` or `gif`. |
| `--keep-page-groups` | `SCANNA_KEEP_PAGE_GROUPS=true` | Record the [capture group](#keep-and-select-tiff-groups) in each TIFF image. |

The copies reflect the scan regions, cleanup and `--rotate`.
Later changes and the final `--groups` list leave these files untouched.
With `--progress` or `--side-details`, each saved copy produces one line beginning with `Page copy saved at` on standard error.
Scanna prints the actual path, including any number added to avoid an existing file.
You can open the image as soon as the line appears, even while the feeder is running.
Without either option, the paths appear at the end of each transfer.
Both modes report saved paths before the next manual prompt.
Use `--also` for additional formats of the finished groups.
Scanna rejects `--page-folder` with `--password-stdin` or `--password-file`.
Unset all three variables to turn inherited copies off.

Use `--series 0` for an open-ended flatbed session.
End of input finishes manual, open-ended flatbed and paused sessions.
A bounded automatic job or a running feeder loop can continue without input.
The feeder waits at least one second between requests.
An unknown command does not advance the scanner.
Each command accepts up to 256 UTF-8 bytes including its line ending.

For `convert` and `read`, `--select-pages` numbers the input pages from 1 across all files.
Each page in a multipage TIFF counts separately.
A hyphen includes both endpoints and commas separate entries.
The list applies before cropping, splitting regions or discarding blank pages.
Overlaps and repeated numbers keep each page once in document order.
An empty list, a descending range or a missing page stops the command before writing or printing.
For `scan`, `--pages` still limits acquisition.

Use `--page-region PAGE=LEFT,TOP,RIGHT,BOTTOM` or `SCANNA_PAGE_REGION` to frame one original input page in `convert`.
Number the input pages from 1 before filtering or moving them.
Use normalized edges from 0 to 1.
Repeat the option in reading order for each area on that page.
Other pages keep the profile regions, `--region` or `--book-spread`.
For a full cover followed by spreads, use `--book-spread --page-region 1=0,0,1,1`.
Invalid rectangles and missing input pages stop the command before output.

Use the same page numbers and rectangles with `read`.
Set `--region` repeatedly or use `--book-spread` for the default crops.
Use `--page-region` to replace those defaults on a particular page.
Use `--rotate` with `portrait`, `landscape` or 0, 90, 180 or 270 degrees clockwise after cropping.
With `--json`, each line describes one crop in output order.
The `turns` field counts additional clockwise quarter turns to make that crop upright.
Word coordinates run from 0 to 1 in the upright image.
The environment variables are `SCANNA_READ_SELECT_PAGES`, `SCANNA_READ_REGION`, `SCANNA_READ_BOOK_SPREAD`, `SCANNA_READ_PAGE_REGION` and `SCANNA_READ_ROTATE`.
For a single image, `onnx` accepts one rectangle and the same rotation targets through `--region` and `--rotate` or `SCANNA_ONNX_REGION` and `SCANNA_ONNX_ROTATE`.

Both `convert` and `read` use the names stored in the input TIFFs.
Repeat `--input-group NAME` once per imported page to replace those names before filtering.
Quote a name that contains spaces or a comma.
Names follow their pages during moves.
Explicit input names split folder output by group.
For stored names, use `--split-by-group` to request separate files.
Use `--select-group NAME` to keep one exact, case-sensitive group within the pages retained by `--select-pages` and `--select-side`.
A missing group, an empty intersection or a different number of labels and pages stops the command before output.
A profile group or explicit output groups can relabel the result.

Use `--move-pages LIST` and `--move-to DESTINATION` together with `convert`.
Number both the list and the destination from 1 after the page and group filters.
The move precedes image processing, output grouping, export and printing.
Use `earlier` or `later` to shift each selected run by one position.
Use `before:N` or `after:N` to gather all selected pages beside page N.
A selected destination keeps the current order.
An invalid list or a missing destination stops the command before output.

Use `--group Receipts` to set the initial group, including multiple regions from each scan.
Use `--source-groups keep` to preserve the incoming names or `--source-groups clear` to remove them before filing.
These choices override the group in a saved profile for one scan or conversion.
The command line takes precedence over `SCANNA_SOURCE_GROUPS`, which accepts `keep` or `clear`.
Choose only one of `--source-groups`, `--group` and `--groups`.

To change groups between scans, keep names in TIFF copies or the finished TIFF, or split the output folder by group.
Use `--split-by-group`, `SCANNA_SPLIT_BY_GROUP=true` or a profile that separates groups to split a folder.
On a timer, send `p` and Enter before you start typing a name.
Scanna reads each command only after Enter.
The command `group July, Paris` assigns one name including the comma and space.
The name can contain Unicode characters.
Changing or clearing the name leaves the next scan waiting for Enter or an explicit resume.

When printing or using a fixed `--groups` list, group commands are available only with `--keep-page-groups`.
The fixed list still determines the final group of each page.
For a fixed list, supply one `--groups` name per output page, in order.
An early finish uses only the names for completed pages.
A completed job still requires an exact match.

If the names do not match the scanned pages, the command reports failure and stops further feeds.
For a single TIFF, check the requested destination or the next available sibling such as `book.recovered-1.tiff`.
For folder output, look for `Recovered 0001.pdf` or the next available number directly in the output folder.
Scanna keeps the primary format, page order, page limit per file and any requested PDF password.
Recovery skips subfolders, extra copies, contact sheets, automatic naming and the post-save program.
A conversion with a group count error leaves the output folder untouched.

When a series stops early, an occupied `-o book.pdf` stays intact.
The console reports the first free recovery name, such as `book.recovered-1.pdf`.
A password also protects the recovery copy.
If acquisition fails, Scanna skips model-based naming and the post-save program for the incomplete document.

### Failed scan exports

Before acquisition, `scan` checks the parent of an explicit output file and rejects a file blocking the requested output folder.
A failure can still occur after the scanner feeds paper.
For example, the reader may become unavailable or a subfolder in the name template may be blocked.

The command stops further feeds, reports the original error and returns a failure status.
It attempts to save completed views in source order without replacing an earlier file.
A failed crop never publishes the uncropped sheet.
Recovery skips OCR, custom naming, companion files and external actions.

| Request | Recovery after an export failure |
| --- | --- |
| `-o book.pdf` | `book.recovered-1.pdf` or the next free number, without searchable text |
| `-o page.png` with two regions | `page.recovered-1.png` and `page.recovered-2.png` |
| `--folder scans --format pdf` | Image-only PDFs named `Recovered 0001.pdf` and up, with the selected page limit |
| Other output formats | One lossless PNG per finished page in the chosen destination |

A protected PDF always requires the original password, including after an OCR failure.
If recovery fails too, inspect the reported destination for any completed files.
Scanna never silently redirects these scans to another directory.
A file committed before a post-save error remains available.
A partially saved batch may have both completed files and a full recovery set.
A failed `convert` does not generate scan recovery files.

In the desktop application, unsaved pages remain open for another export.
Choose **View > Operation details** or press `Ctrl+Shift+D` to see the cause and any recovery guidance.
The independent details window keeps its report while you edit the document.
Request another report to replace the one on screen.

### Find files after an export

Choose **Saved files** in the status bar after a successful export or **Details** after a failure.
The report separates **Not saved** from the files already written.
The list shows the actual filenames after Scanna skipped any occupied numbers.
The full path below the list follows your selection.

| In Operation details | Result |
| --- | --- |
| Click a row or press Up or Down | Select a file in write order. |
| Home or End | Reach the first or last file. |
| **Copy path** or `Alt+P` | Copy the selected path. |
| **Copy all paths** or `Alt+C` | Copy all saved paths, one per line, when several files were saved. |

After an edit, reopen the last export that saved files with `Ctrl+Shift+D`.
This list lasts for the current session.
A post-save program can move a file after Scanna records its path.

For a successful folder export, `scan` and `convert` print the saved paths on standard output.
On failure, check standard error for saved paths, the failed destination when known and any scan recovery files.
A post-save error names the file that the program received.

### Protected PDF batches

Use `--password-stdin` or `--password-file -` to read one UTF-8 line from a pipe.
Subsequent lines remain available to the series controls.
For unattended use, `--password-file` also accepts the path to a private, single-line UTF-8 file.
Keep that file outside the project and limit its permissions to your account.
The `SCANNA_PASSWORD_FILE` environment variable holds only the path.
Never put a password on the command line.

Password input is limited to 4096 bytes including an optional trailing LF or CRLF.
Scanna checks the length after [SASLprep](https://www.rfc-editor.org/rfc/rfc4013.html) and rejects blank passwords, control characters and normalized values over 127 UTF-8 bytes.
Choose a single PDF destination or a PDF folder job.
The command line rejects protected folder jobs that also request other formats or contact sheets, including those inherited from a profile.
Each group, page range and repeated feeder batch gets its own encrypted file.
The password remains scoped to the current invocation.

### Printing

| Desktop range | Pages sent to the printer |
| --- | --- |
| All (`Alt+A`) | Every page in document order. |
| Selection (`Alt+S`) | Only marked pages, even if the marks change with the print window open. |
| Current page (`Alt+C`) | The page visible when you choose **Print**. |
| Range (`Alt+R`) | The page numbers you enter, in document order without duplicates. |
| Group (`Alt+G`) | All pages with the exact selected group name, in document order. |

Press `Ctrl+P` to open the independent print window.
Use `Alt+R` and enter a list such as `5, 1, 3-5` to print pages 1, 3, 4 and 5 once each.
Use `Alt+G` and the up or down arrow to choose a group.
Scanna starts with the current page's group or the first named group if the page has none.
Changing the print range leaves the marks in the main window intact.
Check **Marked pages** or **Source page** after changing the selection behind the window.

Use `Alt+Left` and `Alt+Right` to step through the pages of one copy.
Each numbered crop contributes an output page.
The caption identifies the source page, crop number and file.
Press `Alt+V` to enlarge the preview or reveal it in a narrow window.
Scroll or press `Page Down` and `Page Up` to inspect a tall page.
Press `Alt+V` again to review the printer settings before submitting.
The preview shows the page content before the driver applies paper size, orientation, margins and scaling.

Clearing the marks disables a pending selection print.
Removing the chosen group or entering a page outside the document also disables printing.
Correct the field or choose another range to continue.

Check the page and copy counts at the bottom of the window before printing.
Use **Refresh** to read the current queue state.
If the selected printer disappears, choose another printer explicitly.
A new system default cannot redirect a pending document.

| Print window | Meaning |
| --- | --- |
| **Queue job** | The printer may be offline, stopped or waiting for attention. |
| **Not accepting jobs** | No submission is available until the queue accepts jobs again. |
| **Status unavailable** | The print service supplied no reliable status. |

To inspect the same content without a printer, use `scan` or `convert` with `--print-preview` and `--output` pointing to a new PDF.
The environment variable is `SCANNA_PRINT_PREVIEW`.
Scanna refuses an existing path before acquisition and checks again when writing.
Use `--password-stdin` to protect the PDF.
The preview contains images only and skips profile automation, companion files and forced JPEG recompression.
Omit `--print-to`, `--after-save`, `--ocr`, `--ocr-edits`, `--quality` and `--jxl-quality`.

Use the exact queue name from `scanna printers`.
Use `scanna printers --status` to print the name, status and job count in tab-separated columns.
A dash indicates an unknown count.
A final `default` field identifies the system preference.
Scanna checks for that queue before starting the scanner and again before submission.
The default is one copy with the printer's preferred orientation.
Use `--copies` from 1 through 999 and `--orientation portrait` or `--orientation landscape` to override these settings.
A job number confirms acceptance by the queue.
Check the printer separately for paper or driver errors.

### Interrupted scan to printer

If `scan --print-to` fails during acquisition or processing, Scanna sends no partial job.
A deliberate finish with `q` still submits the completed pages.
If submission itself fails, check the queue before trying again.
An unconfirmed job may already be there.

When completed pages are available, the command attempts to save them as `Recovered.pdf` in a new system temporary folder.
Read the path on standard error and move the file before temporary storage is cleaned up.
The PDF is unencrypted and contains one image per finished page, regardless of the requested copy count.
Scanna never submits the recovery copy automatically.
A failed `convert --print-to` leaves the input files in place.

Rust clients can call `PrintRequest::submit` by reference and pass the retained pages to `scanna::printer::recover` after a failure.

### Feeder limits

Set the desktop limit in sheets and the CLI limit in faces.
Use `--pages 4` for two duplex sheets or four single-sided sheets in each acquisition.
The count includes blank sides and precedes any crop, split or cleanup.
A duplex job requires an even count.
Use `--pages 0` to clear the limit from a saved profile for one run.
Use `--batches` to repeat the acquisition and `--max-pages` to split the processed output into files.
A device may prefeed sheets before it receives a stop request.
Scanna retains extra completed pages and reports an error if the driver exceeds the requested count or returns an unmatched duplex side.
Ctrl+C requests cancellation.

### Scan limits

Use **Profiles and devices > Devices > Scan limits** to limit one acquisition from any source.
Press `Ctrl+,` in the workspace, then `Alt+S` to edit **Sides**.
Press Tab for **Total (MiB)**.
Enter positive whole numbers and press Enter or leave the field.
**Restore limits** restores both values and returns focus to the first invalid field.
The setting lasts for this session and takes effect on the next transfer.

| Setting | Default | Option | Environment |
| --- | ---: | --- | --- |
| Completed physical sides | 500 | `--scan-sides` | `SCANNA_SCAN_SIDES` |
| Total decoded size | 4096 MiB | `--scan-mib` | `SCANNA_SCAN_MIB` |

Both programs accept the options before or after a command.
An explicit option takes precedence over its environment variable.
For example, `scanna scan --device sample --source duplex --scan-sides 4 --scan-mib 64 -o sheets.pdf` allows four sides within 64 MiB.
Use [feeder limits](#feeder-limits) to request a specific number of sheets.

Each completed side counts once, including blank backs.
The size is width times height times bytes per pixel at the original depth.
A 1024 by 512 grayscale image with 16-bit samples counts as 1 MiB.
Splitting it into two views or writing extra copies does not increase that count.
Each flatbed capture or repeated feeder job starts a fresh count.
The [SANE limit](#sane-page-size) still checks each side as the driver sends it.

A side that fits exactly is accepted.
If the next side would exceed either setting, Scanna stops before adding it, reporting it as complete or writing a copy.
Earlier pages follow the [recovery rules](#failed-scan-exports).
The scanner may already have moved the last sheet.
Check both faces before resuming with a smaller stack, a lower resolution or higher limits.
Scanna checks the remaining allowance when the decoder reports the size of the next side.
For a multipage TIFF, it checks each directory before reading the pixels.
If a SANE driver omits the height, even the first byte of a row beyond the allowance stops the scan.
A file source or the sample must fit before Scanna applies a local scan area.
Only the resulting area counts toward the next side.
A device that crops before transmission supplies just the area it scanned.

Scanna checks the actual size again before marking a side complete.
The allowance covers decoded page data.
It does not cap compressed input, driver or decoder buffers, preview frames, the whole document or process memory.
Use **Scan limits** for acquisitions.
Opening an ordinary document uses its own decoder checks.

### Page limits

Use **Profiles and devices > Devices > Page limits** to limit the input size and the number of pixels independently.

| Field | Shortcut in Profiles and devices | Default | Option | Environment |
| --- | --- | ---: | --- | --- |
| Input bytes | `Alt+U` | 1,000,000,000 | `--page-bytes` | `SCANNA_PAGE_BYTES` |
| Pixels | Tab from Input bytes | 250,000,000 | `--page-pixels` | `SCANNA_PAGE_PIXELS` |

Press `Ctrl+,` to open the settings and enter positive whole numbers without grouping marks.

Press Enter or leave the field to apply both values for the next transfer in this session.

If either value is invalid, **Restore page limits** restores the active pair and returns focus to the field to correct.

Both programs accept the options before or after a command and give them priority over the environment.

```text
scanna scan --device sample --page-bytes 64000000 --page-pixels 12000000 -o page.tiff
```

| What counts | How Scanna measures it |
| --- | --- |
| Scanner input | Count the bytes for one side, including row padding and all color planes. |
| File or network response | Count the entire file or response once, even when it contains several pages. |
| Sample scanner | Count the uncompressed image before applying a local crop. |
| Pixels | Multiply the width by the height of each image before local cropping, regardless of color depth. |

A 4,000 by 3,000 image uses exactly 12,000,000 pixels in grayscale or color.

A multipage TIFF shares one input allowance and gets a fresh pixel allowance for each page.

The [scan limits](#scan-limits) and any lower driver or network limits still apply.

If Scanna stops, check the last sheet and [recover the completed sides](#failed-scan-exports) before lowering the resolution or raising the affected limit.

These settings leave ordinary document opening unchanged.

### Protect a single output file

Use one of these choices with `scan -o`, `convert -o` or `--export`.

| Choice | If the name is taken |
| --- | --- |
| `--keep-both` | Use the next available name, starting with `book (2).pdf` for `book.pdf`. |
| `--no-clobber` | Fail before acquisition or import and refuse any new collision during the write. |
| Neither option | Replace an existing regular file if it passes the final check. |

With `--keep-both`, a completed export prints the actual path and passes it to the configured post-save program.
A partial scan follows the [recovery rules](#failed-scan-exports).
A print preview or an insertion into an existing document requires a new file.
You cannot combine these operations with `--keep-both`.

Set `SCANNA_KEEP_BOTH` or `SCANNA_NO_CLOBBER` for `scan` and `convert`.
Use `SCANNA_EXPORT_KEEP_BOTH` or `SCANNA_EXPORT_NO_CLOBBER` for `--export`.

Before replacing a file, Scanna compares its SHA-256 digest and metadata with the original review.
A missing file at review time permits creation only.
A link or a special file cannot be approved for replacement.
On Unix, replacement preserves the existing access bits.
The check and the final rename are separate operations.
Use `--keep-both` or `--no-clobber` for destinations shared with concurrent writers.

Rust clients can prepare an [ExportTarget](crates/scanna/src/document/export/target/mod.rs) before scanning.
Pass it to [ExportFormat::write_to](crates/scanna/src/document/export/format.rs) to obtain the published path.
Choose `new_file`, `keep_both` or `review` to set the policy.

Folder exports choose a free filename and never replace an existing file.
Treat the printed output paths as the record of completed folder exports.

### Local host integration

Run `scanna plugin` from a separate local host or scanner bridge.
Use the console build for a process that reads standard output on Windows.
A status request returns one JSON object with protocol version 1, build information, platform, configuration path, compiled backends and discovered devices.
Device enumeration failures appear in `discovery_error`.
Use `--no-probe` to skip enumeration or `--quiet` to suppress the JSON record.
Keep diagnostic output private because it may include device identifiers and local paths.

Supply `--out` for one capture and choose a new filename.
An explicit device overrides the scanner from the selected profile.
Without a named profile or device, Scanna uses the active profile and falls back to the sample source when no scanner is configured.
Add `--source` to select an input.
A feeder can return multiple pages, so use PDF or TIFF for a stack.
The host owns subsequent processing and Scanna skips the profile's post-save command.
A partial result can include the output path, page count and byte count alongside an error.
Check `ok` and the exit code before accepting the document.
Success returns 0, processing errors return 1, argument errors return 2 and a canceled scan returns 130.
The separate host must provide any TWAIN interface it needs.

### Image geometry

Select **Adjust > Crop and output size** to apply a pixel crop and fit each framed page to a target size.
The visible page is cropped before the other corrections.
Fitting follows trimming and preserves the aspect ratio.
When a source resolution is known, Scanna updates it to retain the physical dimensions.

| Option | Effect |
| --- | --- |
| `--crop x,y,width,height` | Use a nonempty pixel rectangle within each framed page. |
| `--width`, `--height` | Fix one axis or fit within both axes, up to 65,535 pixels per edge and 100 megapixels. |
| `--sharpen` | Apply the first sharpening level. |
| `--sharpen=0` to `--sharpen=5` | Disable sharpening or select a strength. |
| `--deskew=false`, `--auto-orient=false`, `--trim=false` | Disable saved geometry corrections for one job. |
| `--skip-blank=false`, `--white-balance=false`, `--auto-levels=false` | Disable saved filtering or automatic corrections. |
| `--mirror=false`, `--flip=false` | Disable saved reflections. |

## Contact sheets and large TIFFs

Open **Profiles and devices > Output**.
Enable **Separate document for each group** to restart numbering for each group.
Expand **Naming fields, contact sheet and extra formats**.
Choose **Add a numbered PNG contact sheet** and set the grid.
The thumbnails follow the document order and show only the edited, visible pixels.
Each overview ends in `.contact.png` and uses a free filename in the output folder.
Extra pages continue on another sheet.
The grid is independent of the page limit for PDF and TIFF files.

Use `--contact-sheet` with `--folder` for four columns and five rows.
Choose `--contact-sheet=3x4` for three columns and four rows or `--contact-sheet=off` to skip a saved setting.
Scanna allows up to ten columns and twelve rows.
In Rust, use `ContactSheet::render` for one sheet or set `ScanProfile::batch.contact_sheet` for folder exports.

TIFF output uses Deflate compression.
Scanna estimates the uncompressed size with space for directories and compression overhead.
When the estimate exceeds the classic TIFF offset range, it writes [BigTIFF](https://libtiff.gitlab.io/libtiff/specification/bigtiff.html).
For older readers, split a batch into smaller files with `--max-pages`.

## Folder naming

Press `Ctrl+,` and select **Output**.
Choose the destination folder and enter a filename template.
For example, `{group}/Scan {counter:02}` creates a subfolder per group when **Separate document for each group** is enabled.
Set **Pages per file** to zero to keep each group together in one PDF or TIFF.

The example shows the first file using previously recognized text.
New recognition, a naming model or an existing file can change the final name.

### Build a filename

1. In **Output**, place the cursor in **Filename template** or select the text to replace.
2. Open **Insert field** and choose a value from **Document**, **Export date** or **Recognized text**.
3. Type the rest of the name and check **Example** before saving.

Use the arrow keys and Enter to choose a field.
Escape closes the list without changing the draft.

For example, select **Group name** and type `/Été {counter:02}` to name the first PDF in the Receipts group `Receipts/Été 01.pdf`.

The folder and the template each have their own information icon.
Hover over an icon or use Tab to read its explanation.
Press Escape to dismiss it without closing the window.

Automatic saving needs a folder even when the example is valid.
An invalid template leaves the example unavailable until corrected.
For example, change `{counter:13}` to `{counter:02}` for a two-digit minimum.
The console reports the same reason before scanning or converting input.

### Folder output options

| Action | Result |
| --- | --- |
| **File > Save to profile folder** | Save marked pages or the whole document using the current format and grouping. |
| **Save after a scan or at the end of a series** | Save completed acquisitions automatically. |
| `--folder` with `--name` | Use a relative template such as `{type}/{doc_date:%d.%m.%Y} {sender} {counter:03}`. |
| `--max-pages` | Split long documents into smaller files. |
| `--also` | Add another format for every group. |
| `--keep-both` or `--no-clobber` | [Protect a single output file](#protect-a-single-output-file). |

Folder exports always skip existing names.

OCR fields use the first page of each group.
Check inferred names before relying on them for filing.

| Field | Value |
| --- | --- |
| `{date}` | Local export date. |
| `{year}` | Year. |
| `{month}` | Two-digit month. |
| `{day}` | Two-digit day. |
| `{time}` | Local hour, minute and second. |
| `{datetime}` | Local export date and time with hyphens between time components. |
| `{datetime:%Y%m%d-%H%M}` | Compact timestamp using [strftime directives](https://docs.rs/time/latest/time/format_description/fn.parse_strftime_borrowed.html). |
| `{date:%Y}/{date:%m}` | A month folder inside a year folder. |
| `{time:%H-%M}` | Local hour and minute. |
| `{doc_date:%d.%m.%Y}` | Recognized date in day, month and year order. |
| `{counter}` | Four-digit counter. |
| `{counter:03}` | Counter padded to a chosen width from one to twelve. |
| `{group}` | Group name. |
| `{profile}` | Profile name. |
| `{scanner}` | Device identifier. |
| `{page}` | First page number of this file within the group. |
| `{pages}` | Page count of this file. |
| `{title}` | First nonempty line of text. |
| `{sender}` | Likely sender. |
| `{type}` | Inferred document category. |
| `{doc_date}` | First recognized ISO or day-first date, falling back to the current date. |
| `{suggested}` | Available date, sender and document category. |

### After saving

In **Profiles and devices**, open **Automation > After saving** and select **Choose program** or press `Alt+P`.
Choose a trusted executable in the independent file window.
Save the profile to reuse this setting.
The command line accepts `--after-save` followed by an absolute program path.
Windows requires an executable ending in `.exe` on a local drive.
Use `--no-after-save` to skip this step for a single job.
Only use trusted profiles since a saved profile can start a program.

Scanna waits for the program on the export worker after committing each file.
The absolute output path is its only argument.
Scanna never constructs a shell command from a filename or passes the PDF password.
Choose a program that exits after processing a file.
A program failure leaves the saved file in place and stops the remaining batch.

### Local naming models

Built-in filing rules work without a server.
To use a model, open **Profiles and devices > Automation > Local naming model** and enable suggestions.
Choose the service, select **List models** and pick a model with the input capabilities you need.
Listing and loading models send no page contents.
Choose **Text**, **Image** or **Both** and use a field such as `{suggested}` in the folder template.
Only the first page of each group is used.
The text limit is 12,000 UTF-8 bytes and the image is a JPEG rendering of the visible page with a maximum edge of 1,280 pixels.

| Command | Result |
| --- | --- |
| `scanna models` | List models from [Ollama](https://docs.ollama.com/api/tags) on port 11434. |
| `scanna models --service studio --load my-model` | Load an installed model and refresh the [LM Studio list](https://lmstudio.ai/docs/developer/rest/list) on port 1234. |
| `scanna models --service compatible --port 8080` | Read model IDs from a compatible server exposing `/v1/models`. |
| `scanna convert a.png --folder out --name-model my-model --model-input both` | Ask a local vision model for filing fields. |
| `scanna scan --profile Archive --no-model` | Use built-in filing rules for this scan. |

Use `--model-service` and `--model-port` to select the service during conversion or scanning.
Scanna connects only to `127.0.0.1` for naming, without proxy settings or redirects.
Use a trusted local server and a locally hosted model because the service controls its own retention and forwarding.
Unknown capabilities remain unspecified.
Scanna requests the title, sender, type and date with a fixed JSON schema.
[Ollama](https://docs.ollama.com/capabilities/structured-outputs) accepts this schema directly.
[LM Studio](https://lmstudio.ai/docs/developer/openai-compat/structured-output) and compatible local servers receive it in `response_format`.
When a local chat server explicitly reports an unsupported response format with HTTP 400 or 422, Scanna retries once without the format or temperature options.
The retry uses the same local address and the same page content.
The reply must still contain valid JSON with usable filing metadata.
A failed naming request stops that export and preserves earlier files.
Use `--no-model` to retry with built-in rules.

### When a scanner stops responding

If the status bar reports a stalled scanner request, save the pages you have.
Wait for the count to disappear before retrying that scanner.
Hover over the **i** beside **Scanner** or focus it with Tab to read the explanation.
Activate it to open the scanner report.
Use **Details** for an interrupted scan.

If discovery times out, check the connection and choose **Refresh** or press F5.
If only the selected scanner failed to report its settings, choose **Reload scan sources** in the status bar.
This reads that device again without taking a page.
Check the last sheet and both faces before reloading the feeder.
Scanna never starts a replacement scan automatically after a timeout.

The desktop and console accept these settings at startup.
A command-line value takes precedence over its environment variable.
Use zero to disable the corresponding deadline.

| Command-line option | Environment variable | Default | Scope |
| --- | --- | --- | --- |
| `--driver-query-seconds` | `SCANNA_DRIVER_QUERY_SECONDS` | 30 | Each WIA or SANE discovery, source query or maintenance listing |
| `--driver-idle-seconds` | `SCANNA_DRIVER_IDLE_SECONDS` | 300 | Time without scan progress or total time for a SANE maintenance action |
| `--sane-idle-seconds` | `SCANNA_SANE_IDLE_SECONDS` | Inherit the idle limit | Override for transfers in the private SANE process |

A search using both WIA and SANE has a separate allowance for each driver.
[AirScan](#airscan-timeouts) and Image Capture use their own waiting rules.

For direct transfers, Scanna asks the driver to stop after inactivity or cancellation.
It waits up to two more seconds for the driver.
A slow page consumer can take longer to return.
Completed pages stay available in capture order.

### SANE lookups

Scanna runs each search for SANE devices, source query and list of maintenance actions in a separate local process.

If that process stops responding, Scanna stops it before releasing the scanner.

Retry in the same window after checking the device.

A complete reply remains available if the library stalls while unloading after the scanner closes.
That final wait lasts at most two seconds, even when the query deadline is disabled.

Listing maintenance options never activates a scanner control.
An explicit calibration or focus command still runs in the application.
Check the device before repeating an action that may already have started.

A driver running directly in the application can remain blocked until the process exits.
Scanna keeps the device reserved while that call runs.
The console reports any remaining count on standard error at exit.

### SANE transfers

The desktop and console start a private local process for each SANE transfer.
Scanna shows live previews and keeps each complete page as it arrives.
SANE color scans can arrive in one pass or in three separate channels.
Scanna supports 1, 8 and 16 bits per channel in both modes.
A missing or repeated channel stops the transfer before the incomplete page enters the document.
If the driver stops responding, use **Cancel scan** or press Ctrl+C in the console.
Scanna gives the driver two seconds to close before it stops the transfer process.
After the device closes, Scanna checks the driver's final result against the number of pages received.
A driver that stalls while unloading its libraries adds at most two seconds to that wait.
A missing or inconsistent result interrupts the transfer.
A failed transfer never triggers another feed attempt.
Review the completed pages and check the paper before starting another job.

The default inactivity limit is 300 seconds without new scan data.
Even part of a scan line counts as progress before the first preview appears.
An empty read does not restart the wait.
If the limit expires, Scanna reports a timeout and keeps the completed pages.
Increase it for a slow device or set it to zero to wait until you cancel.
Use the [driver settings](#when-a-scanner-stops-responding) to change the limit for either application.
For example, `scanna --sane-idle-seconds 600` starts the desktop with a ten-minute limit.
The limit applies to transfers, including flatbed previews.
Discovery and maintenance still run in the calling process.
Use absolute paths for a custom `SANE_CONFIG_DIR` so the driver sees the same settings in the private job directory.

### SANE page size

Use **Profiles and devices > Devices** to set **SANE limit per side (MiB)**.
Press `Ctrl+,` in the workspace and `Alt+M` in the profile window to reach it directly.
Enter a positive whole number and press Enter or leave the field.
An invalid entry keeps the active limit.
Choose **Revert** to restore its value.
The change lasts for this session and applies to subsequent transfers.

The default is 512 MiB per physical side, including previews.
Each MiB is 1,048,576 bytes.
The driver input must fit with all color planes and any padding at the end of each row.
The decoded image must fit separately.
For example, one-bit input expands to a byte per channel and pixel.
Both representations can be in memory together.
Allow additional space for previews, other pages and processing.

Raising the SANE allowance leaves the separate [page limits](#page-limits) in effect.

If the scanner does not know the height, Scanna checks each incoming block.
When a side exceeds the limit, Scanna stops the transfer and keeps all previous sides.
Check the front and back of the last sheet before starting another job.
Lower the resolution, reduce the physical scan area or raise the limit if the computer has enough memory.

Start either program with `--sane-page-mib 768` to allow a larger page.
The option overrides `SCANNA_SANE_PAGE_MIB`.
For example, `scanna scan --device test:0 --sane-page-mib 64 -o page.tiff` sets a 64 MiB limit on a Linux test scanner.
The [inactivity timeout](#sane-transfers) and the number of feeder sides have separate controls.

### Windows scanner compatibility

Scanna lists registered WIA scanners without a system dialog.
If WIA 2 does not provide usable sources, Scanna checks the older WIA interface before a transfer starts.
Legacy sources carry a WIA 1 label.
For an older feeder, the application asks for one sheet at a time and publishes each completed face.
A failed transfer never triggers another scan on a different interface.

Each legacy WIA bitmap must fit both 512 MiB and the [input byte limit](#page-limits).

Rewriting an existing header does not count its bytes twice.

To enable [SANE on Windows](https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-sane), pass `--sane-library` or set `SCANNA_SANE_LIBRARY` before starting Scanna.
Library callers can use `Scanner::set_sane_library` before discovery.
Choose the absolute drive path to a trusted DLL that matches the application architecture.
For an MSYS2 UCRT64 installation, select `ucrt64/bin/libsane-1.dll` with its dependencies in the same directory.
Leave the variable unset to use WIA alone for local hardware.
Set `SANE_CONFIG_DIR` if the installation needs a separate backend configuration directory.
Unset `SANE_DEBUG_*` variables on Windows because some builds crash when initializing diagnostic logging.
A SANE device has the suffix **SANE** in the device list and an ID starting with `sane+` on Windows and macOS.
Use the complete ID with `--device` or save it in a profile.
Linux uses the driver's original ID.

### Scanner maintenance

Open **Profiles and devices > Devices** and choose **Check available actions** for the selected scanner.
If the connection cannot list maintenance actions, Scanna explains this in place.
The library exposes the same check as `Scanner::can_query_maintenance()`.
Scanna lists calibration and focus only when SANE advertises active, writable controls for those operations.
Follow the device instructions before activating an action.
The sample scanner simulates both operations without touching a device.

### Inspect a crop

Choose **Tools > Histogram** or press `Ctrl+T` on a document page.

Keep the histogram open while selecting another page or using **Tools > Next area**.

The window measures the current crop at its original depth once you release the crop handles.

Apply pending adjustments to see their effect on the counts.

| Control | Result |
| --- | --- |
| **Luma** (`Alt+L`) | Show the brightness of each pixel on white paper. |
| **Red**, **Green** or **Blue** (`Alt+R`, `Alt+G`, `Alt+B`) | Inspect one color channel at a time. |
| **Log scale** (`Alt+S`) | Make small counts easier to see beside a large peak. Clear it for heights proportional to counts. |
| Click or drag on the chart | Inspect the most frequent level in a column. Ties select the lower level. |
| `Alt+V` | Focus the chart. |
| Right or Up, Left or Down | Move by one level in either direction. |
| Page Up or Page Down | Move by one sixteenth of the range. |
| Home or End | Go to zero or the highest possible level. |
| **Level** | Type an exact value to see its count and share of all pixels. |

An 8-bit image has one column for each of its 256 levels.

A 16-bit image groups 256 adjacent levels in each column and keeps all 65,536 counts.

Read the range total below the chart and the exact count beside **Level**.

The statistics cover the entire crop, with the lower middle sample as the median.

### Measure images from the command line

Run `scanna histogram book.tiff --book-spread` to write one JSON line per half of each spread.

| Input | Effect |
| --- | --- |
| `IMAGE` | Supply one or more files in reading order. |
| `--input-group NAME` | Assign one group per imported page. |
| `--select-group NAME` | Keep pages from the named group. |
| `--select-pages LIST` | Select original page numbers across all input files. |
| `--select-side front` or `back` | Keep one side of each sheet. Unmarked stacks start with a front. |
| `--page-rotate LIST=TARGET` | [Turn selected inputs](#turn-specific-input-pages) before framing. |
| `--book-spread` | Measure the left half, then the right half. |
| `--region LEFT,TOP,RIGHT,BOTTOM` | Use normalized edges from 0 to 1. Repeat for more areas. This excludes `--book-spread`. |
| `--page-region PAGE=LEFT,TOP,RIGHT,BOTTOM` | Override the default areas for one original page. |
| `--rotate TARGET` | Orient each finished crop before reporting its dimensions. |

Each record includes `page` in selection order, `area` within that page and the optional `group`.

Both numbers start at one.

The `width`, `height`, `depth` and `pixels` fields describe the measured area.

Each of `luma`, `red`, `green` and `blue` contains `minimum`, `median`, `mean`, `maximum` and the complete `bins` array indexed from zero.

Check the exit status before treating a stream as complete.

### Channel depth and tone curves

Open **Adjust** to see how many bits each channel of the current page uses.
Hover over a thumbnail for the dimensions and depth of that page.
The preview uses eight bits per channel.
Scanna processes the original snapshot when applying edits.

1. Choose **Tools > Tone curve** or use `Ctrl+Shift+E`.
2. Press Enter to add a point in the widest gap.
3. Tab to **Input** and **Output** to edit the coordinates.
4. Use **Remove** to delete one point or **Reset curve** to clear all points.
5. Press `Ctrl+Shift+Enter` to apply the settings to the selection.

You can also click the graph to add a point, drag to move it and right-click to remove it.
A new input must stay between its neighbors.
A point at either end replaces the default black or white endpoint.
Use **Apply all** to process every page.
Undo restores the original snapshots.

Brightness, channel shifts, black and white points and curve coordinates share a profile scale across 8-bit and 16-bit originals.
The interval from 0 to 255 maps to the full input range.
A brightness increase of 1 adds 257 to a 16-bit sample, up to 65,535.
A straight curve through equal input and output values preserves every intermediate sample.
Automatic levels discard half a percent at each end of the histogram when estimating the range.
White balance estimates each channel's white point after excluding the brightest one percent.
Clipping and rounding can still change individual values.

```text
scanna convert photo.tiff --curves 64:48,128:128,192:210 -o edited.png
scanna convert book.tiff --auto-levels --white-balance --quality auto -o book.pdf
```

Rust callers can inspect [`Page::bits_per_channel`](crates/scanna/src/document/page.rs) before and after applying a [`Cleanup`](crates/scanna/src/document/processing/cleanup.rs).
Use [`ColorProfile::correct16`](crates/scanna/src/document/processing/calibration/mod.rs) for individual 16-bit RGB pixels.

### Scanner color correction

Choose **Profiles and devices > Devices > Load color profile** or press `Alt+C` in the profile window.
Choose a JSON file containing RGB measurements or a three-row correction matrix.
Save the profile to retain the computed coefficients without depending on the original file.
Use **Adjust** to apply the correction to existing pages.
The correction runs after levels, before final toning and recognition.

Each pair contains the measured scanner RGB value followed by the desired reference RGB value.
Use samples spanning the color volume, with each component from 0 to 255.
This small example increases the red gain by five percent.

```json
{
  "patches": [
    [[0, 0, 0], [0, 0, 0]],
    [[200, 0, 0], [210, 0, 0]],
    [[0, 200, 0], [0, 200, 0]],
    [[0, 0, 200], [0, 0, 200]]
  ]
}
```

Run `scanna color-profile patches.json` to print the fitted matrix.
Each row contains red, green and blue gains followed by a channel offset.
Use `scanna convert input.tif --scanner-profile patches.json -o corrected.tif` to apply the correction.
Pass `--no-scanner-profile` to ignore the stored matrix for one scan or conversion.
A singular matrix, dependent samples or a file over one MiB fails validation before scanning.
The RGB fit assumes that the source and reference values use the same encoding.

## Data and recognition

Scanna keeps full-resolution page snapshots in temporary files during editing.
Treat these snapshots as sensitive even when the final PDF is protected.
Crops of one page share its preview in memory.
Long series of printed text usually take less memory than the same number of detailed photographs.
Recognition and export still use the full-resolution image.
Passwords apply only to the current export and are excluded from profiles.
Profiles contain device addresses, folder names and settings.
Choose **Profiles and devices > Recognition > Reader** to change the reader for text, filing, rotation and searchable output.
Press `Ctrl+,`, then `Alt+R` to focus the reader list.
Press Space to open it.
Escape closes the list before closing the profile window.
Use `Alt+A` for **Automatic** or `Alt+B` for **Bundled** while the Recognition tab is active.
Press `Alt+L` to edit the language when the reader accepts one.
Select **Use language** to copy an installed tag or restore **System default**.
A tag entered by hand stays editable even if the current machine does not list it.
Close and reopen the profile window to refresh the list after installing a language.
The built-in recognition models work best on printed English.
Automatic mode tries the system first and uses the bundled models if the system fails or finds no text.
For searchable output, plain text or automatic orientation, the reader can start while the feeder transfers the next sheet.
A scan that changes the pixels waits until those changes are complete.
Each source retains up to four text layers in memory for matching crop, rotation and recognition settings.
Changing the visible area requires matching text before export.
External programs and loose model files always read the current image again.
Installed pairs reuse text only for the same verified models and the same visible pixels.
System only mode requires an available operating system reader.
[Windows OCR](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr) requires package identity and an installed language.
The standalone Windows executable can use bundled and automatic modes.
The [system reader query](crates/scanna/src/document/ocr/system.rs) runs on a worker and never starts a scan.
Use `scanna::SystemOcr::discover()` from Rust or `scanna-cli --headless ocr-languages` from a shell.

| JSON status | Meaning |
| --- | --- |
| `available` | Read the tags in `languages`. An empty list means no installed languages. |
| `package_required` | Run an installed Windows package or choose **Bundled** or **Automatic**. |
| `manual_language` | The system reader accepts tags but cannot list them on this system version. |
| `unsupported` | Scanna has no integrated reader on this platform. |

Use `scanna-cli --headless read page.png --engine system --lang fr-FR --json` to require French recognition.
Use `scanna-cli --headless convert page.png --ocr --ocr-engine system --ocr-lang fr-FR -o page.pdf` to produce searchable output.

[Apple Vision](https://developer.apple.com/documentation/vision/vnrecognizetextrequest) takes a language tag such as `fr-FR`.
Scanna uses line proportions if Vision cannot locate an individual word.
Linux uses bundled recognition in automatic mode.
Review names, numbers, accented characters and reading order before filing.
Dust reduction works on visible pixels and does not require an infrared channel.

### Review recognized text

Press `Ctrl+Shift+T` to read the selected pages or return to an existing reading.
Each crop has its own output page, even when the reader found no text.
Use `Alt+Left` and `Alt+Right` to move between pages.
Press `Alt+E` to edit the current page.
Press `Ctrl+C` to copy a selection, `Alt+P` to copy one page of several or `Alt+C` to copy all pages.
Keep a draft in the reading window to copy it without changing exports.
Closing the window keeps the draft available until you replace it or quit Scanna.
Even after removing all source pages, you can reopen edited text with `Ctrl+Shift+T` or **Page > Read text** and copy it.
Reading again requires at least one source page.

Press `Alt+U` to read the current selection again after a change to the pages or recognition settings.
If you edited the text, choose **Keep edits** with `Alt+K` or **Replace edits** with `Alt+R` in the same window.
A failed reading leaves the previous text available.

### Apply corrections to a document

1. Edit the words and spaces while preserving the original line breaks.
   Clear a whole line to omit it from the text layer.
2. Choose **Apply edits** with `Alt+A` to update all edited pages together.
   If a correction fails, Scanna shows the first affected page and keeps every draft without changing the document.
3. Choose **File > Export searchable PDF** with `Alt+F`, then `B`, or **File > Export text** with `Alt+F`, then `T`.
   Both commands use the marked pages or the whole document when nothing is marked.
   They leave the toolbar format unchanged.
   If the destination window was already open, update it with `Alt+U` before saving.

A spelling change keeps the original word box.
Add or remove spaces to correct a boundary, for example `42871` to `42 871` or `note book` to `notebook`.
Keep the letters and digits of the affected words together in the same order during this step.
When a word splits, Scanna estimates the new positions within its box from the number of graphemes in each part.
The actual width of printed characters can differ.
A joined word spans the original boxes.
Reinstating the original words restores their positions.
Other words on the line can have separate spelling corrections.

If a change cannot be matched to the printed words, Scanna opens the affected page and selects the line when its position is known.
Correct it in place or use **Reset line** with `Alt+L` to restore that line to the last reading.
Other edited lines and pages stay available.
Apply the remaining changes with `Alt+A`.
In the desktop editor, apply a spacing change before correcting the spelling of the same words.

Applied words take precedence over automatic recognition, including in file names that use recognized text.
Rotation preserves their positions.
Changing the pixels of a crop clears its correction.
Choose **Restore OCR** with `Alt+O` to recognize the selection without applied corrections.
Scanna replaces the corrections only after a successful reading of the same selection.
Use `Ctrl+Z` in the main window to undo applying or restoring a reading.

The scanned image still shows the original characters.
Clearing a line does not redact the image.
An image-only export leaves the document marked as unsaved when it contains corrections.
Export the entire document as a searchable PDF to save both the images and the corrected words.

### Exchange corrections from the command line

Run `scanna read book.tiff --book-spread --rotate 90 --review > edits.jsonl` to create a UTF-8 file.
Each line contains one JSON record with a one-based `page`, a `fingerprint` and the editable `text`.
Keep the records in order, including empty crops.
Change only `text` and preserve the escaped line breaks.
The same rules for spelling and spacing apply to each line.
Scanna accepts CRLF and a UTF-8 byte order mark.
Protect this file separately because it contains plain text even if you later encrypt the PDF.

Repeat the same selection, framing, rotation and recognition settings when exporting.
Scanna recomputes the words and positions and checks every record before replacing an output file.

```sh
scanna convert book.tiff --book-spread --rotate 90 --ocr-edits edits.jsonl --ocr -o checked.pdf
scanna convert book.tiff --book-spread --rotate 90 --ocr-edits edits.jsonl -o checked.txt
```

Set `SCANNA_READ_REVIEW=true` or `SCANNA_OCR_EDITS=edits.jsonl` for the corresponding option.
Use `read --json` separately to inspect the word coordinates.

### JPEG XL quality

Open **Profiles and devices > Quality** to set compression for each format.
JPEG XL starts at 100 and keeps every rendered 8-bit or 16-bit sample.
Choosing a lower level discards grayscale or color detail.
All levels keep the original bit depth and transparency.
A lower setting can reduce the file size, depending on the page.

| Shortcut in Profiles and devices | Action |
| --- | --- |
| `Alt+Q` | Focus the JPEG XL quality slider. |
| Left or Right | Change the focused slider by one level. |
| `Alt+X` | Restore lossless JPEG XL and return to the slider. |
| `Alt+J` | Toggle JPEG recompression for PDF and JPEG only. |

Save the profile to reuse both settings.
A profile with only a JPEG setting still produces lossless JPEG XL.

| Option for `scan` or `convert` | Effect on this job |
| --- | --- |
| `--quality auto` | Use automatic PDF and JPEG compression and lossless JPEG XL. |
| `--quality 1` through `--quality 100` | Apply one quality level to PDF, JPEG and JPEG XL, including additional copies. |
| `--jxl-quality auto` or `--jxl-quality 100` | Keep JPEG XL lossless even when the job forces JPEG compression. |
| `--jxl-quality 1` through `--jxl-quality 99` | Set only JPEG XL, overriding the shared level. |

The environment variables are `SCANNA_QUALITY` and `SCANNA_JXL_QUALITY`.
An explicit flag overrides its matching variable.
The JPEG XL option takes precedence over the shared level.
In Rust, leave [`ExportSettings::jpeg_xl_quality`](crates/scanna/src/document/export/settings.rs) unset for lossless output.

### PDF and JPEG quality

Open **Profiles and devices > Quality** and leave **Recompress every page as lossy JPEG** clear for automatic compression.
Use `Alt+J` in that panel to toggle recompression.
Use `--quality auto` with `scan` or `convert` to override a saved quality for one job.
Library callers can leave [`ExportSettings::jpeg_quality`](crates/scanna/src/document/export/settings.rs) unset.

Scanna selects the PDF encoding for each page after applying the crop, rotation and edits.
The same rules apply to searchable and protected PDFs.

| Page | Automatic PDF encoding |
| --- | --- |
| Eligible unedited JPEG | Original compressed bytes |
| Pure black and white from an 8-bit image | Lossless, one bit per pixel |
| Grayscale, including equal visible red, green and blue values | Lossless, 8 bits per pixel |
| 16-bit grayscale or color | Lossless, 16 bits per channel |
| Other 8-bit color | JPEG at quality 94 |

PDF output composites transparency over white.
The encoder can preserve only the precision left by earlier edits.
Geometry, color adjustments, scanner corrections and restoration filters retain 16-bit channels from high-depth input.
PNG, TIFF, lossless JPEG XL and automatic PDF export can store these samples.
**Paper** deliberately reduces the image to black and white.

Enable recompression or set `--quality` from 1 through 100 to force lossy 8-bit JPEG across every PDF page and JPEG export.
Even 100 can change the pixels.
For lossless 8-bit color, use PNG, TIFF or JPEG XL at 100.

### Block labels

Choose **Profiles and devices > Recognition > Reader > 5×7 capitals** for dark block labels on a light background.
Use `--engine block` with `read` or `--ocr --ocr-engine block` with `scan` and `convert`.
The reader matches [36 fixed patterns](crates/scanna/src/document/glyph.rs) for letters A through Z and digits 0 through 9 without loading a model.
Separate characters and lines with clear space.
Ambiguous shapes may be omitted and symmetric labels may have more than one plausible orientation.
Use the bundled reader for ordinary printed text.

### Install a local OCR pair

Open **Page > Analyze page > Text and coordinates** and select a trusted detector and recognizer.
Choose **Install and use pair** or press `Alt+I`.
Use **Profiles and devices > Recognition > Reader > Installed pair** to check and select the latest installation.
Save the profile to retain that exact pair for capture, rotation, text export and searchable PDFs.
Select **Bundled** to return to the original models.

| Command | Result |
| --- | --- |
| `scanna ocr-model install --detection detect.onnx --recognition read.onnx` | Install two compatible OCRS models for this configuration. |
| `scanna ocr-model status` | Recheck both models and report their directory and SHA-256 digests. |
| `scanna read letter.png --engine pack` | Read a page with the current installation. |
| `scanna scan --device sample --ocr --ocr-engine pack -o letter.pdf` | Scan and export with the installed pair. |

Each file must be a regular file of at most 64 MiB.
Scanna stores verified copies beside the profile file in a directory with the suffix `.ocr`.
For example, `--config book.json` uses `book.json.ocr`.
The active pair changes only after both copies pass verification and the engine loads.
Existing profiles keep their original hashes.
Reinstall the original files to repair a damaged copy.
The hashes detect changes but cannot identify a trustworthy publisher.

### Additional recognition languages

The default reader runs in Rust and needs no external program.
For other languages, install [Tesseract and language data](https://tesseract-ocr.github.io/tessdoc/Command-Line-Usage.html) separately.
Open **Profiles and devices > Recognition > Reader**, select **Choose Tesseract** or press `Alt+T`, then choose the trusted executable.
Use a language such as `fra` or `fra+eng` matching the installed data.
Only the rendered area is sent to that program.
Scanna uses anonymous temporary files for input and output and allows up to one minute per orientation.
An invalid program or unsupported language stops the operation.
Choose the bundled reader to return to fully built-in recognition.

## Image models

Use **Page > Analyze page** to inspect a local model or the recognized words and their positions.
Select a trusted model and choose the expected input layout and pixel scale.
A fixed input dimension from the model takes precedence over a requested size.
The image analysis window displays up to 32 values per output.
Only use trusted models whose memory and compute requirements fit this computer.
The desktop and CLI run user-selected ONNX files, including installed OCR pairs, in a separate local Scanna process.
The worker receives the rendered crop in an anonymous temporary file.
Each request has a two-minute deadline, a 512 MiB image transfer limit and an 8 MiB result limit.
The child process runs under your account with access to the same files.
Process separation limits the effect of a model crash and provides no security sandbox.

| Option | Meaning |
| --- | --- |
| `--layout` | Choose `auto`, `nchw` for channels first or `nhwc` for channels last. |
| `--normalization` | Choose `zero-to-one`, `minus-one-to-one`, `raw` or `imagenet`. |
| `--width` | Width for dynamic inputs, supplied with height. |
| `--height` | Height for dynamic inputs, supplied with width. |
| `--input-name` | Require the named input on a single-input image model. |
| `--output-name` | Return only this output. |
| `--limit` | Maximum numeric samples per output, defaulting to 16. |

## Rust library

Use [scanna](crates/scanna/src/lib.rs) for acquisition, editing, batch export and printing.
The library has no dependency on the desktop.
Parse a page list with `"1,3-5".parse::<scanna::PageSelection>()`.
Use `PageSelection::indices` for zero-based positions or `PageSelection::retain` to filter a page vector in place.
Both check the entire list before returning any positions or changing the vector.
Build a compact page list from zero-based positions with `PageSelection::from_indices`.
Create [`PageCopies`](crates/scanna/src/workflow/copies/mod.rs) once per session.
Call `check_directory` before capture to detect a missing parent directory.
Use `with_turn` for a manual rotation after cropping.
Call `PageCopies::with_tiff_groups(true)` to record capture groups in TIFF copies for this session.
The method rejects other formats when enabled.
It leaves the document's own disclosure setting unchanged.
Use `PageCopies::on_saved` before attaching the request to receive each committed path in write order.
The callback runs on the writer thread.
Send a copy of the path to your event loop and return promptly.
In builds that unwind on panic, the task reports `DocumentError::PageCopyObserver` if the callback panics.
The list of committed paths includes the image that triggered the callback.
Pass the preview returned by `PageCopies::attach` to each acquisition.
The writer processes one side at a time and queues at most one more.
Call [`PageCopyTask::finish`](crates/scanna/src/workflow/copies/task.rs) off the interface thread after each transfer, including cancellation.
Use the returned paths or `BatchFailure::committed` to identify completed files in that transfer.
In the [desktop workspace](apps/scanna/src/desktop/workspace/page_copies.rs), `Workspace::active_page_copies` returns the paths collected so far during a transfer with copies.
An empty slice means that the first image is pending.
Use `Workspace::saved_files` for the latest completed file report.
Use `ScanSeries::group` to inspect the group for the next acquisition.
Pass `GroupName::new("Receipts")` or `None` to `ScanSeries::set_group` between captures.
Passing `None` clears the group even when the file contains one.
Use `ScanSeries::set_capture_group(CaptureGroup::FromSource)` to read the original names again.
Inspect [`CaptureGroup`](crates/scanna/src/workflow/profile/capture_group.rs) through `ScanProfile::capture_group`.
Use `ScanProfile::set_capture_group` to store the same choice for future jobs.
The existing profile format treats an empty `group` string as inheritance and a nonempty string of spaces as removal.
Prefer the typed methods when editing a profile so trimming a value cannot change its meaning.
Process each new batch with the current `ScanSeries::profile`.
The setter leaves the timer unchanged, so pause it before requesting input.
Use [`Scanner::source_index`](crates/scanna/src/scanner/device.rs) on the results of `scanner::sources` to match an AirScan input, resolution and color.
Pass the selected mode to `Source::request` for a capture or preview.
Use `Scanner::restore_source` with a saved request to check the device, source, recorded feeder type and each specified control.
If the result is `None`, offer the current choices before trying to scan.
[`ScanRequest::settings`](crates/scanna/src/scanner/acquisition/request.rs) returns the four values in the order expected by `Source::request`.
Set `ScanRequest::area` to `Some(ScanArea::from_paper(PaperFormat::A6)?.transposed())` to scan A6 in landscape.
Set it to `None` to read the entire source.
Use `ScanArea::from_pixels` with the original horizontal and vertical DPI for a pixel rectangle.
Call `ScanRequest::area_pixels` to check the window at the requested resolution.
Use `ScanArea { height: 25.4, ..ScanArea::FULL }` for a 25.4 mm strip spanning the width of the bed.
Use `ScanArea::TO_EDGE` for an extent that follows the source.
A saved area uses the string `"max"` for this value.
Use `ScanArea::with_pixel_size` to override either length and keep the original offsets.
Call `ScanArea::pixel_axes` for partial dimensions and `ScanArea::pixels_within` to resolve the current page.
A request can return `None` from `area_pixels` until the device reports its limits.
The driver checks its own limits when it receives the request.
Desktop hosts can open a single known scanner with [`Workspace::for_scanner`](apps/scanna/src/desktop/workspace/mod.rs).
It loads the controls asynchronously and leaves stored preferences alone.
Call `Workspace::refresh_sources` to query that device again without enumerating other scanners.
The desktop keeps the previous controls visible during recovery.
Only the sources in the new response can supply a capture request.
Process frames while `Workspace::busy` is true.
Desktop hosts can use `Workspace::configure_feeder_series` with an advertised feeder ID, delay and optional batch count.
Use `Document::group_counts` for group names and sizes in order of first appearance.
Call [`Page::include_group_in_tiff(true)`](crates/scanna/src/document/page/tiff_group.rs) on the final export copies after processing.
The choice covers all numbered areas and lasts until the group changes or you revoke it.
Use `Page::tiff_group` to inspect the name that a TIFF writer will include.
The writer stores one UTF-8 form field named `ScannaGroup` in each selected image's ASCII [ImageDescription](https://www.loc.gov/preservation/digital/formats/content/tiff_tags.shtml) tag.
The encoded field and its terminating zero must fit the decoder's metadata limit.
An import restores `Page::group` and leaves sharing disabled.
Unrelated and malformed descriptions leave pages ungrouped.
Call `PageSelection::for_group` to select the positions of one named group.
A missing name returns `None`.
Use [`PageTurn`](crates/scanna/src/document/selection/page_turn.rs) with `PageSelection::rotate_pages` for a slice or `Document::rotate_pages` for a document.
Each returns the number of source pages turned and rejects an invalid selection before the first change.
Use `PageTurn::Left`, `PageTurn::Right` or `PageTurn::Half` to turn a selection relative to its displayed orientation.
Call [`Page::histogram`](crates/scanna/src/document/processing/histogram/image_histogram.rs) for the active view or call it on each entry in `Page::output_views()`.

Use [`ChannelHistogram::bins`](crates/scanna/src/document/processing/histogram/channel.rs) for exact counts and `columns()` for a 256-column plot.

Call [`Page::orientation`](crates/scanna/src/document/page/page_orientation.rs) to distinguish portrait, landscape and square (`None`).
Use `Page::set_orientation` on one source or `Document::orient_pages` on a selection.
Only pages of the opposite orientation count as changes.
Use [`PageRotation::Orient`](crates/scanna/src/document/selection/page_rotation.rs) with `PageSelection::apply_rotation` on a slice or `PageCopies::with_rotation` for processed copies.
Use `PageMove::Before` or `PageMove::After` with a one-based `PageNumber`.
Call `PageSelection::preview_move` to check the future positions without changing the order.
Use `PageSelection::reorder` for a slice or `Document::move_pages` to keep focus on the same page.
Both return the resulting selection on a change and `None` if the order stays the same.
Call `ScanTarget::rescan` or `ScanTarget::insert_after` with the document and a `PageNumber` before acquisition.
Use `ScanTarget::prepare` with the selected source to obtain the job profile.
After acquisition and processing succeed, call `ScanTarget::apply` and use the returned views for filing.
A changed target, an empty batch or multiple candidates for a replacement leave the document untouched.
Call `GroupTarget::capture` before editing a group and pass the live list to `GroupTarget::apply`.
A changed page or selection rejects the entire edit.
Use [`GroupAssignment::apply`](crates/scanna/src/document/group_assignment.rs) on a slice or `Document::assign_groups` on an open document.
Each pair combines a borrowed `PageSelection` with `GroupAssignment::from_name`, `FromPage` or `Ungroup`.
Both methods return the number of changed pages and leave all pages intact on failure.
Use `ScanProfile::recover_ungrouped` to preserve an unassigned batch in capture order.
Use `printer::queues` for direct printers, current queue conditions and available job counts.
Use [PrintPreview](crates/scanna/src/printer/print_preview.rs) to inspect one copy without opening a queue.
Call `PrintPreview::select` with a page list or `PrintRequest::preview` on an existing request.
Each entry in `views()` pairs its source page number and optional area index with a borrowed page.
Call `Page::output_preview` on a worker to crop the full image before resizing.
Call `PrintPreview::write_pdf` to save a new image-only PDF.
Use `QueueState::rejects_jobs` to check for an explicit refusal.
Use `QueueState::delayed` to distinguish possible output delays.
Configure [DriverTimeouts](crates/scanna/src/scanner/driver/timeouts.rs) once with `install()` before calling WIA or SANE.
Read the effective values with `DriverTimeouts::current()`.
An inactivity stop reports `ScannerError::DriverIdle` when the transfer has ended.
A direct driver call that outlives the wait reports `ScannerError::DriverBlocked`.
Check `Acquisition::canceled` separately for an explicit cancellation.
Keep the pages in the report even when it contains an issue.
Call [stuck_driver_threads](crates/scanna/src/scanner/driver/call.rs) to count outstanding calls in this process.
A driver returning late releases its reservation without publishing more pages to the caller.

Use [ScanLimits](crates/scanna/src/scanner/acquisition/limits/mod.rs) to set the [side and size limits](#scan-limits) for each acquisition.
Call `ScanLimits::current()` to read the process defaults and `apply()` to change them.
Use `ScanPreview::with_limits` for one job without changing the defaults.
`Page::decoded_bytes()` gives the original sample count in bytes before cropping.
`ScannerError::scan_limit()` distinguishes `ScanLimitExceeded::Sides` from `ScanLimitExceeded::Decoded`.
Inspect both an immediate error and `Acquisition::issue` for a partial transfer.
Background handles include every accepted side in the total.
An owned stream checks the size of each page separately and keeps counting sides across handoffs.
Pass `ScanPreview::count_streamed_pages()` when keeping the streamed pages for a combined export.

Use [PageLimits](crates/scanna/src/scanner/acquisition/limits/page.rs) for the [input and pixel limits](#page-limits).

| Library call | Effect |
| --- | --- |
| `PageLimits::DEFAULT` | Read the original pair of positive 64-bit limits. |
| `PageLimits::current()` | Read the pair for the next acquisition. |
| `limits.apply()` | Change both process defaults without affecting a running transfer. |
| `ScanPreview::with_page_limits` | Set both limits for one request, including an isolated SANE worker. |
| `ScannerError::page_size_limit()` | Recover the original limit as `PageLimitExceeded::Input` or `PageLimitExceeded::Pixels`. |

Check the returned error and the [partial acquisition](crates/scanna/src/scanner/acquisition/mod.rs) for a limit reached after earlier pages.

Set [SanePageLimit](crates/scanna/src/scanner/sane/page_limit.rs) with `apply()` before starting a transfer.
Use `SanePageLimit::current().check_bytes(size)` to check a known input or decoded size in bytes.
The direct driver and the isolated worker keep one setting through the last side.
Each uses the remaining scan allowance in addition to the per-side SANE checks.
The parent checks the size reported by the worker's PNG header before decoding its pixels.
The worker waits for the parent to accept each side and finish its callback before advancing the feeder.
Closing the control pipe stops a worker that is waiting for acceptance.
When using [SaneWorker](crates/scanna/src/scanner/sane/worker/mod.rs), run the executable built with the same library version as the caller.
When `ScannerError::sane_page_limit()` returns a limit, that value belongs to the interrupted job.
The [size control](#sane-page-size) leaves completed sides available.

Choose one worker registration at startup.

| Method | Private process |
| --- | --- |
| [`SaneWorker::enable_with_queries`](crates/scanna/src/scanner/sane/worker/mod.rs) | Device discovery, source queries, maintenance listings and scan transfers |
| `SaneWorker::enable` | Scan transfers only |

Both methods take the absolute path to the matching executable and the transfer idle duration.
Pass `std::time::Duration::ZERO` for manual transfer cancellation only.
Use `DriverTimeouts::query` to set the lookup deadline independently.

A private lookup that expires reports `ScannerError::SaneQueryTimeout`.
A library loading failure in that process reports `ScannerError::SaneWorkerLibrary`.
Check `ScannerError::Sane` for the failed driver operation and status code.
An isolated SANE transfer with no new scan data reports `ScannerError::DriverIdle` when the deadline expires.
An unexpected exit or missing result reports `ScannerError::Interrupted`.
Direct SANE access remains available without registration.
Use `ScanTask::start` and poll it from a running event loop for non-blocking acquisition.
Cloning `ScanTask::handle()` shares progress and cancellation.
Dropping the task before consuming its result still requests cancellation.

Use [`ScanHandle::start`](crates/scanna/src/scanner/acquisition/handle.rs) or `ScanHandle::start_profile` to deliver the final report to one worker callback.
Dropping all handles lets this job continue while the process stays open.
Call `cancel` on any copy to request a stop.
A late stop cannot change a delivered report.
Use `received` for completed physical sides in that transfer.
The desktop exposes the current handle through `Workspace::active_scan` until it consumes the report.
Use `is_done` or `wait_timeout(Duration::ZERO)` for a nonblocking check.
Completion means the final callback has returned or unwound.
Call `wait` or `wait_timeout` on a worker thread outside the callbacks.
A timeout returns `Ok(false)` and leaves the job running.
A blocking wait on a pending transfer returns `ScanWaitError::Callback` inside a scan callback or `ScanWaitError::MainThread` on the macOS main thread.
Keep the macOS event loop running for Image Capture.

Pass [`DuplexBack::Rotate180`](crates/scanna/src/scanner/acquisition/duplex_back.rs) to `ScanProfile::acquire_with_back_side` or `ScanHandle::start_profile_with_back_side` for a front-first duplex feeder.
The page callback and recovery report share the corrected orientation.
For an uncorrected import, call `DuplexBack::Rotate180.apply(&mut pages)` once before processing.
Use `PageSelection::rotate_backs` for a subset of a slice or `Document::rotate_backs` for an editing session.
Both validate the entire list before turning any page.
Use `PageSelection::rotate_paired_backs` for an explicitly front-first list that overrides the recorded sides for one edit.

For high-depth AirScan, pass `Some(scanna::scanner::AIRSCAN_GRAY16)` or `Some(scanna::scanner::AIRSCAN_RGB48)` as the color to `Scanner::source_index`.
Set the same code in the second entry of `Source::defaults()` before calling `Source::request`.
During transfer, inspect `Page::bits_per_channel` and `Page::has_color_channels` on each delivered page.
For a `ScannerError::Network` in the final report, call `NetworkError::mode_mismatch` to get the face number, requested mode and received sample layout.

Read [`Page::sheet_side`](crates/scanna/src/document/page.rs) to distinguish `SheetSide::Front`, `SheetSide::Back` and unknown sides.
Call `PageSelection::record_sides` or `Document::record_sides` before editing a known front-first import.
Use `PageSelection::side_indices` for zero-based positions or `PageSelection::for_side` for a new selection.
A valid range without a match returns `Ok(None)` from `for_side`.

Call [`Acquisition::skip_blank_backs`](crates/scanna/src/scanner/acquisition/report.rs) once per duplex transfer before framing.
It returns the number of skipped sides and leaves incomplete transfers intact.
For a document, [`PageSelection::blank_backs`](crates/scanna/src/document/selection/mod.rs) yields zero-based page indices for review.
Both use [`Page::source_is_blank`](crates/scanna/src/document/page.rs), which checks the original snapshot even after a software crop.

### Choose how to receive pages

| Rust API | Ownership |
| --- | --- |
| [`scanner::acquire`](crates/scanna/src/scanner/mod.rs) | Keep all completed captures in the returned batch. |
| [`scanner::acquire_with_pages`](crates/scanna/src/scanner/acquisition/stream.rs) | Take each page by value on the calling thread, starting at page 1. |
| [`ScanReview`](crates/scanna/src/scanner/acquisition/review.rs) | Hold a completed side for inspection while later sides arrive. |
| [`ScanProfile::acquire_with_pages`](crates/scanna/src/workflow/acquire.rs) | Receive the same stream with the selected back orientation and any eligible concurrent recognition. |
| [`ScanProfile::prepare_processing`](crates/scanna/src/workflow/profile.rs) | Prepare one function to append framed and cleaned views as each source arrives. |

A `ScanPreview::on_page` observer borrows each completed capture before ownership passes to the consumer.
The transfer waits for the consumer to return before the next handoff.
For an interactive review, pass snapshots to a consumer and call `review.extend([page])` on a `ScanReview::default()`.
Call `review.select(PageNumber::new(1))` to hold the first side.
The call returns `false` for a side that has yet to arrive and keeps the previous selection.
Use `review.position()` for the displayed number and `review.sides()` for the original pages.
Call `review.select(None)` to follow the most recent side or `review.into_sides()` to recover all sides in order.
The desktop exposes the selected number through `Workspace::reviewed_side` during capture.
The review retains each original snapshot for its lifetime.
Release each page after using it to avoid accumulating snapshots.
Keeping a crop, an edit or a clone keeps the underlying source available.
The [display preview](crates/scanna/src/document/page/preview.rs) keeps the source's channel count at eight bits per channel.
Scanna reduces the size at the original depth before converting to display values.
It keeps an LZ4 block only when the block is smaller than the preview pixels.

Choose a preview without reading the snapshot file.

| Method | Result |
| --- | --- |
| `Page::display_preview` | Entire oriented page in its stored eight-bit channels. |
| `Page::uncropped_preview` | Entire oriented page in RGBA. |
| `Page::preview` | Current oriented crop in RGBA. |
| `Page::thumbnail` | Small RGBA image sampled from the crop before expanding channels. |

`Page::display_preview` borrows unpacked pixels at the original orientation and returns an owned image for packed or rotated previews.

A driver can still use its own transfer files, and recognition can hold a snapshot while reading it.

Check `StreamedAcquisition::delivered` for the physical count.
Inspect `issue`, `failures` and `canceled` even after receiving pages.
Set the shared stop flag to cancel from the callback.
Pages already handed over remain available to their owner.

The command line processes incoming pages in order and keeps output views for export and recovery.
When skipping blank backs it holds the original stack until a complete duplex transfer is confirmed.
The desktop keeps editable pages in the document.

### Background scans

If the worker exits without sending a result, `ScanTask::poll` returns the confirmed pages once with an interruption in `Acquisition::issue`.
A disconnected task with no confirmed pages returns `ScannerError::Interrupted`.
The desktop follows the same rule and never adds a scanner bed preview to the document.
Recovery requires the application process to stay open.
Use `ScanProfile::acquire` on a worker thread for overlapping feeder acquisition and recognition.
Inspect the partial result before calling `ScanProfile::process` to prepare logical pages.
Call `ScanSeries::begin_flatbed` with an optional scan limit or `ScanSeries::begin_feeder` for repeated batches.
Call `start_transfer` before acquisition and `record` with the number of retained output pages.
In an editor, call `ScanSeries::tag` on new pages before adding them to the document.
After edits, pass the whole document to `ScanSeries::recount` to update the page count without changing the timer.
Call `finish_capture` once per successful flatbed scan or nonempty feeder batch.
If another scan is allowed, call `schedule_next` and use `remaining`, `pause` and `resume` to control the countdown.
An empty feeder poll only needs `schedule_next` while the series continues.

Call `ScanSeries::finish_after_current` during a transfer to stop after it without changing the configured limit.

Process a successful result as usual and count it once with `finish_capture`.

If `finish_requested` is true on an empty feeder poll, end the series without counting a batch.

A pending finish leaves the timer idle and preserves the normal recovery path for an interrupted transfer.

Use `ScanProfile::process_into` to keep completed regions if a later page fails.
Use `ExportFormat::write_recovered` to save a partial document without replacing a previous file.
After an export error, `ScanProfile::recover_after_failure` takes the processed pages, the optional original file path and the original password.
Omit the file path for recovery in the profile's output folder.
Use [`Page::set_areas`](crates/scanna/src/document/page/areas.rs) to attach normalized rectangles to a source page.
`AreaIndex(0)` selects the first area.
Use `Document::pages` for source positions and `Document::output_views` for ordered output.
`Page::render` reads the underlying single crop.
Call `render` on each entry in `Page::output_views` for the individual images.
Single-image cleanup, recognition and model analysis use `Page::active_view`.
Use [`LocalOcr::read_views`](crates/scanna/src/document/ocr/engine.rs) to read every output crop in order, including empty text layers.
Use `Page::cached_text` for a nonblocking lookup of a recognized crop.
Call `LocalOcr::review` on the active view and [`TextReview::apply`](crates/scanna/src/document/page/review.rs) with the matching area index and edited text.
Use `Page::corrected_text` to inspect the applied layer and `Page::clear_text_correction` to return to automatic recognition for one area.
Use `TextReview::revision` to serialize an editable record and `TextRevision::matches` to check its page number and fingerprint before applying it.
Use `ScanProfile::preview_path` to preview a relative output path without writing or starting recognition.
Use `ProfileStore::save_if_unchanged` with the previously loaded store to detect intervening edits.
Serialize concurrent writes in the calling application when the check and replacement must be indivisible.
Call `ModelWorker::enable` once with an absolute path to the matching Scanna executable to run file-based OCR and `ImageModel::analyze_file` in a separate process.
Use `ImageModel::open` to reuse a model in the calling application.
Use `ScanProfile::save_batch_protected` for grouped PDFs with a password supplied at export time.

| Rust export method | Result |
| --- | --- |
| `OutputPlan::validate_template` | Return the first [template error](crates/scanna/src/workflow/output/naming/template_error.rs) without opening the folder. |
| `OutputPlan::needs_directory` | Check whether automatic saving still needs a destination independently of the filename. |
| `OutputPlan::save_report` | Save directly with a template and return the actual paths in write order. |
| `ScanProfile::save_batch_report` | Apply grouping, page limits, companion formats and an optional PDF password. |
| `Workspace::saved_files` | Read the last nonempty list of saved paths in the desktop workspace. |

Both report methods return [`BatchFailure`](crates/scanna/src/workflow/output/error/mod.rs) on failure.
Inspect `committed` for files already written, `destination` for the failed path when known and `reason` for the original `DocumentError`.

A local image conversion needs no scanner.
Use `ImportBatch::visit_path` to process pages as they decode.
Use [`ImportBatch::visit_encoded`](crates/scanna/src/document/batch.rs) for the same ownership and early stop behavior on a byte slice.
Use `Page::from_encoded` to read only the first image.
Return `ControlFlow::Break` with the desired result to stop before the next TIFF directory.
Use `ImportBatch::from_paths` to collect all readable pages and any errors across files.

```rust
use scanna::{ExportFormat, ImportBatch};
use std::path::Path;

fn convert() -> Result<(), scanna::DocumentError> {
    let batch = ImportBatch::from_paths(vec!["front.png".into(), "back.png".into()]);
    if let Some((_, error)) = batch.failures.into_iter().next() {
        return Err(error);
    }
    ExportFormat::SearchablePdf.write_new(&batch.pages, Path::new("book.pdf"))
}
```

Use [the verification guide](docs/verification.md) for native scenarios, hardware checks and current test coverage.

## Credits

The desktop includes [Inter 4.1](https://github.com/rsms/inter/releases/tag/v4.1) under the [SIL Open Font License](apps/scanna/assets/inter/LICENSE.txt).

The [OCR models by Robert Knight](https://huggingface.co/robertknight/ocrs) are distributed unchanged under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
The [model notice](crates/scanna/assets/ocr/NOTICE) records their origins and hashes.
