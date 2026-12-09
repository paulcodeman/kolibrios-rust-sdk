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
    println!("cargo:rerun-if-env-changed=FASM");

    let fasm = env::var_os("FASM").map(PathBuf::from);
    if let Some(path) = &fasm {
        assert!(path.is_absolute(), "FASM must be an absolute path to the executable");
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is required"));
    let library = out_dir.join("libsyscalls.a");
    let work_dir = out_dir.join("fasm-work");
    let staged = work_dir.join("libsyscalls.a.tmp");
    // Cargo may reuse OUT_DIR. Never give the linker the previous build's object.
    remove_generated(&library);
    remove_generated(&staged);

    // Use only relative ASCII arguments. The Windows version of FASM uses
    // Win32 narrow filenames; Rust sets the child working directory itself.
    fs::create_dir_all(work_dir.join("src")).expect("could not create the FASM working directory");
    for name in ["syscalls.S", "func_constants.inc"] {
        fs::copy(Path::new("src").join(name), work_dir.join("src").join(name))
            .unwrap_or_else(|error| panic!("could not stage src/{name}: {error}"));
    }

    let status = Command::new(fasm.as_deref().unwrap_or_else(|| Path::new("fasm")))
        .current_dir(&work_dir)
        .arg(Path::new("src").join("syscalls.S"))
        .arg("libsyscalls.a.tmp")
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
