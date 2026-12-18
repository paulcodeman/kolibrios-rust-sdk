use crate::ffi::OsString;
use crate::sync::Arc;
use crate::fmt;
use crate::fs::TryLockError;
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut, SeekFrom};
use crate::path::{Path, PathBuf};
pub use crate::sys::fs::common::{Dir, ExtraHomeDirs, ExtraMediaDirs};
use crate::sys::time::SystemTime;
use crate::sys::time::kolibrios_calendar::{decode_time, encode_set_time};
use crate::sys::unsupported;

use crate::{ffi::CString, sync::Mutex};

pub struct File {
    path: CString,
    position: Mutex<u64>,
    size_at_open: u64,
    writable: bool,
    readable: bool,
}

#[repr(C)]
struct Request {
    operation: u32,
    offset: u32,
    reserved: u32,
    size: u32,
    data: *const u8,
    encoding: u32,
    path: *const u8,
}

// The pointer must be writable for read/metadata, readable for write,
// and valid for the ABI-selected length. The syscall completes synchronously.
unsafe fn request(op: u32, offset: u32, data: *const u8, len: u32, path: &CString) -> (u32, usize) {
    let packet = Request {
        operation: op, offset, reserved: if op == 1 { 2 } else { 0 }, size: len, data, encoding: 3,
        path: path.as_ptr().cast(),
    };
    let code: u32;
    let count: u32;
    unsafe {
        core::arch::asm!(
            "int 0x40",
            inlateout("eax") 80u32 => code,
            inlateout("ebx") &raw const packet as u32 => count,
            options(nostack)
        );
    }
    (code, count as usize)
}

fn fs_error(code: u32) -> io::Error {
    use io::ErrorKind::*;
    io::Error::from(match code {
        2 => Unsupported,
        5 => NotFound,
        8 => StorageFull,
        10 => PermissionDenied,
        _ => Other,
    })
}

#[derive(Clone, Debug)]
pub struct FileAttr {
    attributes: u32,
    size: u64,
    times: [[u8; 8]; 3],
}

const DIR_HEADER: usize = 32;
const DIR_STRIDE: usize = 560;
const DIR_PAGE: usize = 8;

pub struct ReadDir {
    root: Arc<PathBuf>,
    path: CString,
    page: Box<[u8; DIR_HEADER + DIR_PAGE * DIR_STRIDE]>,
    offset: u32,
    cursor: usize,
    count: usize,
    eof: bool,
}

pub struct DirEntry {
    root: Arc<PathBuf>,
    name: OsString,
    attr: FileAttr,
}

#[derive(Clone, Debug)]
pub struct OpenOptions { read: bool, write: bool, append: bool, truncate: bool, create: bool, create_new: bool }

#[derive(Copy, Clone, Debug, Default)]
pub struct FileTimes {
    accessed: Option<SystemTime>,
    modified: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePermissions(bool);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct FileType(u32);

#[derive(Debug)]
pub struct DirBuilder {}

// Dummy Drops so that `needs_drop::<std::fs::File>()` etc. is true independent of platform,
// avoiding a portability hazard.
// The types not listed here are pure data and don’t implement Drop even when real.
impl Drop for File {
    fn drop(&mut self) {}
}
impl FileAttr {
    fn parse(record: &[u8]) -> Self {
        Self {
            attributes: u32::from_le_bytes(record[..4].try_into().unwrap()),
            size: u64::from_le_bytes(record[32..40].try_into().unwrap()),
            times: [8, 16, 24].map(|offset| record[offset..offset + 8].try_into().unwrap()),
        }
    }

    pub fn size(&self) -> u64 { self.size }
    pub fn perm(&self) -> FilePermissions { FilePermissions(self.attributes & 1 != 0) }
    pub fn file_type(&self) -> FileType { FileType(self.attributes & 0x58) }
    pub fn modified(&self) -> io::Result<SystemTime> { decode_time(self.times[2]) }
    pub fn accessed(&self) -> io::Result<SystemTime> { decode_time(self.times[1]) }
    pub fn created(&self) -> io::Result<SystemTime> { decode_time(self.times[0]) }
}

impl FilePermissions {
    pub fn readonly(&self) -> bool { self.0 }
    pub fn set_readonly(&mut self, readonly: bool) { self.0 = readonly; }
}

impl FileTimes {
    pub fn set_accessed(&mut self, time: SystemTime) { self.accessed = Some(time); }
    pub fn set_modified(&mut self, time: SystemTime) { self.modified = Some(time); }
}

impl FileType {
    pub fn is_dir(&self) -> bool { self.0 & 0x10 != 0 && !self.is_symlink() }
    pub fn is_file(&self) -> bool { self.0 == 0 }
    pub fn is_symlink(&self) -> bool { self.0 & 0x40 != 0 }
}

impl ReadDir {
    pub fn dir(&self) -> io::Result<Dir> { unsupported() }

