#define _LARGEFILE64_SOURCE
#include "llvm/Support/FileSystem.h"
#include "llvm/Support/Process.h"
#include "llvm/Support/Program.h"
#include "kos_status_path.h"
#include <cerrno>
#include <cstdint>
#include <cstring>
#include <sys/stat.h>
#include <unistd.h>

namespace {
struct Descriptor {
    char path[512];
    uint32_t offset;
    bool writable;
};
constexpr int FirstFile=3, FileCount=32;
Descriptor descriptors[FileCount];
bool console[3]={false,true,true};
Descriptor *lookup(int fd) {
    if(fd<FirstFile || fd>=FirstFile+FileCount) return nullptr;
    auto &d=descriptors[fd-FirstFile];
    return d.path[0]? &d : nullptr;
}
bool consoleOpen(int fd) {return fd==1?console[1]:fd==2?console[2]:false;}
int errorFrom(unsigned n) {
    switch(n) {
    case 2: return ENOTSUP;
    case 5: return ENOENT;
    case 7: return EFAULT;
    case 8: return ENOSPC;
    case 10: return EACCES;
    default: return EIO;
    }
}
std::error_code ec(int x) {return std::error_code(x,std::generic_category());}
unsigned packet(unsigned op,uint32_t offset,uint32_t length,const void *buf,
                const char *path,uint32_t &count) {
    struct request { uint32_t op,lo,hi,size; const void *buf; uint32_t encoding; const char *path; };
    static_assert(sizeof(request)==28);
    request p={op,offset,0,length,buf,3,path};
    uint32_t eax=80,ebx=reinterpret_cast<uint32_t>(&p);
    asm volatile("int $0x40":"+a"(eax),"+b"(ebx)::"memory","cc");
    count=ebx;
    return eax;
}
}
extern "C" int kos_console_open(int fd) {return consoleOpen(fd);}
extern "C" __PTRDIFF_TYPE__ kos_write_file(int fd,const void *data,size_t count) {
    auto *d=lookup(fd);
    if(!d || !d->writable) {errno=EBADF;return -1;}
    if(!count) return 0;
    if(!data) {errno=EFAULT;return -1;}
    if(count>static_cast<size_t>(__PTRDIFF_MAX__) || count>UINT32_MAX-d->offset) {
        errno=EFBIG;return -1;
    }
    uint32_t actual;
    unsigned ret=packet(3,d->offset,count,data,d->path,actual);
    if(actual>count) {errno=EIO;return -1;}
    if(ret && !(ret==8 && actual)) {errno=errorFrom(ret);return -1;}
    d->offset+=actual;
    return actual;
}
namespace {
ssize_t readAt(Descriptor *d,void *buf,size_t count,uint32_t offset) {
    if(!d || d->writable) {errno=EBADF;return -1;}
    if(!count) return 0;
    if(!buf) {errno=EFAULT;return -1;}
    if(count>static_cast<size_t>(__PTRDIFF_MAX__)) {errno=EINVAL;return -1;}
    // Kolibri file offsets in this adapter are 32-bit. Read a partial
    // request rather than wrapping if the caller overshoots that bound.
    uint32_t limit=UINT32_MAX-offset;
    if(count>limit) count=limit;
    if(!count) return 0;
    uint32_t n=0;
    auto r=packet(0,offset,count,buf,d->path,n);
    if(r && r!=6) {errno=errorFrom(r);return -1;}
    if(n>count) {errno=EIO;return -1;}
    return n;
}
}
extern "C" ssize_t read(int fd,void *buf,size_t count) {
    auto *d=lookup(fd);
    if(!d) {errno=EBADF;return -1;}
    auto n=readAt(d,buf,count,d->offset);
    if(n>0) d->offset+=static_cast<uint32_t>(n);
    return n;
}
extern "C" ssize_t pread64(int fd,void *buf,size_t count,off64_t offset) {
    if(offset<0 || static_cast<uint64_t>(offset)>UINT32_MAX) {errno=EINVAL;return -1;}
    return readAt(lookup(fd),buf,count,static_cast<uint32_t>(offset));
}
extern "C" int close(int fd) {
    auto r=llvm::sys::Process::SafelyCloseFileDescriptor(fd);
    if(!r) return 0;
    errno=r.value();
    return -1;
}
extern "C" int fstat64(int fd,struct stat64 *out) noexcept {
    if(!out) {errno=EFAULT;return -1;}
    if(consoleOpen(fd)) {std::memset(out,0,sizeof *out);out->st_mode=S_IFCHR;return 0;}
    const auto *d=lookup(fd);
    if(!d) {errno=EBADF;return -1;}
    kos_path_status payload;
    const auto result=kos_stat_path(d->path,&payload);
    if(result) {errno=errorFrom(result);return -1;}
    std::memset(out,0,sizeof *out);
    out->st_mode=(payload.attributes&0x10)?S_IFDIR:S_IFREG;
    out->st_size=payload.size;
    return 0;
}
extern "C" off64_t lseek64(int fd,off64_t amount,int whence) noexcept {
    auto *d=lookup(fd);
    if(!d) {errno=consoleOpen(fd)?ESPIPE:EBADF;return -1;}
    off64_t base=0;
    if(whence==SEEK_CUR) base=d->offset;
    else if(whence==SEEK_END) {
        struct stat64 st;
        if(fstat64(fd,&st)) return -1;
        base=st.st_size;
    } else if(whence!=SEEK_SET) {errno=EINVAL;return -1;}
    if(base<0 || base>UINT32_MAX || amount < -base || amount > UINT32_MAX-base) {
        errno=EINVAL;return -1;
    }
    d->offset=static_cast<uint32_t>(base+amount);
    return d->offset;
}
namespace llvm::sys {
bool Process::FileDescriptorIsDisplayed(int fd) {return consoleOpen(fd);}
bool Process::FileDescriptorHasColors(int) {return false;}
std::error_code ChangeStdoutMode(fs::OpenFlags flags) {
    if(!consoleOpen(1)) return ec(EBADF);
    if(flags&~(fs::OF_TextWithCRLF)) return ec(ENOTSUP);
    return {}; // Native debug stream does not translate bytes.
}
std::error_code Process::SafelyCloseFileDescriptor(int fd) {
    if(consoleOpen(fd)) {console[fd]=false;return {};}
    if(auto *d=lookup(fd)) {d->path[0]=0;return {};}
    return ec(EBADF);
}
}
namespace llvm::sys::fs {
std::error_code status(int fd,file_status &out) {
    if(consoleOpen(fd)) {out=file_status(file_type::character_file,perms_not_known,0);return {};}
    auto *d=lookup(fd);
    if(!d) return ec(EBADF);
    return status(Twine(d->path),out);
}
std::error_code openFile(const Twine &tw,int &fd,CreationDisposition disposition,FileAccess access,OpenFlags flags,unsigned) {
    fd=-1;
    SmallString<128> tmp;
    auto path=tw.toNullTerminatedStringRef(tmp);
    if(path.empty() || path.size()>=sizeof(descriptors[0].path) ||
       std::memchr(path.data(),0,path.size())) return ec(EINVAL);
    char absolute[sizeof(descriptors[0].path)];
    if(!path.starts_with("/")) {
        uint32_t length=30;
        asm volatile("int $0x40":"+a"(length):"b"(5),"c"(absolute),"d"(sizeof absolute),"S"(3):"memory","cc");
        if(length<2 || length>=sizeof absolute || absolute[0]!='/' || absolute[length-1])
            return ec(EIO);
        size_t used=length-1;
        if(absolute[used-1]!='/') {
            if(used==sizeof absolute-1) return ec(ENAMETOOLONG);
            absolute[used++]='/';
        }
        if(path.size()>=sizeof absolute-used) return ec(ENAMETOOLONG);
        std::memcpy(absolute+used,path.data(),path.size()+1);
        path=StringRef(absolute,used+path.size());
    }
    if((flags & ~OF_TextWithCRLF) || (access!=FA_Read && access!=FA_Write) ||
       (disposition!=CD_OpenExisting && disposition!=CD_CreateAlways)) return ec(ENOTSUP);
    if(disposition==CD_CreateAlways && access!=FA_Write) return ec(EACCES);
    unsigned slot=0;
    while(slot<FileCount && descriptors[slot].path[0]) ++slot;
    if(slot==FileCount) return ec(EMFILE);
    if(disposition==CD_OpenExisting) {
        file_status st;
        if(auto failure=status(path,st)) return failure;
        if(st.type()!=file_type::regular_file) return ec(EISDIR);
    } else {
        const unsigned char empty=0;
        uint32_t actual;
        unsigned ret=packet(2,0,0,&empty,path.data(),actual);
        if(ret) return ec(errorFrom(ret));
        if(actual) return ec(EIO);
    }
    auto &d=descriptors[slot];
    std::memcpy(d.path,path.data(),path.size()+1);
    d.offset=0;
    d.writable=access==FA_Write;
    fd=static_cast<int>(slot)+FirstFile;
    return {};
}
}

