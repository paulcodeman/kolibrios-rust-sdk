#include "llvm/ADT/SmallVector.h"
#include "llvm/ADT/Twine.h"
#include "llvm/Support/FileSystem.h"
#include "llvm/Support/Process.h"
#include <new>
#include <cstdlib>

std::optional<std::string> llvm::sys::Process::GetEnv(llvm::StringRef) {
  // Native launch supplies no environment table.
  return std::nullopt;
}
void llvm::sys::fs::expand_tilde(const llvm::Twine &path,
                                 llvm::SmallVectorImpl<char> &dest) {
  // No home directory; preserve a literal "~" like upstream without HOME.
  dest.clear();
  path.toVector(dest);
}

namespace {
std::new_handler NativeNewHandler = nullptr;
}
std::new_handler std::set_new_handler(std::new_handler handler) noexcept {
  return __atomic_exchange_n(&NativeNewHandler, handler, __ATOMIC_ACQ_REL);
}
std::new_handler std::get_new_handler() noexcept {
  return __atomic_load_n(&NativeNewHandler, __ATOMIC_ACQUIRE);
}
