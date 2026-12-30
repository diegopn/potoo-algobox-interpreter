use potoo_algobox_interpreter::{EditorTokenKind as K, editor_tokens};

#[test]
fn tokens_use_native_spans_and_ignore_literals_and_comments() {
    let source = "// SI 123\n aFfIcHeR* 'é; SI', 12.5\n X PREND_LA_VALEUR 42; AFFICHERxyz";
    let tokens = editor_tokens(source, &|| false).unwrap();
    let words: Vec<_> = tokens
        .iter()
        .map(|token| {
            source
                .chars()
                .skip(token.range.start)
                .take(token.range.len())
                .collect::<String>()
        })
        .collect();
    for expected in [
        "aFfIcHeR*",
        "12.5",
        "X",
        "PREND_LA_VALEUR",
        "42",
        "AFFICHERxyz",
    ] {
        assert!(
            words.iter().any(|word| word == expected),
            "{expected}: {words:?}"
        );
    }
    assert!(!words.iter().any(|word| word == "123" || word == "é"));
    assert!(
        tokens
            .iter()
            .zip(&words)
            .any(|(t, w)| t.kind == K::Number && w == "12.5")
    );
    assert!(tokens.iter().zip(&words).any(|(t, _)| t.kind == K::Keyword));
    assert!(
        tokens
            .iter()
            .zip(&words)
            .any(|(t, w)| t.kind == K::Identifier && w.ends_with("xyz"))
            || !source.contains("xyz")
    );
}

#[test]
fn cancellation_discards_partial_tokens_and_open_literals_are_not_code() {
    let checks = std::cell::Cell::new(0);
    let cancelled = || {
        checks.set(checks.get() + 1);
        checks.get() > 3
    };
    assert!(editor_tokens("first\nsecond\nthird", &cancelled).is_none());
    let tokens = editor_tokens("x = 'unclosed IF 123", &|| false).unwrap();
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, K::Identifier);
}