    fn refill(&mut self) -> io::Result<()> {
        self.page.fill(0);
        let (code, count) = unsafe {
            request(1, self.offset, self.page.as_mut_ptr(), DIR_PAGE as u32, &self.path)
        };
        if code != 0 && code != 6 { return Err(fs_error(code)); }
        let version = u32::from_le_bytes(self.page[..4].try_into().unwrap());
        let header_count = u32::from_le_bytes(self.page[4..8].try_into().unwrap());
        if version != 1 || count > DIR_PAGE || header_count != count as u32 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.offset = self.offset.checked_add(count as u32).ok_or(io::ErrorKind::InvalidData)?;
        self.cursor = 0;
        self.count = count;
        self.eof = code == 6 || count < DIR_PAGE;
        Ok(())
    }
}

impl fmt::Debug for ReadDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadDir").field("path", &self.root).finish_non_exhaustive()
    }
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        loop {
            if self.cursor == self.count {
                if self.eof { return None; }
                if let Err(e) = self.refill() {
                    self.eof = true;
                    return Some(Err(e));
                }
                if self.count == 0 { return None; }
            }
            let start = DIR_HEADER + self.cursor * DIR_STRIDE;
            self.cursor += 1;
            let record = &self.page[start..start + DIR_STRIDE];
            let attr = FileAttr::parse(record);
            if attr.attributes & 8 != 0 { continue; }
            // The legacy CD driver can emit overlong UTF-8 for Joliet.
            // Request UTF-16LE names and decode strictly instead.
            let mut units = [0; 260];
            let mut end = None;
            for (i, pair) in record[40..].chunks_exact(2).enumerate() {
                let unit = u16::from_le_bytes([pair[0], pair[1]]);
                if unit == 0 { end = Some(i); break; }
                units[i] = unit;
            }
            let Some(end) = end else {
                return Some(Err(io::ErrorKind::InvalidData.into()));
            };
            let Ok(name) = crate::string::String::from_utf16(&units[..end]) else {
                return Some(Err(io::ErrorKind::InvalidData.into()));
            };
            if matches!(name.as_str(), "." | "..") { continue; }
            if name.is_empty() || name.contains('/') || name.contains('\\') {
                return Some(Err(io::ErrorKind::InvalidData.into()));
            }
            return Some(Ok(DirEntry { root: self.root.clone(), name: name.into(), attr }));
        }
    }
}

impl DirEntry {
    pub fn path(&self) -> PathBuf { self.root.join(&self.name) }
    pub fn file_name(&self) -> OsString { self.name.clone() }
    pub fn metadata(&self) -> io::Result<FileAttr> { Ok(self.attr.clone()) }
    pub fn file_type(&self) -> io::Result<FileType> { Ok(self.attr.file_type()) }
}

impl OpenOptions {
    pub fn new() -> Self {
        Self { read: false, write: false, append: false, truncate: false, create: false, create_new: false }
    }
    pub fn read(&mut self, value: bool) { self.read = value; }
    pub fn write(&mut self, value: bool) { self.write = value; }
    pub fn append(&mut self, value: bool) { self.append = value; }
    pub fn truncate(&mut self, value: bool) { self.truncate = value; }
    pub fn create(&mut self, value: bool) { self.create = value; }
    pub fn create_new(&mut self, value: bool) { self.create_new = value; }
}

