#include "lld/Common/Driver.h"
#include "llvm/ADT/SmallVector.h"
#include "llvm/ADT/StringRef.h"
#include "llvm/Support/FileSystem.h"
#include "llvm/Support/raw_ostream.h"
#include <cstdint>
#include <cstring>
#include <string>
#include <tuple>
#include <unistd.h>

LLD_HAS_DRIVER(elf)
namespace {
using namespace llvm;
using namespace llvm::sys::fs;

constexpr size_t MaxJob = 16 * 1024;
constexpr size_t MaxOutput = 16 * 1024 * 1024;
constexpr size_t MaxPaths = 64;

uint32_t le(const char *p) {
  const auto *u = reinterpret_cast<const unsigned char *>(p);
  return uint32_t(u[0]) | (uint32_t(u[1]) << 8) | (uint32_t(u[2]) << 16) |
         (uint32_t(u[3]) << 24);
}

bool absolutePath(StringRef path) {
  if (path.size() < 2 || path.size() > 511 || !path.starts_with("/") ||
      path.ends_with("/") || path.contains("//"))
    return false;
  for (unsigned char c : path)
    if (c < 32 || c == 127 || c == '\\')
      return false;
  for (path = path.drop_front(); !path.empty();) {
    auto part = path.split('/');
    if (part.first == "." || part.first == "..")
      return false;
    path = part.second;
  }
  return true;
}

bool readJob(const char *name, SmallVectorImpl<char> &bytes) {
  file_status st;
  if (status(name, st) || st.type() != file_type::regular_file ||
      !st.getSize() || st.getSize() > MaxJob)
    return false;
  int fd = -1;
  if (openFile(name, fd, CD_OpenExisting, FA_Read, OF_None, 0))
    return false;
  bytes.resize(static_cast<size_t>(st.getSize()));
  size_t offset = 0;
  while (offset < bytes.size()) {
    auto n = ::read(fd, bytes.data() + offset, bytes.size() - offset);
    if (n <= 0)
      break;
    offset += static_cast<size_t>(n);
  }
  return !closeFile(fd) && offset == bytes.size();
}

bool parseJob(StringRef bytes, SmallVectorImpl<std::string> &paths) {
  for (StringRef line; !bytes.empty();) {
    std::tie(line, bytes) = bytes.split('\n');
    if (line.ends_with("\r"))
      line = line.drop_back();
    if (!absolutePath(line) || paths.size() == MaxPaths)
      return false;
    paths.push_back(line.str());
  }
  return paths.size() >= 3 && StringRef(paths[0]).ends_with_insensitive(".kex");
}

bool validKex(StringRef bytes) {
  if (bytes.size() < 36 || bytes.size() > MaxOutput ||
      !bytes.starts_with("MENUET01"))
    return false;
  const auto *p = bytes.data();
  auto entry = le(p + 12), end = le(p + 16), mem = le(p + 20);
  auto stack = le(p + 24), args = le(p + 28), path = le(p + 32);
  return le(p + 8) == 1 && entry >= 36 && entry < end &&
         end == bytes.size() && mem >= end && stack >= end && stack <= mem &&
         (!args || args < mem) && (!path || path < mem);
}

int fail(const char *msg) {
  llvm::errs() << msg << '\n';
  return 1;
}
}

// The KEX entry stub passes the loader's command-line field. This tool
// accepts a single absolute job file path rather than invoking a shell.
extern "C" int check_data(const char *params) {
  if (!params || !absolutePath(params))
    return fail("KOSLD: EXPECT ABSOLUTE JOB PATH");
  SmallVector<char, 1024> job;
  if (!readJob(params, job))
    return fail("KOSLD: CANNOT READ JOB");
  SmallVector<std::string, 8> paths;
  if (!parseJob(StringRef(job.data(), job.size()), paths))
    return fail("KOSLD: INVALID JOB");
  const auto &output = paths[0];
  file_status st;
  if (status(output, st) != std::errc::no_such_file_or_directory)
    return fail("KOSLD: OUTPUT NOT AVAILABLE");

  SmallVector<const char *, 16> args = {
      "ld.lld", "-m", "elf_i386", "--oformat=binary", "-o", "-", "-T",
      paths[1].c_str()};
  for (size_t i = 2; i < paths.size(); ++i)
    args.push_back(paths[i].c_str());
  const lld::DriverDef defs[] = {{lld::Gnu, &lld::elf::link}};
  SmallVector<char, 256> bytes, diagnostic;
  raw_svector_ostream out(bytes), err(diagnostic);
  auto result = lld::lldMain(args, out, err, defs);
  if (!diagnostic.empty())
    llvm::errs() << err.str();
  if (result.retCode || !result.canRunAgain)
    return fail("KOSLD: LINK FAILED");
  if (!validKex(out.str()))
    return fail("KOSLD: INVALID KEX");

  // This port only supports truncating creation. Recheck just before writing.
  // This is not an exclusive-create guarantee against a competing writer.
  if (status(output, st) != std::errc::no_such_file_or_directory)
    return fail("KOSLD: OUTPUT NOT AVAILABLE");
  int fd = -1;
  if (openFile(output, fd, CD_CreateAlways, FA_Write, OF_None, 0))
    return fail("KOSLD: CANNOT CREATE OUTPUT");
  auto n = ::write(fd, bytes.data(), bytes.size());
  if (closeFile(fd) || n != static_cast<ssize_t>(bytes.size())) {
    remove(output, false);
    return fail("KOSLD: OUTPUT WRITE FAILED");
  }
  return 0;
}
