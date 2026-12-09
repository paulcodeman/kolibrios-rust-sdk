from pathlib import Path
src=Path("source/llvm/lib/TargetParser/Host.cpp")
s=src.read_text()
a="  std::string TargetTripleString = updateTripleOSVersion(LLVM_HOST_TRIPLE);"
b="""#if defined(LLVM_ON_KOLIBRIOS)
  // Kolibri has no supported LLVM OS-version query. The configured host
  // triple already describes the chosen i686 ELF backend for this port.
  std::string TargetTripleString = LLVM_HOST_TRIPLE;
#else
  std::string TargetTripleString = updateTripleOSVersion(LLVM_HOST_TRIPLE);
#endif"""
if b not in s:
    assert s.count(a)==1
    src.write_text(s.replace(a,b))
