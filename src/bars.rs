//! Acceptance bars the DIU OS server writes into a criterion itself (D-145).
//!
//! Most bars are declared by the author of an experiment. When a scientist starts
//! a fit without declaring one, the server declares the built-in calibration bar.
//! Nobody has to take the server's word that this bar was there before the run:
//! it is a constant of this crate, and crates.io dates every published version and
//! never lets one be replaced. An export names the crate version and the constant;
//! a reader checks two things by hand:
//!
//! 1. the constant in that published version equals the bar in the export;
//! 2. that version was published before the run.
//!
//! The run's own time is still the server's word. Closing that gap needs an outside
//! timestamp and is not part of D-145.
//!
//! Changing a value here changes the bar of new experiments only: a declared
//! criterion is frozen with its first run (K-7).

use crate::criterion::{Comparison, Criterion, CriterionSet};
use serde::Serialize;

/// The built-in calibration bar: R² ≥ 0.5, the model explains at least half of the
/// variance of the data. A judgement of the platform (D-143), not a standard.
pub const R2_ACCEPTANCE: f64 = 0.5;

/// The whole built-in criterion of a calibration: `fit.r_squared ≥ R2_ACCEPTANCE`.
///
/// One condition on purpose (D-108 A8). Whether a fit is a measurement at all is
/// decided before the bar is read: [`crate::criterion::fit_no_measurement`].
pub fn calibration_criterion() -> CriterionSet {
    CriterionSet {
        all: vec![Criterion {
            metric: "fit.r_squared".to_string(),
            op: Comparison::Ge,
            threshold: R2_ACCEPTANCE,
            tolerance: None,
        }],
    }
}

/// The built-in bar of the worst series (D-147): the lowest R² among the fitted
/// series, `metrics.r2_min`, is at least 0.5. The model explains at least half of
/// the variance of every series, not of all of them taken together. A judgement of
/// the platform, not a standard.
pub const R2_MIN_ACCEPTANCE: f64 = 0.5;

/// The whole built-in criterion of a fit recorded with evidence schema
/// `diu.evidence/2`: `metrics.r2_min ≥ R2_MIN_ACCEPTANCE`.
///
/// [`calibration_criterion`] stays for the experiments that were declared with it.
/// It reads one R² over all series together, and that number is close to 1 on pure
/// noise when the series live on different levels.
pub fn worst_series_criterion() -> CriterionSet {
    CriterionSet {
        all: vec![Criterion {
            metric: "metrics.r2_min".to_string(),
            op: Comparison::Ge,
            threshold: R2_MIN_ACCEPTANCE,
            tolerance: None,
        }],
    }
}

/// Where a bar can be looked up by someone who does not trust the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BarSource {
    #[serde(rename = "crate")]
    pub crate_name: &'static str,
    pub version: &'static str,
    /// Path inside the crate.
    pub constant: &'static str,
}

/// The source of [`calibration_criterion`] in this build of the kernel.
pub const CALIBRATION_SOURCE: BarSource = BarSource {
    crate_name: "diu-kernel",
    version: crate::VERSION,
    constant: "bars::R2_ACCEPTANCE",
};

/// The source of [`worst_series_criterion`] in this build of the kernel.
pub const WORST_SERIES_SOURCE: BarSource = BarSource {
    crate_name: "diu-kernel",
    version: crate::VERSION,
    constant: "bars::R2_MIN_ACCEPTANCE",
};

#[cfg(test)]
mod tests {
    use super::*;

    // The criterion of every calibration exported since D-143, the production
    // export 3a0c98e9 included. A change here is a new bar, never a refactoring.
    #[test]
    fn the_calibration_criterion_keeps_its_digest() {
        let criterion = calibration_criterion();
        criterion.validate().unwrap();
        assert_eq!(
            criterion.digest().unwrap(),
            "a22c5d864186efcf207f677f7eb461e66cc0d93d4f3a6f524e8aec44e55e487f"
        );
    }

    #[test]
    fn the_source_names_this_crate() {
        assert_eq!(
            serde_json::to_value(CALIBRATION_SOURCE).unwrap(),
            serde_json::json!({
                "crate": env!("CARGO_PKG_NAME"),
                "version": env!("CARGO_PKG_VERSION"),
                "constant": "bars::R2_ACCEPTANCE",
            })
        );
    }

    // D-147: the bar of the worst series. Frozen from its first release, like the
    // one above.
    #[test]
    fn the_worst_series_criterion_keeps_its_digest() {
        let criterion = worst_series_criterion();
        criterion.validate().unwrap();
        assert_eq!(
            criterion.digest().unwrap(),
            "4f7b89399d5faa612b139c8bfea708820bc7161b399969124bfbd5d062af21e1"
        );
        assert_ne!(
            criterion.digest().unwrap(),
            calibration_criterion().digest().unwrap()
        );
    }

    // What the bar is for (N10-AUDIT-1, F1): a high overall R² does not carry a
    // series the model does not describe. A series without R² leaves the bar
    // without its number, and that is never a pass.
    #[test]
    fn the_worst_series_decides() {
        use crate::criterion::{evaluate_fit, Outcome};
        let fit = serde_json::json!({
            "r_squared": 0.9996, "converged": 1.0, "within_bounds": 1.0
        });
        let outcome = |metrics: serde_json::Value| {
            evaluate_fit(
                &worst_series_criterion(),
                &serde_json::json!({ "fit": fit, "metrics": metrics }),
            )
        };
        assert_eq!(outcome(serde_json::json!({ "r2_min": 0.5 })), Outcome::Pass);
        assert_eq!(
            outcome(serde_json::json!({ "r2_min": -15.1 })),
            Outcome::Fail
        );
        assert_eq!(
            outcome(serde_json::json!({ "series": { "n": { "rmse": 1.0 } } })),
            Outcome::NotApplicable
        );
    }

    #[test]
    fn the_worst_series_source_names_this_crate() {
        assert_eq!(
            serde_json::to_value(WORST_SERIES_SOURCE).unwrap(),
            serde_json::json!({
                "crate": env!("CARGO_PKG_NAME"),
                "version": env!("CARGO_PKG_VERSION"),
                "constant": "bars::R2_MIN_ACCEPTANCE",
            })
        );
    }
}
