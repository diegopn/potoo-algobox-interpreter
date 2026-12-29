use potoo_algobox_interpreter::{Host, Interpreter, Value, parse};

struct TestHost;
impl Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        Err("sem entrada".into())
    }
    fn display(&mut self, _: &Value, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
        Ok(())
    }
    fn random_integer(&mut self, lower: i64, _: i64) -> Result<i64, String> {
        Ok(lower)
    }
}

#[test]
fn diagnostics_include_indent_prefix_and_unicode() {
    for (line, column) in [("  AFFICHER 1 + !", 16), ("12: AFFICHER \"á🙂\" !", 19)] {
        let source = format!("VARIABLES\nDEBUT_ALGORITHME\n{line}\nFIN_ALGORITHME");
        let error = parse(&source).unwrap_err().remove(0);
        assert_eq!((error.span.line, error.span.column), (3, column), "{line}");
    }
}

#[test]
fn rejects_exponential_text_growth_before_allocation() {
    let source = "VARIABLES\ns EST_DU_TYPE CHAINE\nDEBUT_ALGORITHME\ns PREND_LA_VALEUR \"x\"\nTANT_QUE VRAI FAIRE\nDEBUT_TANT_QUE\ns PREND_LA_VALEUR s + s\nFIN_TANT_QUE\nFIN_ALGORITHME";
    let program = parse(source).unwrap();
    let error = Interpreter::new(TestHost).run(&program).unwrap_err();
    assert!(error.to_string().contains("texte trop long"));
}
