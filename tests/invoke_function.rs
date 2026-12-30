use potoo_algobox_interpreter::{ExecutionPoint, Host, Interpreter, Value, parse};

#[derive(Default)]
struct TraceHost {
    debug: bool,
    stop_at: Option<usize>,
    points: Vec<ExecutionPoint>,
    output: Vec<String>,
}

impl Host for TraceHost {
    fn input(&mut self) -> Result<String, String> {
        Err("unexpected input".into())
    }
    fn display(&mut self, value: &Value, _: bool) -> Result<(), String> {
        self.output.push(value.to_string());
        Ok(())
    }
    fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
        Err("unexpected drawing".into())
    }
    fn random_integer(&mut self, _: i64, _: i64) -> Result<i64, String> {
        Err("unexpected random request".into())
    }
    fn is_debugging(&self) -> bool {
        self.debug
    }
    fn on_statement(&mut self, point: &ExecutionPoint) -> Result<(), String> {
        self.points.push(point.clone());
        if self.stop_at == Some(point.location.line) {
            Err("stopped".into())
        } else {
            Ok(())
        }
    }
}

const SOURCE: &str = r#"FONCTION double(x)
VARIABLES_FONCTION
temp EST_DU_TYPE NOMBRE
DEBUT_FONCTION
temp PREND_LA_VALEUR x * 2 + global
RENVOYER temp
FIN_FONCTION
VARIABLES
global EST_DU_TYPE NOMBRE
DEBUT_ALGORITHME
global PREND_LA_VALEUR 9
AFFICHER* global
FIN_ALGORITHME
"#;

#[test]
fn invokes_without_running_main_and_reinitializes_globals() {
    let program = parse(SOURCE).unwrap();
    assert!(!program.has_empty_main());
    let mut interpreter = Interpreter::new(TraceHost::default());
    assert_eq!(
        interpreter
            .invoke_function(&program, "DOUBLE", &[Value::Number(4.0)])
            .unwrap(),
        Value::Number(8.0)
    );
    assert!(interpreter.host().output.is_empty());
    interpreter.run(&program).unwrap();
    assert_eq!(interpreter.host().output, ["9"]);
    assert_eq!(
        interpreter
            .invoke_function(&program, "double", &[Value::Number(3.0)])
            .unwrap(),
        Value::Number(6.0)
    );
    assert_eq!(interpreter.host().output, ["9"]);
}

#[test]
fn preserves_debug_locations_and_stops_at_a_function_statement() {
    let source = SOURCE
        .lines()
        .enumerate()
        .map(|(i, line)| format!("{}: {line}\n", i + 1))
        .collect::<String>();
    let program = parse(&source).unwrap();
    let mut interpreter = Interpreter::new(TraceHost {
        debug: true,
        stop_at: Some(6),
        ..TraceHost::default()
    });
    let error = interpreter
        .invoke_function_located(&program, "double", &[Value::Number(5.0)])
        .unwrap_err();
    assert_eq!(error.error.message, "stopped");
    assert_eq!(error.location.unwrap().line, 6);
    let points = &interpreter.host().points;
    assert_eq!(
        points.iter().map(|p| p.location.line).collect::<Vec<_>>(),
        [5, 6]
    );
    assert!(
        points[0]
            .variables
            .iter()
            .any(|v| v.name == "x" && v.value == "5")
    );
    assert!(interpreter.host().output.is_empty());
}

#[test]
fn validates_name_arity_and_missing_return() {
    let source = "FONCTION noresult(x)\nVARIABLES_FONCTION\nDEBUT_FONCTION\nFIN_FONCTION\nVARIABLES\nDEBUT_ALGORITHME\nFIN_ALGORITHME";
    let program = parse(source).unwrap();
    assert!(program.has_empty_main());
    let mut interpreter = Interpreter::new(TraceHost::default());
    assert!(
        interpreter
            .invoke_function(&program, "missing", &[])
            .is_err()
    );
    assert!(
        interpreter
            .invoke_function(&program, "noresult", &[])
            .is_err()
    );
    assert!(
        interpreter
            .invoke_function(&program, "noresult", &[Value::Number(1.0)])
            .is_err()
    );
}
