use potoo_algobox_interpreter::{ExecutionPoint, Host, Interpreter, Span, Value, parse};

#[derive(Default)]
struct TraceHost {
    debugging: bool,
    stop_at: Option<usize>,
    points: Vec<ExecutionPoint>,
    output: String,
    calls: Vec<String>,
    stop: bool,
}

impl Host for TraceHost {
    fn input(&mut self) -> Result<String, String> {
        Ok(String::new())
    }
    fn display(&mut self, value: &Value, newline: bool) -> Result<(), String> {
        self.output.push_str(&value.to_string());
        if newline {
            self.output.push('\n');
        }
        Ok(())
    }
    fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
        Ok(())
    }
    fn random_integer(&mut self, lower: i64, _: i64) -> Result<i64, String> {
        Ok(lower)
    }
    fn should_stop(&mut self) -> bool {
        self.stop
    }
    fn is_debugging(&self) -> bool {
        self.debugging
    }
    fn on_statement(&mut self, point: &ExecutionPoint) -> Result<(), String> {
        self.points.push(point.clone());
        if self.stop_at == Some(point.location.line) {
            Err("debug stopped".into())
        } else {
            Ok(())
        }
    }
    fn call_local_function(&mut self, name: &str, args: &[Value]) -> Result<Option<Value>, String> {
        self.calls.push(name.to_owned());
        match (name, args) {
            ("F1", [Value::Number(n)]) => Ok(Some(Value::Number(*n))),
            ("F2", [Value::Number(a), Value::Number(b)]) => Ok(Some(Value::Number(a + b))),
            _ => Ok(None),
        }
    }
}

const SOURCE: &str = "FONCTION fact(n)\nVARIABLES_FONCTION\ntemp EST_DU_TYPE NOMBRE\nDEBUT_FONCTION\n  SI n <= 1 ALORS\nDEBUT_SI\n  RENVOYER 1\nFIN_SI\n  temp PREND_LA_VALEUR fact(n - 1)\n  RENVOYER n * temp\nFIN_FONCTION\nVARIABLES\nvalues EST_DU_TYPE LISTE\nresult EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\n  values[1] PREND_LA_VALEUR 1:2:3\n  result PREND_LA_VALEUR fact(F1(4)) + F2(2,3)\n  AFFICHER* values\n  AFFICHER* result\nFIN_ALGORITHME\n";

#[test]
fn native_debugging_preserves_calls_lists_and_output() {
    let program = parse(SOURCE).unwrap();
    let mut normal = Interpreter::new(TraceHost::default());
    let mut debug = Interpreter::new(TraceHost {
        debugging: true,
        ..TraceHost::default()
    });
    normal.run(&program).unwrap();
    debug.run(&program).unwrap();
    assert_eq!(normal.host().output, "[1, 2, 3]\n29\n");
    assert_eq!(normal.host().output, debug.host().output);
    assert_eq!(normal.host().calls, ["F1", "F2"]);
    assert_eq!(normal.host().calls, debug.host().calls);
    assert!(normal.host().points.is_empty());
    let point = debug
        .host()
        .points
        .iter()
        .find(|p| p.location.line == 5)
        .unwrap();
    assert_eq!(point.location, Span { line: 5, column: 3 });
    assert!(
        point
            .variables
            .iter()
            .any(|v| v.name == "n" && v.value == "4")
    );
    assert!(
        point
            .variables
            .iter()
            .any(|v| v.name == "temp" && v.value == "0")
    );
    let last = debug.host().points.last().unwrap();
    assert!(
        !last
            .variables
            .iter()
            .any(|v| v.name == "n" || v.name == "temp")
    );
    assert!(
        last.variables
            .iter()
            .any(|v| v.name == "values" && v.value == "[1, 2, 3]")
    );
}

#[test]
fn errors_and_stops_report_original_instructions() {
    let broken = SOURCE.replace("RENVOYER n * temp", "RENVOYER n / 0");
    let program = parse(&broken).unwrap();
    let mut normal = Interpreter::new(TraceHost::default());
    let mut debug = Interpreter::new(TraceHost {
        debugging: true,
        ..TraceHost::default()
    });
    let a = normal.run_located(&program).unwrap_err();
    let b = debug.run_located(&program).unwrap_err();
    assert_eq!(a, b);
    assert_eq!(
        a.location,
        Some(Span {
            line: 10,
            column: 3
        })
    );
    assert!(a.error.message.contains("division par zéro"));

    let program = parse(SOURCE).unwrap();
    let mut stopped = Interpreter::new(TraceHost {
        debugging: true,
        stop_at: Some(7),
        ..TraceHost::default()
    });
    let error = stopped.run_located(&program).unwrap_err();
    assert_eq!(error.location, Some(Span { line: 7, column: 3 }));
    assert_eq!(error.error.message, "debug stopped");
    assert!(stopped.host().output.is_empty());
    let mut cancelled = Interpreter::new(TraceHost {
        stop: true,
        ..TraceHost::default()
    });
    assert!(
        cancelled
            .run(&program)
            .unwrap_err()
            .message
            .contains("interrompue")
    );
}

