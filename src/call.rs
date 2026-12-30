#[derive(Debug)]
enum Kind {
    Name(String),
    Symbol(char),
    Other,
}

type Token = (usize, Kind);

// Token columns and source slices use character and byte offsets respectively.
fn offsets(source: &str) -> Vec<usize> {
    source
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(source.len()))
        .collect()
}

fn group(
    source: &str,
    tokens: &[Token],
    open: usize,
    bytes: &[usize],
) -> Option<(Vec<String>, usize)> {
    let mut start = *bytes.get(tokens.get(open)?.0)?; // just after the opening parenthesis
    let mut stack = Vec::new();
    let mut args = Vec::new();
    for (index, (column, kind)) in tokens.iter().enumerate().skip(open + 1) {
        let at = *bytes.get(column.checked_sub(1)?)?;
        match kind {
            Kind::Symbol('(' | '[') => {
                if let Kind::Symbol(c) = kind {
                    stack.push(*c);
                }
            }
            Kind::Symbol(')') if stack.is_empty() => {
                let last = source.get(start..at)?.trim();
                if !last.is_empty() {
                    args.push(last.to_owned());
                }
                return Some((args, index + 1));
            }
            Kind::Symbol(')' | ']') => {
                let expected = if matches!(kind, Kind::Symbol(')')) {
                    '('
                } else {
                    '['
                };
                if stack.pop() != Some(expected) {
                    return None;
                }
            }
            Kind::Symbol(',') if stack.is_empty() => {
                args.push(source.get(start..at)?.trim().to_owned());
                start = *bytes.get(*column)?;
            }
            _ => {}
        }
    }
    None
}

fn parenthesized(
    source: &str,
    tokens: &[Token],
    name_at: usize,
) -> Option<(String, Vec<String>, usize)> {
    let (Kind::Name(name), _) = (&tokens.get(name_at)?.1, tokens.get(name_at)?.0) else {
        return None;
    };
    if !matches!(tokens.get(name_at + 1)?.1, Kind::Symbol('(')) {
        return None;
    }
    let bytes = offsets(source);
    let (arguments, next) = group(source, tokens, name_at + 1, &bytes)?;
    Some((name.clone(), arguments, next))
}

use crate::catalog::keyword as kw;
use crate::syntax::{Tk as T, tokenize};

// The APPELER_FONCTION command wraps a call expression. Graphics commands
// contain parenthesized coordinates and segment commands contain two pairs.
pub fn call_at(source: &str, line: usize, column: usize) -> Option<(String, Vec<String>)> {
    let raw = source.lines().nth(line.checked_sub(1)?)?;
    let tokens: Vec<Token> = tokenize(raw, line)
        .ok()?
        .into_iter()
        .map(|token| {
            let kind = match token.kind {
                T::Ident(name) => Kind::Name(name),
                T::LParen => Kind::Symbol('('),
                T::RParen => Kind::Symbol(')'),
                T::LBracket => Kind::Symbol('['),
                T::RBracket => Kind::Symbol(']'),
                T::Comma => Kind::Symbol(','),
                T::Minus => Kind::Symbol('-'),
                T::Gt => Kind::Symbol('>'),
                _ => Kind::Other,
            };
            (token.column, kind)
        })
        .collect();
    let mut index = tokens.iter().position(|(at, _)| *at >= column)?;
    if matches!(&tokens[index].1, Kind::Name(name) if name.eq_ignore_ascii_case(kw::APPELER_FONCTION))
    {
        index += 1;
    }
    let (name, mut arguments, next) = parenthesized(raw, &tokens, index)?;
    if name
        .get(..kw::TRACER_SEGMENT.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(kw::TRACER_SEGMENT))
        && matches!(tokens.get(next)?.1, Kind::Symbol('-'))
        && matches!(tokens.get(next + 1)?.1, Kind::Symbol('>'))
        && matches!(tokens.get(next + 2)?.1, Kind::Symbol('('))
    {
        let (second, _) = group(raw, &tokens, next + 2, &offsets(raw))?;
        arguments.extend(second);
    }
    Some((name, arguments))
}

#[cfg(test)]
mod tests {
    use super::call_at;

    #[test]
    fn preserves_function_and_graphics_arguments() {
        let source = "  APPELER_FONCTION foo([1, 2], bar('a,b', 3), \"é\") // trailing";
        assert_eq!(
            call_at(source, 1, 3),
            Some((
                "foo".into(),
                vec!["[1, 2]".into(), "bar('a,b', 3)".into(), "\"é\"".into()]
            ))
        );
        assert_eq!(
            call_at("TRACER_SEGMENT_Rouge (1, 2) -> (foo(3, 4), 5)", 1, 1),
            Some((
                "TRACER_SEGMENT_Rouge".into(),
                vec!["1".into(), "2".into(), "foo(3, 4)".into(), "5".into()]
            ))
        );
        assert_eq!(call_at("APPELER_FONCTION foo(1", 1, 1), None);
        assert_eq!(call_at("PAUSE", 1, 1), None);
    }
}
