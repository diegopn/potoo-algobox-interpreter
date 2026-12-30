use potoo_algobox_interpreter::{SourceRegionKind, editor_regions};

#[test]
fn native_regions_handle_unicode_comments_and_open_literals() {
    let source = "AFFICHER('β//γ') // note\n@ \"open";
    let chars = source.chars().collect::<Vec<_>>();
    let actual = editor_regions(source, &|| false)
        .unwrap()
        .into_iter()
        .map(|r| (chars[r.range].iter().collect::<String>(), r.kind, r.closed))
        .collect::<Vec<_>>();
    let expected = [
        ("'β//γ'", SourceRegionKind::Literal, true),
        ("// note", SourceRegionKind::Comment, false),
        ("\"open", SourceRegionKind::Literal, false),
    ];
    assert_eq!(
        actual,
        expected
            .into_iter()
            .map(|(text, kind, closed)| (text.to_owned(), kind, closed))
            .collect::<Vec<_>>()
    );
    assert!(editor_regions(source, &|| true).is_none());
}