impl File {
    pub fn open(path: &Path, opts: &OpenOptions) -> io::Result<File> {
        let read_only = opts.read && !opts.write && !opts.append && !opts.truncate
            && !opts.create && !opts.create_new;
        let create_truncate = opts.write && !opts.append && opts.truncate
            && opts.create && !opts.create_new;
        if !read_only && !create_truncate { return unsupported(); }
        let path = if read_only {
            read_path(path)?
        } else if opts.read || !path.is_absolute() {
            absolute_path(&workspace_path(path)?)?
        } else {
            absolute_path(path)?
        };
        if create_truncate {
            let empty = [0u8; 1];
            let (code, written) = unsafe { request(2, 0, empty.as_ptr(), 0, &path) };
            if code != 0 { return Err(fs_error(code)); }
            if written != 0 { return Err(io::ErrorKind::InvalidData.into()); }
            return Ok(Self { path, position: Mutex::new(0), size_at_open: 0, writable: true, readable: opts.read });
        }
        // BDFE (40-byte header + up to 520-byte volume label).
        let mut info = [0; 560];
        let (code, _) = unsafe { request(5, 0, info.as_mut_ptr(), 0, &path) };
        if code != 0 { return Err(fs_error(code)); }
        let attributes = u32::from_le_bytes(info[0..4].try_into().unwrap());
        if attributes & 0x18 != 0 { return Err(io::ErrorKind::IsADirectory.into()); }
        let size_at_open = u64::from_le_bytes(info[32..40].try_into().unwrap());
        Ok(Self { path, position: Mutex::new(0), size_at_open, writable: false, readable: true })
    }

