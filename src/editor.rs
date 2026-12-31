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
    for line in source.split('\n') {
        if cancelled() {
            return None;
        }
        crate::syntax::lex_regions_for_editor(
            line,
            |range, literal, closed| {
                regions.push(SourceRegion {
                    range: base + range.start..base + range.end,
                    kind: if literal {
                        SourceRegionKind::Literal
                    } else {
                        SourceRegionKind::Comment
                    },
                    closed,
                });
            },
            cancelled,
        )?;
        base += line.chars().count() + 1;
    }
    (!cancelled()).then_some(regions)
}
