use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn eval(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::Text(s) if s.len() > MAX_TEXT_BYTES => Err(err("texte trop long")),
            Expr::Text(s) => Ok(Value::Text(s.clone())),
            Expr::Boolean(b) => Ok(Value::Boolean(*b)),
            Expr::Variable(name) if name.eq_ignore_ascii_case("Math.PI") => {
                Ok(Value::Number(std::f64::consts::PI))
            }
            Expr::Variable(name)
                if name
                    .get(name.len().saturating_sub(".length".len())..)
                    .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".length")) =>
            {
                let base = &name[..name.len() - ".length".len()];
                let Value::Text(value) = self.variable(base)? else {
                    return Err(err("`.length` nécessite une chaîne de caractères"));
                };
                Ok(Value::Number(value.chars().count() as f64))
            }
            Expr::Variable(name) => self.variable(name),
            Expr::List(values) => values
                .iter()
                .map(|v| self.eval(v))
                .collect::<Result<Vec<_>, _>>()
                .map(|items| Value::List(Rc::new(RefCell::new(items)))),
            Expr::Index(list, index) => {
                let Value::List(values) = self.eval(list)? else {
                    return Err(err("indexation d'une valeur non liste"));
                };
                let pos = as_index(self.eval(index)?)?;
                let values = values.borrow();
                Ok(values[list_slot(pos, values.len())?].clone())
            }
            Expr::Unary(op, expr) => {
                let v = self.eval(expr)?;
                match op {
                    Unary::Negate => Ok(Value::Number(-as_number(v)?)),
                    Unary::Not => Ok(Value::Boolean(!as_bool(v)?)),
                }
            }
            Expr::Binary(left, op, right) => {
                let a = self.eval(left)?;
                if matches!(op, Op::And) && !as_bool(a.clone())? {
                    return Ok(Value::Boolean(false));
                }
                if matches!(op, Op::Or) && as_bool(a.clone())? {
                    return Ok(Value::Boolean(true));
                }
                let b = self.eval(right)?;
                self.binary(a, *op, b)
            }
            Expr::Call(name, args) => {
                let values = args
                    .iter()
                    .map(|a| self.eval(a))
                    .collect::<Result<Vec<_>, _>>()?;
                let value = self.call(name, &values)?;
                validate_value(&value)?;
                Ok(value)
            }
        }
    }
}

impl<H: Host> Interpreter<H> {
    pub(super) fn binary(&self, a: Value, op: Op, b: Value) -> Result<Value, RuntimeError> {
        use Op::*;
        match op {
            Add => match (a, b) {
                (Value::Number(x), Value::Number(y)) => Ok(Value::Number(x + y)),
                (Value::Text(mut x), Value::Text(y)) => {
                    if x.len()
                        .checked_add(y.len())
                        .is_none_or(|len| len > MAX_TEXT_BYTES)
                    {
                        return Err(err("texte trop long"));
                    }
                    x.push_str(&y);
                    Ok(Value::Text(x))
                }
                _ => Err(err("types incompatibles pour +")),
            },
            Sub => Ok(Value::Number(as_number(a)? - as_number(b)?)),
            Mul => Ok(Value::Number(as_number(a)? * as_number(b)?)),
            Div => {
                let d = as_number(b)?;
                if d == 0.0 {
                    Err(err("division par zéro"))
                } else {
                    Ok(Value::Number(as_number(a)? / d))
                }
            }
            Mod => {
                let d = as_number(b)?;
                if d == 0.0 {
                    Err(err("reste par zéro"))
                } else {
                    Ok(Value::Number(as_number(a)? % d))
                }
            }
            Eq => Ok(Value::Boolean(a == b)),
            Ne => Ok(Value::Boolean(a != b)),
            Lt | Le | Gt | Ge => {
                let r = match (a, b) {
                    (Value::Number(x), Value::Number(y)) => match op {
                        Lt => x < y,
                        Le => x <= y,
                        Gt => x > y,
                        _ => x >= y,
                    },
                    (Value::Text(x), Value::Text(y)) => match op {
                        Lt => x < y,
                        Le => x <= y,
                        Gt => x > y,
                        _ => x >= y,
                    },
                    _ => return Err(err("comparaison de valeurs incompatibles")),
                };
                Ok(Value::Boolean(r))
            }
            And => Ok(Value::Boolean(as_bool(a)? && as_bool(b)?)),
            Or => Ok(Value::Boolean(as_bool(a)? || as_bool(b)?)),
        }
    }
}
