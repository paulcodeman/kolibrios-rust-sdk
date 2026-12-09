#include <chrono>
#include <cstdint>
std::chrono::steady_clock::time_point std::chrono::steady_clock::now() noexcept {
    uint32_t lo=26,hi;
    asm volatile("int $0x40":"+a"(lo),"=d"(hi):"b"(10):"memory","cc");
    const auto ticks=uint64_t(lo)|(uint64_t(hi)<<32);
    return time_point(duration(static_cast<duration::rep>(ticks)));
}
