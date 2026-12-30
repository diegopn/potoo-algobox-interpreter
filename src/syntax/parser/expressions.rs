use super::*;
use crate::ast::{Expr, Op, Unary};
use crate::catalog::keyword as kw;

pub(super) struct ExprParser {
    tokens: Vec<Token>,
    at: usize,
    line: usize,
    depth: usize,
    operators: usize,
}
impl ExprParser {
    pub(super) fn parse(source: &str, line: usize) -> Result<Expr, Diagnostic> {
        let tokens = tokenize(source, line)?;
        let mut p = Self {
            tokens,
            at: 0,
            line,
            depth: 0,
            operators: 0,
        };
        let expr = p.expression(0)?;
        if p.current().kind != Tk::Eof {
            return Err(p.error("texte après l'expression"));
        }
        Ok(expr)
    }
    fn expression(&mut self, min: u8) -> Result<Expr, Diagnostic> {
        if self.depth >= 32 {
            return Err(self.error("profondeur maximale d'expression dépassée"));
        }
        self.depth += 1;
        let result = self.expression_inner(min);
        self.depth -= 1;
        result
    }
    fn expression_inner(&mut self, min: u8) -> Result<Expr, Diagnostic> {
        let mut left = self.prefix()?;
        loop {
            if self.take(&Tk::LBracket) {
                self.operators += 1;
                if self.operators > 128 {
                    return Err(self.error("expression trop complexe"));
                }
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
            self.operators += 1;
            if self.operators > 128 {
                return Err(self.error("expression trop complexe"));
            }
            self.at += 1;
            if matches!(self.current().kind, Tk::Plus | Tk::Minus) {
                return Err(
                    self.error("encadrez l’opérande signé entre parenthèses, par exemple 3 + (-2)")
                );
            }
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
            Tk::Ident(s)
                if s.eq_ignore_ascii_case(kw::VRAI) || s.eq_ignore_ascii_case(kw::TRUE) =>
            {
                self.at += 1;
                Ok(Expr::Boolean(true))
            }
            Tk::Ident(s)
                if s.eq_ignore_ascii_case(kw::FAUX) || s.eq_ignore_ascii_case(kw::FALSE) =>
            {
                self.at += 1;
                Ok(Expr::Boolean(false))
            }
            Tk::Ident(s) if s.eq_ignore_ascii_case(kw::NON) || s.eq_ignore_ascii_case(kw::NOT) => {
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
            Tk::Ident(s) if s.eq_ignore_ascii_case(kw::OU) => (Op::Or, 1),
            Tk::Ident(s) if s.eq_ignore_ascii_case(kw::ET) => (Op::And, 2),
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
