from pathlib import Path
src=Path('source/lld/ELF')
p=src/'Config.h'
s=p.read_text()
a='  std::unique_ptr<BitcodeCompiler> lto;'
assert s.count(a)==1
p.write_text(s.replace(a,'''#if defined(LLVM_ON_KOLIBRIOS)
  // Preserve the driver's layout across native ELF archive members.
  static_assert(sizeof(std::unique_ptr<BitcodeCompiler>) == sizeof(void *));
  static_assert(alignof(std::unique_ptr<BitcodeCompiler>) == alignof(void *));
  void *lto = nullptr;
#else
'''+a+'\n#endif'))
p=src/'Driver.cpp'
s=p.read_text()
a='  if (lto)\n    lto->waitForLTOCleanup();'
assert s.count(a)==1
s=s.replace(a,'#if !defined(LLVM_ON_KOLIBRIOS)\n'+a+'\n#endif')
a='void LinkerDriver::compileBitcodeFiles(bool skipLinkedOutput) {'
b='\n}\n\n// The --wrap option'
assert s.count(a)==s.count(b)==1
s=s.replace(a,a+'''
#if defined(LLVM_ON_KOLIBRIOS)
  if (skipLinkedOutput || !ctx.bitcodeFiles.empty())
    ErrAlways(ctx) << "link-time optimization is unsupported for the native KolibriOS linker";
#else
''').replace(b,'\n#endif'+b)
a='''  if (!ctx.bitcodeFiles.empty()) {
    llvm::Triple TT(ctx.bitcodeFiles.front()->obj->getTargetTriple());
    for (auto *s : lto::LTO::getRuntimeLibcallSymbols(TT))
      handleLibcall(ctx, s);
  }'''
assert s.count(a)==1
s=s.replace(a,'''#if defined(LLVM_ON_KOLIBRIOS)
  if (!ctx.bitcodeFiles.empty()) {
    ErrAlways(ctx) << "LLVM bitcode inputs are unsupported for the native KolibriOS linker; use ELF32 objects";
    return;
  }
#else
'''+a+'\n#endif')
p.write_text(s)
