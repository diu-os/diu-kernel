//! D-143 — where a gene's free parameters may be fitted, declared by the gene's author.
//!
//! A fitted run is judged against an acceptance bar; that judgement only says
//! something about the *declared* model if the fitted parameters stay inside the
//! model's domain. Absolute `min`/`max` cannot express that domain in general: a
//! carrying capacity in "thousands of pelts" and one in "individuals per km²" have
//! no common scale. So a rule may refer to the largest observed value of one of the
//! gene's observables, which carries the data's own units.
//!
//! The author declares the rules in the module manifest (`fit_domain`); the platform
//! requires that every free parameter is covered by exactly one rule
//! ([`validate_rules`]) and checks a fitted point against them ([`check_point`]).
//! The solver (outside the kernel) searches only inside this region, so a fit that
//! misses the bar there is a measured FAIL about the declared model.
//!
//! `positive` and `between` are strict (a definition: a rate is positive, an
//! efficiency is below one); the two data-tied rules are closed (`≤`, `≥`), as the
//! founder approved them (D-143: max N / K ≥ 0.1, a·h·max N ≥ 0.1).
use std::collections::BTreeMap;

use serde::Serialize;

/// One declared constraint. Each rule *defines* exactly one free parameter (`key`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum DomainRule {
    /// `key > 0`.
    Positive {
        key: &'static str,
        why: &'static str,
    },
    /// `min < key < max`.
    Between {
        key: &'static str,
        min: f64,
        max: f64,
        why: &'static str,
    },
    /// `0 < key ≤ factor · max(observable)`.
    BelowObservedMax {
        key: &'static str,
        observable: &'static str,
        factor: f64,
        why: &'static str,
    },
    /// `min ≤ times · key · max(observable) ≤ max`, where `times` is a free
    /// parameter defined by an earlier rule and `key > 0`. Keeps a dimensionless
    /// group inside a band: for RM the Holling group `a·h·N` neither vanishes
    /// (linear response, the Lotka–Volterra limit) nor runs away (a fully
    /// saturated, prey-independent response).
    ProductWithinOverObservedMax {
        key: &'static str,
        times: &'static str,
        observable: &'static str,
        min: f64,
        max: f64,
        why: &'static str,
    },
}

impl DomainRule {
    /// The free parameter this rule defines.
    pub fn key(&self) -> &'static str {
        match *self {
            DomainRule::Positive { key, .. }
            | DomainRule::Between { key, .. }
            | DomainRule::BelowObservedMax { key, .. }
            | DomainRule::ProductWithinOverObservedMax { key, .. } => key,
        }
    }

    /// The observable whose largest value this rule reads, if any.
    pub fn observable(&self) -> Option<&'static str> {
        match *self {
            DomainRule::BelowObservedMax { observable, .. }
            | DomainRule::ProductWithinOverObservedMax { observable, .. } => Some(observable),
            _ => None,
        }
    }
}

