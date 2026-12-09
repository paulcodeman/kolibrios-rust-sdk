#include "llvm/Support/Process.h"
extern "C" size_t kos_live_heap_bytes(void);
size_t llvm::sys::Process::GetMallocUsage() { return kos_live_heap_bytes(); }
