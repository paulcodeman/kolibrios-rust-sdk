from pathlib import Path
src=Path("source/llvm/lib/Object/ArchiveWriter.cpp")
s=src.read_text()
a="""                                                     bool Deterministic) {
  sys::fs::file_status Status;
  auto FDOrErr = sys::fs::openNativeFileForRead(FileName);"""
b="""                                                     bool Deterministic) {
#if defined(LLVM_ON_KOLIBRIOS)
  // Deterministic archives don't depend on Unix owners or absent timestamps.
  // Don't invent native metadata for an explicit nondeterministic request.
  if (!Deterministic)
    return errorCodeToError(std::make_error_code(std::errc::operation_not_supported));
#endif
  sys::fs::file_status Status;
  auto FDOrErr = sys::fs::openNativeFileForRead(FileName);"""
if b not in s:
    assert s.count(a)==1
    s=s.replace(a,b)
a="""  if (!Deterministic) {
    M.ModTime = std::chrono::time_point_cast<std::chrono::seconds>(
        Status.getLastModificationTime());
    M.UID = Status.getUser();
    M.GID = Status.getGroup();
    M.Perms = Status.permissions();
  }"""
b="""#if !defined(LLVM_ON_KOLIBRIOS)
"""+a+"""
#endif"""
if b not in s:
    assert s.count(a)==1
    s=s.replace(a,b)
src.write_text(s)
