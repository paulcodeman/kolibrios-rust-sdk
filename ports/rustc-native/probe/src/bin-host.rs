mod check;
fn main() {
    let source = std::fs::read_to_string(std::env::args_os().nth(1).expect("path")).unwrap();
    println!("RUSTC LEXER: PASS {} tokens",check::verify_lexing(&source));
}
