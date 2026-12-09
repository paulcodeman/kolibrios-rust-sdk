from pathlib import Path
src=Path(__file__).resolve().parents[1]/'source/llvm'
def change(path,pairs):
    p=src/path
    s=p.read_text()
    for a,b in pairs:
        assert s.count(a)==1,(p,a)
        s=s.replace(a,b)
    p.write_text(s)
header=src/'include/llvm/Support/KolibriMutex.h'
assert not header.exists()
header.write_text('''#ifndef LLVM_SUPPORT_KOLIBRIMUTEX_H
#define LLVM_SUPPORT_KOLIBRIMUTEX_H
#include <mutex>
#if defined(LLVM_ON_KOLIBRIOS)
#include <atomic>
namespace llvm {
class NativeMutex {
  std::atomic<bool> Held{false};
public:
  void lock() noexcept {
    while (Held.exchange(true, std::memory_order_acquire)) {
      while (Held.load(std::memory_order_relaxed))
        __builtin_ia32_pause();
    }
  }
  void unlock() noexcept { Held.store(false, std::memory_order_release); }
};
}
#else
namespace llvm { using NativeMutex = std::mutex; }
#endif
#endif
''')
change('include/llvm/DebugInfo/DWARF/DWARFVerifier.h', [
 ('#include <mutex>', '#include "llvm/Support/KolibriMutex.h"'),
 ('  std::mutex WriteMutex;', '  NativeMutex WriteMutex;'),
 ('  std::mutex AccessMutex;', '  NativeMutex AccessMutex;'),
])
change('lib/DebugInfo/DWARF/DWARFVerifier.cpp', [
 ('std::lock_guard<std::mutex> Lock(AccessMutex);','std::lock_guard Lock(AccessMutex);'),
 ('std::lock_guard<std::mutex> Lock(WriteMutex);','std::lock_guard Lock(WriteMutex);'),
])
p=src/'lib/Support/TimeProfiler.cpp'
s=p.read_text().replace('std::lock_guard<std::mutex> Lock(Instances.Lock);','std::lock_guard Lock(Instances.Lock);')
p.write_text(s)
change('lib/Support/TimeProfiler.cpp', [
 ('#include <mutex>', '#include "llvm/Support/KolibriMutex.h"'),
 ('  std::mutex Lock;', '  NativeMutex Lock;'),
 ('      : BeginningOfTime(system_clock::now()), StartTime(ClockType::now()),', '''      :
#if !defined(LLVM_ON_KOLIBRIOS)
        BeginningOfTime(system_clock::now()),
#endif
        StartTime(ClockType::now()),'''),
 ('    J.attribute("beginningOfTime",', '''    // KolibriOS exposes elapsed time here but no UTC epoch from this layer.
#if !defined(LLVM_ON_KOLIBRIOS)
    J.attribute("beginningOfTime",'''),
 ('                    .count());\n\n    J.objectEnd();', '                    .count());\n#endif\n\n    J.objectEnd();'),
 ('  const time_point<system_clock> BeginningOfTime;', '#if !defined(LLVM_ON_KOLIBRIOS)\n  const time_point<system_clock> BeginningOfTime;\n#endif'),
])
change('lib/Support/SpecialCaseList.cpp', [
 ('  mutable std::once_flag Warned;', '''#if defined(LLVM_ON_KOLIBRIOS)
  mutable std::atomic_flag Warned = ATOMIC_FLAG_INIT;
#else
  mutable std::once_flag Warned;
#endif'''),
 ('    std::call_once(Warned, [&]() {', '    auto Warn = [&]() {'),
 ('    });\n  }\n  return std::max(OriginalMatch, FixedMatched);', '''    };
#if defined(LLVM_ON_KOLIBRIOS)
    if (!Warned.test_and_set(std::memory_order_relaxed))
      Warn();
#else
    std::call_once(Warned, Warn);
#endif
  }
  return std::max(OriginalMatch, FixedMatched);'''),
 ('#include <mutex>', '#include <atomic>\n#include <mutex>'),
])
