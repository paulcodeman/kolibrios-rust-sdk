# Native release packaging

Build the pinned native compiler with the MVP bootstrap, then use
the direct-link prep scripts to stage the matching standard library
and minigrep sample. The release packaging scripts keep the pinned
toolchain, sample sources and licenses together. The verifier extracts
the actual ZIP and boots stock KolibriOS in QEMU once for a successful
build and once with a missing dependency where no KEX must be produced.

The native application target JSON, startup object and linker layout
come from ports/cross-std/kit, shared with the host compiler kits.

Use an x86-64 Debian trixie environment with GCC/G++ 14, including
32-bit headers. The first alpha used a verified archive built in that
environment; the release workflow builds future archives from source.
The tag workflow uploads verified artifacts for review and does not
publish or overwrite GitHub Releases.
