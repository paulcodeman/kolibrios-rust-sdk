use core::{arch::asm, ffi::CStr};

/// Fields for a file operation. Paths use KolibriOS's default encoding (CP866
/// unless an encoding marker is present). Use [`read_at`] for UTF-8 paths.
#[repr(C, packed)]
pub struct FileInfo {
    pub func: u32,
    pub param1: u32,
    pub param2: u32,
    pub param3: u32,
    pub buf: *mut u8,
    pub name: *const u8,
}

// Syscall 80 expects a full encoding DWORD before the path pointer.
#[repr(C)]
struct FileRequest {
    func: u32,
    offset: u32,
    high: u32,
    size: u32,
    buffer: *mut u8,
    encoding: u32,
    path: *const u8,
}

#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(core::mem::size_of::<FileRequest>() == 28);
    assert!(core::mem::offset_of!(FileRequest, encoding) == 20);
    assert!(core::mem::offset_of!(FileRequest, path) == 24);
};

fn call(request: &FileRequest) -> (u32, u32) {
    let code: u32;
    let bytes: u32;
    unsafe {
        asm!(
            "int 0x40",
            inlateout("eax") 80u32 => code,
            inlateout("ebx") request as *const FileRequest as u32 => bytes,
            options(nostack)
        );
    }
    (code, bytes)
}

/// Calls the raw file operation; returns (status, transferred bytes).
///
/// # Safety
/// `info` and every pointer in the request must be valid for the selected
/// operation, including the zero-terminated path and the full buffer length.
pub unsafe fn fs_read(info: *const FileInfo) -> (u32, u32) {
    let info = &*info;
    call(&FileRequest {
        func: info.func,
        offset: info.param1,
        high: info.param2,
        size: info.param3,
        buffer: info.buf,
        encoding: 0,
        path: info.name,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileError(pub u32);

/// Reads bytes at a byte offset using a UTF-8, NUL-terminated path.
/// A short read (including EOF) is successful and returns its actual length.
pub fn read_at(path: &CStr, offset: u32, buffer: &mut [u8]) -> Result<usize, FileError> {
    if buffer.is_empty() {
        return Ok(0);
    }
    let size = buffer.len();
    let (status, read) = call(&FileRequest {
        func: 0,
        offset,
        high: 0,
        size: size as u32,
        buffer: buffer.as_mut_ptr(),
        encoding: 3,
        path: path.as_ptr().cast(),
    });
    if status == 0 || status == 6 {
        Ok((read as usize).min(size))
    } else {
        Err(FileError(status))
    }
}

/// Sequential UTF-8-path reader backed by offset reads, not an open file handle.
/// As with [`read_at`], the underlying file can change between calls.
pub struct FileReader<'a> {
    path: &'a CStr,
    offset: u64,
    eof: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadError {
    File(FileError),
    OffsetOverflow,
}

impl<'a> FileReader<'a> {
    pub fn new(path: &'a CStr) -> Self {
        Self { path, offset: 0, eof: false }
    }

    /// Returns bytes read, or zero at EOF. An empty buffer leaves state unchanged.
    /// A stream that exceeds the SDK's 32-bit file offset range returns an error.
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<usize, ReadError> {
        if buffer.is_empty() || self.eof {
            return Ok(0);
        }
        let offset = u32::try_from(self.offset).map_err(|_| ReadError::OffsetOverflow)?;
        let remaining = (u64::from(u32::MAX) + 1 - self.offset).min(buffer.len() as u64) as usize;
        let bytes = read_at(self.path, offset, &mut buffer[..remaining]).map_err(ReadError::File)?;
        self.offset += bytes as u64;
        self.eof = bytes == 0;
        Ok(bytes)
    }
}
