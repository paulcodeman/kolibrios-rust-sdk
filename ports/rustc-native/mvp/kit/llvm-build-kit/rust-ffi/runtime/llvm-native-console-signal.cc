#include "llvm/ADT/StringRef.h"
#include "llvm/Support/Process.h"
#include "llvm/Support/Signals.h"
#include <new>
#include <string>

void *operator new[](std::size_t n) { return ::operator new(n); }
void operator delete[](void *p) noexcept { ::operator delete(p); }
void operator delete[](void *p, std::size_t) noexcept { ::operator delete(p); }

namespace llvm::sys {
// Debug-board output is text only. It doesn't process ANSI escape sequences.
bool Process::ColorNeedsFlush() { return false; }
const char *Process::OutputBold(bool) { return ""; }
const char *Process::OutputColor(char, bool, bool) { return ""; }
const char *Process::OutputReverse() { return ""; }
const char *Process::ResetColor() { return ""; }

// Native executable mode does not expose POSIX asynchronous signal handlers.
// Report registration as unsupported; no registrations can require cleanup.
// LLVM ToolOutputFile still removes unsuccessful output in its normal destructor.
bool RemoveFileOnSignal(StringRef, std::string *error) {
  if (error) *error = "Asynchronous signal cleanup is unavailable on KolibriOS";
  return true;
}
void DontRemoveFileOnSignal(StringRef) {}
void RunInterruptHandlers() {}
// KolibriOS does not show host crash dialogs. Match LLVM's Unix hook.
void DisableSystemDialogsOnCrash() {}
} // namespace llvm::sys
