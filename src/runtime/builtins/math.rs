use super::super::*;

pub(super) fn require_arity(
    name: &str,
    args: &[Value],
    expected: usize,
) -> Result<(), RuntimeError> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(err(format!(
            "`{name}` attend {expected} argument(s), reçu {}",
            args.len()
        )))
    }
}

pub(super) fn math_extremum(name: &str, key: &str, args: &[Value]) -> Result<Value, RuntimeError> {
    let maximum = key.eq_ignore_ascii_case("MAX");
    let mut result = if maximum {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };
    for argument in args {
        let value = as_number(argument.clone())?;
        if value.is_nan() {
            return Ok(Value::Number(f64::NAN));
        }
        result = if maximum {
            result.max(value)
        } else {
            result.min(value)
        };
    }
    if args.is_empty() && name.ends_with(".MAX") {
        Ok(Value::Number(f64::NEG_INFINITY))
    } else if args.is_empty() && name.ends_with(".MIN") {
        Ok(Value::Number(f64::INFINITY))
    } else {
        Ok(Value::Number(result))
    }
}

pub(super) fn round_to_decimal_places(value: f64, precision: f64) -> Result<f64, RuntimeError> {
    if !value.is_finite() || !precision.is_finite() {
        return Err(err("ALGOBOX_ARRONDIR exige des nombres finis"));
    }
    let digits = precision.trunc();
    if !(0.0..=100.0).contains(&digits) {
        return Err(err(
            "la précision d'ALGOBOX_ARRONDIR doit être comprise entre 0 et 100",
        ));
    }
    if value.abs() >= 1.0e21 || value == 0.0 {
        return Ok(value);
    }

    let negative = value.is_sign_negative();
    let magnitude = value.abs();
    let decimal_places = digits as usize;
    let magnitude = if is_exact_decimal_rounding_tie(magnitude, decimal_places) {
        magnitude.next_up()
    } else {
        magnitude
    };
    let fixed = format!("{magnitude:.decimal_places$}");
    let signed = if negative { format!("-{fixed}") } else { fixed };
    signed
        .parse::<f64>()
        .map_err(|_| err("ALGOBOX_ARRONDIR n'a pas pu produire un nombre"))
}

pub(super) fn is_exact_decimal_rounding_tie(value: f64, decimal_places: usize) -> bool {
    if value == 0.0 || !value.is_finite() {
        return false;
    }
    let bits = value.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1_u64 << 52) - 1);
    let (significand, binary_exponent) = if exponent == 0 {
        (fraction, -1074)
    } else {
        ((1_u64 << 52) | fraction, exponent - 1023 - 52)
    };
    let scaled_exponent = binary_exponent + decimal_places as i32;
    if scaled_exponent >= 0 {
        return false;
    }
    let denominator_power = (-scaled_exponent) as u32;
    significand.trailing_zeros().saturating_add(1) == denominator_power
}

pub(super) fn parse_integer_prefix(source: &str) -> f64 {
    let source = source
        .trim_start_matches(|character: char| character.is_whitespace() || character == '\u{feff}');
    let (negative, unsigned) = match source.as_bytes().first() {
        Some(b'-') => (true, &source[1..]),
        Some(b'+') => (false, &source[1..]),
        _ => (false, source),
    };
    let (radix, digits) = if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        (16_u32, &unsigned[2..])
    } else {
        (10_u32, unsigned)
    };
    let mut value = 0.0_f64;
    let mut found_digit = false;
    for character in digits.chars() {
        let Some(digit) = character.to_digit(radix) else {
            break;
        };
        found_digit = true;
        value = value * radix as f64 + digit as f64;
    }
    if !found_digit {
        return f64::NAN;
    }
    if negative { -value } else { value }
}

pub(super) fn parse_real_prefix(source: &str) -> f64 {
    let source = source
        .trim_start_matches(|character: char| character.is_whitespace() || character == '\u{feff}');
    let bytes = source.as_bytes();
    let mut end = 0;
    if matches!(bytes.first(), Some(b'+') | Some(b'-')) {
        end = 1;
    }
    let sign_end = end;
    if source
        .get(end..)
        .is_some_and(|rest| rest.starts_with("Infinity"))
    {
        let sign = &source[..sign_end];
        return if sign == "-" {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }

    let integer_start = end;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let mut has_digit = end > integer_start;
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        let fractional_start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        has_digit |= end > fractional_start;
    }
    if !has_digit {
        return f64::NAN;
    }
    let significand_end = end;
    if matches!(bytes.get(end), Some(b'e') | Some(b'E')) {
        let mut exponent_end = end + 1;
        if matches!(bytes.get(exponent_end), Some(b'+') | Some(b'-')) {
            exponent_end += 1;
        }
        let exponent_start = exponent_end;
        while bytes.get(exponent_end).is_some_and(u8::is_ascii_digit) {
            exponent_end += 1;
        }
        if exponent_end > exponent_start {
            end = exponent_end;
        } else {
            end = significand_end;
        }
    }
    source[..end].parse().unwrap_or(f64::NAN)
}
