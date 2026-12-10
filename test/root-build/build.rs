fn main() {
    assert!(cfg!(any(target_os = "linux", target_os = "windows")));
    println!("cargo:rustc-env=SDK_BUILD_HOST_OK=yes");
}
