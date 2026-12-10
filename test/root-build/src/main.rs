fn main() {
    assert_eq!(env!("SDK_BUILD_HOST_OK"), "yes");
    println!("{}", helper::marker());
}
