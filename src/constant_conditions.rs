use crate::ast::{Expr, Stmt};
use crate::catalog::keyword as kw;
use crate::syntax::{Tk, tokenize};

/// A condition whose expression is a direct boolean literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantCondition {
    pub value: bool,
    pub line: usize,
    pub column: usize,
}

/// Inspect condition headers independently, including while a block is open.
pub fn constant_conditions(source: &str) -> Vec<ConstantCondition> {
    let mut result = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let mut header = raw.trim();
        if let Some((prefix, rest)) = header.split_once(": ")
            && !prefix.is_empty()
            && prefix.chars().all(|c| c.is_ascii_digit())
        {
            header = rest;
        }
        let upper = header.to_ascii_uppercase();
        let (open, close) = if upper.starts_with(kw::trailing::SI) {
            (kw::DEBUT_SI, kw::FIN_SI)
        } else if upper.starts_with(kw::trailing::TANT_QUE) {
            (kw::DEBUT_TANT_QUE, kw::FIN_TANT_QUE)
        } else {
            continue;
        };
        let fragment =
            format!("VARIABLES\nDEBUT_ALGORITHME\n{header}\n{open}\n{close}\nFIN_ALGORITHME");
        let Ok(program) = crate::parse(&fragment) else {
            continue;
        };
        let Some(Stmt::Located(_, statement)) = program.statements.first() else {
            continue;
        };
        let value = match statement.as_ref() {
            Stmt::If(Expr::Boolean(value), ..) | Stmt::While(Expr::Boolean(value), ..) => *value,
            _ => continue,
        };
        let Ok(tokens) = tokenize(header, line) else {
            continue;
        };
        let literal = tokens.iter().find(|token| match &token.kind {
            Tk::Ident(name) if value => {
                name.eq_ignore_ascii_case(kw::VRAI) || name.eq_ignore_ascii_case(kw::TRUE)
            }
            Tk::Ident(name) => {
                name.eq_ignore_ascii_case(kw::FAUX) || name.eq_ignore_ascii_case(kw::FALSE)
            }
            _ => false,
        });
        if let (Some(token), Some(start)) = (literal, raw.find(header)) {
            result.push(ConstantCondition {
                value,
                line,
                column: raw[..start].chars().count() + token.column,
            });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{ConstantCondition, constant_conditions};

    #[test]
    fn condition_headers_are_inspected_without_closed_blocks() {
        let source =
            "SI VRAI ALORS\nTANT_QUE (FAUX) FAIRE\nSI VRAI ET FAUX ALORS\nSI NON VRAI ALORS";
        assert_eq!(
            constant_conditions(source),
            vec![
                ConstantCondition {
                    value: true,
                    line: 1,
                    column: 4
                },
                ConstantCondition {
                    value: false,
                    line: 2,
                    column: 11
                },
            ]
        );
    }
}
