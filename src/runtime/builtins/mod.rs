use super::*;

mod math;
mod statistics;

use math::{
    math_extremum, parse_integer_prefix, parse_real_prefix, require_arity, round_to_decimal_places,
};
use statistics::{
    inverse_standard_normal, is_list_summary_function, list_summary, standard_normal_cdf,
};

impl<H: Host> Interpreter<H> {
    pub(super) fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, RuntimeError> {
        let key = name.to_ascii_uppercase();
        if matches!(key.as_str(), "MAX" | "MIN") {
            return math_extremum(name, &key, args);
        }
        if key == "STRING.FROMCHARCODE" {
            require_arity(name, args, 1)?;
            let code = as_integer(args[0].clone())?;
            if !(0..=127).contains(&code) {
                return Err(err("code ASCII attendu entre 0 et 127"));
            }
            let character = char::from(code as u8);
            return Ok(Value::Text(character.to_string()));
        }
        if let Some((receiver, method)) = name.rsplit_once('.') {
            match method.to_ascii_lowercase().as_str() {
                "tostring" => {
                    require_arity(name, args, 0)?;
                    let Value::Number(value) = self.variable(receiver)? else {
                        return Err(err("`.toString()` nécessite un nombre"));
                    };
                    return Ok(Value::Text(Value::Number(value).to_string()));
                }
                "substr" => {
                    require_arity(name, args, 2)?;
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
                    let length = length.max(0) as usize;
                    return Ok(Value::Text(
                        value.chars().skip(start).take(length).collect(),
                    ));
                }
                "charcodeat" => {
                    require_arity(name, args, 1)?;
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
        let n = |i: usize| {
            args.get(i)
                .cloned()
                .ok_or_else(|| err("argument manquant"))
                .and_then(as_number)
        };
        if matches!(key.as_str(), "MATH.MAX" | "MATH.MIN") {
            return math_extremum(name, &key[5..], args);
        }
        let numeric = match key.as_str() {
            "SQRT" => Some(n(0)?.sqrt()),
            "POW" => Some(n(0)?.powf(n(1)?)),
            "FLOOR" => Some(n(0)?.floor()),
            "COS" => Some(n(0)?.cos()),
            "SIN" => Some(n(0)?.sin()),
            "TAN" => Some(n(0)?.tan()),
            "EXP" => Some(n(0)?.exp()),
            "LOG" => Some(n(0)?.ln()),
            "ABS" => Some(n(0)?.abs()),
            "ROUND" => Some((n(0)? + 0.5).floor()),
            "ACOS" => Some(n(0)?.acos()),
            "ASIN" => Some(n(0)?.asin()),
            "ATAN" => Some(n(0)?.atan()),
            "ALGOBOX_ARRONDIR" => {
                let value = n(0)?;
                let precision = n(1)?;
                Some(round_to_decimal_places(value, precision)?)
            }
            "RANDOM" => {
                let value = self.host.random_real(0.0, 1.0).map_err(err)?;
                if !value.is_finite() || !(0.0..1.0).contains(&value) {
                    return Err(err(
                        "l'hôte doit fournir une valeur pseudo-aléatoire dans [0, 1)",
                    ));
                }
                Some(value)
            }
            "ALGOBOX_ALEA_ENT" => {
                let low = as_integer(
                    args.first()
                        .cloned()
                        .ok_or_else(|| err("borne basse manquante"))?,
                )?;
                let high = as_integer(
                    args.get(1)
                        .cloned()
                        .ok_or_else(|| err("borne haute manquante"))?,
                )?;
                if low > high {
                    return Err(err("borne basse supérieure à la borne haute"));
                }
                let value = self.host.random_integer(low, high).map_err(err)?;
                if value < low || value > high {
                    return Err(err("l'hôte a renvoyé un entier hors des bornes demandées"));
                }
                Some(value as f64)
            }
            "ALGOBOX_FACTORIELLE" => {
                let value = as_integer(args[0].clone())?;
                if !(0..70).contains(&value) {
                    return Err(err("la factorielle AlgoBox accepte un entier de 0 à 69"));
                }
                Some((1..=value).fold(1.0, |result, factor| result * factor as f64))
            }
            _ => None,
        };
        if let Some(value) = numeric {
            return Ok(Value::Number(value));
        }
        match key.as_str() {
            "PARSEINT" => {
                require_arity(name, args, 1)?;
                let Value::Text(value) = &args[0] else {
                    return Err(err("`parseInt` nécessite une chaîne de caractères"));
                };
                Ok(Value::Number(parse_integer_prefix(value)))
            }
            "PARSEFLOAT" => {
                require_arity(name, args, 1)?;
                let Value::Text(value) = &args[0] else {
                    return Err(err("`parseFloat` nécessite une chaîne de caractères"));
                };
                Ok(Value::Number(parse_real_prefix(value)))
            }
            name if is_list_summary_function(name) => list_summary(name, args),
            "ALGOBOX_NB_COMBINAISONS" | "ALGOBOX_COEFF_BINOMIAL" => {
                let n = as_integer(args.first().cloned().ok_or_else(|| err("n manquant"))?)?;
                let p = as_integer(args.get(1).cloned().ok_or_else(|| err("p manquant"))?)?;
                if n < 0 || n > 100 || p < 0 || p > n {
                    return Err(err("paramètres binomiaux hors limites"));
                }
                let k = p.min(n - p);
                let mut r = 1.0;
                for i in 0..k {
                    r *= ((n - i) as f64) / ((i + 1) as f64);
                }
                Ok(Value::Number(r))
            }
            "ALGOBOX_LOI_BINOMIALE" => {
                let trials = as_integer(args.first().cloned().ok_or_else(|| err("n manquant"))?)?;
                let probability =
                    as_number(args.get(1).cloned().ok_or_else(|| err("p manquant"))?)?;
                let successes = as_integer(args.get(2).cloned().ok_or_else(|| err("k manquant"))?)?;
                if trials < 0
                    || trials > 100
                    || successes < 0
                    || successes > trials
                    || !(0.0..=1.0).contains(&probability)
                {
                    return Err(err("paramètres de loi binomiale hors limites"));
                }
                let k = successes.min(trials - successes);
                let mut coefficient = 1.0;
                for i in 0..k {
                    coefficient *= (trials - i) as f64 / (i + 1) as f64;
                }
                Ok(Value::Number(
                    coefficient
                        * probability.powf(successes as f64)
                        * (1.0 - probability).powf((trials - successes) as f64),
                ))
            }
            "ALGOBOX_LOI_NORMALE_CR" => Ok(Value::Number(standard_normal_cdf(n(0)?))),
            "ALGOBOX_LOI_NORMALE" => {
                let mean = n(0)?;
                let deviation = n(1)?;
                if !mean.is_finite() || !deviation.is_finite() || deviation <= 0.0 {
                    return Err(err("l'écart-type doit être strictement positif"));
                }
                Ok(Value::Number(standard_normal_cdf(
                    (n(2)? - mean) / deviation,
                )))
            }
            "ALGOBOX_INVERSE_LOI_NORMALE_CR" => Ok(Value::Number(inverse_standard_normal(n(0)?)?)),
            "ALGOBOX_INVERSE_LOI_NORMALE" => {
                let mean = n(0)?;
                let deviation = n(1)?;
                if !mean.is_finite() || !deviation.is_finite() || deviation <= 0.0 {
                    return Err(err("l'écart-type doit être strictement positif"));
                }
                Ok(Value::Number(
                    mean + deviation * inverse_standard_normal(n(2)?)?,
                ))
            }
            "F1" => {
                let value = n(0)?;
                match self.host.call_local_function("F1", &[Value::Number(value)]) {
                    Ok(Some(value)) => match value {
                        Value::Number(_) => Ok(value),
                        _ => Err(err("la fonction F1 doit renvoyer un nombre")),
                    },
                    Ok(None) => Err(err("la fonction F1 n'est pas configurée par l'hôte")),
                    Err(message) => Err(err(message)),
                }
            }
            _ if self.functions.contains_key(&name.to_ascii_lowercase()) => {
                self.call_function(name, args)
            }
            _ => {
                if let Some(value) = self.host.call_local_function(name, args).map_err(err)? {
                    Ok(value)
                } else {
                    Err(err(&format!("fonction AlgoBox inconnue `{name}`")))
                }
            }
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
