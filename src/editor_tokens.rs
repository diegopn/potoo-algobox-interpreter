/// A token for source presentation. Ranges count Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorToken {
    pub range: std::ops::Range<usize>,
    pub kind: EditorTokenKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTokenKind {
    Keyword,
    Number,
    Identifier,
}

/// Returns lexer tokens, including identifiers not in the language catalog.
/// Open strings and comments are excluded. Cancellation discards partial results.
pub fn editor_tokens(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<EditorToken>> {
    use std::sync::OnceLock;

    // The longest match wins, including commands with a trailing *.
    static CATALOG: OnceLock<[Vec<&'static str>; 128]> = OnceLock::new();
    let catalog = CATALOG.get_or_init(|| {
        let mut groups: [Vec<&str>; 128] = std::array::from_fn(|_| Vec::new());
        for &word in crate::LANGUAGE_KEYWORDS
            .iter()
            .chain(crate::BUILTIN_FUNCTIONS)
        {
            groups[word.as_bytes()[0].to_ascii_lowercase() as usize].push(word);
        }
        for group in &mut groups {
            group.sort_unstable_by_key(|word| std::cmp::Reverse(word.len()));
        }
        groups
    });
    let mut result = Vec::new();
    let mut base = 0;
    for line in source.split('\n') {
        if cancelled() {
            return None;
        }

        let ascii = line.is_ascii();
        let (mut character_cursor, mut byte_cursor) = (0, 0);
        let mut consumed = 0;
        let mut interrupted = false;
        let collect = |range: std::ops::Range<usize>, word: bool| {
            let mut process = || -> Option<()> {
                if range.start < consumed {
                    return Some(());
                }
                if cancelled() {
                    return None;
                }
                let start = range.start;
                let mut end = range.end;
                let kind = if !word {
                    EditorTokenKind::Number
                } else {
                    let start_byte = if ascii {
                        start
                    } else {
                        byte_cursor += line[byte_cursor..]
                            .char_indices()
                            .nth(start.checked_sub(character_cursor)?)?
                            .0;
                        character_cursor = start;
                        byte_cursor
                    };
                    // Native identifiers contain only ASCII characters.
                    let end_byte = start_byte + (end - start);
                    let group = line.as_bytes()[start_byte].to_ascii_lowercase() as usize;
                    let matched = catalog[group].iter().find_map(|keyword| {
                        let candidate_end = start_byte.checked_add(keyword.len())?;
                        let candidate = line.get(start_byte..candidate_end)?;
                        if candidate_end < end_byte || !candidate.eq_ignore_ascii_case(keyword) {
                            return None;
                        }
                        if keyword
                            .as_bytes()
                            .last()
                            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
                            && line
                                .as_bytes()
                                .get(candidate_end)
                                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
                        {
                            return None;
                        }
                        Some(start + keyword.chars().count())
                    });
                    if let Some(keyword_end) = matched {
                        end = keyword_end;
                        EditorTokenKind::Keyword
                    } else {
                        EditorTokenKind::Identifier
                    }
                };
                consumed = end;
                result.push(EditorToken {
                    range: base + start..base + end,
                    kind,
                });
                Some(())
            };
            if !interrupted && process().is_none() {
                interrupted = true;
            }
        };
        crate::syntax::lex_for_editor(line, collect, cancelled)?;
        if interrupted {
            return None;
        }
        base += if ascii {
            line.len()
        } else {
            line.chars().count()
        } + 1;
    }
    (!cancelled()).then_some(result)
}
