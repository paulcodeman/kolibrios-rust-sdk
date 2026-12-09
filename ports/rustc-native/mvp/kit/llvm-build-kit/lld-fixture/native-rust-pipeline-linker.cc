#include "lld/Common/Driver.h"
#include "llvm/ADT/SmallVector.h"
#include "llvm/Support/FileSystem.h"
#include "llvm/Support/raw_ostream.h"
#include <cstdint>
#include <cstdlib>
#include <unistd.h>
LLD_HAS_DRIVER(elf)
namespace {
uint32_t le(const char *p) {
 const auto *u=reinterpret_cast<const unsigned char *>(p);
 return uint32_t(u[0])|(uint32_t(u[1])<<8)|(uint32_t(u[2])<<16)|(uint32_t(u[3])<<24);
}
}
extern "C" int check_data() {
 using namespace llvm;
 using namespace llvm::sys::fs;
 constexpr char in[]="/hd0/1/RESULT.O", app[]="/hd0/1/RUSTAPP.KEX";
 file_status st;
 if(status(app,st)!=std::errc::no_such_file_or_directory) return 1;
 for(unsigned i=0;;++i) {
   auto ec=status(in,st);
   if(!ec) break;
   if(ec!=std::errc::no_such_file_or_directory||i==250) return 2;
   unsigned call=5;
   asm volatile("int $0x40":"+a"(call):"b"(15):"memory","cc");
 }
 const char *args[]={"ld.lld","-m","elf_i386","-T","/hd0/1/RUSTAPP.LD",
   "--oformat=binary","-o","-","/hd0/1/ENTRY.O",in};
 const lld::DriverDef defs[]={{lld::Gnu,&lld::elf::link}};
 SmallVector<char,256> bytes, diagnostic;
 raw_svector_ostream out(bytes), err(diagnostic);
 const auto result=lld::lldMain(args,out,err,defs);
 if(!result.canRunAgain) std::abort();
 if(result.retCode||bytes.size()<36||!out.str().starts_with("MENUET01")) {
    llvm::errs()<<err.str(); return 3;
 }
 auto start=le(bytes.data()+12), end=le(bytes.data()+16), mem=le(bytes.data()+20), stack=le(bytes.data()+24);
 if(start<36||start>=end||end!=bytes.size()||mem<end||stack<end||stack>mem) return 4;
 int fd=-1;
 if(openFile(app,fd,CD_CreateAlways,FA_Write,OF_None,0)) return 5;
 auto n=::write(fd,bytes.data(),bytes.size());
 if(closeFile(fd)||n!=static_cast<ssize_t>(bytes.size())) { remove(app,false); return 6; }
 struct Request { uint32_t op, flags; const char *params; uint32_t zero0,zero1,enc; const char *path; };
 Request req{7,0,nullptr,0,0,3,app};
 unsigned rc=80;
 asm volatile("int $0x40":"+a"(rc):"b"(&req):"memory","cc");
 return static_cast<int32_t>(rc)>0?0:7;
}
