#include "lld/Common/Driver.h"
#include "llvm/ADT/SmallVector.h"
#include "llvm/ADT/StringRef.h"
#include "llvm/Support/Allocator.h"
#include "llvm/Support/CommandLine.h"
#include "llvm/Support/FileSystem.h"
#include "llvm/Support/StringSaver.h"
#include "llvm/Support/raw_ostream.h"
#include <cstdint>
#include <cstring>
#include <string>
#include <tuple>
#include <utility>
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

// Keep the compiler-generated link order and flags. Output is always staged
// by this program; options that bypass the validated output are not accepted.
bool parseCompilerJob(StringRef bytes, SmallVectorImpl<std::string> &fields) {
  while (!bytes.empty()) {
    StringRef line;
    std::tie(line, bytes) = bytes.split('\n');
    if (line.empty() || fields.size() >= 128)
      return false;
    for (unsigned char c : line)
      if (c < 32 || c == 127)
        return false;
    fields.push_back(line.str());
  }
  return true;
}

bool parseLinkArgs(ArrayRef<const char *> argv, SmallVectorImpl<std::string> &fields) {
  if (argv.size() >= 2 && StringRef(argv[0]) == "-flavor") {
    if (StringRef(argv[1]) != "gnu")
      return false;
    argv = argv.drop_front(2);
  }
  if (argv.size() < 3 || argv.size() > 129)
    return false;
  fields.emplace_back(); // output is taken out of the argv sent to LLD
  for (size_t i = 0; i < argv.size(); ++i) {
    StringRef arg(argv[i]);
    if (arg == "-o") {
      if (!fields[0].empty() || ++i == argv.size() || !absolutePath(argv[i]))
        return false;
      fields[0] = argv[i];
    } else {
      if (arg.empty())
        return false;
      for (unsigned char c : arg)
        if (c < 32 || c == 127)
          return false;
      fields.push_back(arg.str());
    }
  }
  return !fields[0].empty();
}

bool parseResponseJob(StringRef bytes, SmallVectorImpl<std::string> &fields) {
  // Parse exactly one GNU LLD response file. Do not recursively expand @files:
  // every argument must pass the same KEX validation as a legacy job.
  if (bytes.contains('\0'))
    return false;
  BumpPtrAllocator alloc;
  StringSaver saver(alloc);
  SmallVector<const char *, 32> argv;
  cl::TokenizeGNUCommandLine(bytes, saver, argv);
  return parseLinkArgs(argv, fields);
}

bool prepareCompilerJob(SmallVectorImpl<std::string> &fields,
                        raw_ostream &diagnostics, StringRef layoutDir) {
  if (fields.size() < 2 || !absolutePath(fields[0]) ||
      !StringRef(fields[0]).ends_with_insensitive(".kex"))
    return false;
  unsigned scripts = 0, inputs = 0;
  for (size_t i = 1; i < fields.size(); ++i) {
    StringRef a = fields[i];
    if (absolutePath(a)) {
      ++inputs;
    } else if (a == "-T" || a == "--script" || a == "-L") {
      if (++i == fields.size() || !absolutePath(fields[i]))
        return false;
      scripts += a != "-L";
    } else if (a.consume_front("-T") || a.consume_front("--script=")) {
      if (!absolutePath(a))
        return false;
      ++scripts;
    } else if (a.consume_front("-L")) {
      if (!absolutePath(a))
        return false;
    } else if (a == "-z") {
      if (++i == fields.size() ||
          (fields[i] != "norelro" && fields[i] != "noexecstack"))
        return false;
    } else if (a == "-m") {
      if (++i == fields.size() || fields[i] != "elf_i386")
        return false;
    } else if (a != "--as-needed" && a != "--no-as-needed" && a != "-Bstatic" &&
               a != "-Bdynamic" && a != "--eh-frame-hdr" && a != "--gc-sections" &&
               a != "--no-gc-sections" && a != "--strip-debug" && a != "--strip-all" &&
               a != "-O0" && a != "-O1" && a != "-O2" &&
               a != "--start-group" && a != "--end-group" && a != "--static" &&
               a != "-static" && a != "--no-undefined") {
      diagnostics << "KOSLD: UNSUPPORTED ARG: " << a << '\n';
      return false;
    }
  }
  if (inputs == 0 || scripts > 1)
    return false;
  if (scripts == 1)
    return fields.size() >= 4; // Preserve the explicit-layout validation.
  if (!absolutePath(layoutDir))
    return false;

  // Only the cooperative GNU LLD frontend supplies the executable's directory.
  // Never synthesize paths from the current directory or from response operands.
  auto script = layoutDir.str() + "/RUSTAPP.LD";
  auto entry = layoutDir.str() + "/ENTRY.O";
  if (!absolutePath(script) || !absolutePath(entry))
    return false;
  bool hasEntry = false;
  for (size_t i = 1; i < fields.size(); ++i) {
    StringRef a = fields[i];
    if (a == "-L" || a == "-z" || a == "-m")
      ++i; // The validated option operand is not an input object.
    else if (a == entry)
      hasEntry = true;
  }
  constexpr size_t MaxFields = 130; // Output slot + bounded GNU argument list.
  if (fields.size() + (hasEntry ? 1 : 2) > MaxFields)
    return false;
  fields.push_back("-T" + script);
  if (!hasEntry)
    fields.push_back(std::move(entry));
  return true;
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

int fail(raw_ostream &diagnostics, const char *msg) {
  diagnostics << msg << '\n';
  return 1;
}
}