    pub fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        // SAFETY: the initialized slice is also a valid writable byte range.
        unsafe { self.read_bytes(buf.as_mut_ptr(), buf.len()) }
    }

    // SAFETY: ptr must be valid for writes of up to capacity bytes.
    // Success reports the initialized prefix written by the synchronous syscall.
    unsafe fn read_bytes(&self, ptr: *mut u8, capacity: usize) -> io::Result<usize> {
        if !self.readable { return Err(io::ErrorKind::PermissionDenied.into()); }
        if capacity == 0 { return Ok(0); }
        let mut pos = self.position.lock().map_err(|_| io::ErrorKind::Other)?;
        let offset = u32::try_from(*pos).map_err(|_| io::ErrorKind::Unsupported)?;
        let len = (u64::from(u32::MAX) + 1 - u64::from(offset))
            .min(capacity as u64).min(u64::from(u32::MAX)) as usize;
        // SAFETY: the bounded range is writable for the duration of the request.
        let (code, read) = unsafe { request(0, offset, ptr, len as u32, &self.path) };
        if code != 0 && code != 6 { return Err(fs_error(code)); }
        if read > len { return Err(io::ErrorKind::InvalidData.into()); }
        *pos += read as u64;
        Ok(read)
    }

    pub fn read_buf(&self, mut cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        // SAFETY: the syscall writes only its bounded initialized prefix.
        // MaybeUninit storage remains borrowed for the synchronous request.
        let spare = unsafe { cursor.as_mut() };
        let read = unsafe { self.read_bytes(spare.as_mut_ptr().cast::<u8>(), spare.len()) }?;
        // SAFETY: read_bytes checked the count against the writable range and
        // the successful kernel read initialized exactly those leading bytes.
        unsafe { cursor.advance(read); }
        Ok(())
    }

    pub fn read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        match bufs.iter_mut().find(|buf| !buf.is_empty()) {
            Some(buf) => self.read(buf),
            None => Ok(0),
        }
    }

    pub fn size(&self) -> Option<io::Result<u64>> { (!self.writable).then_some(Ok(self.size_at_open)) }
    pub fn tell(&self) -> io::Result<u64> {
        self.position.lock().map(|pos| *pos).map_err(|_| io::ErrorKind::Other.into())
    }
    pub fn is_read_vectored(&self) -> bool { false }
    pub fn is_write_vectored(&self) -> bool { false }
    pub fn file_attr(&self) -> io::Result<FileAttr> {
        query_attr(&self.path)
    }

    pub fn fsync(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn datasync(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn lock(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn lock_shared(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn try_lock(&self) -> Result<(), TryLockError> {
        Err(TryLockError::Error(crate::sys::unsupported_err()))
    }

    pub fn try_lock_shared(&self) -> Result<(), TryLockError> {
        Err(TryLockError::Error(crate::sys::unsupported_err()))
    }

    pub fn unlock(&self) -> io::Result<()> {
        unsupported()
    }

    pub fn truncate(&self, _size: u64) -> io::Result<()> {
        unsupported()
    }

    pub fn write(&self, buf: &[u8]) -> io::Result<usize> {
        if !self.writable { return Err(io::ErrorKind::PermissionDenied.into()); }
        if buf.is_empty() { return Ok(0); }
        let mut pos = self.position.lock().map_err(|_| io::ErrorKind::Other)?;
        let offset = u32::try_from(*pos).map_err(|_| io::ErrorKind::Unsupported)?;
        let len = (u64::from(u32::MAX) - u64::from(offset)).min(buf.len() as u64) as u32;
        if len == 0 { return Err(io::ErrorKind::Unsupported.into()); }
        let (code, written) = unsafe { request(3, offset, buf.as_ptr(), len, &self.path) };
        if written > len as usize { return Err(io::ErrorKind::InvalidData.into()); }
        *pos += written as u64;
        match code {
            0 => Ok(written),
            8 if written != 0 => Ok(written),
            _ => Err(fs_error(code)),
        }
    }

    pub fn write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        match bufs.iter().find(|buf| !buf.is_empty()) {
            Some(buf) => self.write(buf),
            None => self.write(&[]),
        }
    }

    pub fn flush(&self) -> io::Result<()> {
        // No userspace buffer; this is not a guarantee of persistence.
        Ok(())
    }

    pub fn seek(&self, how: SeekFrom) -> io::Result<u64> {
        let mut pos = self.position.lock().map_err(|_| io::ErrorKind::Other)?;
        let offset = match how {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::Current(delta) => pos.checked_add_signed(delta),
            SeekFrom::End(delta) => query_attr(&self.path)?.size().checked_add_signed(delta),
        };
        let offset = offset.filter(|offset| *offset <= u64::from(u32::MAX))
            .ok_or(io::ErrorKind::InvalidInput)?;
        *pos = offset;
        Ok(offset)
    }

    pub fn duplicate(&self) -> io::Result<File> {
        unsupported()
    }

    pub fn set_permissions(&self, perm: FilePermissions) -> io::Result<()> {
        let path = self.path.to_str().map_err(|_| io::ErrorKind::InvalidInput)?;
        workspace_output(Path::new(path))?;
        set_workspace_perm(&self.path, perm)
    }

    pub fn set_times(&self, times: FileTimes) -> io::Result<()> {
        set_file_times(&self.path, times)
    }
}

impl DirBuilder {
    pub fn new() -> DirBuilder {
        DirBuilder {}
    }

    pub fn mkdir(&self, p: &Path) -> io::Result<()> {
        let resolved = crate::sys::paths::kolibri_absolute_path(p)?;
        let path = absolute_path(&resolved)?;
        if is_scratch_mount(&path) {
            // The mount is not a writable workspace child. Check existence
            // without calling mkdir so create_dir_all can reuse it.
            return if scratch_mount_attr(&path)?.file_type().is_dir() {
                Err(io::ErrorKind::AlreadyExists.into())
            } else {
                unsupported()
            };
        }
        workspace_output(&resolved)?;
        match query_attr(&path) {
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        // KolibriOS mkdir is idempotent. Only allow this prototype in the
        // disposable compiler RAM disk; not an atomic create guarantee.
        let (code, _) = unsafe { request(9, 0, crate::ptr::null(), 0, &path) };
        if code == 0 { Ok(()) } else { Err(fs_error(code)) }
    }
}

impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("File").field("path", &self.path).finish_non_exhaustive()
    }
}

fn absolute_path(path: &Path) -> io::Result<CString> {
    let path = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    if !path.starts_with('/') { return Err(io::ErrorKind::InvalidInput.into()); }
    CString::new(path).map_err(|_| io::ErrorKind::InvalidInput.into())
}

// Resolve once when opening. The kernel API reopens by name for subsequent
// reads: changing CWD must not redirect an open File or ReadDir, but rename
// and unlink do not have POSIX open-handle semantics.
fn read_path(path: &Path) -> io::Result<CString> {
    absolute_path(&crate::sys::paths::kolibri_absolute_path(path)?)
}

pub fn readdir(p: &Path) -> io::Result<ReadDir> {
    let path = read_path(p)?;
    let mut dir = ReadDir {
        root: Arc::new(p.to_path_buf()), path, page: Box::new([0; DIR_HEADER + DIR_PAGE * DIR_STRIDE]),
        offset: 0, cursor: 0, count: 0, eof: false,
    };
    dir.refill()?;
    Ok(dir)
}

pub fn unlink(p: &Path) -> io::Result<()> {
    let path = absolute_path(&workspace_path(p)?)?;
    if query_attr(&path)?.file_type().is_dir() {
        return Err(io::ErrorKind::IsADirectory.into());
    }
    let (code, _) = unsafe { request(8, 0, crate::ptr::null(), 0, &path) };
    if code == 0 { Ok(()) } else { Err(fs_error(code)) }
}

fn workspace_path(path: &Path) -> io::Result<crate::borrow::Cow<'_, Path>> {
    let path = crate::sys::paths::kolibri_absolute_path(path)?;
    workspace_output(&path)?;
    Ok(path)
}

