use crate::{ffi::{CString, OsStr}, fs, io, path::{Path, PathBuf}, str};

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

pub fn temp_dir() -> PathBuf {
    // The standard KolibriOS RAM disk is the SDK's scratch volume.
    // This selects a path, not an exclusive file creation guarantee.
    PathBuf::from("/tmp0/1")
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

pub fn kolibri_absolute_path(path: &Path) -> io::Result<crate::borrow::Cow<'_, Path>> {
    use crate::borrow::Cow;
    let name = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    if name.is_empty() || name.as_bytes().contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if path.is_absolute() {
        return Ok(Cow::Borrowed(path));
    }
    Ok(Cow::Owned(getcwd()?.join(path)))
}

pub fn chdir(path: &Path) -> io::Result<()> {
    let absolute = kolibri_absolute_path(path)?;
    let mut name = absolute.as_os_str().as_encoded_bytes().to_vec();
    // The kernel recognizes terminal dot components only before '/'.
    if name.ends_with(b"/.") || name.ends_with(b"/..") {
        name.push(b'/');
    }
    // Room for the encoding marker, terminator and a kernel alias expansion.
    // Kernel aliases replace the first component with at most 63 bytes.
    if name.len() > 4096 - 64 - 2 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "KolibriOS working directory path is too long"));
    }
    let effective = Path::new(str::from_utf8(&name).map_err(|_| io::ErrorKind::InvalidInput)?);
    check_directory(effective)?;
    let previous = getcwd()?;
    let previous = CString::new(previous.as_os_str().as_encoded_bytes())
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let chosen = CString::new(name).map_err(|_| io::ErrorKind::InvalidInput)?;
    set_kernel_cwd(&chosen);
    // The kernel resolves aliases and dot components, so the read-back need
    // not equal the original input. Ensure it resolves to an actual directory.
    let installed = getcwd().and_then(|path| check_directory(&path));
    if installed.is_err() {
        set_kernel_cwd(&previous);
    }
    installed
}

fn check_directory(path: &Path) -> io::Result<()> {
    let failure = match fs::metadata(path) {
        Ok(attr) if attr.is_dir() => return Ok(()),
        Ok(_) => io::ErrorKind::NotADirectory.into(),
        Err(error) => error,
    };
    // Older kernels mark synthetic roots and volumes as files or devices
    // in the metadata request, although they accept directory iteration.
    fs::read_dir(path).map(|_| ()).map_err(|_| failure)
}

fn set_kernel_cwd(path: &CString) {
    // The UTF-8 setter's leading-slash parser assumes another byte follows.
    // "/./" is normalized by the kernel without advancing past the NUL.
    let path = if path.as_bytes() == b"/" { c"/./".as_ptr() } else { path.as_ptr() };
    // KolibriOS 30.4 is synchronous and has no status result.
    unsafe {
        core::arch::asm!(
            "int 0x40",
            inout("eax") 30u32 => _,
            in("ebx") 4u32,
            in("ecx") path,
            in("edx") 3u32,
            options(nostack),
        );
    }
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

#[derive(Debug)]
pub struct JoinPathsError;

impl crate::fmt::Display for JoinPathsError {
    fn fmt(&self, formatter: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        formatter.write_str("path segment contains the ':' separator")
    }
}

impl crate::error::Error for JoinPathsError {}

pub fn join_paths<I, T>(paths: I) -> Result<crate::ffi::OsString, JoinPathsError>
where
    I: Iterator<Item = T>,
    T: AsRef<OsStr>,
{
    let mut joined = crate::ffi::OsString::new();
    for (index, path) in paths.enumerate() {
        let path = path.as_ref();
        if path.as_encoded_bytes().contains(&b':') {
            return Err(JoinPathsError);
        }
        if index != 0 {
            joined.push(":");
        }
        joined.push(path);
    }
    Ok(joined)
}