#[test]
fn loop_headers_are_reported_even_when_the_body_is_empty() {
    let source = "VARIABLES\ni EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\n  POUR i ALLANT_DE 1 A 3\nDEBUT_POUR\nFIN_POUR\n  TANT_QUE i < 5 FAIRE\nDEBUT_TANT_QUE\ni PREND_LA_VALEUR i + 1\nFIN_TANT_QUE\nFIN_ALGORITHME\n";
    let program = parse(source).unwrap();
    let mut interpreter = Interpreter::new(TraceHost {
        debugging: true,
        ..TraceHost::default()
    });
    interpreter.run(&program).unwrap();
    let locations: Vec<_> = interpreter
        .host()
        .points
        .iter()
        .map(|p| p.location.line)
        .collect();
    assert_eq!(locations, [4, 4, 4, 7, 9, 7, 9, 7]);
    assert_eq!(interpreter.host().points[0].location.column, 3);
}

#[test]
fn caller_errors_use_the_caller_location_after_a_successful_call() {
    let source = SOURCE.replace("fact(F1(4)) + F2(2,3)", "fact(2) / 0");
    let program = parse(&source).unwrap();
    let error = Interpreter::new(TraceHost::default())
        .run_located(&program)
        .unwrap_err();
    assert_eq!(
        error.location,
        Some(Span {
            line: 17,
            column: 3
        })
    );
    assert!(error.error.message.contains("division par zéro"));
}

#[test]
fn cancellation_after_statement_callback_prevents_output() {
    struct StopOnResume(TraceHost);
    impl Host for StopOnResume {
        fn input(&mut self) -> Result<String, String> {
            unreachable!()
        }
        fn display(&mut self, _: &Value, _: bool) -> Result<(), String> {
            panic!("output executed")
        }
        fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
            unreachable!()
        }
        fn random_integer(&mut self, _: i64, _: i64) -> Result<i64, String> {
            unreachable!()
        }
        fn should_stop(&mut self) -> bool {
            self.0.stop
        }
        fn is_debugging(&self) -> bool {
            true
        }
        fn on_statement(&mut self, _: &ExecutionPoint) -> Result<(), String> {
            self.0.stop = true;
            Ok(())
        }
    }
    let program = parse("VARIABLES\nDEBUT_ALGORITHME\nAFFICHER 1\nFIN_ALGORITHME").unwrap();
    let mut interpreter = Interpreter::new(StopOnResume(TraceHost::default()));
    assert!(interpreter.run(&program).is_err());
}

#[test]
fn function_locals_do_not_leak_into_nested_calls() {
    let source = "FONCTION b()\nVARIABLES_FONCTION\nDEBUT_FONCTION\nRENVOYER x\nFIN_FONCTION\nFONCTION a(x)\nVARIABLES_FONCTION\nDEBUT_FONCTION\nRENVOYER b()\nFIN_FONCTION\nVARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nx PREND_LA_VALEUR 7\nAFFICHER a(42)\nFIN_ALGORITHME";
    let program = parse(source).unwrap();
    let mut interpreter = Interpreter::new(TraceHost::default());
    interpreter.run(&program).unwrap();
    assert_eq!(interpreter.host().output, "7");
}

#[test]
fn recursion_is_limited_on_a_small_thread_stack() {
    std::thread::Builder::new().stack_size(2 * 1024 * 1024).spawn(|| {
        let source = "FONCTION f(n)\nVARIABLES_FONCTION\nDEBUT_FONCTION\nRENVOYER f(n+1)\nFIN_FONCTION\nVARIABLES\nDEBUT_ALGORITHME\nAFFICHER f(0)\nFIN_ALGORITHME";
        let program = parse(source).unwrap();
        let result = Interpreter::new(TraceHost::default()).run(&program);
        assert!(result.unwrap_err().message.contains("récursion"));
    }).unwrap().join().unwrap();
}
