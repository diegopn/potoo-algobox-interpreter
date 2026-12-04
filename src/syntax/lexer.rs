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
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        let col = i + 1;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        }
        if c == '!' {
            if chars.get(i + 1) == Some(&'=') {
                out.push(Token {
                    kind: Tk::Ne,
                    column: col,
                });
                i += 2;
                continue;
            }
            return Err(Diagnostic {
                span: Span { line, column: col },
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
            out.push(Token { kind, column: col });
            i += 1;
            continue;
        }
        let mut pair = |b: char, yes: Tk, no: Tk| {
            if chars.get(i + 1) == Some(&b) {
                i += 2;
                yes
            } else {
                i += 1;
                no
            }
        };
        match c {
            '=' => out.push(Token {
                kind: pair('=', Tk::Eq, Tk::Eq),
                column: col,
            }),
            '<' => out.push(Token {
                kind: pair('=', Tk::Le, Tk::Lt),
                column: col,
            }),
            '>' => out.push(Token {
                kind: pair('=', Tk::Ge, Tk::Gt),
                column: col,
            }),
            '"' | '\'' => {
                let quote = c;
                i += 1;
                let mut text = String::new();
                while i < chars.len() && chars[i] != quote {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        text.push(match chars[i] {
                            'n' => '\n',
                            't' => '\t',
                            other => other,
                        });
                    } else {
                        text.push(chars[i]);
                    }
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(Diagnostic {
                        span: Span { line, column: col },
                        message: "chaîne non terminée".into(),
                    });
                }
                i += 1;
                out.push(Token {
                    kind: Tk::Text(text),
                    column: col,
                });
            }
            d if d.is_ascii_digit() => {
                let begin = i;
                i += 1;
                while i < chars.len()
                    && (chars[i].is_ascii_digit()
                        || (chars[i] == '.'
                            && chars.get(i + 1).is_some_and(|v| v.is_ascii_digit())))
                {
                    i += 1;
                }
                let text: String = chars[begin..i].iter().collect();
                let n = text.parse().map_err(|_| Diagnostic {
                    span: Span { line, column: col },
                    message: "nombre incorrect".into(),
                })?;
                out.push(Token {
                    kind: Tk::Number(n),
                    column: col,
                });
            }
            a if a.is_ascii_alphabetic() || a == '_' => {
                let begin = i;
                i += 1;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
                {
                    i += 1;
                }
                out.push(Token {
                    kind: Tk::Ident(chars[begin..i].iter().collect()),
                    column: col,
                });
            }
            _ => {
                return Err(Diagnostic {
                    span: Span { line, column: col },
                    message: format!("caractère inattendu `{c}`"),
                });
            }
        }
    }
    out.push(Token {
        kind: Tk::Eof,
        column: source.chars().count() + 1,
    });
    Ok(out)
}