namespace llvm::sys::fs {
const file_t kInvalidFile = -1;
Expected<file_t> openNativeFile(const Twine &name, CreationDisposition disposition,
                                FileAccess access, OpenFlags flags, unsigned mode) {
    int fd=-1;
    if(auto error=openFile(name,fd,disposition,access,flags,mode))
        return errorCodeToError(error);
    return fd;
}
std::error_code openFileForRead(const Twine &name,int &fd,OpenFlags flags,
                               SmallVectorImpl<char> *realPath) {
    fd=-1;
    // Kolibri can resolve a path but currently does not expose a canonical
    // VFS path (including mount aliases) by file descriptor.
    if(realPath) return ec(ENOTSUP);
    return openFile(name,fd,CD_OpenExisting,FA_Read,flags,0);
}
Expected<file_t> openNativeFileForRead(const Twine &name,OpenFlags flags,
                                      SmallVectorImpl<char> *realPath) {
    int fd=-1;
    if(auto error=openFileForRead(name,fd,flags,realPath))
        return errorCodeToError(error);
    return fd;
}
std::error_code closeFile(file_t &fd) {
    auto before=fd;
    fd=kInvalidFile;
    return Process::SafelyCloseFileDescriptor(before);
}
Expected<size_t> readNativeFile(file_t fd,MutableArrayRef<char> buf) {
    const auto n=::read(fd,buf.data(),buf.size());
    if(n<0) return errorCodeToError(ec(errno));
    return static_cast<size_t>(n);
}
Expected<size_t> readNativeFileSlice(file_t fd,MutableArrayRef<char> buf,uint64_t offset) {
    if(offset>UINT32_MAX)
        return errorCodeToError(ec(EINVAL));
    const auto n=::pread64(fd,buf.data(),buf.size(),static_cast<off64_t>(offset));
    if(n<0) return errorCodeToError(ec(errno));
    return static_cast<size_t>(n);
}
}

