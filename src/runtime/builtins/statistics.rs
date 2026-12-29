use super::super::*;
use super::math::require_arity;

pub(super) fn call(name: &str, args: &[Value]) -> Result<Option<Value>, RuntimeError> {
    let value = match name {
        name if is_list_summary_function(name) => list_summary(name, args)?,
        "ALGOBOX_NB_COMBINAISONS" | "ALGOBOX_COEFF_BINOMIAL" => {
            let n = as_integer(args.first().cloned().ok_or_else(|| err("n manquant"))?)?;
            let p = as_integer(args.get(1).cloned().ok_or_else(|| err("p manquant"))?)?;
            if n < 0 || n > 100 || p < 0 || p > n {
                return Err(err("paramètres binomiaux hors limites"));
            }
            let k = p.min(n - p);
            let mut result = 1.0;
            for index in 0..k {
                result *= (n - index) as f64 / (index + 1) as f64;
            }
            Value::Number(result)
        }
        "ALGOBOX_LOI_BINOMIALE" => {
            let trials = as_integer(args.first().cloned().ok_or_else(|| err("n manquant"))?)?;
            let probability = as_number(args.get(1).cloned().ok_or_else(|| err("p manquant"))?)?;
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
            for index in 0..k {
                coefficient *= (trials - index) as f64 / (index + 1) as f64;
            }
            Value::Number(
                coefficient
                    * probability.powf(successes as f64)
                    * (1.0 - probability).powf((trials - successes) as f64),
            )
        }
        "ALGOBOX_LOI_NORMALE_CR" => Value::Number(standard_normal_cdf(as_number(args[0].clone())?)),
        "ALGOBOX_LOI_NORMALE" => {
            let mean = as_number(args[0].clone())?;
            let deviation = as_number(args[1].clone())?;
            if !mean.is_finite() || !deviation.is_finite() || deviation <= 0.0 {
                return Err(err("l'écart-type doit être strictement positif"));
            }
            Value::Number(standard_normal_cdf(
                (as_number(args[2].clone())? - mean) / deviation,
            ))
        }
        "ALGOBOX_INVERSE_LOI_NORMALE_CR" => {
            Value::Number(inverse_standard_normal(as_number(args[0].clone())?)?)
        }
        "ALGOBOX_INVERSE_LOI_NORMALE" => {
            let mean = as_number(args[0].clone())?;
            let deviation = as_number(args[1].clone())?;
            if !mean.is_finite() || !deviation.is_finite() || deviation <= 0.0 {
                return Err(err("l'écart-type doit être strictement positif"));
            }
            Value::Number(mean + deviation * inverse_standard_normal(as_number(args[2].clone())?)?)
        }
        _ => return Ok(None),
    };
    Ok(Some(value))
}

pub(super) fn is_list_summary_function(name: &str) -> bool {
    matches!(
        name,
        "ALGOBOX_SOMME"
            | "ALGOBOX_MOYENNE"
            | "ALGOBOX_VARIANCE"
            | "ALGOBOX_ECART_TYPE"
            | "ALGOBOX_MEDIANE"
            | "ALGOBOX_QUARTILE1"
            | "ALGOBOX_QUARTILE3"
            | "ALGOBOX_QUARTILE1_BIS"
            | "ALGOBOX_QUARTILE3_BIS"
            | "ALGOBOX_MINIMUM"
            | "ALGOBOX_MAXIMUM"
            | "ALGOBOX_POS_MINIMUM"
            | "ALGOBOX_POS_MAXIMUM"
    )
}

