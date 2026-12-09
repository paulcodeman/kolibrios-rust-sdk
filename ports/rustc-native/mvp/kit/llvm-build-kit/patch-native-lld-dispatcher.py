from pathlib import Path
src=Path('source/lld/Common')
def apply(path,pairs):
    p=src/path
    s=p.read_text()
    for a,b in pairs:
        assert s.count(a)==1,(p,a)
        s=s.replace(a,b)
    p.write_text(s)
apply('DriverDispatcher.cpp', [
 ('                    llvm::ArrayRef<DriverDef> drivers) {\n  int r = 0;', '''                    llvm::ArrayRef<DriverDef> drivers) {
#if defined(LLVM_ON_KOLIBRIOS)
  // Kolibri has no signal recovery. This dedicated linker process will exit
  // on a fatal error, while normal diagnostics return an explicit status.
  return {unsafeLldMain(args, stdoutOS, stderrOS, drivers, /*exitEarly=*/false),
          /*canRunAgain=*/true};
#else
  int r = 0;'''),
 ('  return {r, /*canRunAgain=*/true};\n}', '  return {r, /*canRunAgain=*/true};\n#endif\n}'),
])
apply('ErrorHandler.cpp', [
 ('  CrashRecoveryContext::throwIfCrash(val);', '#if !defined(LLVM_ON_KOLIBRIOS)\n  CrashRecoveryContext::throwIfCrash(val);\n#endif'),
 ('  if (!CrashRecoveryContext::GetCurrent())\n    llvm_shutdown();', '#if !defined(LLVM_ON_KOLIBRIOS)\n  if (!CrashRecoveryContext::GetCurrent())\n    llvm_shutdown();\n#endif'),
 ('std::string ErrorHandler::getLocation(const Twine &msg) {\n  if (!vsDiagnostics)', '''std::string ErrorHandler::getLocation(const Twine &msg) {
#if defined(LLVM_ON_KOLIBRIOS)
  return std::string(logName);
#else
  if (!vsDiagnostics)'''),
 ('  return std::string(logName);\n}\n\nvoid ErrorHandler::reportDiagnostic', '  return std::string(logName);\n#endif\n}\n\nvoid ErrorHandler::reportDiagnostic'),
 ('  // this particular error is printed out as two errors.\n  if (vsDiagnostics)', '  // this particular error is printed out as two errors.\n#if !defined(LLVM_ON_KOLIBRIOS)\n  if (vsDiagnostics)'),
 ('\n  bool exit = false;\n', '\n#endif\n  bool exit = false;\n'),
])