namespace llvm::sys {
Expected<unsigned> Process::getPageSize() {
    // Kolibri i386 user mappings use the normal 4 KiB x86 pages.
    return 4096u;
}
std::error_code ChangeStdinMode(fs::OpenFlags) {
    return ec(ENOTSUP); // This driver has no stdin device.
}
}
namespace llvm::sys::fs {
file_t getStdinHandle() { return kInvalidFile; }
std::error_code remove(const Twine &tw,bool ignoreMissing) {
    SmallString<128> tmp;
    auto path=tw.toNullTerminatedStringRef(tmp);
    if(path.empty() || std::memchr(path.data(),0,path.size())) return ec(EINVAL);
    uint32_t unused=0;
    const auto ret=packet(8,0,0,nullptr,path.data(),unused);
    if(!ret || (ret==5 && ignoreMissing)) return {};
    return ec(errorFrom(ret));
}
mapped_file_region::mapped_file_region(file_t, mapmode, size_t, uint64_t,
                                      std::error_code &error,const char *) {
    // No mmap mapping exists in this port. LLVM MemoryBuffer explicitly
    // falls back to buffered positional reads when this constructor fails.
    error=ec(ENOTSUP);
}
void mapped_file_region::unmapImpl() {
    // Constructor leaves Mapping null; there is no region to release.
    assert(!Mapping);
}
void mapped_file_region::dontNeedImpl() {}
void mapped_file_region::willNeedImpl() {}
void mapped_file_region::randomAccessImpl() {}
int mapped_file_region::alignment() { return 4096; }
std::error_code mapped_file_region::sync() const { return ec(ENOTSUP); }
}

