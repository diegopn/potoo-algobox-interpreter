use std::cell::Cell;
use std::rc::Rc;

use potoo_algobox_interpreter::{Host, Interpreter, Value, parse};

#[test]
fn parsed_program_remains_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<potoo_algobox_interpreter::Program>();
}

struct TestHost {
    stop: bool,
    checks: Rc<Cell<usize>>,
}

impl Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        Ok(String::new())
    }

    fn display(&mut self, _value: &Value, _newline: bool) -> Result<(), String> {
        Ok(())
    }

    fn should_stop(&mut self) -> bool {
        self.checks.set(self.checks.get() + 1);
        self.stop
    }

    fn draw(&mut self, _command: &str, _args: &[Value]) -> Result<(), String> {
        Ok(())
    }

    fn random_integer(&mut self, lower: i64, _upper: i64) -> Result<i64, String> {
        Ok(lower)
    }
}

fn assignment_program(value: u8) -> potoo_algobox_interpreter::Program {
    parse(&format!(
        "VARIABLES\nvalue EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nvalue PREND_LA_VALEUR {value}\nFIN_ALGORITHME\n"
    ))
    .expect("valid assignment program")
}

#[test]
fn execution_moves_variables_and_keeps_previous_results_when_reused() {
    let checks = Rc::new(Cell::new(0));
    let host = TestHost {
        stop: false,
        checks,
    };
    let mut interpreter = Interpreter::new(host);

    let first = interpreter
        .run(&assignment_program(7))
        .expect("first run succeeds");
    let second = interpreter
        .run(&assignment_program(9))
        .expect("second run succeeds");

    assert_eq!(first.variables.get("value"), Some(&Value::Number(7.0)));
    assert_eq!(second.variables.get("value"), Some(&Value::Number(9.0)));
}

#[test]
fn host_cancellation_stops_before_the_first_instruction() {
    let checks = Rc::new(Cell::new(0));
    let host = TestHost {
        stop: true,
        checks: checks.clone(),
    };
    let mut interpreter = Interpreter::new(host);
    let error = interpreter
        .run(&assignment_program(7))
        .expect_err("host requested cancellation");

    assert!(error.message.contains("interrompue par l'hôte"));
    assert_eq!(checks.get(), 1);
}
