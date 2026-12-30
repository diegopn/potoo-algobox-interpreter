use potoo_algobox_interpreter::{Host, Interpreter, Value, editor_output_line_break, parse};

#[derive(Default)]
struct Output(Vec<bool>);

impl Host for Output {
    fn input(&mut self) -> Result<String, String> {
        Err("unexpected input".into())
    }
    fn display(&mut self, _: &Value, newline: bool) -> Result<(), String> {
        self.0.push(newline);
        Ok(())
    }
    fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
        Err("unexpected drawing".into())
    }
    fn random_integer(&mut self, _: i64, _: i64) -> Result<i64, String> {
        Err("unexpected random request".into())
    }
}

#[test]
fn editor_and_runtime_share_output_commands() {
    let commands = ["afficher", "AFFICHER*", "affichercalcul", "AFFICHERCALCUL*"];
    let mut host = Interpreter::new(Output::default());
    for command in commands {
        let source = format!("VARIABLES\nDEBUT_ALGORITHME\n{command} 1\nFIN_ALGORITHME");
        let program = parse(&source).unwrap();
        host.run(&program).unwrap();
        assert_eq!(
            editor_output_line_break(command),
            host.host().0.last().copied()
        );
    }
    assert_eq!(host.host().0, [false, true, false, true]);
    assert_eq!(editor_output_line_break("AFFICHERXYZ"), None);
    assert_eq!(editor_output_line_break("PAUSE"), None);
}
