use std::collections::HashMap;
use std::sync::Arc;

use super::lexer::{Tk, Token, tokenize};
use crate::ast::{DeclaredType, Expr, Function, Op, Program, Stmt, Unary};
use crate::diagnostic::{Diagnostic, Span};

struct ExprParser {
    tokens: Vec<Token>,
    at: usize,
    line: usize,
}
impl ExprParser {
    fn parse(source: &str, line: usize) -> Result<Expr, Diagnostic> {
        let tokens = tokenize(source, line)?;
        let mut p = Self {
            tokens,
            at: 0,
            line,
        };
        let expr = p.expression(0)?;
        if p.current().kind != Tk::Eof {
            return Err(p.error("texte après l'expression"));
        }
        Ok(expr)
    }
    fn expression(&mut self, min: u8) -> Result<Expr, Diagnostic> {
        let mut left = self.prefix()?;
        loop {
            if self.take(&Tk::LBracket) {
                let index = self.expression(0)?;
                self.expect(Tk::RBracket, "`]` attendu")?;
                left = Expr::Index(Box::new(left), Box::new(index));
                continue;
            }
            if self.current().kind == Tk::LParen {
                if let Expr::Variable(name) = left {
                    self.at += 1;
                    let mut args = Vec::new();
                    if self.current().kind != Tk::RParen {
                        loop {
                            args.push(self.expression(0)?);
                            if !self.take(&Tk::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(Tk::RParen, "`)` attendu")?;
                    left = Expr::Call(name, args);
                    continue;
                }
            }
            if self.current().kind == Tk::Colon {
                if min <= 0 {
                    let mut items = vec![left];
                    while self.take(&Tk::Colon) {
                        items.push(self.expression(1)?);
                    }
                    left = Expr::List(items);
                    continue;
                }
            }
            let Some((op, prec)) = self.operator() else {
                break;
            };
            if prec < min {
                break;
            }
            self.at += 1;
            let right = self.expression(prec + 1)?;
            left = Expr::Binary(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }
    fn prefix(&mut self) -> Result<Expr, Diagnostic> {
        let tok = self.current().clone();
        match tok.kind {
            Tk::Number(n) => {
                self.at += 1;
                Ok(Expr::Number(n))
            }
            Tk::Text(s) => {
                self.at += 1;
                Ok(Expr::Text(s))
            }
            Tk::Ident(s) if s.eq_ignore_ascii_case("VRAI") || s.eq_ignore_ascii_case("TRUE") => {
                self.at += 1;
                Ok(Expr::Boolean(true))
            }
            Tk::Ident(s) if s.eq_ignore_ascii_case("FAUX") || s.eq_ignore_ascii_case("FALSE") => {
                self.at += 1;
                Ok(Expr::Boolean(false))
            }
            Tk::Ident(s) if s.eq_ignore_ascii_case("NON") || s.eq_ignore_ascii_case("NOT") => {
                self.at += 1;
                Ok(Expr::Unary(Unary::Not, Box::new(self.expression(6)?)))
            }
            Tk::Ident(s) => {
                self.at += 1;
                Ok(Expr::Variable(s))
            }
            Tk::Minus => {
                self.at += 1;
                Ok(Expr::Unary(Unary::Negate, Box::new(self.expression(6)?)))
            }
            Tk::LParen => {
                self.at += 1;
                let expr = self.expression(0)?;
                self.expect(Tk::RParen, "`)` attendu")?;
                Ok(expr)
            }
            Tk::LBracket => {
                self.at += 1;
                let mut values = Vec::new();
                if self.current().kind != Tk::RBracket {
                    loop {
                        values.push(self.expression(0)?);
                        if !self.take(&Tk::Comma) {
                            break;
                        }
                    }
                }
                self.expect(Tk::RBracket, "`]` attendu")?;
                Ok(Expr::List(values))
            }
            _ => Err(Diagnostic {
                span: Span {
                    line: self.line,
                    column: tok.column,
                },
                message: "expression attendue".into(),
            }),
        }
    }
    fn operator(&self) -> Option<(Op, u8)> {
        let v = match &self.current().kind {
            Tk::Ident(s) if s.eq_ignore_ascii_case("OU") => (Op::Or, 1),
            Tk::Ident(s) if s.eq_ignore_ascii_case("ET") => (Op::And, 2),
            Tk::Eq => (Op::Eq, 3),
            Tk::Ne => (Op::Ne, 3),
            Tk::Lt => (Op::Lt, 3),
            Tk::Le => (Op::Le, 3),
            Tk::Gt => (Op::Gt, 3),
            Tk::Ge => (Op::Ge, 3),
            Tk::Plus => (Op::Add, 4),
            Tk::Minus => (Op::Sub, 4),
            Tk::Star => (Op::Mul, 5),
            Tk::Slash => (Op::Div, 5),
            Tk::Percent => (Op::Mod, 5),
            _ => return None,
        };
        Some(v)
    }
    fn current(&self) -> &Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)]
    }
    fn take(&mut self, kind: &Tk) -> bool {
        if std::mem::discriminant(&self.current().kind) == std::mem::discriminant(kind) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, kind: Tk, msg: &str) -> Result<(), Diagnostic> {
        if self.take(&kind) {
            Ok(())
        } else {
            Err(self.error(msg))
        }
    }
    fn error(&self, msg: &str) -> Diagnostic {
        Diagnostic {
            span: Span {
                line: self.line,
                column: self.current().column,
            },
            message: msg.into(),
        }
    }
}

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

struct LineParser<'a> {
    lines: &'a [(usize, &'a str)],
    at: usize,
    declarations: &'a HashMap<String, DeclaredType>,
    fallback_declarations: Option<&'a HashMap<String, DeclaredType>>,
    parameters: &'a [String],
}
impl LineParser<'_> {
    fn block(&mut self, ends: &[&str]) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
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
            if starts_with_ascii_ci(line, "SI ")
                && let Some(alors) = find_ascii_ci(line, " ALORS")
            {
                let condition_text = line[3..alors].trim().trim_matches(['(', ')']);
                let condition =
                    ExprParser::parse(&condition_text, self.line_no()).map_err(|e| vec![e])?;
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
                statements.push(Stmt::If(condition, yes, no));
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
                let start_expr = ExprParser::parse(range[..a_pos].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                let end_expr = ExprParser::parse(range[a_pos + 3..].trim(), self.line_no())
                    .map_err(|e| vec![e])?;
                self.at += 1;
                self.expect_line("DEBUT_POUR")?;
                let body = self.block(&["FIN_POUR"])?;
                self.expect_line("FIN_POUR")?;
                statements.push(Stmt::For(name, start_expr, end_expr, body));
                continue;
            }
            if starts_with_ascii_ci(line, "TANT_QUE ") {
                let Some(pos) = rfind_ascii_ci(line, " FAIRE") else {
                    return Err(vec![self.error("mot-clé FAIRE attendu après TANT_QUE")]);
                };
                let condition_text = line[9..pos].trim().trim_matches(['(', ')']);
                let condition =
                    ExprParser::parse(&condition_text, self.line_no()).map_err(|e| vec![e])?;
                self.at += 1;
                self.expect_line("DEBUT_TANT_QUE")?;
                let body = self.block(&["FIN_TANT_QUE"])?;
                self.expect_line("FIN_TANT_QUE")?;
                statements.push(Stmt::While(condition, body));
                continue;
            }
            if starts_with_ascii_ci(line, "RENVOYER ") {
                let value =
                    ExprParser::parse(line[9..].trim(), self.line_no()).map_err(|e| vec![e])?;
                statements.push(Stmt::Return(value));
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
                let expression = ExprParser::parse(line[skip..].trim(), self.line_no())
                    .map_err(|error| vec![error])?;
                statements.push(Stmt::DisplayCalculation(expression, newline));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "AFFICHER*") || starts_with_ascii_ci(line, "AFFICHER ") {
                let newline = starts_with_ascii_ci(line, "AFFICHER*");
                let skip = "AFFICHER".len() + usize::from(newline);
                let expr =
                    ExprParser::parse(line[skip..].trim(), self.line_no()).map_err(|e| vec![e])?;
                statements.push(Stmt::Display(expr, newline));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "LIRE ") {
                let name = line[5..].trim().to_owned();
                statements.push(Stmt::Read(name));
                self.at += 1;
                continue;
            }
            if line.eq_ignore_ascii_case("PAUSE") {
                statements.push(Stmt::Pause);
                self.at += 1;
                continue;
            }
            if line.eq_ignore_ascii_case("EFFACER_GRAPHIQUE") {
                statements.push(Stmt::Draw("EFFACER_GRAPHIQUE".to_owned(), Vec::new()));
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
                    .map(|source| ExprParser::parse(source, self.line_no()))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| vec![error])?;
                statements.push(Stmt::Draw(command, args));
                self.at += 1;
                continue;
            }
            if starts_with_ascii_ci(line, "APPELER_FONCTION ") {
                let expression =
                    ExprParser::parse(line["APPELER_FONCTION".len()..].trim(), self.line_no())
                        .map_err(|error| vec![error])?;
                if !matches!(expression, Expr::Call(_, _)) {
                    return Err(vec![
                        self.error("un appel de fonction est attendu après APPELER_FONCTION"),
                    ]);
                }
                statements.push(Stmt::Evaluate(expression));
                self.at += 1;
                continue;
            }
            if let Some(pos) = find_ascii_ci(line, " PREND_LA_VALEUR ") {
                let lhs = line[..pos].trim();
                let rhs = line[pos + 17..].trim();
                let (name, index) = if let Some(bracket) = lhs.find('[') {
                    let close = lhs
                        .rfind(']')
                        .ok_or_else(|| vec![self.error("`]` attendu dans l'indice")])?;
                    (
                        lhs[..bracket].trim().to_owned(),
                        Some(
                            ExprParser::parse(&lhs[bracket + 1..close], self.line_no())
                                .map_err(|e| vec![e])?,
                        ),
                    )
                } else {
                    (lhs.to_owned(), None)
                };
                if self.declaration_type(&name).is_none() {
                    return Err(vec![self.error(&format!("variable `{name}` non déclarée"))]);
                }
                let value = ExprParser::parse(rhs, self.line_no()).map_err(|e| vec![e])?;
                statements.push(Stmt::Assign { name, index, value });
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
    fn is_line(&self, expected: &str) -> bool {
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
    fn error(&self, message: &str) -> Diagnostic {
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

fn split_args(source: &str) -> Vec<&str> {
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
