use super::expressions::ExprParser;
use super::*;
use crate::ast::{Expr, Stmt};

pub(super) struct LineParser<'a> {
    pub(super) lines: &'a [(usize, &'a str)],
    pub(super) columns: &'a [usize],
    pub(super) at: usize,
    pub(super) declarations: &'a HashMap<String, DeclaredType>,
    pub(super) fallback_declarations: Option<&'a HashMap<String, DeclaredType>>,
    pub(super) parameters: &'a [String],
    pub(super) depth: usize,
}
impl LineParser<'_> {
    fn parse_expression(&self, source: &str, line: usize) -> Result<Expr, Diagnostic> {
        let (_, text) = self.lines[self.at];
        let offset = text
            .find(source)
            .map_or(0, |byte| text[..byte].chars().count());
        let column = self.columns.get(line - 1).copied().unwrap_or(1) + offset;
        ExprParser::parse(source, line).map_err(|mut diagnostic| {
            diagnostic.span.column += column - 1;
            diagnostic
        })
    }

    pub(super) fn block(&mut self, ends: &[&str]) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
        if self.depth >= 32 {
            return Err(vec![self.error("profondeur maximale des blocs dépassée")]);
        }
        self.depth += 1;
        let result = self.block_inner(ends);
        self.depth -= 1;
        result
    }
    fn block_inner(&mut self, ends: &[&str]) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        while self.at < self.lines.len() {
            let line = self.lines[self.at].1;
            if line.is_empty() || line.starts_with("//") {
                self.at += 1;
                continue;
            }
            if ends.iter().any(|e| line.eq_ignore_ascii_case(e)) {
                break;
            }
            let line_no = self.line_no();
            macro_rules! push_stmt {
                ($stmt:expr) => {
                    statements.push(Stmt::Located(line_no, Box::new($stmt)))
                };
            }
            if starts_with_ascii_ci(line, "SI ")
                && let Some(alors) = find_ascii_ci(line, " ALORS")
            {
                if alors < 3 {
                    return Err(vec![self.error("condition SI manquante")]);
                }
                let suffix = line[alors + " ALORS".len()..].trim();
                if !suffix.is_empty() && !suffix.starts_with("//") {
                    return Err(vec![self.error("texte après ALORS")]);
                }
                let condition_text = line[3..alors].trim();
                let condition = self
                    .parse_expression(&condition_text, self.line_no())
                    .map_err(|e| vec![e])?;
                self.at += 1;
                self.expect_line("DEBUT_SI")?;
                let yes = self.block(&["FIN_SI"])?;
                self.expect_line("FIN_SI")?;
                let mut no = Vec::new();
                if self.is_line("SINON") {
                    self.at += 1;
                    self.expect_line("DEBUT_SINON")?;
                    no = self.block(&["FIN_SINON"])?;
                    self.expect_line("FIN_SINON")?;
                }
                push_stmt!(Stmt::If(condition, yes, no));
                continue;
            }
            if starts_with_ascii_ci(line, "POUR ") {
                let rest = &line[5..];
                let Some(split) = find_ascii_ci(rest, " ALLANT_DE ") else {
                    return Err(vec![self.error(
                        "syntaxe POUR attendue: POUR variable ALLANT_DE début A fin",
                    )]);
                };
                let name = rest[..split].trim().to_owned();
                match self.declaration_type(&name) {
                    Some(DeclaredType::Number) => {}
                    Some(_) => {
                        return Err(vec![
                            self.error("la variable POUR doit être de type NOMBRE"),
                        ]);
                    }
                    None => {
                        return Err(vec![
                            self.error(&format!("variable POUR `{name}` non déclarée")),
                        ]);
                    }
                }
                let range = &rest[split + 11..];
                let Some(a_pos) = find_ascii_ci(range, " A ") else {
                    return Err(vec![self.error("`A` attendu dans la borne POUR")]);
                };
                let start_expr = self
                    .parse_expression(range[..a_pos].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                let end_expr = self
                    .parse_expression(range[a_pos + 3..].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                self.at += 1;
                self.expect_line("DEBUT_POUR")?;
                let body = self.block(&["FIN_POUR"])?;
                self.expect_line("FIN_POUR")?;
                push_stmt!(Stmt::For(name, start_expr, end_expr, body));
                continue;
            }
            if starts_with_ascii_ci(line, "TANT_QUE ") {
                let Some(pos) = rfind_ascii_ci(line, " FAIRE") else {
                    return Err(vec![self.error("mot-clé FAIRE attendu après TANT_QUE")]);
                };
                if pos < 9 {
                    return Err(vec![self.error("condition TANT_QUE manquante")]);
                }
                let suffix = line[pos + " FAIRE".len()..].trim();
                if !suffix.is_empty() && !suffix.starts_with("//") {
                    return Err(vec![self.error("texte après FAIRE")]);
                }
                let condition_text = line[9..pos].trim();
                let condition = self
                    .parse_expression(&condition_text, self.line_no())
                    .map_err(|e| vec![e])?;
                self.at += 1;
                self.expect_line("DEBUT_TANT_QUE")?;
                let body = self.block(&["FIN_TANT_QUE"])?;
                self.expect_line("FIN_TANT_QUE")?;
                push_stmt!(Stmt::While(condition, body));
                continue;
            }
            if starts_with_ascii_ci(line, "RENVOYER ") {
                let value = self
                    .parse_expression(line[9..].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                push_stmt!(Stmt::Return(value));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "AFFICHERCALCUL*")
                || starts_with_ascii_ci(line, "AFFICHERCALCUL ")
            {
                let newline = starts_with_ascii_ci(line, "AFFICHERCALCUL*");
                let skip = if newline {
                    "AFFICHERCALCUL*".len()
                } else {
                    "AFFICHERCALCUL".len()
                };
                let expression = self
                    .parse_expression(line[skip..].trim(), self.line_no())
                    .map_err(|error| vec![error])?;
                push_stmt!(Stmt::DisplayCalculation(expression, newline));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "AFFICHER*") || starts_with_ascii_ci(line, "AFFICHER ") {
                let newline = starts_with_ascii_ci(line, "AFFICHER*");
                let skip = "AFFICHER".len() + usize::from(newline);
                let expr = self
                    .parse_expression(line[skip..].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                push_stmt!(Stmt::Display(expr, newline));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "LIRE ") {
                let target = self
                    .parse_expression(line[5..].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                let (name, index) = match target {
                    Expr::Variable(name) => (name, None),
                    Expr::Index(base, index) => match *base {
                        Expr::Variable(name) => (name, Some(*index)),
                        _ => return Err(vec![self.error("cible de LIRE invalide")]),
                    },
                    _ => return Err(vec![self.error("cible de LIRE invalide")]),
                };
                if self.declaration_type(&name).is_none() {
                    return Err(vec![self.error("variable de LIRE non déclarée")]);
                }
                push_stmt!(Stmt::Read { name, index });
                self.at += 1;
                continue;
            }
            if line.eq_ignore_ascii_case("PAUSE") {
                push_stmt!(Stmt::Pause);
                self.at += 1;
                continue;
            }
            if line.eq_ignore_ascii_case("EFFACER_GRAPHIQUE") {
                push_stmt!(Stmt::Draw("EFFACER_GRAPHIQUE".to_owned(), Vec::new()));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "TRACER_POINT")
                || starts_with_ascii_ci(line, "TRACER_SEGMENT")
            {
                let (command, coordinates) =
                    parse_drawing_statement(&line).map_err(|message| vec![self.error(&message)])?;
                let args = coordinates
                    .iter()
                    .map(|source| self.parse_expression(source, self.line_no()))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| vec![error])?;
                push_stmt!(Stmt::Draw(command, args));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "APPELER_FONCTION ") {
                let expression = self
                    .parse_expression(line["APPELER_FONCTION".len()..].trim(), self.line_no())
                    .map_err(|error| vec![error])?;
                if !matches!(expression, Expr::Call(_, _)) {
                    return Err(vec![
                        self.error("un appel de fonction est attendu après APPELER_FONCTION"),
                    ]);
                }
                push_stmt!(Stmt::Evaluate(expression));
                self.at += 1;
                continue;
            }
            if let Some(pos) = find_ascii_ci(line, " PREND_LA_VALEUR ") {
                let lhs = line[..pos].trim();
                let rhs = line[pos + 17..].trim();
                let (name, index) = if let Some(bracket) = lhs.find('[') {
                    let close = lhs
                        .rfind(']')
                        .filter(|close| *close > bracket && lhs[*close + 1..].trim().is_empty())
                        .ok_or_else(|| vec![self.error("`]` attendu dans l'indice")])?;
                    (
                        lhs[..bracket].trim().to_owned(),
                        Some(
                            self.parse_expression(&lhs[bracket + 1..close], self.line_no())
                                .map_err(|e| vec![e])?,
                        ),
                    )
                } else {
                    (lhs.to_owned(), None)
                };
                if self.declaration_type(&name).is_none() {
                    return Err(vec![self.error(&format!("variable `{name}` non déclarée"))]);
                }
                let value = self
                    .parse_expression(rhs, self.line_no())
                    .map_err(|e| vec![e])?;
                push_stmt!(Stmt::Assign { name, index, value });
                self.at += 1;
                continue;
            }
            return Err(vec![self.error("instruction AlgoBox non reconnue")]);
        }
        Ok(statements)
    }
    fn expect_line(&mut self, expected: &str) -> Result<(), Vec<Diagnostic>> {
        if self.is_line(expected) {
            self.at += 1;
            Ok(())
        } else {
            Err(vec![self.error(&format!("ligne `{expected}` attendue"))])
        }
    }
    pub(super) fn is_line(&self, expected: &str) -> bool {
        self.lines
            .get(self.at)
            .is_some_and(|(_, s)| s.eq_ignore_ascii_case(expected))
    }
    fn declaration_type(&self, name: &str) -> Option<DeclaredType> {
        if self
            .parameters
            .iter()
            .any(|parameter| parameter.eq_ignore_ascii_case(name))
        {
            return Some(DeclaredType::Number);
        }
        let key = name.to_ascii_lowercase();
        self.declarations
            .get(&key)
            .or_else(|| self.fallback_declarations.and_then(|types| types.get(&key)))
            .copied()
    }
    fn line_no(&self) -> usize {
        self.lines.get(self.at).map(|(n, _)| *n).unwrap_or(1)
    }
    pub(super) fn error(&self, message: &str) -> Diagnostic {
        Diagnostic {
            span: Span {
                line: self.line_no(),
                column: 1,
            },
            message: message.into(),
        }
    }
}

fn parse_drawing_statement(line: &str) -> Result<(String, Vec<String>), String> {
    let trimmed = line.trim();
    let (base, coordinate_count) = if starts_with_ascii_ci(trimmed, "TRACER_POINT") {
        ("TRACER_POINT", 2)
    } else if starts_with_ascii_ci(trimmed, "TRACER_SEGMENT") {
        ("TRACER_SEGMENT", 4)
    } else {
        return Err("commande graphique AlgoBox inconnue".into());
    };
    let suffix = trimmed
        .get(base.len()..)
        .ok_or_else(|| "commande graphique AlgoBox incorrecte".to_owned())?;
    let (color, remainder) = if let Some(color_suffix) = suffix.strip_prefix('_') {
        let color_end = color_suffix
            .find(char::is_whitespace)
            .unwrap_or(color_suffix.len());
        let color = &color_suffix[..color_end];
        let normalized = match color.to_ascii_lowercase().as_str() {
            "rouge" => "Rouge",
            "vert" => "Vert",
            "bleu" => "Bleu",
            "blanc" => "Blanc",
            _ => return Err(format!("couleur de tracé AlgoBox inconnue `{color}`")),
        };
        (Some(normalized), color_suffix[color_end..].trim())
    } else {
        (None, suffix.trim())
    };
    if !suffix.is_empty()
        && !suffix.starts_with('_')
        && !suffix.chars().next().is_some_and(char::is_whitespace)
    {
        return Err(format!("instruction `{base}` mal formée"));
    }
    let (first, rest) = take_parenthesized_pair(remainder)?;
    let mut coordinates = first;
    if coordinate_count == 4 {
        let segment_rest = rest
            .trim_start()
            .strip_prefix("->")
            .ok_or_else(|| "`->` attendu entre les extrémités du segment".to_owned())?
            .trim_start();
        let (second, trailing) = take_parenthesized_pair(segment_rest)?;
        if !trailing.trim().is_empty() {
            return Err("texte après les coordonnées du segment".into());
        }
        coordinates.extend(second);
    } else if !rest.trim().is_empty() {
        return Err("texte après les coordonnées du point".into());
    }
    let command = match color {
        Some(color) => format!("{base}_{color}"),
        None => base.to_owned(),
    };
    Ok((command, coordinates))
}

fn take_parenthesized_pair(source: &str) -> Result<(Vec<String>, &str), String> {
    let source = source.trim_start();
    let Some(after_open) = source.strip_prefix('(') else {
        return Err("coordonnées graphiques devem estar entre parênteses".into());
    };
    let mut depth = 1_i32;
    let mut quote = None;
    let mut close_at = None;
    for (index, character) in after_open.char_indices() {
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close_at = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_at = close_at.ok_or_else(|| "`)` attendu après as coordenadas".to_owned())?;
    let inner = &after_open[..close_at];
    let coordinates = split_args(inner);
    if coordinates.len() != 2 || coordinates.iter().any(|coordinate| coordinate.is_empty()) {
        return Err("cada ponto ou extremidade exige duas coordenadas".into());
    }
    Ok((
        coordinates.into_iter().map(str::to_owned).collect(),
        &after_open[close_at + 1..],
    ))
}

pub(super) fn split_args(source: &str) -> Vec<&str> {
    let mut args = Vec::new();
    let (mut depth, mut quoted, mut start) = (0_i32, None, 0_usize);
    for (i, c) in source.char_indices() {
        if let Some(q) = quoted {
            if c == q {
                quoted = None
            }
        } else {
            match c {
                '"' | '\'' => quoted = Some(c),
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if depth == 0 => {
                    args.push(source[start..i].trim());
                    start = i + 1
                }
                _ => {}
            }
        }
    }
    args.push(source[start..].trim());
    args
}
