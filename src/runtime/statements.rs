use super::*;

impl<H: Host> Interpreter<H> {
    fn notify_statement(&mut self, location: Span) -> Result<(), RuntimeError> {
        if self.host.is_debugging() {
            let mut variables: Vec<_> = self
                .variables
                .iter()
                .filter(|(name, _)| {
                    self.frames.last().is_none_or(|frame| {
                        self.global_names.contains(*name) || frame.contains(*name)
                    })
                })
                .map(|(name, value)| VariableSnapshot {
                    name: name.clone(),
                    value: value.to_string(),
                })
                .collect();
            variables.sort_by(|a, b| a.name.cmp(&b.name));
            self.host
                .on_statement(&ExecutionPoint {
                    location,
                    variables,
                })
                .map_err(err)?;
            if self.host.should_stop() {
                return Err(err("exécution interrompue par l'hôte"));
            }
        }
        Ok(())
    }

    pub(super) fn block(&mut self, statements: &[Stmt]) -> Result<Option<Value>, RuntimeError> {
        let previous = self.location;
        let result = self.block_inner(statements);
        if matches!(result, Ok(None)) {
            self.location = previous;
        }
        result
    }

    fn block_inner(&mut self, statements: &[Stmt]) -> Result<Option<Value>, RuntimeError> {
        for stmt in statements {
            let stmt = if let Stmt::Located(line, inner) = stmt {
                let location = Span {
                    line: *line,
                    column: self.columns.get(line - 1).copied().unwrap_or(1),
                };
                self.location = Some(location);
                self.tick()?;
                self.notify_statement(location)?;
                inner.as_ref()
            } else {
                self.tick()?;
                stmt
            };
            match stmt {
                Stmt::Located(..) => unreachable!("nested statement location"),
                Stmt::Assign { name, index, value } => {
                    let val = self.eval(value)?;
                    if let Some(index) = index {
                        let pos = as_index(self.eval(index)?)?;
                        let target = self.variable(name)?;
                        let Value::List(items) = target else {
                            return Err(err("indexation sur une variable non liste"));
                        };
                        match val {
                            Value::Number(number) => {
                                let mut items = items.borrow_mut();
                                let slot = list_slot(pos, items.len())?;
                                items[slot] = Value::Number(number);
                            }
                            Value::List(values) => {
                                let values = values.borrow().clone();
                                if values
                                    .iter()
                                    .any(|value| !matches!(value, Value::Number(_)))
                                {
                                    return Err(err(
                                        "une liste AlgoBox ne contient que des nombres",
                                    ));
                                }
                                let mut items = items.borrow_mut();
                                let start = pos - 1;
                                if start > items.len() {
                                    return Err(err(&format!(
                                        "poste de liste {pos} hors limites 1..={}",
                                        items.len() + 1
                                    )));
                                }
                                for (offset, value) in values.into_iter().enumerate() {
                                    let slot = start + offset;
                                    if let Some(existing) = items.get_mut(slot) {
                                        *existing = value;
                                    } else {
                                        items.push(value);
                                    }
                                }
                            }
                            _ => {
                                return Err(err("une liste AlgoBox ne contient que des nombres"));
                            }
                        }
                    } else {
                        self.set(name, val)?;
                    }
                }
                Stmt::Read(name) => {
                    let input = self.host.input().map_err(err)?;
                    let value = match self.types.get(&name.to_ascii_lowercase()) {
                        Some(DeclaredType::Number) => Value::Number(
                            input
                                .trim()
                                .parse()
                                .map_err(|_| err("entrée numérique attendue"))?,
                        ),
                        Some(DeclaredType::Text) => Value::Text(input),
                        Some(DeclaredType::Boolean) => {
                            match input.trim().to_ascii_lowercase().as_str() {
                                "true" | "vrai" => Value::Boolean(true),
                                "false" | "faux" => Value::Boolean(false),
                                _ => return Err(err("valeur logique attendue")),
                            }
                        }
                        Some(DeclaredType::List) => {
                            let values = input
                                .split(':')
                                .map(|part| {
                                    part.trim()
                                        .parse::<f64>()
                                        .map(Value::Number)
                                        .map_err(|_| err("liste attendue: nombres séparés par `:`"))
                                })
                                .collect::<Result<Vec<_>, _>>()?;
                            Value::List(Rc::new(RefCell::new(values)))
                        }
                        None => return Err(err("variable non déclarée")),
                    };
                    self.set(name, value)?;
                }
                Stmt::Display(expr, newline) => {
                    let value = self.eval(expr)?;
                    self.host.display(&value, *newline).map_err(err)?;
                    self.note_output()?;
                }
                Stmt::DisplayCalculation(expression, newline) => {
                    let value = Value::Number(as_number(self.eval(expression)?)?);
                    self.host.display(&value, *newline).map_err(err)?;
                    self.note_output()?;
                }
                Stmt::Evaluate(expression) => {
                    self.eval(expression)?;
                }
                Stmt::If(cond, yes, no) => {
                    if as_bool(self.eval(cond)?)? {
                        if let Some(value) = self.block(yes)? {
                            return Ok(Some(value));
                        }
                    } else {
                        if let Some(value) = self.block(no)? {
                            return Ok(Some(value));
                        }
                    }
                }
                Stmt::For(name, start, end, body) => {
                    let location = self.location;
                    let first = as_number(self.eval(start)?)?;
                    let last = as_number(self.eval(end)?)?;
                    if first <= last {
                        let mut n = first;
                        let mut iterations = 0;
                        while n <= last {
                            self.tick_loop_iteration(&mut iterations, "POUR")?;
                            self.tick()?;
                            if iterations > 1
                                && let Some(location) = location
                            {
                                self.notify_statement(location)?;
                            }
                            self.set(name, Value::Number(n))?;
                            if let Some(value) = self.block(body)? {
                                return Ok(Some(value));
                            }
                            let next = n + 1.0;
                            if next == n {
                                break;
                            }
                            n = next;
                        }
                    }
                }
                Stmt::While(cond, body) => {
                    let location = self.location;
                    let mut iterations = 0;
                    loop {
                        if iterations > 0
                            && let Some(location) = location
                        {
                            self.notify_statement(location)?;
                        }
                        if !as_bool(self.eval(cond)?)? {
                            break;
                        }
                        self.tick_loop_iteration(&mut iterations, "TANT_QUE")?;
                        self.tick()?;
                        if let Some(value) = self.block(body)? {
                            return Ok(Some(value));
                        }
                    }
                }
                Stmt::Pause => self.host.pause().map_err(err)?,
                Stmt::Draw(command, args) => {
                    let values = args
                        .iter()
                        .map(|x| self.eval(x))
                        .collect::<Result<Vec<_>, _>>()?;
                    self.host.draw(command, &values).map_err(err)?;
                }
                Stmt::Return(expression) => return Ok(Some(self.eval(expression)?)),
            }
        }
        Ok(None)
    }
}
