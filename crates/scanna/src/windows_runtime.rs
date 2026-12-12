//! Bind the Windows Runtime to the calling worker until its last interface drops.

use std::{marker::PhantomData, rc::Rc};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

pub(crate) struct WindowsRuntime(PhantomData<Rc<()>>);

impl WindowsRuntime {
    pub(crate) fn initialize() -> windows::core::Result<Self> {
        // Only a successful call creates a guard that cannot leave its thread.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
        Ok(Self(PhantomData))
    }
}

impl Drop for WindowsRuntime {
    fn drop(&mut self) {
        // All dependent interfaces are local to the guarded scope.
        unsafe { RoUninitialize() };
    }
}
