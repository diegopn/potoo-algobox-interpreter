//! Text-mode interpreter for documented AlgoBox algorithms.

/// Canonical assignment operator.
pub const ASSIGNMENT_OPERATOR: &str = catalog::keyword::PREND_LA_VALEUR;

mod ast;
mod call;
mod constant_conditions;
mod diagnostic;
mod editor;
mod editor_analysis;
mod editor_expression;
mod editor_tokens;
mod inspection;
mod runtime;
mod syntax;
mod value;

pub use ast::Program;
pub use call::call_at;
pub use constant_conditions::{ConstantCondition, constant_conditions};
pub use diagnostic::{Diagnostic, Span};
pub use editor::{SourceRegion, SourceRegionKind, editor_regions};
pub use editor_analysis::{
    EditorCall, EditorConstruct, EditorDimension, EditorLine, EditorSymbol, editor_analysis,
};
pub use editor_expression::{EditorExpression, editor_expression};
pub use editor_tokens::{EditorToken, EditorTokenKind, editor_tokens};
pub use inspection::{SourceConstruct, SourceInfo, SourceSymbol, declared_names, source_info};
pub use runtime::{
    Execution, ExecutionPoint, Host, Interpreter, LocatedRuntimeError, RuntimeError,
    VariableSnapshot,
};
pub use syntax::{editor_output_line_break, parse};
pub use value::{ListReference, Value};

mod catalog;
pub use catalog::{
    BUILTIN_FUNCTIONS, EditorGraphicsCommand, LANGUAGE_KEYWORDS, RESERVED_WORDS,
    editor_graphics_command,
};
