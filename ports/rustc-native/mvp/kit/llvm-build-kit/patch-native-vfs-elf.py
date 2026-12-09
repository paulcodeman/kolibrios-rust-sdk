from pathlib import Path
src=Path('source/llvm')
def edit(path, old, new):
 p=src/path;s=p.read_text()
 if new in s:return
 assert s.count(old)==1,(str(p),s.count(old))
 p.write_text(s.replace(old,new))
edit('lib/Target/X86/MCTargetDesc/X86MCTargetDesc.cpp',
 '    TargetRegistry::RegisterCOFFStreamer(*T, createX86WinCOFFStreamer);',
 '''#if !defined(LLVM_ON_KOLIBRIOS)
    TargetRegistry::RegisterCOFFStreamer(*T, createX86WinCOFFStreamer);
#endif''')
edit('lib/CGData/CodeGenData.cpp','std::once_flag CodeGenData::OnceFlag;','llvm::once_flag CodeGenData::OnceFlag;')
edit('lib/CGData/CodeGenData.cpp','  std::call_once(CodeGenData::OnceFlag,','  llvm::call_once(CodeGenData::OnceFlag,')
edit('include/llvm/CGData/CodeGenData.h','  static std::once_flag OnceFlag;','  static llvm::once_flag OnceFlag;')
p=src/'include/llvm/CGData/CodeGenData.h';s=p.read_text()
if '#include "llvm/Support/Threading.h"' not in s:
 i=s.index('#include ')
 p.write_text(s[:i]+'#include "llvm/Support/Threading.h"\n'+s[i:])
edit('lib/Support/VirtualFileSystem.cpp',
'''Status::Status(const file_status &Status)
    : UID(Status.getUniqueID()), MTime(Status.getLastModificationTime()),
#if defined(LLVM_ON_KOLIBRIOS)
      User(UINT32_MAX), Group(UINT32_MAX),
#else
      User(Status.getUser()), Group(Status.getGroup()),
#endif
      Size(Status.getSize()), Type(Status.type()), Perms(Status.permissions()) {}''',
'''Status::Status(const file_status &Status)
#if defined(LLVM_ON_KOLIBRIOS)
    // The syscall supplies size and type, but no inode, UTC timestamp or
    // ownership. Anonymous stats are distinct virtual identities. A known
    // path gets a stable identity in copyWithNewName().
    : UID(getNextVirtualUniqueID()), MTime(), User(UINT32_MAX), Group(UINT32_MAX),
#else
    : UID(Status.getUniqueID()), MTime(Status.getLastModificationTime()),
      User(Status.getUser()), Group(Status.getGroup()),
#endif
      Size(Status.getSize()), Type(Status.type()), Perms(Status.permissions()) {}''')
edit('lib/Support/VirtualFileSystem.cpp',
'''Status Status::copyWithNewName(const file_status &In, const Twine &NewName) {
  return copyWithNewName(Status(In), NewName);
}''',
'''Status Status::copyWithNewName(const file_status &In, const Twine &NewName) {
#if defined(LLVM_ON_KOLIBRIOS)
  // Process-local lexical path identity, not an inode. Different mount
  // aliases are deliberately not deduplicated. No UTC mtime is available.
  SmallString<256> key;
  NewName.toVector(key);
  if (sys::path::is_absolute(key) || !sys::fs::make_absolute(key)) {
    sys::path::remove_dots(key, true);
    static StringMap<UniqueID> Paths;
    auto it = Paths.find(key);
    if (it == Paths.end())
      it = Paths.try_emplace(key, getNextVirtualUniqueID()).first;
    return Status(NewName, it->second, sys::TimePoint<>(), UINT32_MAX,
                  UINT32_MAX, In.getSize(), In.type(), In.permissions());
  }
#endif
  return copyWithNewName(Status(In), NewName);
}''')
edit('lib/Support/VirtualFileSystem.cpp',
'''    Expected<file_t> FDOrErr = sys::fs::openNativeFileForRead(
        adjustPath(Name, Storage), Flags, &RealName);''',
'''#if defined(LLVM_ON_KOLIBRIOS)
    // Opening a file works without claiming that the kernel supplied a
    // canonical path. Bind the lexical name now before the cwd can change.
    adjustPath(Name, Storage).toVector(RealName);
    if (auto EC = sys::fs::make_absolute(RealName))
      return EC;
    Expected<file_t> FDOrErr = sys::fs::openNativeFileForRead(RealName, Flags);
#else
    Expected<file_t> FDOrErr = sys::fs::openNativeFileForRead(
        adjustPath(Name, Storage), Flags, &RealName);
#endif''')
edit('lib/Support/VirtualFileSystem.cpp',
'''    S = Status::copyWithNewName(RealStatus, S.getName());''',
'''#if defined(LLVM_ON_KOLIBRIOS)
    S = Status::copyWithNewName(Status::copyWithNewName(RealStatus, RealName),
                                S.getName());
#else
    S = Status::copyWithNewName(RealStatus, S.getName());
#endif''')
edit('lib/Support/VirtualFileSystem.cpp',
'''  return Status::copyWithNewName(RealStatus, Path);
}''',
'''#if defined(LLVM_ON_KOLIBRIOS)
  SmallString<256> identity;
  SmallString<256> adjusted;
  adjustPath(Path, adjusted).toVector(identity);
  return Status::copyWithNewName(Status::copyWithNewName(RealStatus, identity), Path);
#else
  return Status::copyWithNewName(RealStatus, Path);
#endif
}''')
edit('lib/MC/MCAsmBackend.cpp',
'''                                    raw_pwrite_stream &DwoOS) const {
  auto TW = createObjectTargetWriter();
  switch (TW->getFormat()) {''',
'''                                    raw_pwrite_stream &DwoOS) const {
  auto TW = createObjectTargetWriter();
#if defined(LLVM_ON_KOLIBRIOS)
  if (TW->getFormat() != Triple::ELF)
    report_fatal_error("only ELF split debug output is supported by this Kolibri build");
  return std::make_unique<ELFObjectWriter>(
      cast<MCELFObjectTargetWriter>(std::move(TW)), OS, DwoOS,
      Endian == llvm::endianness::little);
#else
  switch (TW->getFormat()) {''')
edit('lib/MC/MCAsmBackend.cpp',
'''    report_fatal_error("dwo only supported with COFF, ELF, and Wasm");
  }
}''',
'''    report_fatal_error("dwo only supported with COFF, ELF, and Wasm");
  }
#endif
}''')
