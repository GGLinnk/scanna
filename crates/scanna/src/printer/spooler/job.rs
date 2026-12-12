use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDCW, DEVMODEW, DIB_RGB_COLORS, DeleteDC,
            GetDeviceCaps, HALFTONE, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, SRCCOPY, SetBrushOrgEx,
            SetStretchBltMode, StretchDIBits, VERTRES,
        },
        Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage},
    },
    core::{Error, PCWSTR, w},
};

use crate::{
    document::{Page, over_white},
    printer::{PrintRequest, PrinterError},
};

use super::{layout, settings, system_error};

const BITMAP_CHANNELS: usize = 4;

struct Job {
    device: HDC,
    pending: bool,
}

impl Drop for Job {
    fn drop(&mut self) {
        // Incomplete documents are aborted before releasing their device context.
        unsafe {
            if self.pending {
                AbortDoc(self.device);
            }
            let _ = DeleteDC(self.device);
        }
    }
}

pub(in crate::printer) fn submit(request: &PrintRequest) -> Result<i32, PrinterError> {
    let content = request.preview().map_err(|_| PrinterError::EmptyDocument)?;
    let name: Vec<_> = request.printer.encode_utf16().chain([0]).collect();
    let name = PCWSTR(name.as_ptr());
    let mut mode = settings::configure(name, request.orientation)?;
    // The spooler validated the printer and its driver settings.
    let device = unsafe {
        CreateDCW(
            w!("WINSPOOL"),
            name,
            PCWSTR::null(),
            Some(mode.ptr::<DEVMODEW>()),
        )
    };
    if device.is_invalid() {
        return Err(last_error("create the printer device context"));
    }
    let mut job = Job {
        device,
        pending: false,
    };
    // These dimensions refer to the current DEVMODE's printable area.
    let [width, height, dpi_x, dpi_y] = [HORZRES, VERTRES, LOGPIXELSX, LOGPIXELSY]
        .map(|index| unsafe { GetDeviceCaps(Some(device), index) });
    if [width, height, dpi_x, dpi_y]
        .into_iter()
        .any(|value| value <= 0)
    {
        return Err(PrinterError::PrintableArea);
    }
    let info = DOCINFOW {
        cbSize: std::mem::size_of::<DOCINFOW>() as i32,
        lpszDocName: w!("Scanna document"),
        ..Default::default()
    };
    // The approved queue receives the job directly.
    let job_id = unsafe { StartDocW(device, &info) };
    if job_id <= 0 {
        return Err(last_error("start the print job"));
    }
    job.pending = true;
    for _ in 0..request.copies.max(1) {
        for view in content.views() {
            draw_page(device, view.page, [width, height], [dpi_x, dpi_y])?;
        }
    }
    if unsafe { EndDoc(device) } <= 0 {
        return Err(last_error("submit the print job"));
    }
    job.pending = false;
    Ok(job_id)
}

fn draw_page(device: HDC, page: &Page, paper: [i32; 2], dpi: [i32; 2]) -> Result<(), PrinterError> {
    let rgba = page.render()?.into_rgba8();
    let source_width = rgba.width() as i32;
    let source_height = rgba.height() as i32;
    let [x, y, width, height] = layout::fit([source_width, source_height], paper, dpi)
        .ok_or(PrinterError::PrintableArea)?;
    let mut pixels = rgba.into_raw();
    for pixel in pixels.as_chunks_mut::<BITMAP_CHANNELS>().0 {
        let [red, green, blue] = over_white(*pixel);
        *pixel = [blue, green, red, 0];
    }
    let bitmap = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: source_width,
            // A negative bitmap height makes the source top-down.
            biHeight: -source_height,
            biBitCount: BITMAP_CHANNELS as u16 * u8::BITS as u16,
            biPlanes: 1,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // The bitmap describes the BGRA buffer, which remains alive during the blit.
    unsafe {
        if StartPage(device) <= 0 {
            return Err(last_error("start a print page"));
        }
        SetStretchBltMode(device, HALFTONE);
        let _ = SetBrushOrgEx(device, 0, 0, None);
        if StretchDIBits(
            device,
            x,
            y,
            width,
            height,
            0,
            0,
            source_width,
            source_height,
            Some(pixels.as_ptr().cast()),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        ) <= 0
        {
            return Err(last_error("draw an image to the printer"));
        }
        if EndPage(device) <= 0 {
            return Err(last_error("finish a print page"));
        }
    }
    Ok(())
}

pub(super) fn last_error(action: &'static str) -> PrinterError {
    let error = Error::from_thread();
    let error = if error.code().is_ok() {
        E_FAIL.into()
    } else {
        error
    };
    system_error(action)(error)
}
