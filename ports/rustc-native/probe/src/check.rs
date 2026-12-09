pub fn verify_lexing(input: &str) -> usize {
    use rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
    let mut offset = 0;
    let mut actual = Vec::new();
    for token in tokenize(input, FrontmatterAllowed::Yes) {
        let end = offset + token.len as usize;
        let part = &input[offset..end];
        offset = end;
        let class = match token.kind {
            TokenKind::Whitespace => continue,
            TokenKind::Ident => "id",
            TokenKind::Literal { .. } => "literal",
            TokenKind::BlockComment { terminated: true, .. } => "comment",
            TokenKind::OpenParen | TokenKind::CloseParen | TokenKind::OpenBrace
            | TokenKind::CloseBrace | TokenKind::Eq | TokenKind::Semi => "punct",
            _ => panic!("unexpected token: {:?}", token.kind),
        };
        actual.push((class, part));
    }
    assert_eq!(offset,input.len());
    assert_eq!(actual, [
        ("id","fn"), ("id","main"), ("punct","("), ("punct",")"), ("punct","{"),
        ("comment","/* outer /* inner */ */"), ("id","let"), ("id","число"),
        ("punct","="), ("literal","0xff_u8"), ("punct",";"), ("id","let"), ("id","s"),
        ("punct","="), ("literal","r#\"Kolibri\"#"), ("punct",";"), ("punct","}"),
    ]);
    actual.len()
}
