from pathlib import Path
src=Path('source/llvm/lib/Support/Program.cpp')
s=src.read_text()
a="""#ifdef _WIN32
#include "Windows/Program.inc"
#endif"""
b=a+"""
#if defined(LLVM_ON_KOLIBRIOS)
#include "KolibriProgram.inc"
#endif"""
if b not in s:
    assert s.count(a)==1
    src.write_text(s.replace(a,b))
