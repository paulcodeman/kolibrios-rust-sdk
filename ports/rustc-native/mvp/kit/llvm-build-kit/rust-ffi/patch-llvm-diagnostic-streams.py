from pathlib import Path
k=Path(__file__).resolve().parents[1]
src=k/'source/llvm'
def change(p,pairs):
    s=p.read_text()
    for a,b in pairs:
        assert s.count(a)==1,(p,a)
        s=s.replace(a,b)
    p.write_text(s)
change(src/'include/llvm/Analysis/CFGPrinter.h', [
 ('    std::stringstream Attrs;', '    std::string Buffer;\n    raw_string_ostream Attrs(Buffer);'),
 ('      if (!Attrs.str().empty())', '      if (!Buffer.empty())'),
 ('    return Attrs.str();', '    return Buffer;'),
])
change(src/'lib/Analysis/ImportedFunctionsInliningStatistics.cpp', [
 ('#include "llvm/Support/raw_ostream.h"', '#include "llvm/Support/Format.h"\n#include "llvm/Support/raw_ostream.h"'),
 ('  std::stringstream Str;\n  Str << std::setprecision(4) << Msg << ": " << Fraction << " [" << Result', '  std::string Buffer;\n  raw_string_ostream Str(Buffer);\n  Str << Msg << ": " << Fraction << " [" << format("%.4g", Result)'),
 ('  return Str.str();', '  return Buffer;'),
])
change(src/'lib/Transforms/IPO/MemProfContextDisambiguation.cpp', [
 ('    std::stringstream SStream;\n    SStream << std::hex << "N0x" << (unsigned long long)Node;\n    std::string Result = SStream.str();', '    std::string Result;\n    raw_string_ostream SStream(Result);\n    SStream << "N" << format_hex(reinterpret_cast<uintptr_t>(Node), 0);'),
])
change(src/'lib/Transforms/Instrumentation/AddressSanitizer.cpp', [
 ('    std::ostringstream Name;\n    Name << kAsanSetShadowPrefix;\n    Name << std::setw(2) << std::setfill(\'0\') << std::hex << Val;\n    AsanSetShadowFunc[Val] = ASan.Inserter.insertFunction(\n        Name.str(), IRB.getVoidTy(), IntptrTy, IntptrTy);', '    std::string Name(kAsanSetShadowPrefix);\n    constexpr char Hex[] = "0123456789abcdef";\n    Name += Hex[Val >> 4];\n    Name += Hex[Val & 15];\n    AsanSetShadowFunc[Val] = ASan.Inserter.insertFunction(\n        Name, IRB.getVoidTy(), IntptrTy, IntptrTy);'),
])
change(src/'lib/Passes/StandardInstrumentations.cpp', [
 ('  sys::AddSignalHandler(SignalHandler, nullptr);', '''#if defined(LLVM_ON_KOLIBRIOS)
  report_fatal_error("crash-time IR capture is unsupported on KolibriOS");
#else
  sys::AddSignalHandler(SignalHandler, nullptr);
#endif'''),
])
