# Scanna desktop design

Scanna keeps acquisition settings beside the document so the operator can check each scan without leaving the work area.

## Layout

| Region | Logical points | Behavior |
| --- | --- | --- |
| Main window | 1220 × 780, minimum 880 × 580 | Keep the scanner, preview, pages and current status visible. |
| Title | 38 high | Keep the modified indicator and document name between the six menus and window controls. |
| Scanner | 320 wide, 280 in compact mode | Group source settings above series options and keep capture actions at the bottom. |
| Preview | 16 outer margin, 20 at heights of 720 or more | Keep crop handles, area numbers and the image inside the document surface. |
| Pages | 8 vertical margin, 12 at heights of 720 or more | Keep removal separate from movement and use **Page actions** when space is limited. |
| Print | 864 × 516 | Reserve 484 for settings and at least 248 for the preview with 32 between them. |
| Profiles and devices | 600 × 760, minimum 500 × 370 | Cap the opening height at the parent height and preserve subsequent changes. |
| Narrow print window | Below 764 available points | Switch between settings and preview with `Alt+V` without losing the range. |

The [workspace dimensions](apps/scanna/src/desktop/layout/defaults.rs) and [print dimensions](apps/scanna/src/desktop/layout/peripherals/print/defaults.rs) govern these layouts.

## Type

The [font setup](apps/scanna/src/desktop/theme/typography.rs) loads Inter with egui's proportional fallback.

| Role | Face | Points |
| --- | --- | --- |
| Caption | Regular | 14 |
| Body and fields | Regular | 15 |
| Command | Medium | 15 |
| Field label | SemiBold | 15 |
| Heading | SemiBold | 18 |

Keep the field label visible after entry.

Use explicit command names when a symbol may be missing from the bundled fonts.

## Color

The [theme constants](apps/scanna/src/desktop/theme/defaults.rs) define both appearances.

| Role | Light | Dark |
| --- | --- | --- |
| Window title | `#F5F8FD` | `#121925` |
| Preview bed and field fill | `#EBF0F8` | `#131B28` |
| Settings and menu background | `#FFFFFF` | `#1B2534` |
| Toolbar and raised controls | `#F3F6FB` | `#273548` |
| Control outline | `#76869D` | `#748BA6` |
| Group boundary | `#D5DFEC` | `#334357` |
| Primary label | `#152132` | `#E8EFF9` |
| Secondary label and shortcut | `#394E69` | `#BCCEE1` |
| Active tab and primary action | `#0E59A1` | `#84C9FF` |
| Text on a primary action | `#FFFFFF` | `#092643` |
| Error message | `#AC2520` | `#FFAB9F` |
| Completed operation | `#096B46` | `#8EDFB9` |

Use a text label alongside status color.

Check enabled text at 4.5 to 1 and essential control edges at 3 to 1 against their immediate backgrounds.

## Space and alignment

| Element | Logical points |
| --- | --- |
| Panel inset | 16 |
| Related items | 6 vertical, 8 horizontal |
| Action row | 36 high |
| Single-line field | 30 high |
| Corner radius | 6 |
| Tab indicator | 2 high |
| Toolbar separator | 20 high in an 8 wide slot |
| Section boundary | 12 clear on each side inside its pane |

[Action rows](apps/scanna/src/desktop/theme/spacing.rs) reserve the tallest control before positioning the first label.

Center text, controls and [18 point outline icons](apps/scanna/src/desktop/theme/icon.rs) together.

Use one physical pixel for an inset separator between distinct command groups.

Keep horizontal rules out of reading lines, images and adjacent panes.

## Export quality

