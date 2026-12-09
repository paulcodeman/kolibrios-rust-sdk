from pathlib import Path
src=Path("source/llvm/lib/Support/CommandLine.cpp")
s=src.read_text()
a="""static bool parseDouble(Option &O, StringRef Arg, double &Value) {
  if (to_float(Arg, Value))
    return false;"""
b="""static bool parseDouble(Option &O, StringRef Arg, double &Value) {
#if defined(LLVM_ON_KOLIBRIOS)
  // Parse through LLVM's own APFloat implementation rather than libc's
  // locale-dependent strtod. Allow ordinary rounding, but reject overflow.
  if (!Arg.getAsDouble(Value, /*AllowInexact=*/true))
    return false;
#else
  if (to_float(Arg, Value))
    return false;
#endif"""
if b not in s:
    assert s.count(a)==1
    src.write_text(s.replace(a,b))
