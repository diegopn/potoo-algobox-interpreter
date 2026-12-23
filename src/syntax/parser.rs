mod expressions;
mod statements;

use std::collections::HashMap;
use std::sync::Arc;

use super::lexer::{Tk, Token, tokenize};
use crate::ast::{DeclaredType, Function, Program};
use crate::diagnostic::{Diagnostic, Span};
use statements::{LineParser, split_args};

fn trim_source_line(source: &str) -> &str {
    let bytes = source.as_bytes();
    let has_ascii_whitespace_at_edge = bytes.first().is_some_and(|byte| byte.is_ascii_whitespace())
        || bytes.last().is_some_and(|byte| byte.is_ascii_whitespace());

    if has_ascii_whitespace_at_edge {
        source.trim_ascii().trim()
    } else {
        source.trim()
    }
}

fn starts_with_ascii_ci(value: &str, prefix: &str) -> bool {
    value
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn find_ascii_ci(value: &str, needle: &str) -> Option<usize> {
    value
        .as_bytes()
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

fn rfind_ascii_ci(value: &str, needle: &str) -> Option<usize> {
    value
        .as_bytes()
        .windows(needle.len())
        .rposition(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

#[cfg(test)]
mod whitespace_tests {
    use super::trim_source_line;

    #[test]
    fn line_trimming_matches_unicode_whitespace_semantics() {
        for source in [
            " \tVARIABLES \r\n",
            "\u{2003}VARIABLES\u{00a0}",
            " \u{2003}VARIABLES\u{00a0}\t",
            "\u{2003} \t",
        ] {
            assert_eq!(trim_source_line(source), source.trim());
        }
    }
}

#[cfg(test)]
mod keyword_scan_tests {
    use super::{find_ascii_ci, rfind_ascii_ci, starts_with_ascii_ci};

    #[test]
    fn keyword_scans_ignore_ascii_case_and_keep_utf8_byte_offsets() {
        let line = "pré ALORS alors";

        assert!(starts_with_ascii_ci("aFFichER 1", "AFFICHER"));
        assert_eq!(find_ascii_ci(line, " ALORS"), Some(4));
        assert_eq!(rfind_ascii_ci(line, " ALORS"), Some(10));
    }
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let lines: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .map(|(n, source_line)| {
            let mut line = trim_source_line(source_line);
            if let Some((prefix, rest)) = line.split_once(": ") {
                if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
                    line = rest;
                }
            }
            (n + 1, line)
        })
        .collect();
    let mut declarations = HashMap::new();
    let mut start = None;
    let mut variables_header = None;
    let mut saw_variables = false;
    for (index, (line_no, line)) in lines.iter().enumerate() {
        if line.eq_ignore_ascii_case("VARIABLES") {
            saw_variables = true;
            variables_header = Some(index);
            continue;
        }
        if line.eq_ignore_ascii_case("DEBUT_ALGORITHME") {
            start = Some(index + 1);
            break;
        }
        if saw_variables && !line.is_empty() && !line.starts_with("//") {
            if let Some((name, ty)) = line.split_once(" EST_DU_TYPE ") {
                let kind = match declared_type(ty.trim()) {
                    Some(kind) => kind,
                    None => {
                        return Err(vec![Diagnostic {
                            span: Span {
                                line: *line_no,
                                column: 1,
                            },
                            message: format!("type AlgoBox inconnu `{}`", ty.trim()),
                        }]);
                    }
                };
                declarations.insert(name.trim().to_ascii_lowercase(), kind);
            } else {
                return Err(vec![Diagnostic {
                    span: Span {
                        line: *line_no,
                        column: 1,
                    },
                    message: "déclaration attendue sous VARIABLES".into(),
                }]);
            }
        }
    }
    if !saw_variables {
        return Err(vec![Diagnostic {
            span: Span { line: 1, column: 1 },
            message: "section VARIABLES manquante".into(),
        }]);
    }
    let Some(start) = start else {
        return Err(vec![Diagnostic {
            span: Span {
                line: lines.len().max(1),
                column: 1,
            },
            message: "DEBUT_ALGORITHME manquant".into(),
        }]);
    };
    let functions = Arc::new(parse_functions(
        &lines,
        variables_header.unwrap_or(0),
        &declarations,
    )?);
    let mut parser = LineParser {
        lines: &lines,
        at: start,
        declarations: &declarations,
        fallback_declarations: None,
        parameters: &[],
    };
    let statements = parser.block(&["FIN_ALGORITHME"])?;
    if !parser.is_line("FIN_ALGORITHME") {
        return Err(vec![parser.error("FIN_ALGORITHME manquant")]);
    }
    parser.at += 1;
    if parser.lines[parser.at..]
        .iter()
        .any(|(_, s)| !s.is_empty() && !s.starts_with("//"))
    {
        return Err(vec![parser.error("instructions après FIN_ALGORITHME")]);
    }
    Ok(Program {
        declarations,
        functions,
        statements,
        columns: source
            .lines()
            .map(|line| line.chars().take_while(|c| c.is_whitespace()).count() + 1)
            .collect(),
    })
}

fn declared_type(source: &str) -> Option<DeclaredType> {
    match source.to_ascii_uppercase().as_str() {
        "NOMBRE" => Some(DeclaredType::Number),
        "CHAINE" => Some(DeclaredType::Text),
        "LISTE" => Some(DeclaredType::List),
        _ => None,
    }
}

fn parse_functions(
    lines: &[(usize, &str)],
    before_variables: usize,
    globals: &HashMap<String, DeclaredType>,
) -> Result<HashMap<String, Arc<Function>>, Vec<Diagnostic>> {
    let mut functions = HashMap::new();
    let mut at = 0;
    while at < before_variables {
        let (line_no, line) = &lines[at];
        if !starts_with_ascii_ci(line, "FONCTION ") {
            at += 1;
            continue;
        }
        let header = line[9..].trim();
        let open = header.find('(').ok_or_else(|| {
            vec![Diagnostic {
                span: Span {
                    line: *line_no,
                    column: 1,
                },
                message: "`(` attendu dans l'en-tête FONCTION".into(),
            }]
        })?;
        let close = header.rfind(')').ok_or_else(|| {
            vec![Diagnostic {
                span: Span {
                    line: *line_no,
                    column: 1,
                },
                message: "`)` attendu dans l'en-tête FONCTION".into(),
            }]
        })?;
        let name = header[..open].trim().to_owned();
        let parameters: Vec<String> = if header[open + 1..close].trim().is_empty() {
            Vec::new()
        } else {
            split_args(&header[open + 1..close])
                .iter()
                .map(|p| p.to_string())
                .collect()
        };
        let vars_marker = (at + 1..before_variables)
            .find(|i| lines[*i].1.eq_ignore_ascii_case("VARIABLES_FONCTION"))
            .ok_or_else(|| {
                vec![Diagnostic {
                    span: Span {
                        line: *line_no,
                        column: 1,
                    },
                    message: "VARIABLES_FONCTION manquant".into(),
                }]
            })?;
        let body_marker = (vars_marker + 1..before_variables)
            .find(|i| lines[*i].1.eq_ignore_ascii_case("DEBUT_FONCTION"))
            .ok_or_else(|| {
                vec![Diagnostic {
                    span: Span {
                        line: *line_no,
                        column: 1,
                    },
                    message: "DEBUT_FONCTION manquant".into(),
                }]
            })?;
        let mut local_declarations = HashMap::new();
        for (decl_line_no, decl) in &lines[vars_marker + 1..body_marker] {
            if decl.is_empty() || decl.starts_with("//") {
                continue;
            }
            let Some((var, ty)) = decl.split_once(" EST_DU_TYPE ") else {
                return Err(vec![Diagnostic {
                    span: Span {
                        line: *decl_line_no,
                        column: 1,
                    },
                    message: "déclaration locale attendue".into(),
                }]);
            };
            let Some(kind) = declared_type(ty.trim()) else {
                return Err(vec![Diagnostic {
                    span: Span {
                        line: *decl_line_no,
                        column: 1,
                    },
                    message: format!("type AlgoBox inconnu `{}`", ty.trim()),
                }]);
            };
            local_declarations.insert(var.trim().to_ascii_lowercase(), kind);
        }
        let (body, next_at) = {
            let mut parser = LineParser {
                lines,
                at: body_marker + 1,
                declarations: &local_declarations,
                fallback_declarations: Some(globals),
                parameters: &parameters,
            };
            let body = parser.block(&["FIN_FONCTION"])?;
            if !parser.is_line("FIN_FONCTION") {
                return Err(vec![parser.error("FIN_FONCTION manquant")]);
            }
            (body, parser.at + 1)
        };
        let function = Function {
            name: name.clone(),
            parameters,
            declarations: local_declarations,
            body,
        };
        let key = name.to_ascii_lowercase();
        if functions.insert(key, Arc::new(function)).is_some() {
            return Err(vec![Diagnostic {
                span: Span {
                    line: *line_no,
                    column: 1,
                },
                message: format!("fonction `{name}` déclarée plusieurs fois"),
            }]);
        }
        at = next_at;
    }
    Ok(functions)
}
