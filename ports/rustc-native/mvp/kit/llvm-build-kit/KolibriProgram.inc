#include "llvm/Support/FileSystem.h"
#include "llvm/Support/Path.h"

llvm::sys::ProcessInfo::ProcessInfo()
    : Pid(InvalidPid), Process(0), ReturnCode(-1) {}

static bool Execute(ProcessInfo &PI, StringRef, ArrayRef<StringRef>,
                    std::optional<ArrayRef<StringRef>>,
                    ArrayRef<std::optional<StringRef>>, unsigned,
                    std::string *message, BitVector *, bool) {
  PI = ProcessInfo();
  if (message)
    *message = "This Kolibri compiler runtime does not support child processes";
  return false;
}

ProcessInfo llvm::sys::Wait(const ProcessInfo &, std::optional<unsigned>,
                           std::string *message, std::optional<ProcessStatistics> *statistics,
                           bool) {
  if (message)
    *message = "No waitable child process in this Kolibri compiler runtime";
  if (statistics)
    statistics->reset();
  return ProcessInfo();
}

llvm::ErrorOr<std::string>
llvm::sys::findProgramByName(StringRef name, ArrayRef<StringRef> paths) {
  if (name.empty() || name.contains('\0'))
    return std::make_error_code(std::errc::invalid_argument);
  if (name.contains('/'))
    return name.str();
  // Kolibri has no inherited PATH. Honor paths explicitly supplied by caller.
  for (StringRef directory : paths) {
    SmallString<256> candidate(directory);
    sys::path::append(candidate, name);
    if (!sys::fs::access(candidate, sys::fs::AccessMode::Execute))
      return candidate.str().str();
  }
  return std::make_error_code(std::errc::no_such_file_or_directory);
}