Group [compression settings](apps/scanna/src/desktop/layout/tools/profiles/quality.rs) under **Quality** beside **Output**.
Keep all five tabs on one line at the minimum window width.
Use the control outline color for each four-point slider track.
Check [non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) against adjacent surfaces in both themes.
Keep the [slider and number](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/slider) together.
Align both formats on the same caption and value columns.
Give each slider a [visible name](https://www.w3.org/WAI/WCAG22/Understanding/labels-or-instructions.html) that also identifies it to assistive technology.
Show whether the current JPEG XL level discards detail and offer a direct return to 100.
Explain the 8-bit conversion next to the JPEG setting.
Underline the format access keys while Alt is held and return focus to the control after a keyboard change.

## Text recognition

Use one [reader list](apps/scanna/src/desktop/layout/tools/profiles/recognition.rs) for the six mutually exclusive options.
Keep each label on one line in the [combo box](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/combo-box).
Leave space before the two entries that load external files.
Align the reader and language fields on the same left edge.
Keep the selected tag editable beside the list of system languages.
State which reader will run when the system has no usable languages.
Expose the reason and recovery through the fixed information target when **System only** cannot run.
Let the open list handle Escape before the surrounding tool window or a document shortcut.

## AirScan timeouts

Group the two [numeric fields](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/number-box) below the AirScan connection settings.
Keep [labels and units](https://www.w3.org/WAI/WCAG22/Understanding/labels-or-instructions.html) visible during editing.
Reserve room for both full values before the scanner maintenance section.
Use the space left by **Connect** and **Discover** for the address.
Keep the session scope and retry rule beside the fields.
Move focus to **Response (s)** with Alt+W and keep the pair in view.
Show invalid input and a way to restore the previous limits in place.
Reserve the same row for the error so maintenance stays in place.
Explain unsupported maintenance where the query would otherwise appear.

## SANE page size

Keep the label and unit visible beside the [page limit](apps/scanna/src/desktop/layout/tools/profiles/sane.rs) in **Devices**.
Show both the AirScan address and the SANE page limit at the full height.
Bring the requested field and its feedback into view immediately in shorter windows.
Use the same field width as the AirScan settings.
Bring the field into view with Alt+M without changing either timeout.
Keep the session scope, pending edit or error below the value.
Apply a valid edit when leaving **Devices** by tab or shortcut.
Leave the other limit unchanged when its own input is invalid.
Return focus to the number when **Revert** restores it.
Keep [recovery guidance](https://fluent2.microsoft.design/components/web/react/core/messagebar/usage) in **Details** beside the error and the number of retained pages.

## Limits per acquisition

Group the side count and decoded size in [Scan limits](apps/scanna/src/desktop/layout/tools/profiles/scan_limits.rs).
Use Alt+S to reach **Sides** from any tab and Tab to reach **Total (MiB)**.
Reserve Alt+L for the reader language.
Keep the [field labels and inline validation](https://fluent2.microsoft.design/components/web/react/core/field/usage) beside the controls.
Use the same field widths and focus behavior as the AirScan settings.
Identify the first invalid field and explain which value it accepts.
Return focus to that field when **Restore limits** restores the previous pair.
Keep the description of blank sides and decoded size visible with the numbers.
Scroll the requested pair into view without changing a manually resized window.

## Limits per page

Place [Page limits](apps/scanna/src/desktop/layout/tools/profiles/page_limits.rs) directly after Scan limits in Devices.

Keep the [numeric labels](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/number-box) visible beside the values while editing.

Use Alt+U to reach **Input bytes** from any tab and Tab to reach **Pixels**.

Explain the difference between one input stream and one decoded side below the fields.

Use the same [row alignment and focus handling](apps/scanna/src/desktop/layout/tools/profiles/pair.rs) for both pairs.

Keep the information target and **Restore page limits** on the same row as the field help.

Preserve both active settings until the pair is valid and keep the scan limits independent.

## Scanner controls

Keep resolution and color in the existing [drop-down lists](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/combo-box).
Show **Gray 16-bit** or **RGB 16-bit** in narrow fields and retain the depth beside **Backs 180°** during capture.
Reserve at least 115 points for the paired color field without moving the resolution field when the selection changes.
Distinguish **B&W dither** from **Color dither** even when the device offers both.
Keep the full color name in the list and on hover.
When one AirScan source offers many depths at the same resolution, show the mode count in the source field and the exact choices under **Color mode**.

When the saved mode disappears, keep the [source list](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/combo-box) unselected.
Show **Choose a source** and leave every available option selectable.
[Explain how to recover](https://www.w3.org/WAI/WCAG22/Understanding/error-suggestion.html) beside the scanner.
Include the previous color and resolution when available.
Use **Waiting for source selection** in the status bar when no document result takes precedence.
Keep **Refresh** and the filing group available.
Hide settings that belong to a different source.
Disable capture, preview and series commands, including their keyboard shortcuts.
Choosing a source restores its controls without starting a scan.

Show **Skip blank backs** opposite **Source** only for a duplex feeder.
Reserve 24 points for this row below 720 points of window height and 30 otherwise.
Keep the full outline of every feeder field visible above the fixed capture actions.
Show **All blanks skipped** when the general cleanup filter applies.
Keep the locked series summary on one line for the original paper size and the active back filter.
Use **Tools > Select blank backs** to mark matches for review without deleting pages.

Keep the current physical **Area** beside **Turn backs** on duplex sources.
Center the area label, its linked value and the checkbox on the same row.
Use **Scan area** when the full row is available.
Keep the document's **Paper size** separate from the physical size requested from the scanner.
Show the active 180 degree correction beside the resolution and color mode during a series.

Use one line for the selected mode and keep the full scanner and source names available on hover.

Show each setting once when an AirScan source name also lists its capabilities.
Keep the feeder setting in **Scan** and the reversible edit for marked pages in **Page**.

Keep sheet count, batch count and delay in three labeled columns when they fit.

Stack long numeric values before they can overlap.

Show the **Feeder settings** heading from 756 points of window height.
At 720 through 755 points, retain the group boundary and give the heading's space to the fields.

Below 720 points of window height, use the feeder preview slot for the group field and keep **Profiles** on its own side of the row.

Keep **Scan now** and **Finish series** in the same positions for flatbed and feeder sessions.

Keep [progress and controls together](https://developer.gnome.org/hig/patterns/feedback/progress-bars.html) and count completed captures separately from retained pages.

Reserve one action row for the timer, the pending group edit or the transfer state.

During capture, label the finish action **Finish after scan** or **Finish after batch** in both the panel and the Scan menu.

Confirm the request in the same row with **Last scan** or **Last batch** and keep **Cancel scan** within reach.

Disable **Scan now** while the next group is being edited.

After a recoverable flatbed error, keep the controls in place, explain the failure through the information target and require an explicit resume for timed scans.

Show **Next group** above the locked settings and align **Change…** with its label.

### File capture

Display the page source and **Full page** link in place of driver settings a file cannot supply.
Align the [**Use file groups** checkbox](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/checkbox) with the **Group** label.
Leave the name field visible while the checkbox controls whether it accepts input.
Give the field a separate row at every window width.
Keep both timing fields above the fixed capture actions by omitting the series heading and boundary below 720 points.

Use 464 by 264 points for the independent **Group for next scans** window with a file source.
Keep the 464 by 224 layout for other scanners.
Show the effect on future pages before applying a change.
Keep the running timer paused after Apply and Cancel.

## Page orientation

Keep the [orientation choices](apps/scanna/src/desktop/layout/preview/orientation.rs) in the preview heading row.
Use two [radio buttons](https://learn.microsoft.com/en-us/windows/apps/design/controls/radio-button) for mutually exclusive directions.
Show **Mixed** when both directions occur in the selection and **Square** when no page has a direction.
Hide the choices on the scanner bed.
Keep the heading, choices and tabs on one center line.
Use arrow keys within a group and keep Undo available when a choice has keyboard focus.

## Histogram

Keep the [histogram window](apps/scanna/src/desktop/layout/histogram/mod.rs) independent of the page controls.

Show the page and active area opposite the dimensions and bit depth.

Choose one named channel at a time and keep the count readable when the vertical scale changes.

Center the range caption on the plot even when the end labels have different widths.

Draw adjacent columns with shared pixel boundaries so narrowing the window cannot add false gaps.

Pair the chart with [readable values](https://www.w3.org/WAI/tutorials/images/complex/) for both the selected sample and the distribution.

Support [keyboard inspection](https://www.w3.org/WAI/ARIA/apg/patterns/slider/) and expose the count at the selected level to assistive technology.

Clear obsolete counts while the new area loads.

## Inspection during capture

Keep [received sides](apps/scanna/src/desktop/layout/pages/incoming.rs) separate from the document.
Use physical numbers and the recorded face before processing.
Keep four slots at most and let the number field reach every completed side.
Reserve the width of **Live preview** before sizing the slots.
Show numbers at compact widths and add thumbnails when both fit.
Keep an unusually long number in the tooltip if only the image fits.
Use the existing preview for inspection with a separate zoom, pan and detail view.
Keep the inspected side stationary on arrival and leave cancellation available.
Return to live capture in one action.

## Page strip

Keep the [page number](apps/scanna/src/desktop/layout/pages/navigation.rs) beside the total and separate from the group menu.

- Use the [source position](https://helpx.adobe.com/acrobat/desktop/get-started/learn-the-basics/navigation.html) for navigation.
- Show the export count separately when one source contributes several pages.
- Align the field, its labels and the action controls on the same vertical center.

Select the number on entry so the first digit replaces it.

- [Wait for confirmation](https://www.w3.org/WAI/WCAG22/Understanding/on-input.html) before changing pages.
- Keep the marked range when the user cancels or enters an invalid number.
- [Explain the valid range](https://www.w3.org/WAI/WCAG22/Understanding/error-identification.html) through the information target beside the total.
- Preserve the operation message throughout number entry.

Use [thumbnail tiles](apps/scanna/src/desktop/layout/pages.rs) of 184 by 46 points.
Center each preview in a 32 point square and leave 12 points before the caption.
Keep the caption on a common left edge for portrait and landscape pages.

Center the selected tile when space allows.
Stop at the first or last tile without bouncing when a batch arrives.
Leave the strip where the user scrolls until the next selection or document change.

Show the page number and group or name on the first line.
Shorten this line independently of the second.
Use the secondary color for the recorded side, crop count or page name.
Never infer a side from the current page position.
Keep the full description available on hover and in the accessibility tree.

## Page selection

Open **Select pages** at 464 by 324 points.
Keep the page count aligned with the field label and reserve space for the validation target below the field.
Group **All**, **Fronts** and **Backs** in one [radio group](https://learn.microsoft.com/en-us/windows/apps/design/controls/radio-button).
Keep arrow keys local to the focused group.
Use the space below the choices for the number of matches, their page numbers and the pairing rule.
Show **Pair and select** when the action will record a new pairing.
Keep **Select** for pages that already have a side or a selection by number alone.
Keep the actions in place when the count changes or the field reports an error.

## Commands

Use the filled accent for the principal action of each work area.

Keep routine toolbar actions quiet until hover or focus.

| Menu feature | Behavior |
| --- | --- |
| Opening | Click a menu or use `Alt` with its mnemonic. |
| Menu focus | Press and release `Alt` or use `F10`. |
| Movement | Use the arrow keys to visit menus and available commands. |
| Dismissal | Return to the workspace with Escape. |
| Command list | Reserve at least 388 points for commands and shortcuts inside an 8 point frame inset. |
| Group label | Align the name with the first command in a 116 point column, followed by an 8 point gap. |
| Row | Fit 36, 40 or 44 point targets to the space below the title bar. |
| Boundary | Leave 12 points on each side of a group separator at every supported size. |
| Shortcut | Reserve at least 56 points between the label and the right-aligned accelerator. |

Use [short headings](https://fluent2.microsoft.design/components/web/react/core/menu/usage) so a reader can find **Order** before reading any of the rotation commands.

Keep [related actions together](https://developer.gnome.org/hig/patterns/controls/menus.html) and put the three theme choices in their own group.

Keep headings outside the selection highlight and skip them during keyboard navigation.

Use the title bar background behind alternate groups to connect each heading to its commands and shortcuts.
Keep up to [twelve commands](https://developer.gnome.org/hig/patterns/controls/menus.html) in each menu to leave room for the group separators.
Keep physical acquisition under **Scan**, page order and orientation under **Page**, and area editing and virtual sources under **Tools**.
Reserve the selection highlight for the command the user can activate.

Underline available [access keys](https://learn.microsoft.com/en-us/windows/apps/develop/input/access-keys) during keyboard navigation.
Use the same [letter rendering](apps/scanna/src/desktop/theme/access.rs) in tool windows while Alt is held.
Keep font, spacing and hit areas stable when the underline changes.

Keep the same text sections with and without Alt so shaping preserves each letter position.
Reserve shortcut columns for command menus.

Measure the full column before checking which commands are available.

Show [keyboard accelerators](https://learn.microsoft.com/en-us/windows/apps/develop/input/keyboard-accelerators) beside available commands only.

Keep every label and group heading in place when the set of available commands changes.

Resolve Ctrl, Command and Shift combinations independently of access letters while a menu has focus.

Keep Escape local to the menu.

Expose each letter on the control it operates and omit permanent Alt badges.
Leave the underlines out when opening a menu with the pointer.

Highlight only the current menu and command while the pointer rests over a different title.

Keep every command visible even when the window is only 580 points high.

Use 80% opacity for unavailable commands in the light menu to keep the labels legible.

Place **Rotate 180°** with the two quarter-turn commands and show its [accelerator](https://learn.microsoft.com/en-us/windows/apps/develop/input/keyboard-accelerators) in the shortcut column.

Measure the [menu entries](apps/scanna/src/desktop/layout/menu/defaults.rs) using the platform's shortcut names.

## Windows

Open each tool and file chooser in an independent native window centered on the invoking window when the platform exposes its bounds.

Keep the main window usable during directory reads.

Resolve the list of user folders off the interface thread once per file window.

Select the path with the [address bar shortcuts](https://support.microsoft.com/en-us/accessibility/windows/keyboard-shortcuts-in-windows).

Clear the listing, selection and pending replacement when the address changes.

Keep file actions unavailable until the directory read for the current address succeeds.

Ignore an earlier response after another edit.

Reserve a fixed space beside the address and folder name for [error identification](https://www.w3.org/WAI/WCAG22/Understanding/error-identification.html).

Keep both drafts editable after an error and let Escape dismiss the explanation without closing the window.

Return focus to the folder name after a failed creation.

Open [page copies](apps/scanna/src/desktop/layout/files/copies.rs) from **File** in the independent folder window.

Keep the image format and the optional [series checkbox](https://learn.microsoft.com/en-us/windows/apps/design/controls/checkbox) above a separate notice about unencrypted images.

Leave the checkbox clear on opening and after a scanner change.

Offer **Include group names** with `Alt+G` only for TIFF copies of the current scan settings.

Keep the [option label](https://www.w3.org/WAI/WCAG22/Understanding/labels-or-instructions.html) next to the unencrypted file notice without moving the folder list or the start action.

Keep the warning about blank backs visible at minimum width.

Clear the choice when leaving TIFF or changing scanner settings.

Keep this choice independent of the final document.

Name the primary action for the selected operation.

Reserve Enter for navigation and require `Ctrl+Enter` or explicit activation to scan.

Identify page copies separately from a finished document in the file report.

Show **Include group names in TIFF** below the destination only for TIFF exports with named pages.

Align the unchecked option and a visible privacy notice on one control row.

Reserve the row height from the file list so the save and cancel actions stay in place.

Clear consent after a change to the reviewed pages and cancel any pending replacement when consent changes.

Keep a [replacement decision](https://learn.microsoft.com/en-us/windows/win32/uxguide/mess-confirm) next to the file name in the independent export window.

Reserve one control row for the existing file notice and the effect of keeping both files.

Keep **Keep both** available during the file check and give it the primary style.

Enable **Replace file** only after reading the destination successfully.

Keep the two [keyboard choices](apps/scanna/src/desktop/layout/files/browser/conflict.rs) distinct from **Save** so repeated Enter cannot confirm replacement.

Underline the access letters on request and leave a section gap between choices.

Open **Scan area** at 500 by 430 points.
Use a 144 point list of sizes and leave 20 points before the dimensions.
Make each choice at least 30 points high and keep the selected size visible while editing the right column.
Use 12 points between field labels and values when the editor has 280 points of body height and 6 otherwise.
Use [radio buttons](https://learn.microsoft.com/en-us/windows/apps/design/controls/radio-button) for portrait and landscape.
Show the unit and keep field labels above the values.
Pair width with height and left with top.
Keep 20 points between the dimension columns.
Align the two **Max** [checkboxes](https://developer.gnome.org/hig/patterns/controls/checkboxes.html) after a 64 point label and the field gap.
Give each checkbox its own [accessible name](https://learn.microsoft.com/en-us/windows/apps/design/controls/checkbox).
Show the affected edge in the value position while the corresponding measurement is automatic.
Keep the other axis editable and leave both offsets available.
Show orientation only when both dimensions are fixed.
Restore the previous width or height when the limit is cleared on the same source.
Keep **Apply** and **Cancel** at the bottom, including at the minimum height of 370 points.
Support [keyboard navigation](https://developer.gnome.org/hig/guidelines/keyboard.html) through the list and the fields.
Keep edits local until applied and show an explanation if the source changes.

Open **Group pages** and **Group for next scans** at 464 by 224 points.
Keep the visible field label opposite the target pages or pause indicator.
Offer **Existing groups** with `Alt+G` only when the document contains names.
Keep three rows visible before scrolling and align the page counts on the right.
Follow the [keyboard pattern for choosing a value](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) with arrow keys, Enter and Escape.
Preserve the complete name when a row is truncated.
A choice fills the draft and returns focus to the field.
Require a separate confirmation to apply the draft.
When the target changes, replace the list command with **Use selection** and retain the draft.

Respect subsequent moves and never add a modal overlay.

## Feedback

Describe the action, its result and any recovery step in plain language.
Keep the [error explanation](apps/scanna/src/desktop/theme/feedback.rs) in a bubble anchored to a visible **i**.
Reserve the same row before, during and after a validation error.
Keep the field and the next action in place when the explanation changes.
Reveal the explanation on [hover or keyboard focus](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus.html).
Let the pointer enter the bubble and expose the message to assistive technology without taking focus.

Give each native window its own accessible title and keep focus and actions with that window.

Remove the window from the [accessibility tree](apps/scanna/src/desktop/accessibility/linux/mod.rs) when it closes.

Announce a correction once when it changes in the focused field.

Keep the explanation available on demand without repeating its text when the bubble appears.

Use [Escape to dismiss an explanation](https://www.w3.org/WAI/ARIA/apg/patterns/tooltip/) in the window where it appears.

Keep focus on the original control and preserve the draft.

Let an open menu or list handle Escape before the explanation or window.

Keep the bubble hidden until the user returns to the target, activates it again or the message changes.

Keep longer diagnostic reports selectable in an independent window.

Show progress while a scan or preview is pending.

Keep one 30 point slot at the left of the [status bar](https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-status-bars) for the spinner, success mark or information target.

Start the status text at the same position in every state.

Show the result once in the bar and use the bubble for the recovery step.

Anchor **View copies**, **Saved files** and **Details** at the right edge.

Place undo and scanner recovery to their left and keep Tab order consistent with reading order.

Keep stalled scanner requests separate from the current operation in the status bar.
Use a text count, the error color and a section gap.
Replace **Ready** with retry guidance while requests remain stalled.
Keep the last scan result and its **Details** link available.
After a timeout, name the problem and show how many pages Scanna kept.
In **Details**, ask the user to check the last page on the glass or find the first missing sheet in a feeder.
For two-sided scans, ask the user to check both sides of the last sheet before reloading.
Announce each [status message](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) politely without moving focus.
Check once a second while the count is positive and remove the notice when it reaches zero.
After a failed source lookup, offer **Reload scan sources** once the driver returns or the private lookup process has stopped.
Keep the selected device and the existing pages available.
Keep F5 available to refresh the full list and preserve any document report.

Use the information bubble beside **Scanner** to name the recovery action for a timeout.
Keep the [hover and focus explanation](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus.html) open while the pointer moves onto it.
Dismiss it with Escape without starting another lookup.
Direct the user to **Refresh** for discovery or **Reload scan sources** for the selected device.
Keep the sample link in place while an empty scanner list is loading.
Center the progress indicator and information bubble in the same space beside **Scanner**.
Keep **Refresh** and the scanner and source selectors in place when duplex controls or a scrollbar appear.
Announce a failed discovery separately from an unavailable scan source.

Keep the last confirmed controls visible when a refresh interrupts a configured scanner.
Disable the settings that need confirmation and keep the group editable after an unsuccessful lookup.
Keep the compact feeder group beside **Profiles** and the flatbed group beside its timer.
Keep **Repeat** in its usual place and disable it while the feeder is unavailable.
Show retained scan bounds in the same neutral ink as the other unavailable settings.
Give inactive primary commands a neutral surface and outline, preserving their icon and text positions.
Reserve the accent fill for actions that the operator can take.
Show **Choose a source** when other modes are available.
Leave the [source selector](https://learn.microsoft.com/en-us/windows/apps/design/controls/combo-box) unselected until the operator chooses a replacement.
Use the information bubble beside **Scanner** to identify the missing mode and [suggest a correction](https://www.w3.org/WAI/WCAG22/Understanding/error-suggestion.html).
Preserve the active crop area and any newer paper or filing changes when the original mode returns.

Clear a stale preview when a selection becomes invalid.

Open menus immediately and keep essential status readable without motion.

## Folder exports

Keep the output folder, filename preview, grouping choice and page limit visible before the advanced settings.
Underline the access letter within its label and align the page limit with its unit.

Place **Insert field** beside the filename label.
Group entries by their source and align the template expressions in a second column.
Replace only the selected characters and return the cursor to the end of the insertion.
Keep the draft and selection when the user dismisses the picker.

Reserve a separate information target beside each affected [field](https://fluent2.microsoft.design/components/web/react/core/field/usage).
Keep the example at the same position while the user corrects either issue.
Show the relative filename even when automatic saving still needs a destination.
Give a [specific correction](https://www.w3.org/WAI/WCAG22/Understanding/error-suggestion.html) when a field or width is invalid.
Make each explanation [dismissible and reachable on hover and focus](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus.html).

Use the status bar for a [nonblocking result](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/infobar).
Leave the document focused until the user requests **Operation details**.
Keep an open report stable while the user works in another window.

Show the number of physical sides next to the number of committed copies during a [scan with page copies](README.md#save-images-during-a-scan).
Make **View copies** and `Ctrl+Shift+D` open the same independent report.
Show a waiting message until the first file is readable.
Keep the privacy warning visible while the scanner runs.
Append paths in publication order and preserve the selected row when results arrive.
Replace the live status with the outcome of that transfer in the same window.
Keep an earlier report open until the user asks to follow a different session.

Apply the [list and details pattern](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/list-details) to saved files.
Reserve at most 40% of the row for the folder name.
Show the selected path in full below the list.
Let both labels shorten independently and show the full path on hover.
Keep the failed destination outside the saved list and its copy commands.
Use a text label and the error color together.

## Validation

Check [rendered layouts and interactions](docs/verification.md#desktop-readability) in both themes and at fractional scale.

Record compositor limitations separately from measured placement.

Check both the controls a screen reader can reach and the words it speaks.

The [Orca check](docs/verification.md#screen-reader-navigation-on-linux) covers the output window on Linux.

Verify other platforms and system reduced motion behavior independently.
