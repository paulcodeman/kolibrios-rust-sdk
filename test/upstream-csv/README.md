# Upstream CSV portability check

The cross-compiler CI downloads the unmodified rust-csv 1.4.0
`tutorial-read-01.rs`, checks its SHA-256, and builds the locked Cargo
project with the root launcher on Linux and Windows. Each host runs
its desktop binary and builds its own KolibriOS executable. The two
KolibriOS builds then run in stock QEMU guests. The input exercises a
UTF-8 BOM, a Cyrillic filename with spaces, a leading-zero ID, and
quoted commas, quotes and CRLF. Missing and malformed files must exit
with errors. The test does not run Cargo inside KolibriOS.