pub(super) fn list_summary(name: &str, args: &[Value]) -> Result<Value, RuntimeError> {
    require_arity(name, args, 3)?;
    let Value::List(items) = &args[0] else {
        return Err(err("une liste de nombres est attendue"));
    };
    let items = items.borrow();
    let first = as_index(args[1].clone())?;
    let last = as_index(args[2].clone())?;
    let start = list_slot(first, items.len())?;
    let end = list_slot(last, items.len())?;
    if start > end {
        return Err(err("intervalle de liste inversé"));
    }
    let numbers = items[start..=end]
        .iter()
        .cloned()
        .map(as_number)
        .collect::<Result<Vec<_>, _>>()?;
    if numbers.iter().any(|number| !number.is_finite()) {
        return Err(err("les opérations statistiques exigent des nombres finis"));
    }
    let count = numbers.len();

    let result = match name {
        "ALGOBOX_SOMME" => numbers.iter().sum(),
        "ALGOBOX_MOYENNE" => mean(&numbers),
        "ALGOBOX_VARIANCE" => variance(&numbers),
        "ALGOBOX_ECART_TYPE" => variance(&numbers).sqrt(),
        "ALGOBOX_MINIMUM" => numbers.iter().copied().fold(f64::INFINITY, f64::min),
        "ALGOBOX_MAXIMUM" => numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "ALGOBOX_POS_MINIMUM" | "ALGOBOX_POS_MAXIMUM" => {
            let selected = if name == "ALGOBOX_POS_MINIMUM" {
                numbers
                    .iter()
                    .enumerate()
                    .min_by(|(_, left), (_, right)| left.total_cmp(right))
            } else {
                numbers
                    .iter()
                    .enumerate()
                    .max_by(|(_, left), (_, right)| left.total_cmp(right))
            }
            .map(|(index, _)| index)
            .ok_or_else(|| err("intervalle de liste vide"))?;
            return Ok(Value::Number((first + selected) as f64));
        }
        "ALGOBOX_MEDIANE" => median(numbers.clone()),
        "ALGOBOX_QUARTILE1" | "ALGOBOX_QUARTILE3" => {
            if count < 4 {
                return Err(err("les quartiles exigent au moins 4 valeurs"));
            }
            let mut sorted = numbers.clone();
            sorted.sort_by(f64::total_cmp);
            let midpoint = count / 2;
            let half = if name == "ALGOBOX_QUARTILE1" {
                &sorted[..midpoint]
            } else if count % 2 == 0 {
                &sorted[midpoint..]
            } else {
                &sorted[midpoint + 1..]
            };
            median(half.to_vec())
        }
        "ALGOBOX_QUARTILE1_BIS" | "ALGOBOX_QUARTILE3_BIS" => {
            if count < 4 {
                return Err(err("les quartiles exigent au moins 4 valeurs"));
            }
            let mut sorted = numbers;
            sorted.sort_by(f64::total_cmp);
            let fraction = if name == "ALGOBOX_QUARTILE1_BIS" {
                0.25
            } else {
                0.75
            };
            let rank = ((count as f64 * fraction).ceil() as usize).max(1);
            sorted[rank - 1]
        }
        _ => return Err(err(format!("fonction de liste inconnue `{name}`"))),
    };
    Ok(Value::Number(result))
}

fn mean(numbers: &[f64]) -> f64 {
    let count = numbers.len() as f64;
    numbers.iter().map(|number| number / count).sum()
}

fn variance(numbers: &[f64]) -> f64 {
    let origin = numbers[0];
    let count = numbers.len() as f64;
    let offset = numbers
        .iter()
        .map(|number| (number - origin) / count)
        .sum::<f64>();
    numbers
        .iter()
        .map(|number| ((number - origin) - offset).powi(2) / count)
        .sum()
}

pub(super) fn median(mut sorted: Vec<f64>) -> f64 {
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        let (left, right) = (sorted[middle - 1], sorted[middle]);
        if left.is_sign_negative() == right.is_sign_negative() {
            left + (right - left) / 2.0
        } else {
            (left + right) / 2.0
        }
    } else {
        sorted[middle]
    }
}

pub(super) fn standard_normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let density = 0.398_942_280_401_432_7 * (-0.5 * x * x).exp();
    let tail = density
        * t
        * (0.319_381_53
            + t * (-0.356_563_782
                + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    if x >= 0.0 { 1.0 - tail } else { tail }
}

pub(super) fn inverse_standard_normal(probability: f64) -> Result<f64, RuntimeError> {
    if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return Err(err("la probabilité doit être comprise entre 0 et 1"));
    }
    if probability == 0.0 {
        return Ok(f64::NEG_INFINITY);
    }
    if probability == 1.0 {
        return Ok(f64::INFINITY);
    }
    let (mut lower, mut upper) = (-38.0, 38.0);
    for _ in 0..128 {
        let middle = (lower + upper) / 2.0;
        if standard_normal_cdf(middle) < probability {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    Ok((lower + upper) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::{mean, median, variance};

    #[test]
    fn statistics_avoid_overflow_and_cancellation() {
        assert_eq!(mean(&[1e308, 1e308]), 1e308);
        assert_eq!(mean(&[-1e308, 1e308]), 0.0);
        assert_eq!(median(vec![1e308, 1e308]), 1e308);
        assert_eq!(median(vec![-1e308, 1e308]), 0.0);
        assert_eq!(variance(&[1e16, 1e16 + 2.0]), 1.0);
    }
}