using PublishKex = bool (*)(const char *, const char *, size_t);
static int link_parsed(ArrayRef<std::string> paths, bool compilerJob,
                       raw_ostream &diagnostics, PublishKex publish) {
  const auto &output = paths[0];
  file_status st;
  if (status(output, st) != std::errc::no_such_file_or_directory)
    return fail(diagnostics, "KOSLD: OUTPUT NOT AVAILABLE");

  SmallVector<const char *, 16> args = {
      "ld.lld", "-m", "elf_i386", "--oformat=binary", "-o", "-"};
  if (!compilerJob)
    args.push_back("-T");
  for (size_t i = 1; i < paths.size(); ++i)
    args.push_back(paths[i].c_str());
  const lld::DriverDef defs[] = {{lld::Gnu, &lld::elf::link}};
  SmallVector<char, 256> bytes, diagnostic;
  raw_svector_ostream out(bytes), err(diagnostic);
  auto result = lld::lldMain(args, out, err, defs);
  if (!diagnostic.empty())
    diagnostics << err.str();
  if (result.retCode || !result.canRunAgain)
    return fail(diagnostics, "KOSLD: LINK FAILED");
  if (!validKex(out.str()))
    return fail(diagnostics, "KOSLD: INVALID KEX");

  if (publish) {
    // Cooperating SDK peers use distinct staging names. The RAM-volume
    // filesystem supplies the atomic no-replace destination rename.
    if (!publish(output.c_str(), bytes.data(), bytes.size()))
      return 1;
    return 0;
  }

  // This port only supports truncating creation. Recheck just before writing.
  // This is not an exclusive-create guarantee against a competing writer.
  if (status(output, st) != std::errc::no_such_file_or_directory)
    return fail(diagnostics, "KOSLD: OUTPUT NOT AVAILABLE");
  int fd = -1;
  if (openFile(output, fd, CD_CreateAlways, FA_Write, OF_None, 0))
    return fail(diagnostics, "KOSLD: CANNOT CREATE OUTPUT");
  auto n = ::write(fd, bytes.data(), bytes.size());
  if (closeFile(fd) || n != static_cast<ssize_t>(bytes.size())) {
    remove(output, false);
    return fail(diagnostics, "KOSLD: OUTPUT WRITE FAILED");
  }
  return 0;
}

// The KEX entry stub passes the loader's command-line field. This tool
// accepts a single absolute job file path rather than invoking a shell.
static int link_job(StringRef params, raw_ostream &diagnostics,
                    PublishKex publish = nullptr, StringRef layoutDir = {}) {
  bool response = params.consume_front("@");
  if (!absolutePath(params))
    return fail(diagnostics, "KOSLD: EXPECT ABSOLUTE JOB PATH");
  SmallVector<char, 1024> job;
  if (!readJob(params.data(), job))
    return fail(diagnostics, "KOSLD: CANNOT READ JOB");
  SmallVector<std::string, 8> paths;
  StringRef lines(job.data(), job.size());
  bool compilerJob = response || lines.consume_front("KOSLD-ARGV-1\n");
  bool parsed = response ? parseResponseJob(lines, paths)
                         : compilerJob ? parseCompilerJob(lines, paths)
                                       : parseJob(lines, paths);
  if (!parsed ||
      (compilerJob && !prepareCompilerJob(paths, diagnostics,
                                          response ? layoutDir : StringRef())))
    return fail(diagnostics, "KOSLD: INVALID JOB");
  // Ordinary cooperative response files use the same validated no-replace
  // RAM-volume publication as direct argv. Manual and status-only jobs
  // retain their separate one-path behavior.
  if (response && publish && !StringRef(paths[0]).starts_with("/tmp0/1/"))
    return fail(diagnostics, "KOSLD: RESPONSE OUTPUT REQUIRES /tmp0/1");
  return link_parsed(paths, compilerJob, diagnostics, response ? publish : nullptr);
}

