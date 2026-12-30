use super::*;

mod math;
mod statistics;

use statistics::is_list_summary_function;

impl<H: Host> Interpreter<H> {
    pub(super) fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, RuntimeError> {
        let key = name.to_ascii_uppercase();
        if matches!(key.as_str(), "MAX" | "MIN") {
            return math::math_extremum(name, &key, args);
        }
        if key == "STRING.FROMCHARCODE" {
            math::require_arity(name, args, 1)?;
            let code = as_integer(args[0].clone())?;
            if !(0..=127).contains(&code) {
                return Err(err("code ASCII attendu entre 0 et 127"));
            }
            return Ok(Value::Text(char::from(code as u8).to_string()));
        }
        if let Some((receiver, method)) = name.rsplit_once('.') {
            match method.to_ascii_lowercase().as_str() {
                "tostring" => {
                    math::require_arity(name, args, 0)?;
                    let Value::Number(value) = self.variable(receiver)? else {
                        return Err(err("`.toString()` nécessite un nombre"));
                    };
                    return Ok(Value::Text(Value::Number(value).to_string()));
                }
                "substr" => {
                    math::require_arity(name, args, 2)?;
                    let Value::Text(value) = self.variable(receiver)? else {
                        return Err(err("`.substr()` nécessite une chaîne de caractères"));
                    };
                    let start = as_integer(args[0].clone())?;
                    let length = as_integer(args[1].clone())?;
                    let start = if start < 0 {
                        (value.chars().count() as i64 + start).max(0) as usize
                    } else {
                        start as usize
                    };
                    return Ok(Value::Text(
                        value
                            .chars()
                            .skip(start)
                            .take(length.max(0) as usize)
                            .collect(),
                    ));
                }
                "charcodeat" => {
                    math::require_arity(name, args, 1)?;
                    let Value::Text(value) = self.variable(receiver)? else {
                        return Err(err("`.charCodeAt()` nécessite une chaîne de caractères"));
                    };
                    let index = as_index_zero_based(args[0].clone())?;
                    let character = value
                        .chars()
                        .nth(index)
                        .ok_or_else(|| err("position de caractère hors limites"))?;
                    if !character.is_ascii() {
                        return Err(err("le code ASCII n'est pas défini pour ce caractère"));
                    }
                    return Ok(Value::Number(character as u8 as f64));
                }
                _ => {}
            }
        }
        if let Some(expected) = builtin_arity(&key)
            && args.len() != expected
        {
            return Err(err(format!(
                "`{name}` attend {expected} argument(s), reçu {}",
                args.len()
            )));
        }
        if let Some(value) = math::call(self, name, &key, args)? {
            return Ok(value);
        }
        if let Some(value) = statistics::call(&key, args)? {
            return Ok(value);
        }
        if key == "F1" {
            let value = as_number(args[0].clone())?;
            return match self.host.call_local_function("F1", &[Value::Number(value)]) {
                Ok(Some(value)) => match value {
                    Value::Number(_) => Ok(value),
                    _ => Err(err("la fonction F1 doit renvoyer un nombre")),
                },
                Ok(None) => Err(err("la fonction F1 n'est pas configurée par l'hôte")),
                Err(message) => Err(err(message)),
            };
        }
        if self.functions.contains_key(&name.to_ascii_lowercase()) {
            return self.call_function(name, args, false);
        }
        if let Some(value) = self.host.call_local_function(name, args).map_err(err)? {
            Ok(value)
        } else {
            Err(err(&format!("fonction AlgoBox inconnue `{name}`")))
        }
    }
}

fn builtin_arity(name: &str) -> Option<usize> {
    match name {
        "SQRT"
        | "FLOOR"
        | "COS"
        | "SIN"
        | "TAN"
        | "EXP"
        | "LOG"
        | "ABS"
        | "ROUND"
        | "ACOS"
        | "ASIN"
        | "ATAN"
        | "RANDOM"
        | "ALGOBOX_LOI_NORMALE_CR"
        | "ALGOBOX_INVERSE_LOI_NORMALE_CR"
        | "ALGOBOX_FACTORIELLE"
        | "PARSEINT"
        | "PARSEFLOAT"
        | "F1" => Some(if name == "RANDOM" { 0 } else { 1 }),
        "POW"
        | "ALGOBOX_ARRONDIR"
        | "ALGOBOX_ALEA_ENT"
        | "ALGOBOX_NB_COMBINAISONS"
        | "ALGOBOX_COEFF_BINOMIAL" => Some(2),
        "ALGOBOX_LOI_BINOMIALE" | "ALGOBOX_LOI_NORMALE" | "ALGOBOX_INVERSE_LOI_NORMALE" => Some(3),
        name if is_list_summary_function(name) => Some(3),
        _ => None,
    }
}
