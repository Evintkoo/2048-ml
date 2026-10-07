//! Project-level training helpers for group-preserving evaluation.

use automl::training::{
    CVStrategy, CrossValidator, ModelType, TaskType, TrainEngine, TrainingConfig,
};
use polars::prelude::{DataFrame, IdxCa, IdxSize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TrainingError {
    #[error("group count {groups} does not match row count {rows}")]
    GroupLength { groups: usize, rows: usize },
    #[error("dataset requires at least {splits} distinct game groups")]
    TooFewGroups { splits: usize },
    #[error("grouped CV failed: {0}")]
    AutoMl(#[from] automl::AutoMLError),
    #[error("Polars dataframe operation failed: {0}")]
    Polars(#[from] polars::error::PolarsError),
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupedCvResult {
    pub fold_accuracy: Vec<f64>,
    pub fold_metrics: Vec<crate::evaluation::ClassificationSummary>,
    pub mean_accuracy: f64,
    pub std_accuracy: f64,
    pub mean_macro_f1: f64,
    pub std_macro_f1: f64,
    /// True when a progress callback stopped CV early; scores then cover only the completed folds.
    pub pruned: bool,
}

/// Builds the canonical tree-policy training configuration. Classical tree
/// adapters do not implement early stopping, so keep that framework option
/// disabled explicitly for both grouped CV and final fitting.
pub fn policy_training_config(
    model: ModelType,
    seed: u64,
    n_estimators: usize,
    max_depth: usize,
) -> TrainingConfig {
    let mut config = TrainingConfig::new(TaskType::MultiClassification, "action")
        .with_model(model)
        .with_n_estimators(n_estimators)
        .with_max_depth(max_depth)
        .with_random_state(seed);
    config.early_stopping = false;
    config
}

/// Runs AutoML training independently on game-group folds. The framework's
/// `cross_val_score` helper does not accept groups, so this wrapper uses its
/// `CrossValidator` splitter and scores held-out rows directly.
pub fn grouped_cross_validate(
    data: &DataFrame,
    groups: &[i64],
    model: ModelType,
    seed: u64,
    n_splits: usize,
) -> Result<GroupedCvResult, TrainingError> {
    grouped_cross_validate_configured(data, groups, model, seed, n_splits, 100, 6)
}

/// Runs grouped CV with the model parameters used by a training trial. This
/// keeps each HyperOptX objective on the same game-group folds while applying
/// only parameters that are supported by the selected framework model adapter.
pub fn grouped_cross_validate_configured(
    data: &DataFrame,
    groups: &[i64],
    model: ModelType,
    seed: u64,
    n_splits: usize,
    n_estimators: usize,
    max_depth: usize,
) -> Result<GroupedCvResult, TrainingError> {
    grouped_cross_validate_with_progress(
        data,
        groups,
        model,
        seed,
        n_splits,
        n_estimators,
        max_depth,
        &mut |_, _| false,
    )
}

/// Like [`grouped_cross_validate_configured`], but after each completed fold calls
/// `on_fold(fold_index, running_mean_accuracy)`. Returning `true` stops CV early
/// (used to feed a HyperOptX pruner); the result then has `pruned = true`.
#[allow(clippy::too_many_arguments)]
pub fn grouped_cross_validate_with_progress(
    data: &DataFrame,
    groups: &[i64],
    model: ModelType,
    seed: u64,
    n_splits: usize,
    n_estimators: usize,
    max_depth: usize,
    on_fold: &mut dyn FnMut(usize, f64) -> bool,
) -> Result<GroupedCvResult, TrainingError> {
    if groups.len() != data.height() {
        return Err(TrainingError::GroupLength {
            groups: groups.len(),
            rows: data.height(),
        });
    }
    let unique_groups: std::collections::HashSet<i64> = groups.iter().copied().collect();
    if unique_groups.len() < n_splits {
        return Err(TrainingError::TooFewGroups { splits: n_splits });
    }
    let group_array = ndarray::Array1::from_iter(groups.iter().copied());
    let validator =
        CrossValidator::new(CVStrategy::GroupKFold { n_splits }).with_random_state(seed);
    let folds = validator.split(data.height(), None, Some(&group_array))?;
    let mut fold_accuracy = Vec::with_capacity(folds.len());
    let mut fold_metrics = Vec::with_capacity(folds.len());
    let mut pruned = false;
    for (fold_index, fold) in folds.into_iter().enumerate() {
        let train_groups: std::collections::HashSet<i64> =
            fold.train_indices.iter().map(|&i| groups[i]).collect();
        if fold
            .test_indices
            .iter()
            .any(|&i| train_groups.contains(&groups[i]))
        {
            return Err(TrainingError::AutoMl(automl::AutoMLError::ValidationError(
                "a game group occurs in both training and validation fold".to_string(),
            )));
        }
        let train_indices = to_index_ca(&fold.train_indices)?;
        let test_indices = to_index_ca(&fold.test_indices)?;
        let train = data.take(&train_indices)?;
        let test = data.take(&test_indices)?;
        let config =
            policy_training_config(model.clone(), seed, n_estimators, max_depth).with_cv(0);
        let mut engine = TrainEngine::new(config);
        engine.fit(&train)?;
        let predicted = engine.predict(&test)?;
        let actual = test
            .column("action")?
            .cast(&polars::prelude::DataType::Float64)?;
        let actual = actual.f64()?.into_no_null_iter();
        let actual: Vec<usize> = actual.map(|action| action as usize).collect();
        let predicted: Vec<usize> = predicted.iter().map(|&action| action as usize).collect();
        let summary = crate::evaluation::summarize_classification(&actual, &predicted, 4)
            .ok_or_else(|| {
                TrainingError::AutoMl(automl::AutoMLError::ValidationError(
                    "grouped CV fold contains empty, unaligned, or out-of-range action labels"
                        .to_string(),
                ))
            })?;
        fold_accuracy.push(summary.accuracy);
        fold_metrics.push(summary);
        let running = fold_accuracy.iter().sum::<f64>() / fold_accuracy.len() as f64;
        if on_fold(fold_index, running) {
            pruned = true;
            break;
        }
    }
    let mean_accuracy = fold_accuracy.iter().sum::<f64>() / fold_accuracy.len() as f64;
    let variance = fold_accuracy
        .iter()
        .map(|score| (score - mean_accuracy).powi(2))
        .sum::<f64>()
        / fold_accuracy.len() as f64;
    let fold_macro_f1: Vec<f64> = fold_metrics
        .iter()
        .map(|summary| summary.macro_f1)
        .collect();
    let mean_macro_f1 = fold_macro_f1.iter().sum::<f64>() / fold_macro_f1.len() as f64;
    let variance_macro_f1 = fold_macro_f1
        .iter()
        .map(|score| (score - mean_macro_f1).powi(2))
        .sum::<f64>()
        / fold_macro_f1.len() as f64;
    Ok(GroupedCvResult {
        fold_accuracy,
        fold_metrics,
        mean_accuracy,
        std_accuracy: variance.sqrt(),
        mean_macro_f1,
        std_macro_f1: variance_macro_f1.sqrt(),
        pruned,
    })
}

fn to_index_ca(indices: &[usize]) -> Result<IdxCa, TrainingError> {
    let indices: Result<Vec<IdxSize>, TrainingError> = indices
        .iter()
        .map(|&i| {
            IdxSize::try_from(i).map_err(|_| {
                TrainingError::AutoMl(automl::AutoMLError::InvalidInput(
                    "dataset row index exceeds Polars index capacity".to_string(),
                ))
            })
        })
        .collect();
    Ok(IdxCa::from_vec("idx".into(), indices?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_training_config_disables_unsupported_tree_early_stopping() {
        let config = policy_training_config(ModelType::RandomForest, 42, 32, 8);
        assert_eq!(config.task_type, TaskType::MultiClassification);
        assert_eq!(config.model_type, ModelType::RandomForest);
        assert_eq!(config.random_seed, Some(42));
        assert_eq!(config.n_estimators, Some(32));
        assert_eq!(config.max_depth, Some(8));
        assert!(!config.early_stopping);
    }
}
