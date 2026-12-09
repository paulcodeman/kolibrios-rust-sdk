#include "llvm/Support/Memory.h"
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <new>
#include <system_error>

using llvm::sys::Memory;
using llvm::sys::MemoryBlock;
namespace { constexpr std::size_t Page=4096; }
MemoryBlock Memory::allocateMappedMemory(std::size_t n,const MemoryBlock *const,
                                         unsigned flags,std::error_code &error) {
    error.clear();
    if (!n) return {};
    if ((flags & MF_RWE_MASK)!=(MF_READ|MF_WRITE) ||
        (flags & ~(MF_RWE_MASK|MF_HUGE_HINT))) {
        error=std::make_error_code(std::errc::operation_not_supported);
        return {};
    }
    if (n>SIZE_MAX-(Page-1)) {
        error=std::make_error_code(std::errc::value_too_large);
        return {};
    }
    const std::size_t rounded=(n+Page-1)&~(Page-1);
    // Neither exotic protection nor executable memory is offered. LLD only
    // needs ordinary, page-aligned anonymous RW bytes for its output buffer.
    void *p=::operator new(rounded,std::align_val_t(Page),std::nothrow);
    if(!p) {
        error=std::make_error_code(std::errc::not_enough_memory);
        return {};
    }
    std::memset(p,0,rounded);
    MemoryBlock b(p,rounded);
    b.Flags=MF_READ|MF_WRITE;
    return b;
}
std::error_code Memory::releaseMappedMemory(MemoryBlock &b) {
    if (b.base()) ::operator delete(b.base(),std::align_val_t(Page));
    b=MemoryBlock();
    return {};
}
std::error_code Memory::protectMappedMemory(const MemoryBlock &b,unsigned flags) {
    if(!b.base()) return std::make_error_code(std::errc::invalid_argument);
    if(flags==b.Flags) return {};
    return std::make_error_code(std::errc::operation_not_supported);
}