/// The platform requirement (D-143 decision (б)): the rules cover the free
/// parameters exactly once each, in the same order, every product refers to an
/// earlier parameter, and every number is usable.
pub fn validate_rules(free_params: &[&str], rules: &[DomainRule]) -> Result<(), String> {
    if rules.len() != free_params.len() {
        return Err(format!(
            "fit_domain declares {} rules for {} free parameters [{}]",
            rules.len(),
            free_params.len(),
            free_params.join(", ")
        ));
    }
    for (i, (rule, key)) in rules.iter().zip(free_params).enumerate() {
        if rule.key() != *key {
            return Err(format!(
                "fit_domain rule {i} defines `{}`, expected `{key}` (rules follow the free-parameter order)",
                rule.key()
            ));
        }
        match *rule {
            DomainRule::Between { min, max, .. }
                if !(min.is_finite() && max.is_finite() && min < max) =>
            {
                return Err(format!(
                    "fit_domain `{key}`: interval ({min}, {max}) is empty or not finite"
                ));
            }
            DomainRule::BelowObservedMax { factor, .. }
                if !(factor.is_finite() && factor > 0.0) =>
            {
                return Err(format!(
                    "fit_domain `{key}`: factor must be a positive number"
                ));
            }
            DomainRule::ProductWithinOverObservedMax {
                times, min, max, ..
            } => {
                if !(min.is_finite() && max.is_finite() && min > 0.0 && min < max) {
                    return Err(format!(
                        "fit_domain `{key}`: band [{min}, {max}] must be positive, finite and non-empty"
                    ));
                }
                if !free_params[..i].contains(&times) {
                    return Err(format!(
                        "fit_domain `{key}`: `{times}` must be a free parameter defined earlier"
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Whether `params` lie inside the declared region. `observed_max` maps each
/// observable a rule names to the largest observed value in the bound data set.
/// `Err` names the first violated rule.
pub fn check_point(
    rules: &[DomainRule],
    params: &BTreeMap<String, f64>,
    observed_max: &BTreeMap<String, f64>,
) -> Result<(), String> {
    let get = |k: &str| {
        params
            .get(k)
            .copied()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("`{k}` is missing or not a finite number"))
    };
    let obs = |o: &str| {
        observed_max
            .get(o)
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(|| format!("the largest observed `{o}` is missing or not positive"))
    };
    for rule in rules {
        match *rule {
            DomainRule::Positive { key, .. } => {
                let v = get(key)?;
                if v <= 0.0 {
                    return Err(format!("`{key}` = {v} is not > 0"));
                }
            }
            DomainRule::Between { key, min, max, .. } => {
                let v = get(key)?;
                if !(min < v && v < max) {
                    return Err(format!("`{key}` = {v} is not inside ({min}, {max})"));
                }
            }
            DomainRule::BelowObservedMax {
                key,
                observable,
                factor,
                ..
            } => {
                let (v, m) = (get(key)?, obs(observable)?);
                // NaN fails both comparisons and is refused.
                if !(v > 0.0 && v <= factor * m) {
                    return Err(format!(
                        "`{key}` = {v} is not inside (0, {factor} · max {observable} = {}]",
                        factor * m
                    ));
                }
            }
            DomainRule::ProductWithinOverObservedMax {
                key,
                times,
                observable,
                min,
                max,
                ..
            } => {
                let (v, t, m) = (get(key)?, get(times)?, obs(observable)?);
                if v <= 0.0 {
                    return Err(format!("`{key}` = {v} is not > 0"));
                }
                let g = t * v * m;
                if g.is_nan() || g < min || g > max {
                    return Err(format!(
                        "{times} · {key} · max {observable} = {g} is not inside [{min}, {max}]"
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RM: &[DomainRule] = &[
        DomainRule::Positive { key: "r", why: "" },
        DomainRule::BelowObservedMax {
            key: "K",
            observable: "n",
            factor: 10.0,
            why: "",
        },
        DomainRule::Positive { key: "a", why: "" },
        DomainRule::ProductWithinOverObservedMax {
            key: "h",
            times: "a",
            observable: "n",
            min: 0.1,
            max: 10.0,
            why: "",
        },
        DomainRule::Between {
            key: "e",
            min: 0.0,
            max: 1.0,
            why: "",
        },
        DomainRule::Positive { key: "d", why: "" },
    ];
    const FREE: &[&str] = &["r", "K", "a", "h", "e", "d"];

    fn point(v: [f64; 6]) -> BTreeMap<String, f64> {
        FREE.iter()
            .zip(v)
            .map(|(k, x)| (k.to_string(), x))
            .collect()
    }
    fn maxima() -> BTreeMap<String, f64> {
        BTreeMap::from([("n".to_string(), 77.4)])
    }

    #[test]
    fn rules_must_cover_every_free_parameter_once_in_order() {
        assert!(validate_rules(FREE, RM).is_ok());
        assert!(validate_rules(FREE, &RM[..5])
            .unwrap_err()
            .contains("5 rules for 6"));
        let mut swapped = RM.to_vec();
        swapped.swap(0, 2);
        assert!(validate_rules(FREE, &swapped)
            .unwrap_err()
            .contains("expected `r`"));
        let bad_times = [
            RM[0],
            RM[1],
            RM[2],
            DomainRule::ProductWithinOverObservedMax {
                key: "h",
                times: "d",
                observable: "n",
                min: 0.1,
                max: 10.0,
                why: "",
            },
            RM[4],
            RM[5],
        ];
        assert!(validate_rules(FREE, &bad_times)
            .unwrap_err()
            .contains("defined earlier"));
        let empty = [
            RM[0],
            RM[1],
            RM[2],
            RM[3],
            DomainRule::Between {
                key: "e",
                min: 1.0,
                max: 1.0,
                why: "",
            },
            RM[5],
        ];
        assert!(validate_rules(FREE, &empty).is_err());
    }

    #[test]
    fn heuristic_start_is_inside_and_lotka_volterra_limit_is_outside() {
        // Gene heuristic on Hudson Bay: inside.
        assert!(check_point(
            RM,
            &point([1.0, 77.4, 1.0, 1.0 / 77.4, 0.5, 0.25]),
            &maxima()
        )
        .is_ok());
        // LOCAL-E2E-ALL best unconstrained fit: K = 2534 > 10·77.4.
        let lv = point([0.568, 2534.0, 0.0283, 1.3e-16, 0.914, 0.819]);
        let why = check_point(RM, &lv, &maxima()).unwrap_err();
        assert!(why.contains("`K`"), "{why}");
        // Same point with K pulled in: the Holling group a·h·N ≈ 3e-16 is caught.
        let lv_h = point([0.568, 700.0, 0.0283, 1.3e-16, 0.914, 0.819]);
        assert!(check_point(RM, &lv_h, &maxima())
            .unwrap_err()
            .contains("a · h"));
        // The opposite limit: Holling fully saturated (a ≈ 6.5e9, the pre-band fit).
        let sat = point([2.42, 43.6, 6.5e9, 0.76, 0.249, 0.233]);
        assert!(check_point(RM, &sat, &maxima())
            .unwrap_err()
            .contains("is not inside [0.1, 10]"));
        // Conversion efficiency of 1 or more is outside.
        assert!(check_point(
            RM,
            &point([1.0, 77.4, 1.0, 1.0 / 77.4, 1.0, 0.25]),
            &maxima()
        )
        .is_err());
        // Missing data maximum is refused, not assumed.
        assert!(check_point(
            RM,
            &point([1.0, 77.4, 1.0, 1.0 / 77.4, 0.5, 0.25]),
            &BTreeMap::new()
        )
        .is_err());
    }

    #[test]
    fn rules_serialise_with_a_rule_tag() {
        let v = serde_json::to_value(RM[3]).unwrap();
        assert_eq!(v["rule"], "product_within_over_observed_max");
        assert_eq!(v["max"], 10.0);
        assert_eq!(v["times"], "a");
    }
}
