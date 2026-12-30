use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use crate::ast::{DeclaredType, Expr, Function, Op, Program, Stmt, Unary};
use crate::diagnostic::Span;
use crate::value::Value;

const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
const MAX_LIST_ELEMENTS: usize = 1_000_000;

mod builtins;
mod expressions;
mod functions;
mod state;
mod statements;
mod values;

use values::*;

pub trait Host {
    fn input(&mut self) -> Result<String, String>;
    fn display(&mut self, value: &Value, newline: bool) -> Result<(), String>;
    /// Called after each 1,000 output operations. Return true to continue.
    fn confirm_continue_after_output_limit(&mut self) -> Result<bool, String> {
        Ok(false)
    }
    fn pause(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn should_stop(&mut self) -> bool {
        false
    }
    /// Enable callbacks before source statements execute.
    fn is_debugging(&self) -> bool {
        false
    }
    /// Receives a snapshot before a statement. Return an error to stop execution.
    fn on_statement(&mut self, _point: &ExecutionPoint) -> Result<(), String> {
        Ok(())
    }
    fn draw(&mut self, command: &str, args: &[Value]) -> Result<(), String>;
    fn random_integer(&mut self, lower: i64, upper: i64) -> Result<i64, String>;
    fn random_real(&mut self, lower: f64, upper: f64) -> Result<f64, String> {
        const SCALE: i64 = 1_000_000_000_000;
        if !lower.is_finite() || !upper.is_finite() || lower > upper {
            return Err("invalid real random range".to_owned());
        }
        if lower == upper {
            return Ok(lower);
        }
        let sample = self.random_integer(0, SCALE - 1)?;
        if !(0..SCALE).contains(&sample) {
            return Err("host returned an integer outside the requested random range".to_owned());
        }
        let unit = sample as f64 / SCALE as f64;
        let value = if lower.is_sign_positive() == upper.is_sign_positive() {
            lower + (upper - lower) * unit
        } else {
            lower * (1.0 - unit) + upper * unit
        };
        Ok(value.max(lower).min(upper.next_down()))
    }
    fn call_local_function(
        &mut self,
        _name: &str,
        _args: &[Value],
    ) -> Result<Option<Value>, String> {
        Ok(None)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Execution {
    pub variables: HashMap<String, Value>,
    pub instructions: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableSnapshot {
    pub name: String,
    pub value: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionPoint {
    pub location: Span,
    pub variables: Vec<VariableSnapshot>,
}
/// A runtime error with a source location when an instruction is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocatedRuntimeError {
    pub error: RuntimeError,
    pub location: Option<Span>,
}
impl fmt::Display for LocatedRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(location) = self.location {
            write!(f, "{}:{}: ", location.line, location.column)?;
        }
        self.error.fmt(f)
    }
}
impl std::error::Error for LocatedRuntimeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError {
    pub message: String,
}
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for RuntimeError {}

pub struct Interpreter<H: Host> {
    host: H,
    variables: HashMap<String, Value>,
    types: HashMap<String, DeclaredType>,
    functions: Arc<HashMap<String, Arc<Function>>>,
    instructions: usize,
    call_depth: usize,
    loop_iterations: usize,
    outputs_since_confirmation: usize,
    columns: Vec<usize>,
    location: Option<Span>,
    frames: Vec<(HashMap<String, Value>, HashMap<String, DeclaredType>)>,
}
impl<H: Host> Interpreter<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            variables: HashMap::new(),
            types: HashMap::new(),
            functions: Arc::new(HashMap::new()),
            instructions: 0,
            call_depth: 0,
            loop_iterations: 0,
            outputs_since_confirmation: 0,
            columns: Vec::new(),
            location: None,
            frames: Vec::new(),
        }
    }
    pub fn host(&self) -> &H {
        &self.host
    }
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }
    pub fn run(&mut self, program: &Program) -> Result<Execution, RuntimeError> {
        self.initialize(program);
        if self.block(&program.statements)?.is_some() {
            return Err(err(
                "RENVOYER ne peut être utilisé qu'à l'intérieur d'une fonction",
            ));
        }
        Ok(Execution {
            variables: std::mem::take(&mut self.variables),
            instructions: self.instructions,
        })
    }

    fn initialize(&mut self, program: &Program) {
        self.columns.clone_from(&program.columns);
        self.location = None;
        self.frames.clear();
        self.types = program.declarations.clone();
        self.functions = program.functions.clone();
        self.variables.clear();
        self.instructions = 0;
        self.call_depth = 0;
        self.loop_iterations = 0;
        self.outputs_since_confirmation = 0;
        for (name, ty) in &self.types {
            self.variables.insert(name.clone(), default_value(*ty));
        }
    }

    /// Calls a named function after initializing the program, without executing
    /// the main block. Host callbacks and normal function limits still apply.
    pub fn invoke_function(
        &mut self,
        program: &Program,
        name: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        self.initialize(program);
        self.call_function(name, args, false)
    }

    /// Calls a function and reports the responsible source statement on failure.
    pub fn invoke_function_located(
        &mut self,
        program: &Program,
        name: &str,
        args: &[Value],
    ) -> Result<Value, LocatedRuntimeError> {
        self.invoke_function(program, name, args)
            .map_err(|error| LocatedRuntimeError {
                error,
                location: self.location,
            })
    }

    /// Runs the program and reports the responsible statement when available.
    pub fn run_located(&mut self, program: &Program) -> Result<Execution, LocatedRuntimeError> {
        self.run(program).map_err(|error| LocatedRuntimeError {
            error,
            location: self.location,
        })
    }
}

fn err(message: impl ToString) -> RuntimeError {
    RuntimeError {
        message: message.to_string(),
    }
}