fn workspace_output(path: &Path) -> io::Result<&str> {
    let path = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let relative = path.strip_prefix("/tmp0/1/").ok_or(io::ErrorKind::Unsupported)?;
    if relative.is_empty() || relative.split('/').any(|p| p.is_empty() || matches!(p, "." | "..")) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(relative)
}

pub fn rename(old: &Path, new: &Path) -> io::Result<()> {
    let old = absolute_path(&workspace_path(old)?)?;
    let new = crate::sys::paths::kolibri_absolute_path(new)?;
    let relative = workspace_output(&new)?;
    let new_path = absolute_path(&new)?;
    // The verified native operation is rename to a new name, not replace.
    match query_attr(&new_path) {
        Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let partition_absolute = CString::new(crate::format!("/{relative}"))
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    let (code, _) = unsafe { request(10, 0, partition_absolute.as_ptr().cast(), 0, &old) };
    if code == 0 { Ok(()) } else { Err(fs_error(code)) }
}

pub fn rename_noreplace(old: &Path, new: &Path) -> io::Result<()> {
    let old = absolute_path(&workspace_path(old)?)?;
    let new = crate::sys::paths::kolibri_absolute_path(new)?;
    let relative = workspace_output(&new)?;
    let path = absolute_path(&new)?;
    let partition_absolute = CString::new(crate::format!("/{relative}"))
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    // The stock scratch volume serializes FAT rename and refuses an occupied
    // target. Query attributes only after failure to classify the error; a
    // preflight exists check cannot implement no-replace.
    let (code, _) = unsafe { request(10, 0, partition_absolute.as_ptr().cast(), 0, &old) };
    if code == 0 { return Ok(()); }
    if code == 10 && query_attr(&path).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Err(fs_error(code))
}

pub fn set_perm(p: &Path, perm: FilePermissions) -> io::Result<()> {
    set_workspace_perm(&absolute_path(&workspace_path(p)?)?, perm)
}

pub fn set_perm_nofollow(p: &Path, perm: FilePermissions) -> io::Result<()> {
    // Symlink permission changes aren't supported. This path is restricted
    // to the scratch volume; check the metadata before updating attributes.
    set_perm(p, perm)
}

fn set_workspace_perm(path: &CString, perm: FilePermissions) -> io::Result<()> {
    let mut record = query_record(path)?;
    if record[0] & 0x48 != 0 {
        return unsupported();
    }
    let previous = record[0];
    record[0] = (previous & !1) | u8::from(perm.readonly());
    if record[0] == previous {
        return Ok(());
    }
    let (code, _) = unsafe { request(6, 0, record.as_ptr(), 0, path) };
    if code == 0 { Ok(()) } else { Err(fs_error(code)) }
}

pub fn set_times(p: &Path, times: FileTimes) -> io::Result<()> {
    set_file_times(&absolute_path(p)?, times)
}

fn set_file_times(path: &CString, times: FileTimes) -> io::Result<()> {
    let accessed = times.accessed.map(encode_set_time).transpose()?;
    let modified = times.modified.map(encode_set_time).transpose()?;
    // Syscall 80.6 replaces the attribute header, not just the requested
    // timestamp. Preserve the exact flags, creation date and all other bytes.
    // Like the experimental File handle, this operation is path-based.
    let mut record = query_record(path)?;
    if record[0] & 0x48 != 0 || (record[0] & 0x10 != 0 && !is_subdirectory(path)) {
        return unsupported();
    }
    if accessed.is_none() && modified.is_none() {
        return Ok(());
    }
    if let Some(accessed) = accessed {
        record[16..24].copy_from_slice(&accessed);
    }
    if let Some(modified) = modified {
        record[24..32].copy_from_slice(&modified);
    }
    let (code, _) = unsafe { request(6, 0, record.as_ptr(), 0, path) };
    if code == 0 { Ok(()) } else { Err(fs_error(code)) }
}

// Timestamp setters are verified for real subdirectories, not the virtual
// filesystem tree or a device's partition root. Do not accept dot components
// that could alias a mount root without filesystem-level canonicalization.
fn is_subdirectory(path: &CString) -> bool {
    let path = path.as_bytes();
    let mut parts = path.split(|&byte| byte == b'/').filter(|part| !part.is_empty());
    let _device = parts.next();
    let _partition = parts.next();
    parts.next().is_some() && path.split(|&byte| byte == b'/').all(|part| part != b"." && part != b"..")
}

pub fn set_times_nofollow(_p: &Path, _times: FileTimes) -> io::Result<()> {
    unsupported()
}

pub fn rmdir(p: &Path) -> io::Result<()> {
    let path = absolute_path(&workspace_path(p)?)?;
    if !query_attr(&path)?.file_type().is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    // KolibriOS rejects deletion of nonempty directories at the syscall.
    let (code, _) = unsafe { request(8, 0, crate::ptr::null(), 0, &path) };
    if code == 0 { Ok(()) } else { Err(fs_error(code)) }
}

pub fn remove_dir_all(path: &Path) -> io::Result<()> {
    // Limit this to the same reserved FAT RAM volume as other mutations.
    // FAT on this volume has no symlink or mount-point traversal. There are
    // no directory handles, so concurrent renames may still stop the walk.
    let root = workspace_path(path)?.into_owned();
    if root.to_str().is_some_and(|p| p.contains('\\')) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    enum Step { Visit(PathBuf), Remove(PathBuf) }
    let mut work = Vec::new();
    work.push(Step::Visit(root));
    while let Some(step) = work.pop() {
        // The root stays at the bottom of the work list until everything
        // below it has been removed. Only missing descendants are ignored.
        let at_root = work.is_empty();
        let result = match step {
            Step::Visit(path) => (|| {
                let ty = query_attr(&absolute_path(&path)?)?.file_type();
                if ty.is_symlink() { return unsupported(); }
                if !ty.is_dir() {
                    return if at_root { Err(io::ErrorKind::NotADirectory.into()) } else { unlink(&path) };
                }
                let entries = readdir(&path)?;
                work.push(Step::Remove(path));
                // Finish listing the directory before deleting any entry:
                // FAT enumeration offsets can shift on removal.
                for entry in entries {
                    let entry = entry?;
                    if entry.file_type()?.is_symlink() { return unsupported(); }
                    work.push(Step::Visit(entry.path()));
                }
                Ok(())
            })(),
            Step::Remove(path) => rmdir(&path),
        };
        match result {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !at_root => {}
            other => other?,
        }
    }
    Ok(())
}

pub fn exists(path: &Path) -> io::Result<bool> {
    match stat(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn readlink(_p: &Path) -> io::Result<PathBuf> {
    unsupported()
}

pub fn symlink(_original: &Path, _link: &Path) -> io::Result<()> {
    unsupported()
}

pub fn link(_src: &Path, _dst: &Path) -> io::Result<()> {
    unsupported()
}

pub fn stat(p: &Path) -> io::Result<FileAttr> {
    let path = read_path(p)?;
    if is_scratch_mount(&path) { scratch_mount_attr(&path) } else { query_attr(&path) }
}

fn is_scratch_mount(path: &CString) -> bool {
    path.to_str().is_ok_and(|p| p.trim_end_matches('/') == "/tmp0/1")
}

fn scratch_mount_attr(path: &CString) -> io::Result<FileAttr> {
    let mut attr = query_attr(path)?;
    if attr.file_type().0 == 0x08 {
        // The stock FAT mount reports a volume label, not a directory bit.
        // Confirm it with a directory operation; do not reinterpret labels
        // or rewrite any raw metadata sent back to the kernel.
        let name = path.to_str().map_err(|_| io::ErrorKind::InvalidInput)?;
        if readdir(Path::new(name)).is_ok() {
            attr.attributes = (attr.attributes & !0x08) | 0x10;
        }
    }
    Ok(attr)
}

fn query_attr(path: &CString) -> io::Result<FileAttr> {
    Ok(FileAttr::parse(&query_record(path)?))
}

fn query_record(path: &CString) -> io::Result<[u8; DIR_STRIDE]> {
    let mut record = [0; DIR_STRIDE];
    let (code, _) = unsafe { request(5, 0, record.as_mut_ptr(), 0, path) };
    if code == 0 { Ok(record) } else { Err(fs_error(code)) }
}

// Use the kernel's directory entries rather than assuming a filesystem's
// case-folding rules or discarding ".." before checking preceding components.
fn named_entry(parent: &Path, name: &crate::ffi::OsStr) -> io::Result<DirEntry> {
    let name = name.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let mut folded = None;
    let mut ambiguous = false;
    for entry in readdir(parent)? {
        let entry = entry?;
        if entry.name == name {
            return Ok(entry);
        }
        if entry.name.to_str().is_some_and(|s| s.eq_ignore_ascii_case(name)) {
            ambiguous |= folded.is_some();
            folded = Some(entry);
        }
    }

    // Only accept a case-folded spelling if the filesystem itself accepts
    // the requested name and returns the same metadata. A DOS short alias
    // with an unrelated spelling or an ambiguous folded name stays unsupported.
    let actual = stat(&parent.join(name))?;
    if let Some(entry) = folded
        && !ambiguous
        && !entry.attr.file_type().is_symlink()
        && !actual.file_type().is_symlink()
        && entry.attr.attributes == actual.attributes
        && entry.attr.size == actual.size
        && entry.attr.times == actual.times
    {
        return Ok(entry);
    }
    unsupported()
}

fn directory(path: &Path, attr: Option<&FileAttr>) -> io::Result<()> {
    match attr {
        Some(attr) if attr.file_type().is_symlink() => unsupported(),
        Some(attr) if attr.file_type().is_dir() => Ok(()),
        // A virtual device node can be enumerable even when its
        // synthetic metadata has no directory bit.
        Some(_) if path.components().count() > 2 => Err(io::ErrorKind::NotADirectory.into()),
        _ => readdir(path).map(|_| ()),
    }
}

fn resolve_existing(path: &Path, allow_final_symlink: bool) -> io::Result<(PathBuf, Option<FileAttr>)> {
    use crate::path::Component;

    let source = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let must_be_dir = source.ends_with('/') || source.ends_with("/.");
    let input = crate::sys::paths::kolibri_absolute_path(path)?;
    let mut output = PathBuf::from("/");
    let mut attr = None;
    for component in input.components() {
        match component {
            Component::RootDir => {}
            Component::CurDir => directory(&output, attr.as_ref())?,
            Component::ParentDir => {
                directory(&output, attr.as_ref())?;
                output.pop();
                attr = None;
            }
            Component::Normal(name) => {
                directory(&output, attr.as_ref())?;
                let entry = named_entry(&output, name)?;
                output.push(entry.name);
                attr = Some(entry.attr);
            }
            Component::Prefix(_) => return unsupported(),
        }
    }
    if must_be_dir {
        directory(&output, attr.as_ref())?;
    }
    if !allow_final_symlink && attr.as_ref().is_some_and(|a| a.file_type().is_symlink()) {
        return unsupported();
    }
    Ok((output, attr))
}

pub fn lstat(p: &Path) -> io::Result<FileAttr> {
    let (path, attr) = resolve_existing(p, true)?;
    match attr {
        Some(attr) => Ok(attr),
        None => stat(&path),
    }
}

pub fn canonicalize(p: &Path) -> io::Result<PathBuf> {
    resolve_existing(p, false).map(|(path, _)| path)
}

pub fn copy(from: &Path, to: &Path) -> io::Result<u64> {
    // Limit this subset to a fresh destination on the compiler's RAM scratch
    // volume. Do not truncate a pre-existing path or a FAT alias.
    let from = workspace_path(from)?;
    let to = workspace_path(to)?;
    if exists(&to)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let mut input = crate::fs::File::open(&from)?;
    let mut output = crate::fs::File::create(&to)?;
    io::copy(&mut input, &mut output)
}
