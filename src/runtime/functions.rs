use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn call_function(
        &mut self,
        name: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let function = self
            .functions
            .get(&name.to_ascii_lowercase())
            .cloned()
            .ok_or_else(|| err("fonction introuvable"))?;
        if args.len() != function.parameters.len() {
            return Err(err(&format!(
                "la fonction `{}` attend {} argument(s), reçu {}",
                function.name,
                function.parameters.len(),
                args.len()
            )));
        }
        if self.call_depth >= 256 {
            return Err(err("profondeur maximale de récursion dépassée"));
        }
        let mut names: Vec<String> = function
            .parameters
            .iter()
            .map(|n| n.to_ascii_lowercase())
            .collect();
        names.extend(function.declarations.keys().cloned());
        names.sort();
        names.dedup();
        let saved: HashMap<String, (Option<Value>, Option<DeclaredType>)> = names
            .iter()
            .map(|key| {
                (
                    key.clone(),
                    (
                        self.variables.get(key).cloned(),
                        self.types.get(key).copied(),
                    ),
                )
            })
            .collect();
        for (parameter, value) in function.parameters.iter().zip(args.iter().cloned()) {
            let key = parameter.to_ascii_lowercase();
            self.types.insert(key.clone(), value_type(&value));
            self.variables.insert(key, value);
        }
        for (name, ty) in &function.declarations {
            self.types.insert(name.clone(), *ty);
            self.variables.insert(name.clone(), default_value(*ty));
        }
        self.call_depth += 1;
        self.frames.push(names.into_iter().collect());
        let caller_location = self.location;
        let result = self.block(&function.body);
        if result.is_ok() {
            self.location = caller_location;
        }
        self.frames.pop();
        self.call_depth -= 1;
        for (key, (variable, ty)) in saved {
            if let Some(value) = variable {
                self.variables.insert(key.clone(), value);
            } else {
                self.variables.remove(&key);
            }
            if let Some(ty) = ty {
                self.types.insert(key.clone(), ty);
            } else {
                self.types.remove(&key);
            }
        }
        match result? {
            Some(value) => Ok(value),
            None => Err(err(&format!(
                "la fonction `{}` n'a pas renvoyé de valeur",
                function.name
            ))),
        }
    }
}
