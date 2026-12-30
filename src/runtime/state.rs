use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn variable(&self, name: &str) -> Result<Value, RuntimeError> {
        let key = name.to_ascii_lowercase();
        self.frames
            .last()
            .and_then(|(vars, _)| vars.get(&key))
            .or_else(|| self.variables.get(&key))
            .cloned()
            .ok_or_else(|| err(format!("variable '{name}' non déclarée")))
    }
    pub(super) fn type_of(&self, name: &str) -> Option<DeclaredType> {
        let key = name.to_ascii_lowercase();
        self.frames
            .last()
            .and_then(|(_, types)| types.get(&key))
            .or_else(|| self.types.get(&key))
            .copied()
    }
    pub(super) fn set(&mut self, name: &str, value: Value) -> Result<(), RuntimeError> {
        validate_value(&value)?;
        let key = name.to_ascii_lowercase();
        let ty = self
            .type_of(name)
            .ok_or_else(|| err(format!("variable '{name}' non déclarée")))?;
        let valid = matches!(
            (ty, &value),
            (DeclaredType::Number, Value::Number(_))
                | (DeclaredType::Text, Value::Text(_))
                | (DeclaredType::Boolean, Value::Boolean(_))
                | (DeclaredType::List, Value::List(_))
        );
        let numeric_list = !matches!(ty, DeclaredType::List)
            || matches!(&value, Value::List(items) if items.borrow().iter().all(|item| matches!(item, Value::Number(_))));
        if !valid || !numeric_list {
            return Err(err(format!("valeur incompatible avec le type de '{name}'")));
        }
        if let Some((variables, types)) = self.frames.last_mut()
            && types.contains_key(&key)
        {
            variables.insert(key, value);
        } else {
            self.variables.insert(key, value);
        }
        Ok(())
    }
    pub(super) fn tick(&mut self) -> Result<(), RuntimeError> {
        if self.host.should_stop() {
            return Err(err("exécution interrompue par l'hôte"));
        }
        self.instructions = self.instructions.saturating_add(1);
        Ok(())
    }

    pub(super) fn note_output(&mut self) -> Result<(), RuntimeError> {
        self.outputs_since_confirmation += 1;
        if self.outputs_since_confirmation == 1_000 {
            if !self
                .host
                .confirm_continue_after_output_limit()
                .map_err(err)?
            {
                return Err(err("exécution arrêtée après 1 000 affichages"));
            }
            self.outputs_since_confirmation = 0;
        }
        Ok(())
    }

    pub(super) fn tick_loop_iteration(
        &mut self,
        loop_iterations: &mut usize,
        loop_kind: &str,
    ) -> Result<(), RuntimeError> {
        if *loop_iterations >= 500_000 {
            return Err(err(format!(
                "limite de 500000 itérations {loop_kind} dépassée"
            )));
        }
        if self.loop_iterations >= 5_000_000 {
            return Err(err("limite globale de cinq millions d'itérations dépassée"));
        }
        *loop_iterations += 1;
        self.loop_iterations += 1;
        Ok(())
    }
}
