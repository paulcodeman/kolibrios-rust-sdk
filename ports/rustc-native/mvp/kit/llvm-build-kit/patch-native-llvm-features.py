from pathlib import Path
src=Path('source/llvm')
def edit(path, old, new):
 p=src/path
 s=p.read_text()
 if new in s: return
 assert s.count(old)==1,(str(p),s.count(old))
 p.write_text(s.replace(old,new))
edit('lib/Support/PrettyStackTrace.cpp','    sys::Watchdog W(5);','''#if !defined(LLVM_ON_KOLIBRIOS)
    sys::Watchdog W(5);
#endif''')
edit('lib/IR/LegacyPassManager.cpp',
 '''  dbgs() << "[" << std::chrono::system_clock::now() << "] " << (void *)this
         << std::string(getDepth() * 2 + 1, ' ');''',
 '''#if defined(LLVM_ON_KOLIBRIOS)
  // The target provides monotonic uptime, not a configured UTC clock.
  dbgs() << "[uptime " << std::chrono::duration_cast<std::chrono::milliseconds>(
      std::chrono::steady_clock::now().time_since_epoch()).count() << "ms] ";
  dbgs() << (void *)this << std::string(getDepth() * 2 + 1, ' ');
#else
  dbgs() << "[" << std::chrono::system_clock::now() << "] " << (void *)this
         << std::string(getDepth() * 2 + 1, ' ');
#endif''')
edit('lib/MC/MCParser/AsmParser.cpp',
 '''    std::ostringstream MaxNestingDepthError;
    MaxNestingDepthError << "macros cannot be nested more than "
                         << MaxNestingDepth << " levels deep."
                         << " Use -asm-macro-max-nesting-depth to increase "
                            "this limit.";
    return TokError(MaxNestingDepthError.str());''',
 '''    std::string MaxNestingDepthError;
    raw_string_ostream OS(MaxNestingDepthError);
    OS << "macros cannot be nested more than "
       << MaxNestingDepth << " levels deep."
       << " Use -asm-macro-max-nesting-depth to increase this limit.";
    return TokError(OS.str());''')
edit('lib/Support/Unix/DynamicLibrary.inc',
 '#if defined(HAVE_DLOPEN)\n#include <dlfcn.h>',
 '#if defined(HAVE_DLOPEN) && !defined(LLVM_ON_KOLIBRIOS)\n#include <dlfcn.h>')
edit('lib/Support/Unix/DynamicLibrary.inc','#if defined(__GLIBC__)','#if defined(__GLIBC__) && !defined(LLVM_ON_KOLIBRIOS)')
edit('lib/Support/Timer.cpp','  std::once_flag InitDeferredFlag;','  llvm::once_flag InitDeferredFlag;')
edit('lib/Support/Timer.cpp','    std::call_once(InitDeferredFlag,','    llvm::call_once(InitDeferredFlag,')
edit('include/llvm/CGData/StableFunctionMap.h','    std::once_flag LazyLoadFlag;','    llvm::once_flag LazyLoadFlag;')
pth=src/'include/llvm/CGData/StableFunctionMap.h'
text=pth.read_text()
if '#include "llvm/Support/Threading.h"' not in text:
 first=text.index('#include ')
 pth.write_text(text[:first]+'#include "llvm/Support/Threading.h"\n'+text[first:])
edit('lib/CGData/StableFunctionMap.cpp','  std::call_once(Storage.LazyLoadFlag,','  llvm::call_once(Storage.LazyLoadFlag,')
edit('lib/MC/MCAsmBackend.cpp','''  switch (TW->getFormat()) {
  case Triple::MachO:''','''#if defined(LLVM_ON_KOLIBRIOS)
  if (TW->getFormat() != Triple::ELF)
    report_fatal_error("only ELF object output is supported by this Kolibri build");
  return std::make_unique<ELFObjectWriter>(
      cast<MCELFObjectTargetWriter>(std::move(TW)), OS, IsLE);
#else
  switch (TW->getFormat()) {
  case Triple::MachO:''')
edit('lib/MC/MCAsmBackend.cpp','''    llvm_unreachable("unexpected object format");
  }
}''','''    llvm_unreachable("unexpected object format");
  }
#endif
}''')
edit('lib/MC/TargetRegistry.cpp','''  MCStreamer *S = nullptr;
  switch (T.getObjectFormat()) {''','''  MCStreamer *S = nullptr;
#if defined(LLVM_ON_KOLIBRIOS)
  if (T.getObjectFormat() != Triple::ELF)
    report_fatal_error("only ELF object output is supported by this Kolibri build");
  if (ELFStreamerCtorFn)
    S = ELFStreamerCtorFn(T, Ctx, std::move(TAB), std::move(OW),
                          std::move(Emitter));
  else
    S = createELFStreamer(Ctx, std::move(TAB), std::move(OW),
                          std::move(Emitter));
#else
  switch (T.getObjectFormat()) {''')
edit('lib/MC/TargetRegistry.cpp','''  if (ObjectTargetStreamerCtorFn)
    ObjectTargetStreamerCtorFn(*S, STI);''','''#endif
  if (ObjectTargetStreamerCtorFn)
    ObjectTargetStreamerCtorFn(*S, STI);''')
