#include "llvm/Support/Process.h"
#include <cstdint>
#include <cstdlib>

namespace {
uint32_t getLE(const unsigned char *p) {
    return uint32_t(p[0])|(uint32_t(p[1])<<8)|(uint32_t(p[2])<<16)|(uint32_t(p[3])<<24);
}
}
llvm::sys::Process::Pid llvm::sys::Process::getProcessId() {
    // Kolibri function 9 with slot -1 fills process_information for self.
    alignas(4) unsigned char record[1024]={};
    uint32_t result=9;
    asm volatile("int $0x40":"+a"(result):"b"(record),"c"(-1):"memory","cc");
    if (result==UINT32_MAX) std::abort();
    auto pid=getLE(record+30);
    if(!pid) std::abort();
    return static_cast<llvm::sys::Process::Pid>(pid);
}
extern "C" char *getenv(const char *) noexcept {
    // The target launch ABI supplies a command-line buffer, not an environ.
    return nullptr;
}

#include <chrono>
unsigned llvm::sys::Process::GetRandomNumber() {
    // Match LLVM's non-ARC4RANDOM fallback class: clock-and-PID-seeded
    // temporary-name generator, not a cryptographic entropy source.
    static uint64_t state=static_cast<uint64_t>(
        std::chrono::steady_clock::now().time_since_epoch().count()) ^
        (uint64_t(getProcessId())<<32);
    uint64_t z=(state+=UINT64_C(0x9e3779b97f4a7c15));
    z=(z^(z>>30))*UINT64_C(0xbf58476d1ce4e5b9);
    z=(z^(z>>27))*UINT64_C(0x94d049bb133111eb);
    return static_cast<unsigned>(z^(z>>31));
}
