use crate::catalog::keyword as kw;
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

// The parser and editor share the output command definitions.
const OUTPUT_COMMANDS: &[(&str, bool, bool)] = &[
    (kw::AFFICHERCALCUL_STAR, true, true),
    (kw::AFFICHERCALCUL, false, true),
    (kw::AFFICHER_STAR, true, false),
    (kw::AFFICHER, false, false),
];

fn output_command(line: &str) -> Option<(&'static str, bool, bool)> {
    OUTPUT_COMMANDS.iter().copied().find(|(name, newline, _)| {
        starts_with_ascii_ci(line, name)
            && (*newline || line.as_bytes().get(name.len()) == Some(&b' '))
    })
}

/// The implicit line break for an AlgoBox output command name.
pub fn editor_output_line_break(name: &str) -> Option<bool> {
    OUTPUT_COMMANDS
        .iter()
        .find_map(|(command, newline, _)| name.eq_ignore_ascii_case(command).then_some(*newline))
}

fn keyword_positions<'a>(value: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    let bytes = value.as_bytes();
    let mut quote = None;
    let mut escaped = false;
    (0..bytes.len()).filter(move |&index| {
        let byte = bytes[index];
        if escaped {
            escaped = false;
            return false;
        }
        if let Some(delimiter) = quote {
            if byte == 92 {
                escaped = true;
            } else if byte == delimiter {
                quote = None;
            }
            return false;
        }
        if byte == 34 || byte == 39 {
            quote = Some(byte);
            return false;
        }
        bytes
            .get(index..index + needle.len())
            .is_some_and(|part| part.eq_ignore_ascii_case(needle.as_bytes()))
    })
}
pub(crate) fn find_ascii_ci(value: &str, needle: &str) -> Option<usize> {
    keyword_positions(value, needle).next()
}
pub(crate) fn rfind_ascii_ci(value: &str, needle: &str) -> Option<usize> {
    keyword_positions(value, needle).last()
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !crate::RESERVED_WORDS
            .iter()
            .any(|word| name.eq_ignore_ascii_case(word))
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
    use super::kw;
    use super::{find_ascii_ci, rfind_ascii_ci, starts_with_ascii_ci};

    #[test]
    fn keyword_scans_ignore_ascii_case_and_keep_utf8_byte_offsets() {
        let line = "pré ALORS alors";

        assert!(starts_with_ascii_ci("aFFichER 1", kw::AFFICHER));
        assert_eq!(find_ascii_ci(line, kw::leading::ALORS), Some(4));
        assert_eq!(rfind_ascii_ci(line, kw::leading::ALORS), Some(10));
    }
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    if source.len() > 16 * 1024 * 1024 {
        return Err(vec![Diagnostic {
            span: Span { line: 1, column: 1 },
            message: "source exceeds 16 MiB".into(),
        }]);
    }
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
    let columns: Vec<_> = source
        .lines()
        .zip(&lines)
        .map(|(raw, (_, line))| {
            let offset = line.as_ptr() as usize - raw.as_ptr() as usize;
            raw[..offset].chars().count() + 1
        })
        .collect();
    let mut declarations = HashMap::new();
    let mut start = None;
    let mut variables_header = None;
    let mut saw_variables = false;
    for (index, (line_no, line)) in lines.iter().enumerate() {
        if line.eq_ignore_ascii_case(kw::VARIABLES) {
            saw_variables = true;
            variables_header = Some(index);
            continue;
        }
        if line.eq_ignore_ascii_case(kw::DEBUT_ALGORITHME) {
            start = Some(index + 1);
            break;
        }
        if saw_variables && !line.is_empty() && !line.starts_with("//") {
            if let Some((name, ty)) = line.split_once(kw::surrounded::EST_DU_TYPE) {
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
                let name = name.trim();
                if !valid_name(name)
                    || declarations
                        .insert(name.to_ascii_lowercase(), kind)
                        .is_some()
                {
                    return Err(vec![Diagnostic {
                        span: Span {
                            line: *line_no,
                            column: 1,
                        },
                        message: format!(
                            "nom de variable invalide ou déclaré plusieurs fois: {name}"
                        ),
                    }]);
                }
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
        &columns,
    )?);
    let mut parser = LineParser {
        lines: &lines,
        columns: &columns,
        at: start,
        declarations: &declarations,
        fallback_declarations: None,
        parameters: &[],
        depth: 0,
    };
    let statements = parser.block(&[kw::FIN_ALGORITHME])?;
    if !parser.is_line(kw::FIN_ALGORITHME) {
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
        columns,
    })
}

fn declared_type(source: &str) -> Option<DeclaredType> {
    match source.to_ascii_uppercase().as_str() {
        kw::NOMBRE => Some(DeclaredType::Number),
        kw::CHAINE => Some(DeclaredType::Text),
        kw::LISTE => Some(DeclaredType::List),
        _ => None,
    }
}

fn parse_functions(
    lines: &[(usize, &str)],
    before_variables: usize,
    globals: &HashMap<String, DeclaredType>,
    columns: &[usize],
) -> Result<HashMap<String, Arc<Function>>, Vec<Diagnostic>> {
    let mut functions = HashMap::new();
    let mut at = 0;
    while at < before_variables {
        let (line_no, line) = &lines[at];
        if !starts_with_ascii_ci(line, kw::trailing::FONCTION) {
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
        if close < open || !header[close + 1..].trim().is_empty() {
            return Err(vec![Diagnostic {
                span: Span {
                    line: *line_no,
                    column: 1,
                },
                message: "délimiteurs invalides dans l'en-tête FONCTION".into(),
            }]);
        }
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
            .find(|i| lines[*i].1.eq_ignore_ascii_case(kw::VARIABLES_FONCTION))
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
            .find(|i| lines[*i].1.eq_ignore_ascii_case(kw::DEBUT_FONCTION))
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
            let Some((var, ty)) = decl.split_once(kw::surrounded::EST_DU_TYPE) else {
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
            let var = var.trim();
            if !valid_name(var)
                || local_declarations
                    .insert(var.to_ascii_lowercase(), kind)
                    .is_some()
            {
                return Err(vec![Diagnostic {
                    span: Span {
                        line: *decl_line_no,
                        column: 1,
                    },
                    message: format!("nom de variable invalide ou déclaré plusieurs fois: {var}"),
                }]);
            }
        }
        let (body, next_at) = {
            let mut parser = LineParser {
                lines,
                columns,
                at: body_marker + 1,
                declarations: &local_declarations,
                fallback_declarations: Some(globals),
                parameters: &parameters,
                depth: 0,
            };
            let body = parser.block(&[kw::FIN_FONCTION])?;
            if !parser.is_line(kw::FIN_FONCTION) {
                return Err(vec![parser.error("FIN_FONCTION manquant")]);
            }
            (body, parser.at + 1)
        };
        let function = Function {
            source_line: *line_no,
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
