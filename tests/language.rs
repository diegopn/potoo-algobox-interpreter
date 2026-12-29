use potoo_algobox_interpreter::parse;

const LIST_STATISTICS_PROGRAM: &str = "VARIABLES\n\
values EST_DU_TYPE LISTE\n\
total EST_DU_TYPE NOMBRE\n\
DEBUT_ALGORITHME\n\
values[1] PREND_LA_VALEUR 1:2:3\n\
total PREND_LA_VALEUR ALGOBOX_SOMME(values,1,3)\n\
AFFICHER total\n\
FIN_ALGORITHME\n";

#[test]
fn public_api_parses_list_statistics_program() {
    assert!(parse(LIST_STATISTICS_PROGRAM).is_ok());
}

#[test]
fn public_api_parses_nested_control_flow_and_operator_precedence() {
    let source = "VARIABLES\n\
counter EST_DU_TYPE NOMBRE\n\
DEBUT_ALGORITHME\n\
counter PREND_LA_VALEUR 0\n\
SI 1 + 2 * 3 = 7 ET VRAI ALORS\n\
DEBUT_SI\n\
POUR counter ALLANT_DE 1 A 3\n\
DEBUT_POUR\n\
counter PREND_LA_VALEUR counter + 1\n\
FIN_POUR\n\
FIN_SI\n\
FIN_ALGORITHME\n";

    parse(source).expect("nested instructions should parse");
}

#[test]
fn public_api_reports_unclosed_nested_control_flow() {
    let source = "VARIABLES\n\
DEBUT_ALGORITHME\n\
SI 1 = 1 ALORS\n\
DEBUT_SI\n\
FIN_ALGORITHME\n";

    let diagnostics = parse(source).expect_err("unclosed SI block should be rejected");
    assert_eq!(diagnostics[0].message, "instruction AlgoBox non reconnue");
}

#[test]
fn malformed_delimiters_and_reserved_names_are_rejected() {
    for line in ["SI ALORS", "TANT_QUE FAIRE", "a][ PREND_LA_VALEUR 1"] {
        let source =
            format!("VARIABLES\na EST_DU_TYPE LISTE\nDEBUT_ALGORITHME\n{line}\nFIN_ALGORITHME");
        assert!(parse(&source).is_err(), "{line}");
    }
    for declaration in [
        "NOMBRE EST_DU_TYPE NOMBRE",
        "a EST_DU_TYPE NOMBRE\na EST_DU_TYPE CHAINE",
    ] {
        assert!(
            parse(&format!(
                "VARIABLES\n{declaration}\nDEBUT_ALGORITHME\nFIN_ALGORITHME"
            ))
            .is_err()
        );
    }
    assert!(parse("FONCTION f)(\nVARIABLES\nDEBUT_ALGORITHME\nFIN_ALGORITHME").is_err());
}

#[test]
fn conditions_preserve_grouping_and_quoted_keywords() {
    let source = "VARIABLES\ns EST_DU_TYPE CHAINE\nDEBUT_ALGORITHME\nSI (1+2) < 4 ALORS\nDEBUT_SI\nFIN_SI\nSI s = \" ALORS\" ALORS\nDEBUT_SI\nFIN_SI\nTANT_QUE (1+2) < 0 FAIRE\nDEBUT_TANT_QUE\nFIN_TANT_QUE\nFIN_ALGORITHME";
    assert!(parse(source).is_ok());
    assert!(parse(&source.replace("4 ALORS", "4 ALORS nonsense")).is_err());
}

#[test]
fn deeply_nested_input_is_rejected() {
    let source = format!(
        "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER {}1{}\nFIN_ALGORITHME",
        "(".repeat(20_000),
        ")".repeat(20_000)
    );
    assert!(parse(&source).is_err());
    let source = format!(
        "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER {}1\nFIN_ALGORITHME",
        "1+".repeat(20_000)
    );
    assert!(parse(&source).is_err());
}
