use crate::ast::{DeclaredType, Stmt};
use crate::catalog::keyword as kw;
use crate::{LANGUAGE_KEYWORDS, parse};

/// A construct identified by the interpreter for source presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceConstruct {
    Program,
    Function,
    VariableDeclaration,
    Assignment,
    Call,
    Input,
    Output,
    Decision,
    Loop,
    Return,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSymbol {
    pub name: String,
    pub type_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInfo {
    pub construct: SourceConstruct,
    pub name: Option<String>,
    pub parameters: Vec<SourceSymbol>,
    pub variables: Vec<SourceSymbol>,
}

impl SourceInfo {
    fn new(construct: SourceConstruct, name: Option<String>) -> Self {
        Self {
            construct,
            name,
            parameters: Vec::new(),
            variables: Vec::new(),
        }
    }
}

fn type_name(kind: DeclaredType) -> &'static str {
    match kind {
        DeclaredType::Number => "NOMBRE",
        DeclaredType::Text => "CHAINE",
        DeclaredType::Boolean => "BOOLEEN",
        DeclaredType::List => "LISTE",
    }
}

fn command_name(line: &str) -> Option<String> {
    LANGUAGE_KEYWORDS
        .iter()
        .filter(|word| {
            line.get(..word.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(word))
        })
        .filter(|word| {
            line[word.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        })
        .max_by_key(|word| word.len())
        .map(|word| (*word).to_owned())
}

fn statement_at(statements: &[Stmt], line: usize) -> Option<&Stmt> {
    for statement in statements {
        match statement {
            Stmt::Located(at, inner) if *at == line => return Some(inner),
            Stmt::Located(_, inner) => {
                if let Some(found) = statement_at(std::slice::from_ref(inner.as_ref()), line) {
                    return Some(found);
                }
            }
            Stmt::If(_, yes, no) => {
                if let Some(found) = statement_at(yes, line).or_else(|| statement_at(no, line)) {
                    return Some(found);
                }
            }
            Stmt::For(_, _, _, body) | Stmt::While(_, body) => {
                if let Some(found) = statement_at(body, line) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

fn statement_info(statement: &Stmt, command: Option<String>) -> Option<SourceInfo> {
    use SourceConstruct::*;
    let (construct, name) = match statement {
        Stmt::Located(_, inner) => return statement_info(inner, command),
        Stmt::Assign { name, .. } => (Assignment, Some(name.clone())),
        Stmt::Read { .. } => (Input, command),
        Stmt::Display(_, newline) => (
            Output,
            Some(
                if *newline {
                    kw::AFFICHER_STAR
                } else {
                    kw::AFFICHER
                }
                .to_owned(),
            ),
        ),
        Stmt::DisplayCalculation(_, newline) => (
            Output,
            Some(
                if *newline {
                    kw::AFFICHERCALCUL_STAR
                } else {
                    kw::AFFICHERCALCUL
                }
                .to_owned(),
            ),
        ),
        Stmt::If(..) => (Decision, command),
        Stmt::For(..) | Stmt::While(..) => (Loop, command),
        Stmt::Return(..) => (Return, command),
        Stmt::Evaluate(..) => (Call, command),
        Stmt::Pause => (Call, Some("PAUSE".to_owned())),
        Stmt::Draw(name, _) => (Call, Some(name.clone())),
    };
    Some(SourceInfo::new(construct, name))
}

/// Inspects a source line using the same parser and declarations as execution.
/// Incomplete sources are inspected through parser-validated fragments.
pub fn source_info(source: &str, line: usize) -> Option<SourceInfo> {
    let raw = source.lines().nth(line.checked_sub(1)?)?.trim();
    let raw = raw
        .split_once(": ")
        .and_then(|(prefix, rest)| {
            (!prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit())).then_some(rest)
        })
        .unwrap_or(raw);
    let command = command_name(raw);
    if raw.eq_ignore_ascii_case("VARIABLES") {
        return Some(SourceInfo::new(
            SourceConstruct::VariableDeclaration,
            command,
        ));
    }
    if raw.eq_ignore_ascii_case("DEBUT_ALGORITHME") || raw.eq_ignore_ascii_case("FIN_ALGORITHME") {
        return Some(SourceInfo::new(SourceConstruct::Program, command));
    }

    let program = parse(source)
        .or_else(|_| {
            let prefix = source.lines().take(line).collect::<Vec<_>>().join("\n");
            parse(&format!("{prefix}\nFIN_ALGORITHME"))
        })
        .ok();
    if let Some(program) = program {
        if let Some(function) = program
            .functions
            .values()
            .find(|function| function.source_line == line)
        {
            let mut info = SourceInfo::new(SourceConstruct::Function, Some(function.name.clone()));
            info.parameters = function
                .parameters
                .iter()
                .map(|name| SourceSymbol {
                    name: name.clone(),
                    type_name: function
                        .declarations
                        .get(&name.to_ascii_lowercase())
                        .map_or("?", |kind| type_name(*kind))
                        .to_owned(),
                })
                .collect();
            return Some(info);
        }
        if let Some(statement) = statement_at(&program.statements, line).or_else(|| {
            program
                .functions
                .values()
                .find_map(|function| statement_at(&function.body, line))
        }) {
            return statement_info(statement, command);
        }
    }

    // A declaration is parsed in the same VARIABLES section used by the full parser.
    let declaration = format!("VARIABLES\n{raw}\nDEBUT_ALGORITHME\nFIN_ALGORITHME");
    if let Ok(program) = parse(&declaration) {
        if !program.declarations.is_empty() {
            let name = raw
                .split_once(" EST_DU_TYPE ")
                .map(|(name, _)| name.trim().to_owned())?;
            let mut info = SourceInfo::new(SourceConstruct::VariableDeclaration, None);
            info.variables = program
                .declarations
                .iter()
                .map(|(_, kind)| SourceSymbol {
                    name: name.clone(),
                    type_name: type_name(*kind).to_owned(),
                })
                .collect();
            return Some(info);
        }
    }
    let fragment = format!("VARIABLES\nDEBUT_ALGORITHME\n{raw}\nFIN_ALGORITHME");
    if let Ok(program) = parse(&fragment) {
        return statement_at(&program.statements, 3)
            .and_then(|statement| statement_info(statement, command));
    }
    None
}

/// Names declared in the program, including declarations in recoverable lines.
pub fn declared_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |name: &str| {
        if seen.insert(name.to_ascii_lowercase()) {
            names.push(name.to_owned());
        }
    };
    if let Ok(program) = parse(source) {
        for name in program.declarations.keys() {
            add(name);
        }
        for function in program.functions.values() {
            add(&function.name);
            for name in &function.parameters {
                add(name);
            }
            for name in function.declarations.keys() {
                add(name);
            }
        }
    } else {
        for raw in source.lines().map(str::trim) {
            let raw = raw
                .split_once(": ")
                .and_then(|(prefix, rest)| {
                    (!prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()))
                        .then_some(rest)
                })
                .unwrap_or(raw);
            let declaration = format!("VARIABLES\n{raw}\nDEBUT_ALGORITHME\nFIN_ALGORITHME");
            if let Ok(program) = parse(&declaration) {
                for name in program.declarations.keys() {
                    add(name);
                }
            }
        }
    }
    names.sort_by_cached_key(|name| name.to_ascii_lowercase());
    names
}
