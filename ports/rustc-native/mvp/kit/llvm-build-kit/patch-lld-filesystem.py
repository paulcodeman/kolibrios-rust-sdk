from pathlib import Path
src=Path('source/lld/Common/Filesystem.cpp')
s=src.read_text()
a="""  sys::fs::remove(path);
#else
  if (parallel::strategy.ThreadsRequested == 1)"""
b="""  sys::fs::remove(path);
#elif defined(LLVM_ON_KOLIBRIOS)
  // This is a speed optimization, not part of output creation.
  // Don't detach a thread on the single-threaded Kolibri host.
  return;
#else
  if (parallel::strategy.ThreadsRequested == 1)"""
if b not in s:
    assert s.count(a)==1
    src.write_text(s.replace(a,b))
