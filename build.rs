use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};

fn remove_generated(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => panic!("could not remove {}: {error}", path.display()),
    }
}

fn main() {
    println!("cargo:rerun-if-changed=src/syscalls.S");
    println!("cargo:rerun-if-changed=src/func_constants.inc");
    println!("cargo:rerun-if-changed=link.x");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is required"));
    let library = out_dir.join("libsyscalls.a");
    let staged = out_dir.join("libsyscalls.a.tmp");
    // Cargo may reuse OUT_DIR. Never give the linker the previous build's object.
    remove_generated(&library);
    remove_generated(&staged);

    let status = Command::new("fasm")
        .arg("src/syscalls.S")
        .arg(&staged)
        .status()
        .unwrap_or_else(|error| panic!("could not launch fasm: {error}"));
    assert!(status.success(), "fasm failed on src/syscalls.S: {status}");

    let metadata = fs::metadata(&staged)
        .unwrap_or_else(|error| panic!("fasm did not produce {}: {error}", staged.display()));
    assert!(
        metadata.is_file() && metadata.len() > 0,
        "fasm did not produce a nonempty file: {}",
        staged.display()
    );
    fs::rename(&staged, &library)
        .unwrap_or_else(|error| panic!("could not install {}: {error}", library.display()));
    println!("cargo:rustc-link-search={}", out_dir.display());
}
