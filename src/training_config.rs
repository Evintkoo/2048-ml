//! Versioned YAML input contract for the `train` command.
//!
//! Every field is optional and only supplies a default: an explicit CLI flag
//! always wins. Unknown fields are rejected so that a key that is not wired
//! (for example `validation_split` or preprocessing) cannot be silently ignored.

use crate::hyperopt_config::{HyperOptSearchConfig, PrunerSettings};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const TRAINING_CONFIG_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentSection {
    pub name: Option<String>,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrainingSection {
    /// Only `MultiClassification` is meaningful for the four-action policy.
    pub task_type: Option<String>,
    pub model: Option<String>,
    pub n_estimators: Option<usize>,
    pub max_depth: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationSection {
    pub cv_folds: Option<usize>,
    pub development_fraction: Option<f64>,
    /// Must be absent or `false`: the framework's tree adapters have no early stopping.
    pub early_stopping: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OptimizerSection {
    #[serde(default)]
    pub enabled: bool,
    /// Shorthand for `HyperOptSearchConfig::defaults(n_trials)`.
    pub n_trials: Option<usize>,
    /// Path to a schema-v1 HyperOpt JSON search file (alternative to `n_trials`).
    pub hyperopt_config: Option<std::path::PathBuf>,
    /// Median pruner; only used together with `n_trials`
    /// (a JSON search file carries its own `pruner`).
    pub pruner: Option<PrunerSettings>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrainingConfigFile {
    pub schema_version: u32,
    #[serde(default)]
    pub experiment: ExperimentSection,
    #[serde(default)]
    pub training: TrainingSection,
    #[serde(default)]
    pub validation: ValidationSection,
    #[serde(default)]
    pub optimizer: OptimizerSection,
    pub seed: Option<u64>,
}

impl TrainingConfigFile {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.schema_version == TRAINING_CONFIG_SCHEMA_VERSION,
            "unsupported training config schema version {}; supported version is {}",
            self.schema_version,
            TRAINING_CONFIG_SCHEMA_VERSION
        );
        if let Some(task) = &self.training.task_type {
            anyhow::ensure!(
                task.eq_ignore_ascii_case("multiclassification"),
                "training.task_type must be MultiClassification for the four-action policy"
            );
        }
        anyhow::ensure!(
            self.validation.early_stopping != Some(true),
            "validation.early_stopping=true is unsupported: the AutoML tree/KNN/NaiveBayes adapters have no early stopping, so the root keeps it disabled"
        );
        if let Some(folds) = self.validation.cv_folds {
            anyhow::ensure!(folds >= 2, "validation.cv_folds must be at least 2");
        }
        anyhow::ensure!(
            self.training.n_estimators != Some(0) && self.training.max_depth != Some(0),
            "training.n_estimators and training.max_depth must be greater than zero"
        );
        let optimizer = &self.optimizer;
        if optimizer.enabled {
            anyhow::ensure!(
                optimizer.n_trials.is_some() != optimizer.hyperopt_config.is_some(),
                "optimizer.enabled requires exactly one of optimizer.n_trials or optimizer.hyperopt_config"
            );
            anyhow::ensure!(
                optimizer.pruner.is_none() || optimizer.n_trials.is_some(),
                "optimizer.pruner applies to optimizer.n_trials; put the pruner inside the hyperopt_config JSON instead"
            );
        } else {
            anyhow::ensure!(
                optimizer.n_trials.is_none()
                    && optimizer.hyperopt_config.is_none()
                    && optimizer.pruner.is_none(),
                "optimizer settings are present but optimizer.enabled is false"
            );
        }
        Ok(())
    }

    pub fn read(path: &Path) -> anyhow::Result<Self> {
        let config: Self = serde_yaml::from_slice(&fs::read(path)?)?;
        config.validate()?;
        Ok(config)
    }

    /// Search settings implied by the optimizer section, if tuning is enabled.
    /// A relative `hyperopt_config` path is resolved against the YAML file's directory.
    pub fn search_config(&self, yaml_path: &Path) -> anyhow::Result<Option<HyperOptSearchConfig>> {
        if !self.optimizer.enabled {
            return Ok(None);
        }
        let config = if let Some(file) = &self.optimizer.hyperopt_config {
            let resolved = if file.is_absolute() {
                file.clone()
            } else {
                yaml_path.parent().unwrap_or(Path::new("")).join(file)
            };
            HyperOptSearchConfig::read(&resolved)?
        } else {
            let mut config =
                HyperOptSearchConfig::defaults(self.optimizer.n_trials.unwrap_or_default());
            config.pruner = self.optimizer.pruner.clone();
            config.validate()?;
            config
        };
        Ok(Some(config))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(yaml: &str) -> anyhow::Result<TrainingConfigFile> {
        let config: TrainingConfigFile = serde_yaml::from_str(yaml)?;
        config.validate()?;
        Ok(config)
    }

    #[test]
    fn parses_full_example() {
        let config = parse(
            "schema_version: 1\nexperiment: {name: rf-v1, version: '1.0'}\n\
             training: {task_type: multiclassification, model: random_forest, n_estimators: 20, max_depth: 4}\n\
             validation: {cv_folds: 3, development_fraction: 0.8, early_stopping: false}\n\
             optimizer: {enabled: true, n_trials: 4, pruner: {kind: median, n_startup_trials: 1}}\n\
             seed: 7\n",
        )
        .unwrap();
        assert_eq!(config.seed, Some(7));
        assert_eq!(config.training.n_estimators, Some(20));
        let search = config.search_config(Path::new("x.yaml")).unwrap().unwrap();
        assert_eq!(search.n_trials, 4);
        assert_eq!(search.pruner.unwrap().n_startup_trials, 1);
    }

    #[test]
    fn rejects_unsupported_or_unwired_settings() {
        assert!(parse("schema_version: 2\n").is_err());
        assert!(parse("schema_version: 1\nvalidation: {early_stopping: true}\n").is_err());
        assert!(parse("schema_version: 1\nvalidation: {validation_split: 0.2}\n").is_err());
        assert!(parse("schema_version: 1\noptimizer: {enabled: true}\n").is_err());
        assert!(parse("schema_version: 1\noptimizer: {enabled: false, n_trials: 3}\n").is_err());
        assert!(parse("schema_version: 1\ntraining: {task_type: regression}\n").is_err());
    }

    #[test]
    fn empty_optimizer_means_no_search() {
        let config = parse("schema_version: 1\nseed: 1\n").unwrap();
        assert!(config.search_config(Path::new("x.yaml")).unwrap().is_none());
    }

    #[test]
    fn tracked_example_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("config/training.example.yaml");
        let config = TrainingConfigFile::read(&path).unwrap();
        assert_eq!(config.seed, Some(42));
    }
}
