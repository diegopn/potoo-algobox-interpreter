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
