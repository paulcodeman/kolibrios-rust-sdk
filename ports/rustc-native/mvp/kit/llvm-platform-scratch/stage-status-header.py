from pathlib import Path
src=Path('llvm-platform-scratch/include/llvm/Support/FileSystem.h')
out=Path('llvm-stage/llvm/include/llvm/Support/FileSystem.h')
s=src.read_text()
a="""  uint32_t FileSizeLow = 0;
  #endif"""
b="""  uint32_t FileSizeLow = 0;
  #elif defined(LLVM_ON_KOLIBRIOS)
  uint64_t KolibriFileSize = 0;
  #endif"""
assert s.count(a)==1
s=s.replace(a,b)
a="  // getters\n  file_type type()"
b="""#if defined(LLVM_ON_KOLIBRIOS)
  basic_file_status(file_type Type, perms Perms, uint64_t Size)
      : KolibriFileSize(Size), Type(Type), Perms(Perms) {}
#endif

  // getters
  file_type type()"""
assert s.count(a)==1
s=s.replace(a,b)
a="    return (uint64_t(FileSizeHigh) << 32) + FileSizeLow;\n  }\n#endif"
b="""    return (uint64_t(FileSizeHigh) << 32) + FileSizeLow;
  }
#elif defined(LLVM_ON_KOLIBRIOS)
  uint64_t getSize() const { return KolibriFileSize; }
#endif"""
assert s.count(a)==1
s=s.replace(a,b)
a="        PathHash(PathHash) {}\n  #endif"
b="""        PathHash(PathHash) {}
  #elif defined(LLVM_ON_KOLIBRIOS)
  file_status(file_type Type, perms Perms, uint64_t Size)
      : basic_file_status(Type, Perms, Size) {}
  #endif"""
assert s.count(a)==1
out.write_text(s.replace(a,b))
