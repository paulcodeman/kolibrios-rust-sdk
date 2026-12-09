from pathlib import Path
src=Path('source/llvm/lib/Support/Timer.cpp')
s=src.read_text()
a="""  TimeRecord Result;
  sys::TimePoint<> now;
  std::chrono::nanoseconds user, sys;"""
b="""  TimeRecord Result;
#if defined(LLVM_ON_KOLIBRIOS)
  // Report elapsed wall time via the monotonic counter. Kolibri does not
  // currently expose a user/kernel CPU accounting split to this runtime.
  if (Start) {
    Result.MemUsed = getMemUsage();
    Result.InstructionsExecuted = getCurInstructionsExecuted();
  }
  Result.WallTime = Seconds(std::chrono::steady_clock::now().time_since_epoch()).count();
  if (!Start) {
    Result.InstructionsExecuted = getCurInstructionsExecuted();
    Result.MemUsed = getMemUsage();
  }
  return Result;
#else
  sys::TimePoint<> now;
  std::chrono::nanoseconds user, sys;"""
if b not in s:
    assert s.count(a)==1
    s=s.replace(a,b)
a="""  Result.SystemTime = Seconds(sys).count();
  return Result;
}"""
b="""  Result.SystemTime = Seconds(sys).count();
  return Result;
#endif
}"""
if b not in s:
    assert s.count(a)==1
    s=s.replace(a,b)
src.write_text(s)
