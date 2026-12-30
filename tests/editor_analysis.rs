use potoo_algobox_interpreter::{EditorConstruct as C, editor_analysis};

#[test]
fn projects_native_constructs_and_call_arguments() {
    let source = "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nAPPELER_FONCTION foo(1, bar(2, 3))\nFIN_ALGORITHME";
    let variable = editor_analysis(source, 2, &|| false).unwrap();
    assert_eq!(variable.construct, C::VariableDeclaration);
    assert_eq!(variable.variables[0].name, "x");
    let line = editor_analysis(source, 4, &|| false).unwrap();
    assert_eq!(line.construct, C::Call);
    let call = line.call.unwrap();
    assert_eq!(call.member, "foo");
    assert_eq!(call.arguments, ["1", "bar(2, 3)"]);
    assert!(editor_analysis(source, 4, &|| true).is_none());
}
