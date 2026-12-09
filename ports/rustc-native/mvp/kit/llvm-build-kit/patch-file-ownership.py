from pathlib import Path
p=Path("source/llvm/lib/Support/FileUtilities.cpp")
s=p.read_text()
a="#ifndef _WIN32\n    // Keep ownership if llvm-objcopy is called under root."
b="#if defined(LLVM_ON_UNIX)\n    // Keep ownership if llvm-objcopy is called under root."
if b not in s:
    assert s.count(a)==1
    p.write_text(s.replace(a,b))

# VFS carries legacy numeric owner fields even when no native user/group
# mapping exists. Use an explicit unknown marker in the adapter, never uid 0.
p=Path("source/llvm/lib/Support/VirtualFileSystem.cpp")
s=p.read_text()
a="""      User(Status.getUser()), Group(Status.getGroup()), Size(Status.getSize()),
      Type(Status.type()), Perms(Status.permissions()) {}"""
b="""#if defined(LLVM_ON_KOLIBRIOS)
      User(UINT32_MAX), Group(UINT32_MAX),
#else
      User(Status.getUser()), Group(Status.getGroup()),
#endif
      Size(Status.getSize()), Type(Status.type()), Perms(Status.permissions()) {}"""
if b not in s:
    assert s.count(a)==1
    s=s.replace(a,b)
a="""Status Status::copyWithNewName(const file_status &In, const Twine &NewName) {
  return Status(NewName, In.getUniqueID(), In.getLastModificationTime(),
                In.getUser(), In.getGroup(), In.getSize(), In.type(),
                In.permissions());
}"""
b="""Status Status::copyWithNewName(const file_status &In, const Twine &NewName) {
  return copyWithNewName(Status(In), NewName);
}"""
if b not in s:
    assert s.count(a)==1
    s=s.replace(a,b)
p.write_text(s)
