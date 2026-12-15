use std::{
    ffi::c_void,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use windows::{
    Win32::System::Com::{
        ISequentialStream_Impl, IStream, IStream_Impl, LOCKTYPE, STATFLAG, STATSTG, STGC,
        STREAM_SEEK, STREAM_SEEK_CUR,
    },
    core::{AgileReference, HRESULT, Ref, Result, implement},
};

use crate::scanner::ScanPreview;

use super::bitmap::Bitmap;

#[implement(IStream)]
pub(super) struct PreviewStream {
    stream: AgileReference<IStream>,
    raster: Arc<Mutex<Bitmap>>,
    preview: ScanPreview,
}

impl PreviewStream {
    pub(super) fn wrap(stream: &IStream, path: PathBuf, preview: ScanPreview) -> Result<IStream> {
        // WIA can write from a different COM apartment.
        Ok(Self {
            stream: AgileReference::new(stream)?,
            raster: Arc::new(Mutex::new(Bitmap::new(path))),
            preview,
        }
        .into())
    }
}

impl ISequentialStream_Impl for PreviewStream_Impl {
    fn Read(&self, buffer: *mut c_void, count: u32, read: *mut u32) -> HRESULT {
        match self.stream.resolve() {
            Ok(stream) => unsafe { stream.Read(buffer, count, Some(read)) },
            Err(error) => error.code(),
        }
    }

    fn Write(&self, buffer: *const c_void, count: u32, written: *mut u32) -> HRESULT {
        let stream = match self.stream.resolve() {
            Ok(stream) => stream,
            Err(error) => return error.code(),
        };
        let mut start = 0;
        let mut accepted = 0;
        // The driver can seek backwards or preallocate a bottom-up BMP before writing its rows.
        let positioned = unsafe { stream.Seek(0, STREAM_SEEK_CUR, Some(&mut start)) }.is_ok();
        let status = unsafe { stream.Write(buffer, count, Some(&mut accepted)) };
        if !written.is_null() {
            unsafe { written.write(accepted) };
        }
        if status.is_ok() && accepted > 0 {
            if !positioned {
                self.preview.note_input();
                return status;
            }
            let mut raster = self
                .raster
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            raster.record(start..start.saturating_add(u64::from(accepted)));
            self.preview.update(|| {
                unsafe { stream.Commit(windows::Win32::System::Com::STGC_DEFAULT) }.ok()?;
                raster.preview()
            });
        }
        status
    }
}

impl IStream_Impl for PreviewStream_Impl {
    fn Seek(&self, delta: i64, origin: STREAM_SEEK, position: *mut u64) -> Result<()> {
        unsafe { self.stream.resolve()?.Seek(delta, origin, Some(position)) }
    }

    fn SetSize(&self, size: u64) -> Result<()> {
        unsafe { self.stream.resolve()?.SetSize(size)? };
        self.raster
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .truncate(size);
        Ok(())
    }

    fn CopyTo(
        &self,
        target: Ref<IStream>,
        count: u64,
        read: *mut u64,
        written: *mut u64,
    ) -> Result<()> {
        unsafe {
            self.stream
                .resolve()?
                .CopyTo(target.ok()?, count, Some(read), Some(written))
        }
    }

    fn Commit(&self, flags: &STGC) -> Result<()> {
        unsafe { self.stream.resolve()?.Commit(*flags) }
    }

    fn Revert(&self) -> Result<()> {
        unsafe { self.stream.resolve()?.Revert() }
    }

    fn LockRegion(&self, offset: u64, count: u64, kind: &LOCKTYPE) -> Result<()> {
        unsafe { self.stream.resolve()?.LockRegion(offset, count, *kind) }
    }

    fn UnlockRegion(&self, offset: u64, count: u64, kind: u32) -> Result<()> {
        unsafe { self.stream.resolve()?.UnlockRegion(offset, count, kind) }
    }

    fn Stat(&self, stat: *mut STATSTG, flags: &STATFLAG) -> Result<()> {
        unsafe { self.stream.resolve()?.Stat(stat, *flags) }
    }

    fn Clone(&self) -> Result<IStream> {
        Ok(PreviewStream {
            stream: AgileReference::new(&unsafe { self.stream.resolve()?.Clone()? })?,
            raster: self.raster.clone(),
            preview: self.preview.clone(),
        }
        .into())
    }
}
