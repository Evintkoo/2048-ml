//! Versioned input contract for root-level HyperOptX search settings.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const HYPEROPT_CONFIG_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IntegerRange {
    pub low: i64,
    pub high: i64,
}

/// Optional median pruner over per-fold running-mean grouped-CV accuracy.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PrunerSettings {
    pub kind: String,
    #[serde(default = "default_startup_trials")]
    pub n_startup_trials: usize,
    #[serde(default)]
    pub n_warmup_steps: usize,
}

fn default_startup_trials() -> usize {
    5
}

impl PrunerSettings {
    pub fn to_automl(&self) -> automl::optimizer::PrunerConfig {
        automl::optimizer::PrunerConfig::Median {
            n_startup_trials: self.n_startup_trials,
            n_warmup_steps: self.n_warmup_steps,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HyperOptSearchConfig {
    pub schema_version: u32,
    pub n_trials: usize,
    pub sampler: String,
    pub n_estimators: IntegerRange,
    pub max_depth: IntegerRange,
    /// Absent (the default) disables pruning; schema version 1 files without it stay valid.
    #[serde(default)]
    pub pruner: Option<PrunerSettings>,
}

impl HyperOptSearchConfig {
    pub fn defaults(n_trials: usize) -> Self {
        Self {
            schema_version: HYPEROPT_CONFIG_SCHEMA_VERSION,
            n_trials,
            sampler: "tpe".to_string(),
            n_estimators: IntegerRange { low: 20, high: 200 },
            max_depth: IntegerRange { low: 2, high: 10 },
            pruner: None,
        }
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.schema_version == HYPEROPT_CONFIG_SCHEMA_VERSION,
            "unsupported HyperOpt config schema version {}; supported version is {}",
            self.schema_version,
            HYPEROPT_CONFIG_SCHEMA_VERSION
        );
        anyhow::ensure!(self.n_trials > 0, "n_trials must be greater than zero");
        anyhow::ensure!(
            self.sampler.eq_ignore_ascii_case("tpe"),
            "sampler must be 'tpe' for the current root integration"
        );
        validate_range("n_estimators", &self.n_estimators)?;
        validate_range("max_depth", &self.max_depth)?;
        if let Some(pruner) = &self.pruner {
            anyhow::ensure!(
                pruner.kind.eq_ignore_ascii_case("median"),
                "pruner.kind must be 'median' for the current root integration"
            );
        }
        Ok(())
    }

    pub fn read(path: &Path) -> anyhow::Result<Self> {
        let bytes = fs::read(path)?;
        let config: Self = serde_json::from_slice(&bytes)?;
        config.validate()?;
        Ok(config)
    }
}

fn validate_range(name: &str, range: &IntegerRange) -> anyhow::Result<()> {
    anyhow::ensure!(range.low > 0, "{name}.low must be greater than zero");
    anyhow::ensure!(range.high >= range.low, "{name}.high must be >= {name}.low");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_search_config_is_versioned_and_valid() {
        let config = HyperOptSearchConfig::defaults(7);
        config.validate().unwrap();
        assert_eq!(config.schema_version, HYPEROPT_CONFIG_SCHEMA_VERSION);
        assert_eq!(config.n_trials, 7);
    }

    #[test]
    fn search_config_rejects_unknown_versions_ranges_and_samplers() {
        let mut config = HyperOptSearchConfig::defaults(1);
        config.schema_version += 1;
        assert!(config.validate().is_err());

        let mut config = HyperOptSearchConfig::defaults(1);
        config.max_depth.high = 1;
        assert!(config.validate().is_err());

        let mut config = HyperOptSearchConfig::defaults(1);
        config.sampler = "grid".to_string();
        assert!(config.validate().is_err());
    }

    #[test]
    fn pruner_is_optional_and_validated() {
        let legacy = r#"{"schema_version":1,"n_trials":3,"sampler":"tpe",
            "n_estimators":{"low":2,"high":4},"max_depth":{"low":1,"high":3}}"#;
        let config: HyperOptSearchConfig = serde_json::from_str(legacy).unwrap();
        assert!(config.pruner.is_none());
        config.validate().unwrap();

        let with_pruner = r#"{"schema_version":1,"n_trials":3,"sampler":"tpe",
            "n_estimators":{"low":2,"high":4},"max_depth":{"low":1,"high":3},
            "pruner":{"kind":"median","n_startup_trials":2}}"#;
        let config: HyperOptSearchConfig = serde_json::from_str(with_pruner).unwrap();
        config.validate().unwrap();
        assert_eq!(config.pruner.as_ref().unwrap().n_warmup_steps, 0);

        let mut bad = config;
        bad.pruner.as_mut().unwrap().kind = "hyperband".to_string();
        assert!(bad.validate().is_err());
    }
}