#include "llvm/Support/Path.h"
namespace {
std::error_code readCwd(llvm::SmallVectorImpl<char> &out) {
    char cwd[4096];
    uint32_t length=30;
    asm volatile("int $0x40":"+a"(length):"b"(5),"c"(cwd),"d"(sizeof cwd),"S"(3):"memory","cc");
    if(length>=sizeof cwd) return ec(ENAMETOOLONG);
    if(length<2 || cwd[0]!='/' || cwd[length-1]) return ec(EIO);
    out.assign(cwd,cwd+length-1);
    return {};
}
std::error_code absolutePath(const llvm::Twine &tw,llvm::SmallVectorImpl<char> &out) {
    llvm::SmallString<256> storage;
    const auto path=tw.toStringRef(storage);
    if(path.empty() || path.contains('\0')) return ec(EINVAL);
    if(path.starts_with("/")) out.assign(path.begin(),path.end());
    else {
        if(auto error=readCwd(out)) return error;
        llvm::sys::path::append(out,path);
    }
    return {};
}
bool scratchPath(llvm::StringRef p) {
    if(!p.consume_front("/tmp0/1/") || p.empty()) return false;
    while(true) {
        auto parts=p.split('/');
        if(parts.first.empty() || parts.first=="." || parts.first==".." ||
           parts.first.contains('\\')) return false;
        if(!p.contains('/')) return true;
        p=parts.second;
    }
}
}
namespace llvm::sys::fs {
std::error_code current_path(SmallVectorImpl<char> &out) {return readCwd(out);}
std::error_code set_current_path(const Twine &tw) {
    SmallString<256> path;
    if(auto error=absolutePath(tw,path)) return error;
    llvm::sys::path::remove_dots(path,true);
    file_status st;
    if(auto error=status(path,st)) return error;
    if(st.type()!=file_type::directory_file) return ec(ENOTDIR);
    uint32_t result=30;
    asm volatile("int $0x40":"+a"(result):"b"(4),"c"(path.c_str()),"d"(3):"memory","cc");
    SmallString<256> after;
    if(auto error=readCwd(after)) return error;
    llvm::sys::path::remove_dots(after,true);
    while(path.size()>1 && path.back()=='/') path.pop_back();
    while(after.size()>1 && after.back()=='/') after.pop_back();
    if(StringRef(path)!=StringRef(after)) return ec(EIO);
    return {};
}
std::error_code create_directory(const Twine &tw,bool ignoreExisting,perms) {
    SmallString<256> path;
    if(auto error=absolutePath(tw,path)) return error;
    file_status st;
    if(auto error=status(path,st)) {
        if(error!=std::errc::no_such_file_or_directory) return error;
    } else {
        return ignoreExisting && st.type()==file_type::directory_file ? std::error_code() : ec(EEXIST);
    }
    uint32_t unused=0;
    const auto ret=packet(9,0,0,nullptr,path.c_str(),unused);
    if(ret) return ec(errorFrom(ret));
    return {};
}
std::error_code rename(const Twine &src,const Twine &dst) {
    SmallString<256> oldPath,newPath;
    if(auto error=absolutePath(src,oldPath)) return error;
    if(auto error=absolutePath(dst,newPath)) return error;
    if(!scratchPath(oldPath) || !scratchPath(newPath)) return ec(ENOTSUP);
    file_status st;
    if(auto error=status(oldPath,st)) return error;
    if(auto error=status(newPath,st)) {
        if(error!=std::errc::no_such_file_or_directory) return error;
    } else {
        // Only native no-replace rename has been verified. Never delete
        // a real destination to emulate POSIX replacement.
        return ec(ENOTSUP);
    }
    StringRef within=newPath;
    if(!within.consume_front("/tmp0/1")) return ec(EINVAL);
    SmallString<256> partitionPath(within);
    uint32_t unused=0;
    const auto ret=packet(10,0,0,partitionPath.c_str(),oldPath.c_str(),unused);
    return ret?ec(errorFrom(ret)):std::error_code();
}
std::error_code access(const Twine &tw,AccessMode mode) {
    file_status st;
    if(auto error=status(tw,st)) return error;
    if(mode==AccessMode::Exist) return {};
    SmallString<256> path;
    if(auto error=absolutePath(tw,path)) return error;
    if(mode==AccessMode::Write) {
        // Only the verified writable RAM-disk mount is covered. No write
        // is performed to probe other, possibly protected, storage.
        if(path!="/tmp0/1" && !scratchPath(path)) return ec(ENOTSUP);
        kos_path_status payload;
        if(unsigned result=kos_stat_path(path.c_str(),&payload)) return ec(errorFrom(result));
        return payload.attributes&1 ? ec(EACCES):std::error_code();
    }
    if(st.type()!=file_type::regular_file) return ec(EACCES);
    unsigned char magic[8]={};
    uint32_t actual=0;
    unsigned result=packet(0,0,sizeof magic,magic,path.c_str(),actual);
    if(result && result!=6) return ec(errorFrom(result));
    if((actual>=8 && (!std::memcmp(magic,"MENUET01",8) ||
                      !std::memcmp(magic,"MENUET02",8))) ||
       (actual>=8 && !std::memcmp(magic,"KPCK",4))) return {};
    return ec(ENOEXEC);
}
std::error_code lockFile(int,LockKind) {return ec(ENOTSUP);}
std::error_code unlockFile(int) {return ec(ENOTSUP);}
std::error_code is_local(const Twine &tw,bool &local) {
    SmallString<256> path;
    if(auto error=absolutePath(tw,path)) return error;
    file_status st;
    if(auto error=status(path,st)) return error;
    auto prefix=StringRef(path).drop_front().split('/').first;
    if(prefix=="sys" || prefix=="tmp0") {local=true;return {};}
    for(StringRef device:{StringRef("hd"),StringRef("fd"),StringRef("cd")}) {
        if(!prefix.starts_with(device)) continue;
        auto idx=prefix.drop_front(device.size());
        bool decimal=true;
        for(char b:idx) if(b<'0'||b>'9') {decimal=false;break;}
        if(decimal) {local=true;return {};}
    }
    return ec(ENOTSUP);
}
}
namespace llvm::sys::path {
bool home_directory(SmallVectorImpl<char> &out) {
    out.clear();
    return false; // Kolibri has no per-user home directory.
}
void system_temp_directory(bool,SmallVectorImpl<char> &out) {
    constexpr llvm::StringLiteral temp("/tmp0/1");
    out.assign(temp.begin(),temp.end());
}
}

