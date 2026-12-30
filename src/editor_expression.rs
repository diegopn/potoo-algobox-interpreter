use crate::catalog::keyword as kw;
use crate::syntax::{Tk, find_ascii_ci, rfind_ascii_ci, tokenize};
use crate::{SourceConstruct as C, editor_regions, source_info};

/// Original source text for a recognized instruction.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorExpression {
    pub text: Option<String>,
    pub target: Option<String>,
    /// Byte range of the first integer literal in `text`, excluding any sign.
    pub integer_range: Option<std::ops::Range<usize>>,
}

fn integer_range(text: &str) -> Option<std::ops::Range<usize>> {
    let offsets: Vec<_> = text
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(text.len()))
        .collect();
    let tokens = tokenize(text, 1)
        .ok()?
        .into_iter()
        .map(|token| (token.column, matches!(token.kind, Tk::Number(_))));
    for (column, is_number) in tokens {
        if !is_number {
            continue;
        }
        let start = *offsets.get(column.checked_sub(1)?)?;
        let end = start
            + text
                .as_bytes()
                .get(start..)?
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
        if end == start || text.as_bytes().get(end) == Some(&b'.') {
            continue;
        }
        return Some(start..end);
    }
    None
}

fn nonempty(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn without_outer_parentheses(text: &str, line: usize) -> &str {
    let text = text.trim();
    let Ok(tokens) = tokenize(text, line) else {
        return text;
    };
    if !matches!(tokens.first().map(|t| &t.kind), Some(Tk::LParen)) {
        return text;
    }
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            Tk::LParen => depth += 1,
            Tk::RParen => {
                depth -= 1;
                if depth == 0 {
                    return if matches!(tokens.get(index + 1).map(|t| &t.kind), Some(Tk::Eof)) {
                        &text[1..text.len() - 1]
                    } else {
                        text
                    };
                }
            }
            _ => {}
        }
    }
    text
}

fn header_construct(header: &str) -> Option<C> {
    let upper = header.to_ascii_uppercase();
    let (open, close, construct) = if upper.starts_with(kw::trailing::SI) {
        (kw::DEBUT_SI, kw::FIN_SI, C::Decision)
    } else if upper.starts_with(kw::trailing::TANT_QUE) {
        (kw::DEBUT_TANT_QUE, kw::FIN_TANT_QUE, C::Loop)
    } else {
        return None;
    };
    let fragment =
        format!("VARIABLES\nDEBUT_ALGORITHME\n{header}\n{open}\n{close}\nFIN_ALGORITHME");
    crate::parse(&fragment).ok().map(|_| construct)
}

/// Return source text at a one-based statement position. Incomplete blocks
/// can still expose a valid condition header.
pub fn editor_expression(source: &str, line: usize, column: usize) -> Option<EditorExpression> {
    let raw = source.lines().nth(line.checked_sub(1)?)?;
    let comment = editor_regions(raw, &|| false)?
        .into_iter()
        .find(|region| region.kind == crate::SourceRegionKind::Comment)
        .map_or(raw.chars().count(), |region| region.range.start);
    let end = raw
        .char_indices()
        .nth(comment)
        .map_or(raw.len(), |(byte, _)| byte);
    let mut statement = raw[..end].trim();
    if let Some((prefix, rest)) = statement.split_once(": ")
        && !prefix.is_empty()
        && prefix.chars().all(|c| c.is_ascii_digit())
    {
        statement = rest.trim_start();
    }
    let start = raw.find(statement)?;
    if column == 0 || column > raw[..start].chars().count() + 1 {
        return None;
    }
    let construct = source_info(source, line)
        .map(|info| info.construct)
        .or_else(|| header_construct(statement))?;
    let mut result = EditorExpression::default();
    match construct {
        C::Decision => {
            let end = find_ascii_ci(statement, kw::leading::ALORS)?;
            result.text = nonempty(without_outer_parentheses(
                &statement[kw::SI.len()..end],
                line,
            ));
        }
        C::Loop
            if statement
                .to_ascii_uppercase()
                .starts_with(kw::trailing::TANT_QUE) =>
        {
            let end = rfind_ascii_ci(statement, kw::leading::FAIRE)?;
            result.text = nonempty(without_outer_parentheses(
                &statement[kw::TANT_QUE.len()..end],
                line,
            ));
        }
        C::Assignment => {
            let operator = find_ascii_ci(statement, kw::surrounded::PREND_LA_VALEUR)?;
            result.target = nonempty(&statement[..operator]);
            result.text = nonempty(&statement[operator + kw::surrounded::PREND_LA_VALEUR.len()..]);
        }
        C::Input => result.target = nonempty(&statement[kw::LIRE.len()..]),
        C::Output => {
            let command = source_info(source, line)?.name?;
            result.text = nonempty(&statement[command.len()..]);
        }
        C::Return => result.text = nonempty(&statement[kw::RENVOYER.len()..]),
        _ => return None,
    }
    result.integer_range = result.text.as_deref().and_then(integer_range);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::{EditorExpression, editor_expression};

    #[test]
    fn original_parts_follow_the_native_grammar() {
        let source = "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nx PREND_LA_VALEUR 2 + 3 // note\nSI (x > 0) ALORS\nTANT_QUE (x < 4) FAIRE";
        assert_eq!(
            editor_expression(source, 4, 1),
            Some(EditorExpression {
                text: Some("2 + 3".into()),
                target: Some("x".into()),
                integer_range: Some(0..1),
            })
        );
        assert_eq!(
            editor_expression(source, 5, 1).unwrap().text.as_deref(),
            Some("x > 0")
        );
        assert_eq!(
            editor_expression(source, 6, 1).unwrap().text.as_deref(),
            Some("x < 4")
        );
    }
}

#[cfg(test)]
mod integer_range_tests {
    use super::integer_range;

    #[test]
    fn skips_strings_and_reals_and_excludes_the_sign() {
        let text = "'é42' + 3.5 + (-12) + 7";
        let start = text.find("12").unwrap();
        assert_eq!(integer_range(text), Some(start..start + 2));
        assert_eq!(integer_range("'12' + 3.0"), None);
    }
}
