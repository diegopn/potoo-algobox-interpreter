use potoo_algobox_interpreter::{SourceConstruct as Kind, declared_names, source_info};

#[test]
fn inspects_native_statements_declarations_and_partial_programs() {
    let source = "VARIABLES\nSomme EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nSomme PREND_LA_VALEUR 1\nAFFICHER* Somme\nPAUSE\nFIN_ALGORITHME";
    assert_eq!(
        source_info(source, 2).unwrap().construct,
        Kind::VariableDeclaration
    );
    assert_eq!(source_info(source, 4).unwrap().construct, Kind::Assignment);
    let output = source_info(source, 5).unwrap();
    assert_eq!(output.construct, Kind::Output);
    assert_eq!(output.name.as_deref(), Some("AFFICHER*"));
    assert_eq!(source_info(source, 6).unwrap().construct, Kind::Call);
    assert!(
        declared_names(source)
            .iter()
            .any(|name| name.eq_ignore_ascii_case("Somme"))
    );
    assert_eq!(
        source_info(
            "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nAFFICHER 1\n(",
            4
        )
        .unwrap()
        .construct,
        Kind::Output
    );
}

#[test]
fn completes_declarations_without_program_wrappers() {
    assert_eq!(
        declared_names("compte EST_DU_TYPE NOMBRE\ncompte PREND_LA_VALEUR 2"),
        ["compte"]
    );
    assert!(declared_names("nombre EST_DU_TYPE NOMBRE").is_empty());
}

#[test]
fn declared_names_deduplicate_ascii_case_and_keep_sort_order() {
    let source = "zeta EST_DU_TYPE NOMBRE\nSomme EST_DU_TYPE NOMBRE\nsomme EST_DU_TYPE NOMBRE\nAlpha EST_DU_TYPE NOMBRE";
    assert_eq!(declared_names(source), ["alpha", "somme", "zeta"]);
}
