use objc2::{
    MainThreadMarker,
    rc::{Retained, autoreleasepool},
};
use objc2_foundation::NSObject;

pub(super) fn run<T: Send>(action: impl FnOnce() -> T + Send) -> T {
    if MainThreadMarker::new().is_some() {
        return autoreleasepool(|_| action());
    }
    let mut result = None;
    dispatch2::DispatchQueue::main().exec_sync(|| {
        result = Some(autoreleasepool(|_| action()));
    });
    result.expect("the dispatch queue executed the main-thread call")
}

pub(super) struct MainObject(usize);

impl MainObject {
    pub(super) fn retain(object: Retained<NSObject>) -> Self {
        debug_assert!(MainThreadMarker::new().is_some());
        Self(Retained::into_raw(object) as usize)
    }

    pub(super) fn with<T: Send>(&self, action: impl FnOnce(&NSObject) -> T + Send) -> T {
        run(|| {
            // This main-thread object is retained for the duration of the synchronous call.
            action(unsafe { &*(self.0 as *const NSObject) })
        })
    }

    pub(super) fn with_pair<T: Send>(
        &self,
        other: &Self,
        action: impl FnOnce(&NSObject, &NSObject) -> T + Send,
    ) -> T {
        self.with(|first| {
            // The closure runs on the main queue. Both owners are borrowed until it returns.
            let second = unsafe { &*(other.0 as *const NSObject) };
            action(first, second)
        })
    }
}

impl Drop for MainObject {
    fn drop(&mut self) {
        run(|| {
            // The retained reference is released on its owning thread.
            drop(unsafe { Retained::from_raw(self.0 as *mut NSObject) });
        });
    }
}
