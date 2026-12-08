use super::*;

pub(super) fn as_number(value: Value) -> Result<f64, RuntimeError> {
    if let Value::Number(n) = value {
        Ok(n)
    } else {
        Err(err("nombre attendu"))
    }
}
pub(super) fn value_type(value: &Value) -> DeclaredType {
    match value {
        Value::Number(_) => DeclaredType::Number,
        Value::Text(_) => DeclaredType::Text,
        Value::Boolean(_) => DeclaredType::Boolean,
        Value::List(_) => DeclaredType::List,
    }
}
pub(super) fn default_value(ty: DeclaredType) -> Value {
    match ty {
        DeclaredType::Number => Value::Number(0.0),
        DeclaredType::Text => Value::Text(String::new()),
        DeclaredType::Boolean => Value::Boolean(false),
        DeclaredType::List => Value::List(Rc::new(RefCell::new(Vec::new()))),
    }
}
pub(super) fn as_integer(value: Value) -> Result<i64, RuntimeError> {
    let n = as_number(value)?;
    if n.fract() != 0.0 || !n.is_finite() || n < i64::MIN as f64 || n >= 9_223_372_036_854_775_808.0
    {
        Err(err("entier attendu"))
    } else {
        Ok(n as i64)
    }
}
pub(super) fn as_bool(value: Value) -> Result<bool, RuntimeError> {
    if let Value::Boolean(v) = value {
        Ok(v)
    } else {
        Err(err("valeur logique attendue"))
    }
}
pub(super) fn as_index(value: Value) -> Result<usize, RuntimeError> {
    let n = as_integer(value)?;
    if n < 1 {
        Err(err("les indices de liste commencent à 1"))
    } else {
        Ok(n as usize)
    }
}
pub(super) fn list_slot(index: usize, len: usize) -> Result<usize, RuntimeError> {
    if index == 0 || index > len {
        Err(err(&format!(
            "poste de liste {index} hors limites 1..={len}"
        )))
    } else {
        Ok(index - 1)
    }
}

pub(super) fn as_index_zero_based(value: Value) -> Result<usize, RuntimeError> {
    let index = as_integer(value)?;
    if index < 0 {
        Err(err("la position de caractère ne peut pas être négative"))
    } else {
        usize::try_from(index).map_err(|_| err("position de caractère hors limites"))
    }
}