namespace llvm::sys::fs {
std::error_code real_path(const Twine &tw,SmallVectorImpl<char> &out,bool expandTilde) {
    SmallString<256> storage;
    const auto spelling=tw.toStringRef(storage);
    if(expandTilde && spelling.starts_with("~")) return ec(ENOTSUP);
    SmallString<256> absolute;
    if(auto error=absolutePath(spelling,absolute)) return error;
    const auto path=StringRef(absolute);
    // Canonicalization is confined to verified FAT-like mounts where this
    // kernel doesn't expose symlinks. Do not invent a real path for ext/NTFS
    // or for two different mount names that might alias one namespace.
    if(path!="/tmp0/1" && !path.starts_with("/tmp0/1/") &&
       path!="/fd/1" && !path.starts_with("/fd/1/")) return ec(ENOTSUP);
    file_status st;
    if(auto error=status(path,st,false)) return error;
    if(st.type()==file_type::symlink_file) return ec(ENOTSUP);
    SmallString<256> normalized(path);
    llvm::sys::path::remove_dots(normalized,true);
    auto n=StringRef(normalized);
    if(n!="/tmp0/1" && !n.starts_with("/tmp0/1/") &&
       n!="/fd/1" && !n.starts_with("/fd/1/")) return ec(ENOTSUP);
    out.assign(n.begin(),n.end());
    return {};
}
}
