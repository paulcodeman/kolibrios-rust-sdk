from pathlib import Path
src=Path('source')
def edit(path,*pairs):
    p=src/path;s=p.read_text()
    for a,b in pairs:
        assert s.count(a)==1,(p,a)
        s=s.replace(a,b)
    p.write_text(s)
edit('llvm/lib/Support/RandomNumberGenerator.cpp',(
    'std::error_code llvm::getRandomBytes(void *Buffer, size_t Size) {\n#ifdef _WIN32',
    '''std::error_code llvm::getRandomBytes(void *Buffer, size_t Size) {
#if defined(LLVM_ON_KOLIBRIOS)
  // No cryptographic RNG or /dev/urandom equivalent in this host runtime.
  return Size ? std::make_error_code(std::errc::operation_not_supported)
              : std::error_code();
#elif defined(_WIN32)'''))
edit('llvm/lib/Support/Process.cpp',(
    '[[noreturn]] void Process::Exit(int RetCode, bool NoCleanup) {\n  if (CrashRecoveryContext *CRC = CrashRecoveryContext::GetCurrent())\n    CRC->HandleExit(RetCode);',
    '''#if defined(LLVM_ON_KOLIBRIOS)
[[noreturn]] void Process::ExitNoCleanup(int) {
  asm volatile("int $0x40" : : "a"(-1) : "memory", "cc");
  __builtin_trap();
}
#endif

[[noreturn]] void Process::Exit(int RetCode, bool NoCleanup) {
#if !defined(LLVM_ON_KOLIBRIOS)
  if (CrashRecoveryContext *CRC = CrashRecoveryContext::GetCurrent())
    CRC->HandleExit(RetCode);
#endif'''))
edit('llvm/include/llvm/Support/Parallel.h',(
    '  mutable std::mutex Mutex;\n  mutable std::condition_variable Cond;',
    '''#if defined(LLVM_ON_KOLIBRIOS)
  // Retain the ABI layout of already-built archive members; the serial
  // dispatcher has no waiting threads and constructs neither native object.
  alignas(std::mutex) unsigned char UnusedMutex[sizeof(std::mutex)]{};
  alignas(std::condition_variable)
      unsigned char UnusedCondition[sizeof(std::condition_variable)]{};
#else
  mutable std::mutex Mutex;
  mutable std::condition_variable Cond;
#endif'''),(
    '  void dec() {\n    std::lock_guard<std::mutex> lock(Mutex);',
    '''  void dec() {
#if defined(LLVM_ON_KOLIBRIOS)
    if (Count.fetch_sub(1, std::memory_order_acq_rel) == 0)
      std::abort();
#else
    std::lock_guard<std::mutex> lock(Mutex);'''),(
    '      Cond.notify_all();\n  }',
    '      Cond.notify_all();\n#endif\n  }'),(
    '  void sync() const {\n    std::unique_lock<std::mutex> lock(Mutex);\n    Cond.wait(lock, [&] { return Count.load(std::memory_order_relaxed) == 0; });\n  }',
    '''  void sync() const {
#if defined(LLVM_ON_KOLIBRIOS)
    if (Count.load(std::memory_order_acquire) != 0)
      std::abort(); // Waiting would deadlock in a single-threaded tool.
#else
    std::unique_lock<std::mutex> lock(Mutex);
    Cond.wait(lock, [&] { return Count.load(std::memory_order_relaxed) == 0; });
#endif
  }'''))
edit('llvm/lib/Support/FileOutputBuffer.cpp',(
    '  if (Path == "-")\n    return createInMemoryBuffer("-", Size, /*Mode=*/0);',
    '''  if (Path == "-")
    return createInMemoryBuffer("-", Size, /*Mode=*/0);
#if defined(LLVM_ON_KOLIBRIOS)
  return errorCodeToError(std::make_error_code(std::errc::operation_not_supported));
#else'''),(
    '    return createInMemoryBuffer(Path, Size, Mode);\n  }\n}',
    '    return createInMemoryBuffer(Path, Size, Mode);\n  }\n#endif\n}'))
edit('lld/include/lld/Common/Memory.h',(
    'getSpecificAllocSingletonThreadLocal() {\n#if defined(__MINGW32__)',
    '''getSpecificAllocSingletonThreadLocal() {
#if defined(LLVM_ON_KOLIBRIOS)
  // No shared access from worker threads on this host. Use the existing
  // context-owned arena, so it is freed after each call to the linker.
  return getSpecificAllocSingleton<T>();
#elif defined(__MINGW32__)'''))
edit('lld/ELF/ScriptLexer.cpp',(
    '  if (ctx.arg.sysroot == "")',
    '''#if defined(LLVM_ON_KOLIBRIOS)
  // The driver explicitly rejects --sysroot on this host.
  (void)ctx;
#else
  if (ctx.arg.sysroot == "")'''),(
    '    isUnderSysroot = true;\n    return;\n  }\n}',
    '    isUnderSysroot = true;\n    return;\n  }\n#endif\n}'))
edit('lld/ELF/Driver.cpp',(
    '  ctx.arg.sysroot = args.getLastArgValue(OPT_sysroot);',
    '''  ctx.arg.sysroot = args.getLastArgValue(OPT_sysroot);
#if defined(LLVM_ON_KOLIBRIOS)
  if (!ctx.arg.sysroot.empty())
    ErrAlways(ctx) << "--sysroot is not supported by the native KolibriOS linker";
#endif'''))
edit('lld/ELF/Writer.cpp',(
    '      std::mt19937 g(seed ? seed : std::random_device()());',
    '''#if defined(LLVM_ON_KOLIBRIOS)
      if (!seed) {
        Err(ctx) << "native KolibriOS --shuffle-sections needs an explicit nonzero seed";
        return;
      }
      std::mt19937 g(seed);
#else
      std::mt19937 g(seed ? seed : std::random_device()());
#endif'''))
