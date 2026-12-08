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
