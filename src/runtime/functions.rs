use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn call_function(
        &mut self,
        name: &str,
        args: &[Value],
        allow_no_return: bool,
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
        if self.call_depth >= 32 {
            return Err(err("profondeur maximale de récursion dépassée"));
        }
        let mut types = function.declarations.clone();
        let mut variables: HashMap<String, Value> = types
            .iter()
            .map(|(name, ty)| (name.clone(), default_value(*ty)))
            .collect();
        for (parameter, value) in function.parameters.iter().zip(args.iter().cloned()) {
            let key = parameter.to_ascii_lowercase();
            types.insert(key.clone(), value_type(&value));
            variables.insert(key, value);
        }
        self.call_depth += 1;
        self.frames.push((variables, types));
        let caller_location = self.location;
        let result = self.block(&function.body);
        if result.is_ok() {
            self.location = caller_location;
        }
        self.frames.pop();
        self.call_depth -= 1;
        match result? {
            Some(value) => Ok(value),
            None if allow_no_return => Ok(Value::Number(0.0)),
            None => Err(err(&format!(
                "la fonction `{}` n'a pas renvoyé de valeur",
                function.name
            ))),
        }
    }
}
