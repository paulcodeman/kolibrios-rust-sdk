use crate::{ffi::OsStr, io, path::{Path, PathBuf}, str};

pub fn current_exe() -> io::Result<PathBuf> {
    let path = crate::sys::args::startup_executable()
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

pub fn getcwd() -> io::Result<PathBuf> {
    let mut bytes = [0u8; 4096];
    let len: u32;
    // KolibriOS 30.5 returns the byte length including the NUL terminator.
    unsafe {
        core::arch::asm!(
            "push esi",
            "mov esi, 3",
            "int 0x40",
            "pop esi",
            inlateout("eax") 30u32 => len,
            in("ebx") 5u32,
            in("ecx") bytes.as_mut_ptr(),
            in("edx") bytes.len() as u32,
        );
    }
    let len = len as usize;
    if !(2..=bytes.len()).contains(&len) || bytes[len - 1] != 0 || bytes[0] != b'/' {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let path = str::from_utf8(&bytes[..len - 1]).map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(PathBuf::from(path))
}

pub struct SplitPathsRef<'a>(crate::slice::Split<'a, u8, fn(&u8) -> bool>);
pub struct SplitPaths<'a>(SplitPathsRef<'a>);
fn split_ref(input: &OsStr) -> SplitPathsRef<'_> {
    SplitPathsRef(input.as_encoded_bytes().split(|b| *b == b':'))
}
pub fn split_paths(input: &OsStr) -> SplitPaths<'_> { SplitPaths(split_ref(input)) }
pub fn split_paths_ref(input: &OsStr) -> Option<SplitPathsRef<'_>> { Some(split_ref(input)) }
impl<'a> Iterator for SplitPathsRef<'a> {
    type Item = &'a Path;
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|bytes| {
            // SAFETY: ASCII ':' marks a self-synchronizing boundary in this OsStr.
            Path::new(unsafe { OsStr::from_encoded_bytes_unchecked(bytes) })
        })
    }
}
impl Iterator for SplitPaths<'_> {
    type Item = PathBuf;
    fn next(&mut self) -> Option<Self::Item> { self.0.next().map(Path::to_path_buf) }
}