// Rust's Command quotes its argument. Preserve the legacy unquoted job path
// too, and accept exactly one quoted argument without a shell.
static int link_command(StringRef command, raw_ostream &diagnostics) {
  if (!command.starts_with("\""))
    return link_job(command, diagnostics);
  if (!command.consume_front("\"") || !command.consume_back("\"") ||
      command.contains('"') || command.contains('\\'))
    return fail(diagnostics, "KOSLD: EXPECT ONE QUOTED JOB PATH");
  const auto job = command.str();
  return link_job(job, diagnostics);
}

static bool report_status(uint32_t parent, int result) {
  const uint32_t packet[] = {0x5354534Bu, static_cast<uint32_t>(result)};
  for (unsigned attempt = 0; attempt < 200; ++attempt) {
    unsigned call = 60;
    asm volatile("int $0x40" : "+a"(call)
                 : "b"(2), "c"(parent), "d"(packet), "S"(sizeof packet)
                 : "memory", "cc");
    if (call == 0)
      return true;
    if (call != 2 && call != 3)
      return false;
    // Command can snapshot the mailbox before the child exits. Retry a
    // locked or full inbox rather than losing the only exit report.
    call = 5;
    asm volatile("int $0x40" : "+a"(call) : "b"(1) : "memory", "cc");
  }
  return false;
}

extern "C" int check_data(const char *params) {
  StringRef command = params ? StringRef(params) : StringRef();
  uint32_t parent = 0;
  if (command.consume_front("--status=")) {
    if (command.size() < 10 || command[8] != ' ' ||
        command.take_front(8).getAsInteger(16, parent) || !parent)
      return fail(llvm::errs(), "KOSLD: INVALID STATUS PARENT");
    command = command.drop_front(9);
  }
  int result = link_command(command, llvm::errs());
  if (parent && !report_status(parent, result)) {
    llvm::errs() << "KOSLD: STATUS UNDELIVERED\n";
    if (!result)
      result = 1;
  }
  return result;
}

// The cooperative entry owns argument decoding and exit reporting. Keep KEX
// validation and LLD diagnostics common to it and the legacy manual entry.
using EmitDiagnostic = void (*)(const char *, size_t);
extern "C" int kosld_link_job(const char *job, const char *layoutDir,
                              EmitDiagnostic emit, PublishKex publish) {
  SmallVector<char, 256> bytes;
  raw_svector_ostream diagnostics(bytes);
  const int result = job && emit && publish
                         ? link_job(job, diagnostics, publish,
                                    layoutDir ? StringRef(layoutDir) : StringRef())
                         : 1;
  if (!bytes.empty())
    emit(bytes.data(), bytes.size());
  return result;
}

// Direct argv goes through the same parser and KEX validation as a GNU job.
extern "C" int kosld_link_args(const char *const *argv, size_t count,
                               const char *layoutDir, EmitDiagnostic emit,
                               PublishKex publish) {
  if (!argv || !emit || !publish || count > 131)
    return 1;
  SmallVector<char, 256> bytes;
  raw_svector_ostream diagnostics(bytes);
  SmallVector<std::string, 8> paths;
  int result;
  if (!parseLinkArgs(ArrayRef<const char *>(argv, count), paths) ||
      !prepareCompilerJob(paths, diagnostics,
                          layoutDir ? StringRef(layoutDir) : StringRef())) {
    result = fail(diagnostics, "KOSLD: INVALID JOB");
  } else if (!StringRef(paths[0]).starts_with("/tmp0/1/")) {
    result = fail(diagnostics, "KOSLD: DIRECT OUTPUT REQUIRES /tmp0/1");
  } else {
    result = link_parsed(paths, true, diagnostics, publish);
  }
  if (!bytes.empty())
    emit(bytes.data(), bytes.size());
  return result;
}
