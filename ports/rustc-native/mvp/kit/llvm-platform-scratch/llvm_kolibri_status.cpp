#include "llvm/Support/FileSystem.h"
#include "kos_status_path.h"
#include <cstring>

#ifndef LLVM_ON_KOLIBRIOS
#error This adapter must only be built for KolibriOS
#endif
#if LLVM_ENABLE_IO_SANDBOX
#error KolibriOS status does not support LLVM IO sandbox
#endif

namespace llvm::sys::fs {
std::error_code status(const Twine &path, file_status &result, bool follow) {
    SmallString<128> storage;
    const StringRef name = path.toNullTerminatedStringRef(storage);
    if (name.empty() || std::memchr(name.data(), 0, name.size()))
        return std::make_error_code(std::errc::invalid_argument);
    kos_path_status payload{};
    switch (kos_stat_path(name.data(), &payload)) {
    case 0: break;
    case 2: return std::make_error_code(std::errc::operation_not_supported);
    case 5: return std::make_error_code(std::errc::no_such_file_or_directory);
    case 7: return std::make_error_code(std::errc::bad_address);
    case 8: return std::make_error_code(std::errc::no_space_on_device);
    case 10: return std::make_error_code(std::errc::permission_denied);
    default: return std::make_error_code(std::errc::io_error);
    }
    const auto flags = payload.attributes;
    if ((flags & 0x40) && follow)
        return std::make_error_code(std::errc::operation_not_supported);
    const auto type = (flags & 0x40) ? file_type::symlink_file :
        (flags & 0x10) ? file_type::directory_file :
        (flags & 8) ? file_type::type_unknown : file_type::regular_file;
    // Do not infer Unix permissions or file identity from FAT attributes.
    result = file_status(type, perms_not_known, payload.size);
    return {};
}
} // namespace llvm::sys::fs
