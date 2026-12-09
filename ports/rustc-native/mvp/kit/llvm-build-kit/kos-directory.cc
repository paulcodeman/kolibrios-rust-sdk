#include "llvm/Support/ConvertUTF.h"
#include "llvm/Support/FileSystem.h"
#include <cerrno>
#include <cstdint>
#include <cstring>
#include <memory>
#include <new>
#include <system_error>

using namespace llvm;
using namespace llvm::sys::fs;
namespace {
constexpr unsigned Header=32,Stride=560,Page=8;
struct Cursor {
    std::string root;
    unsigned offset=0, index=0, count=0;
    bool eof=false, follow=true;
    unsigned char page[Header+Stride*Page];
};
uint32_t le32(const unsigned char *p) {
    return uint32_t(p[0])|(uint32_t(p[1])<<8)|(uint32_t(p[2])<<16)|(uint32_t(p[3])<<24);
}
std::error_code err(int code) {return std::error_code(code,std::generic_category());}
std::error_code nativeError(unsigned code) {
    switch(code) {
    case 2:return err(ENOTSUP);
    case 5:return err(ENOENT);
    case 7:return err(EFAULT);
    case 10:return err(EACCES);
    default:return err(EIO);
    }
}
std::error_code refill(Cursor &c) {
    struct request {
        uint32_t op, offset, nameEncoding, count;
        void *buffer;
        uint32_t pathEncoding;
        const char *path;
    } p={1,c.offset,2,Page,c.page,3,c.root.c_str()};
    static_assert(sizeof(request)==28);
    std::memset(c.page,0,sizeof c.page);
    uint32_t eax=80,ebx=reinterpret_cast<uint32_t>(&p);
    asm volatile("int $0x40":"+a"(eax),"+b"(ebx)::"memory","cc");
    if(eax!=0 && eax!=6) return nativeError(eax);
    if(le32(c.page)!=1 || ebx>Page || le32(c.page+4)!=ebx ||
        ebx>UINT32_MAX-c.offset) return err(EIO);
    c.eof=eax==6 || ebx<Page;
    c.offset+=ebx;
    c.index=0;c.count=ebx;
    return {};
}
std::error_code resolveRoot(StringRef path,std::string &out) {
    if(path.empty() || path.contains('\0')) return err(EINVAL);
    if(path.starts_with("/")) {out=path.str();return {};}
    char cwd[512];
    uint32_t length=30;
    asm volatile("int $0x40":"+a"(length):"b"(5),"c"(cwd),"d"(sizeof cwd),"S"(3):"memory","cc");
    if(length<2 || length>=sizeof cwd || cwd[0]!='/' || cwd[length-1]) return err(EIO);
    out.assign(cwd,length-1);
    if(out.back()!='/') out.push_back('/');
    out.append(path.data(),path.size());
    return {};
}
}
namespace llvm::sys::fs::detail {
std::error_code directory_iterator_destruct(DirIterState &state) {
    delete reinterpret_cast<Cursor*>(state.IterationHandle);
    state.IterationHandle=0;
    state.CurrentEntry=directory_entry();
    return {};
}
std::error_code directory_iterator_increment(DirIterState &state) {
    auto *c=reinterpret_cast<Cursor*>(state.IterationHandle);
    if(!c) return {};
    for(;;) {
        if(c->index==c->count) {
            if(c->eof) return directory_iterator_destruct(state);
            if(auto e=refill(*c)) {directory_iterator_destruct(state);return e;}
            if(!c->count) return directory_iterator_destruct(state);
        }
        auto *record=c->page+Header+Stride*c->index++;
        const auto flags=le32(record);
        if(flags&8) continue;  // volume label
        UTF16 name16[260];
        unsigned count=0;
        for(;count<260;++count) {
            auto *unit=record+40+count*2;
            name16[count]=uint16_t(unit[0])|(uint16_t(unit[1])<<8);
            if(!name16[count]) break;
        }
        UTF8 name8[1040];
        const UTF16 *start=name16;
        UTF8 *end=name8;
        if(!count || count==260 ||
           ConvertUTF16toUTF8(&start,name16+count,&end,name8+sizeof name8,strictConversion)!=conversionOK) {
            directory_iterator_destruct(state);
            return err(EIO);
        }
        StringRef name(reinterpret_cast<const char*>(name8),end-name8);
        if(name=="." || name=="..") continue;
        if(name.contains('/') || name.contains('\\')) {
            directory_iterator_destruct(state);return err(EIO);
        }
        std::string full=c->root;
        if(full.back()!='/') full.push_back('/');
        full.append(name.data(),name.size());
        const auto type=(flags&0x40)?file_type::symlink_file:
            (flags&0x10)?file_type::directory_file:file_type::regular_file;
        const auto size=uint64_t(le32(record+32))|(uint64_t(le32(record+36))<<32);
        if(type==file_type::symlink_file && c->follow)
            state.CurrentEntry=directory_entry(full,true);
        else
            state.CurrentEntry=directory_entry(full,c->follow,type,basic_file_status(type,perms_not_known,size));
        return {};
    }
}
std::error_code directory_iterator_construct(DirIterState &state,StringRef name,bool follow) {
    auto c=std::unique_ptr<Cursor>(new(std::nothrow) Cursor);
    if(!c) return err(ENOMEM);
    if(auto error=resolveRoot(name,c->root)) return error;
    c->follow=follow;
    state.IterationHandle=reinterpret_cast<intptr_t>(c.release());
    return directory_iterator_increment(state);
}
}
namespace llvm::sys::fs {
ErrorOr<basic_file_status> directory_entry::status() const {
    if(Status.type()!=file_type::status_error) return Status;
    file_status st;
    if(auto error=fs::status(Path,st,FollowSymlinks)) return error;
    return static_cast<basic_file_status&>(st);
}
}
