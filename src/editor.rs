/// A lexical region for source presentation. Ranges count Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRegion {
    pub range: std::ops::Range<usize>,
    pub kind: SourceRegionKind,
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRegionKind {
    Literal,
    Comment,
}

/// Returns native lexer regions, including unfinished literals.
pub fn editor_regions(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<SourceRegion>> {
    let mut regions = Vec::new();
    let mut base = 0;
    for (line_index, line) in source.split('\n').enumerate() {
        if cancelled() {
            return None;
        }
        let mut text = line;
        let mut offset = 0;
        loop {
            let status = crate::syntax::tokenize_with_regions(
                text,
                line_index + 1,
                |range, literal, closed| {
                    regions.push(SourceRegion {
                        range: base + offset + range.start..base + offset + range.end,
                        kind: if literal {
                            SourceRegionKind::Literal
                        } else {
                            SourceRegionKind::Comment
                        },
                        closed,
                    });
                },
            );
            let Err(error) = status else { break };
            if error.message == "chaîne non terminée" {
                break;
            }
            let skip = error.span.column;
            let Some((byte, character)) = text.char_indices().nth(skip.saturating_sub(1)) else {
                break;
            };
            text = &text[byte + character.len_utf8()..];
            offset += skip;
            if text.is_empty() {
                break;
            }
        }
        base += line.chars().count() + 1;
    }
    (!cancelled()).then_some(regions)
}
