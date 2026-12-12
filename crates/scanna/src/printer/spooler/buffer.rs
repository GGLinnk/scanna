#[derive(Default)]
pub(super) struct SpoolBuffer(Vec<usize>);

impl SpoolBuffer {
    pub(super) fn allocate(bytes: usize) -> Self {
        Self(vec![0; bytes.div_ceil(std::mem::size_of::<usize>())])
    }

    pub(super) fn bytes(&mut self) -> &mut [u8] {
        let size = std::mem::size_of_val(self.0.as_slice());
        // The aligned allocation is initialized and writable as bytes.
        unsafe { std::slice::from_raw_parts_mut(self.0.as_mut_ptr().cast(), size) }
    }

    pub(super) fn ptr<T>(&mut self) -> *mut T {
        self.0.as_mut_ptr().cast()
    }
}
