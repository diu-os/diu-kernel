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
}
