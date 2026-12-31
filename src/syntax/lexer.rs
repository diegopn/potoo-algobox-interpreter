use crate::diagnostic::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tk {
    Ident(String),
    Number(f64),
    Text(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Eof,
}
#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub(crate) kind: Tk,
    pub(crate) column: usize,
}

pub(crate) fn tokenize(source: &str, line: usize) -> Result<Vec<Token>, Diagnostic> {
    lex_inner(source, line, |_, _, _| {}, |_, _| {}, None, true)
}

pub(crate) fn lex_for_editor(
    source: &str,
    lexeme: impl FnMut(std::ops::Range<usize>, bool),
    cancelled: &dyn Fn() -> bool,
) -> Option<()> {
    lex_inner(source, 1, |_, _, _| {}, lexeme, Some(cancelled), false).ok()?;
    (!cancelled()).then_some(())
}

pub(crate) fn lex_regions_for_editor(
    source: &str,
    region: impl FnMut(std::ops::Range<usize>, bool, bool),
    cancelled: &dyn Fn() -> bool,
) -> Option<()> {
    lex_inner(source, 1, region, |_, _| {}, Some(cancelled), false).ok()?;
    (!cancelled()).then_some(())
}

fn lex_inner(
    source: &str,
    line: usize,
    mut region: impl FnMut(std::ops::Range<usize>, bool, bool),
    mut lexeme: impl FnMut(std::ops::Range<usize>, bool),
    cancelled: Option<&dyn Fn() -> bool>,
    collect_tokens: bool,
) -> Result<Vec<Token>, Diagnostic> {
    let mut at = 0;
    let mut column = 1;
    let mut next_check = 0;
    let mut out = Vec::new();
    while at < source.len() {
        let c = source[at..]
            .chars()
            .next()
            .expect("byte offset must point to a character boundary");
        check_cancelled(cancelled, column, &mut next_check, line)?;
        let token_column = column;
        if c.is_whitespace() {
            at += c.len_utf8();
            column += 1;
            continue;
        }
        if source[at..].starts_with("//") {
            region(column - 1..source.chars().count(), false, false);
            break;
        }
        if c == '!' {
            if source.as_bytes().get(at + 1) == Some(&b'=') {
                if collect_tokens {
                    out.push(Token {
                        kind: Tk::Ne,
                        column: token_column,
                    });
                }
                at += 2;
                column += 2;
                continue;
            }
            if cancelled.is_some() {
                at += 1;
                column += 1;
                continue;
            }
            return Err(Diagnostic {
                span: Span {
                    line,
                    column: token_column,
                },
                message: "`!` doit être suivi de `=`".into(),
            });
        }
        let single = match c {
            '(' => Some(Tk::LParen),
            ')' => Some(Tk::RParen),
            '[' => Some(Tk::LBracket),
            ']' => Some(Tk::RBracket),
            ',' => Some(Tk::Comma),
            ':' => Some(Tk::Colon),
            '+' => Some(Tk::Plus),
            '-' => Some(Tk::Minus),
            '*' => Some(Tk::Star),
            '/' => Some(Tk::Slash),
            '%' => Some(Tk::Percent),
            _ => None,
        };
        if let Some(kind) = single {
            if collect_tokens {
                out.push(Token {
                    kind,
                    column: token_column,
                });
            }
            at += c.len_utf8();
            column += 1;
            continue;
        }
        match c {
            '=' | '<' | '>' => {
                at += 1;
                column += 1;
                let second = source.as_bytes().get(at) == Some(&b'=');
                let kind = match (c, second) {
                    ('=', _) => Tk::Eq,
                    ('<', true) => Tk::Le,
                    ('<', false) => Tk::Lt,
                    ('>', true) => Tk::Ge,
                    ('>', false) => Tk::Gt,
                    _ => unreachable!(),
                };
                if second {
                    at += 1;
                    column += 1;
                }
                if collect_tokens {
                    out.push(Token {
                        kind,
                        column: token_column,
                    });
                }
            }
            '"' | '\'' => {
                let quote = c;
                at += 1;
                column += 1;
                let content_start = at;
                let mut segment_start = at;
                let mut text: Option<String> = None;
                let mut closed = false;
                while at < source.len() {
                    check_cancelled(cancelled, column, &mut next_check, line)?;
                    let current = source[at..]
                        .chars()
                        .next()
                        .expect("byte offset must point to a character boundary");
                    if current == quote {
                        at += 1;
                        column += 1;
                        closed = true;
                        break;
                    }
                    if current == '\\' && at + 1 < source.len() {
                        if collect_tokens {
                            text.get_or_insert_with(String::new)
                                .push_str(&source[segment_start..at]);
                        }
                        at += 1;
                        column += 1;
                        let next = source[at..]
                            .chars()
                            .next()
                            .expect("escape has a following character");
                        if collect_tokens {
                            text.as_mut().expect("escape initializes the string").push(
                                match next {
                                    'n' => '\n',
                                    't' => '\t',
                                    other => other,
                                },
                            );
                        }
                        at += next.len_utf8();
                        column += 1;
                        segment_start = at;
                    } else {
                        at += current.len_utf8();
                        column += 1;
                    }
                }
                region(token_column - 1..column - 1, true, closed);
                if !closed && cancelled.is_some() {
                    break;
                }
                if !closed {
                    return Err(Diagnostic {
                        span: Span {
                            line,
                            column: token_column,
                        },
                        message: "chaîne non terminée".into(),
                    });
                }
                if collect_tokens {
                    let text = match text {
                        Some(mut text) => {
                            text.push_str(&source[segment_start..at - quote.len_utf8()]);
                            text
                        }
                        None => source[content_start..at - quote.len_utf8()].to_owned(),
                    };
                    out.push(Token {
                        kind: Tk::Text(text),
                        column: token_column,
                    });
                }
            }
            d if d.is_ascii_digit() => {
                let start = at;
                while at < source.len() {
                    check_cancelled(cancelled, column, &mut next_check, line)?;
                    let byte = source.as_bytes()[at];
                    if byte.is_ascii_digit()
                        || byte == b'.'
                            && source
                                .as_bytes()
                                .get(at + 1)
                                .is_some_and(u8::is_ascii_digit)
                    {
                        at += 1;
                        column += 1;
                    } else {
                        break;
                    }
                }
                lexeme(token_column - 1..column - 1, false);
                if collect_tokens {
                    let n = source[start..at].parse().map_err(|_| Diagnostic {
                        span: Span {
                            line,
                            column: token_column,
                        },
                        message: "nombre incorrect".into(),
                    })?;
                    out.push(Token {
                        kind: Tk::Number(n),
                        column: token_column,
                    });
                }
            }
            a if a.is_ascii_alphabetic() || a == '_' => {
                let start = at;
                while at < source.len() {
                    check_cancelled(cancelled, column, &mut next_check, line)?;
                    let byte = source.as_bytes()[at];
                    if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' {
                        at += 1;
                        column += 1;
                    } else {
                        break;
                    }
                }
                lexeme(token_column - 1..column - 1, true);
                if collect_tokens {
                    out.push(Token {
                        kind: Tk::Ident(source[start..at].to_owned()),
                        column: token_column,
                    });
                }
            }
            _ if cancelled.is_some() => {
                at += c.len_utf8();
                column += 1;
            }
            _ => {
                return Err(Diagnostic {
                    span: Span {
                        line,
                        column: token_column,
                    },
                    message: format!("caractère inattendu `{c}`"),
                });
            }
        }
    }
    if collect_tokens {
        out.push(Token {
            kind: Tk::Eof,
            column: source.chars().count() + 1,
        });
    }
    Ok(out)
}

fn check_cancelled(
    cancelled: Option<&dyn Fn() -> bool>,
    column: usize,
    next_check: &mut usize,
    line: usize,
) -> Result<(), Diagnostic> {
    if column >= *next_check {
        if cancelled.is_some_and(|check| check()) {
            return Err(Diagnostic {
                span: Span { line, column },
                message: "inspection cancelled".into(),
            });
        }
        *next_check = column.saturating_add(4096);
    }
    Ok(())
}
