//! Reproducible descriptive score statistics for held-out game evaluations.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Clone, Debug, PartialEq)]
pub struct ScoreSummary {
    pub n: usize,
    pub mean: f64,
    pub sample_std_dev: f64,
    pub median: f64,
    pub percentile_90: f64,
    pub percentile_99: f64,
    pub min: u64,
    pub max: u64,
    pub games_above_2048: usize,
    pub games_above_4096: usize,
    pub games_above_8192: usize,
    pub mean_ci_95: (f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionFrequencySummary {
    pub count: u64,
    pub proportion: f64,
    pub ci_95: (f64, f64),
}

/// Classification diagnostics for an explicitly ordered class label set.
/// `confusion_matrix[actual][predicted]` counts each observation.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassificationSummary {
    pub n: usize,
    pub accuracy: f64,
    pub macro_precision: f64,
    pub macro_recall: f64,
    pub macro_f1: f64,
    pub per_class_f1: Vec<f64>,
    pub confusion_matrix: Vec<Vec<u64>>,
}

/// Summarize predictions using class IDs in `0..class_count`.
/// Returns `None` for empty, mismatched, or out-of-range input.
pub fn summarize_classification(
    actual: &[usize],
    predicted: &[usize],
    class_count: usize,
) -> Option<ClassificationSummary> {
    if actual.is_empty()
        || actual.len() != predicted.len()
        || class_count == 0
        || actual
            .iter()
            .chain(predicted)
            .any(|&label| label >= class_count)
    {
        return None;
    }

    let mut confusion_matrix = vec![vec![0_u64; class_count]; class_count];
    for (&truth, &guess) in actual.iter().zip(predicted) {
        confusion_matrix[truth][guess] += 1;
    }

    let mut precision_sum = 0.0;
    let mut recall_sum = 0.0;
    let mut f1_sum = 0.0;
    let mut per_class_f1 = Vec::with_capacity(class_count);
    let mut correct = 0_u64;
    for class_id in 0..class_count {
        let true_positive = confusion_matrix[class_id][class_id];
        let actual_count = confusion_matrix[class_id].iter().sum::<u64>();
        let predicted_count = confusion_matrix
            .iter()
            .map(|row| row[class_id])
            .sum::<u64>();
        correct += true_positive;

        // Undefined precision/recall for absent classes is set to zero so the
        // macro averages always cover the caller-declared class set.
        let precision = if predicted_count == 0 {
            0.0
        } else {
            true_positive as f64 / predicted_count as f64
        };
        let recall = if actual_count == 0 {
            0.0
        } else {
            true_positive as f64 / actual_count as f64
        };
        let f1 = if precision + recall == 0.0 {
            0.0
        } else {
            2.0 * precision * recall / (precision + recall)
        };
        precision_sum += precision;
        recall_sum += recall;
        f1_sum += f1;
        per_class_f1.push(f1);
    }

    Some(ClassificationSummary {
        n: actual.len(),
        accuracy: correct as f64 / actual.len() as f64,
        macro_precision: precision_sum / class_count as f64,
        macro_recall: recall_sum / class_count as f64,
        macro_f1: f1_sum / class_count as f64,
        per_class_f1,
        confusion_matrix,
    })
}

/// Fraction of policy predictions that choose a legal action for their board.
pub fn valid_action_prediction_rate(
    predicted_actions: &[usize],
    legal_actions: &[[bool; 4]],
) -> Option<f64> {
    if predicted_actions.is_empty()
        || predicted_actions.len() != legal_actions.len()
        || predicted_actions.iter().any(|&action| action >= 4)
    {
        return None;
    }
    let legal_predictions = predicted_actions
        .iter()
        .zip(legal_actions)
        .filter(|(action, legal)| legal[**action])
        .count();
    Some(legal_predictions as f64 / predicted_actions.len() as f64)
}

/// Summarize pooled action proportions and uncertainty by resampling complete
/// games. This preserves within-game dependence between consecutive moves.
pub fn summarize_action_frequencies(
    per_game_counts: &[[u64; 4]],
    seed: u64,
    bootstrap_replicates: usize,
) -> Option<[ActionFrequencySummary; 4]> {
    if per_game_counts.is_empty() || bootstrap_replicates == 0 {
        return None;
    }
    let counts = std::array::from_fn::<_, 4, _>(|action| {
        per_game_counts.iter().map(|game| game[action]).sum::<u64>()
    });
    let total_moves = counts.iter().sum::<u64>();
    if total_moves == 0 {
        return None;
    }

    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut bootstrap_proportions: [Vec<f64>; 4] =
        std::array::from_fn(|_| Vec::with_capacity(bootstrap_replicates));
    for _ in 0..bootstrap_replicates {
        let mut sampled_counts = [0_u64; 4];
        for _ in 0..per_game_counts.len() {
            let game = per_game_counts[rng.gen_range(0..per_game_counts.len())];
            for action in 0..4 {
                sampled_counts[action] += game[action];
            }
        }
        let sampled_total = sampled_counts.iter().sum::<u64>();
        if sampled_total > 0 {
            for action in 0..4 {
                bootstrap_proportions[action]
                    .push(sampled_counts[action] as f64 / sampled_total as f64);
            }
        }
    }

    Some(std::array::from_fn(|action| {
        let proportion = counts[action] as f64 / total_moves as f64;
        let mut values = std::mem::take(&mut bootstrap_proportions[action]);
        values.sort_by(f64::total_cmp);
        ActionFrequencySummary {
            count: counts[action],
            proportion,
            ci_95: (
                quantile_sorted(&values, 0.025),
                quantile_sorted(&values, 0.975),
            ),
        }
    }))
}

pub fn summarize_scores(
    scores: &[u64],
    seed: u64,
    bootstrap_replicates: usize,
) -> Option<ScoreSummary> {
    if scores.is_empty() || bootstrap_replicates == 0 {
        return None;
    }
    let mut ordered = scores.to_vec();
    ordered.sort_unstable();
    let ordered_f64: Vec<f64> = ordered.iter().map(|&score| score as f64).collect();
    let mean = scores.iter().map(|&score| score as f64).sum::<f64>() / scores.len() as f64;
    let variance = if scores.len() > 1 {
        scores
            .iter()
            .map(|&score| (score as f64 - mean).powi(2))
            .sum::<f64>()
            / (scores.len() - 1) as f64
    } else {
        0.0
    };
    let median = quantile_sorted(&ordered_f64, 0.5);
    let percentile_90 = quantile_sorted(&ordered_f64, 0.9);
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut means = Vec::with_capacity(bootstrap_replicates);
    for _ in 0..bootstrap_replicates {
        let sample_mean = (0..scores.len())
            .map(|_| scores[rng.gen_range(0..scores.len())] as f64)
            .sum::<f64>()
            / scores.len() as f64;
        means.push(sample_mean);
    }
    means.sort_by(f64::total_cmp);
    Some(ScoreSummary {
        n: scores.len(),
        mean,
        sample_std_dev: variance.sqrt(),
        median,
        percentile_90,
        percentile_99: quantile_sorted(&ordered_f64, 0.99),
        min: *ordered.first().unwrap(),
        max: *ordered.last().unwrap(),
        games_above_2048: scores.iter().filter(|&&score| score >= 2048).count(),
        games_above_4096: scores.iter().filter(|&&score| score >= 4096).count(),
        games_above_8192: scores.iter().filter(|&&score| score >= 8192).count(),
        mean_ci_95: (
            quantile_sorted(&means, 0.025),
            quantile_sorted(&means, 0.975),
        ),
    })
}

pub fn bootstrap_mean_difference_ci(
    first: &[u64],
    second: &[u64],
    seed: u64,
    bootstrap_replicates: usize,
) -> Option<(f64, f64)> {
    if first.is_empty() || second.is_empty() || bootstrap_replicates == 0 {
        return None;
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut differences = Vec::with_capacity(bootstrap_replicates);
    for _ in 0..bootstrap_replicates {
        let first_mean = (0..first.len())
            .map(|_| first[rng.gen_range(0..first.len())] as f64)
            .sum::<f64>()
            / first.len() as f64;
        let second_mean = (0..second.len())
            .map(|_| second[rng.gen_range(0..second.len())] as f64)
            .sum::<f64>()
            / second.len() as f64;
        differences.push(first_mean - second_mean);
    }
    differences.sort_by(f64::total_cmp);
    Some((
        quantile_sorted(&differences, 0.025),
        quantile_sorted(&differences, 0.975),
    ))
}

/// Percentile bootstrap interval for the mean of paired first-minus-second
/// observations. The shared index is resampled once per pair.
pub fn paired_bootstrap_mean_difference_ci(
    first: &[u64],
    second: &[u64],
    seed: u64,
    bootstrap_replicates: usize,
) -> Option<(f64, f64)> {
    if first.is_empty() || first.len() != second.len() || bootstrap_replicates == 0 {
        return None;
    }
    let differences: Vec<f64> = first
        .iter()
        .zip(second)
        .map(|(&a, &b)| a as f64 - b as f64)
        .collect();
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut means = Vec::with_capacity(bootstrap_replicates);
    for _ in 0..bootstrap_replicates {
        means.push(
            (0..differences.len())
                .map(|_| differences[rng.gen_range(0..differences.len())])
                .sum::<f64>()
                / differences.len() as f64,
        );
    }
    means.sort_by(f64::total_cmp);
    Some((
        quantile_sorted(&means, 0.025),
        quantile_sorted(&means, 0.975),
    ))
}

/// Two-sided Mann–Whitney U test with average ranks, tie correction, and a
/// normal approximation. Suitable for the large held-out game counts in plans.
pub fn mann_whitney_u_pvalue(first: &[u64], second: &[u64]) -> Option<f64> {
    if first.is_empty() || second.is_empty() {
        return None;
    }
    let mut combined: Vec<(u64, bool)> = first
        .iter()
        .copied()
        .map(|score| (score, true))
        .chain(second.iter().copied().map(|score| (score, false)))
        .collect();
    combined.sort_unstable_by_key(|(score, _)| *score);
    let n1 = first.len() as f64;
    let n2 = second.len() as f64;
    let n = n1 + n2;
    let mut rank_sum_first = 0.0;
    let mut tie_term = 0.0;
    let mut begin = 0;
    while begin < combined.len() {
        let mut end = begin + 1;
        while end < combined.len() && combined[end].0 == combined[begin].0 {
            end += 1;
        }
        let tie_len = end - begin;
        let average_rank = ((begin + 1 + end) as f64) / 2.0;
        rank_sum_first += combined[begin..end]
            .iter()
            .filter(|(_, is_first)| *is_first)
            .count() as f64
            * average_rank;
        let t = tie_len as f64;
        tie_term += t.powi(3) - t;
        begin = end;
    }
    let u1 = rank_sum_first - n1 * (n1 + 1.0) / 2.0;
    let mean_u = n1 * n2 / 2.0;
    let tie_factor = 1.0 - tie_term / (n * (n - 1.0));
    let variance = n1 * n2 * (n + 1.0) * tie_factor / 12.0;
    if variance <= 0.0 {
        return Some(1.0);
    }
    let z = ((u1 - mean_u).abs() - 0.5).max(0.0) / variance.sqrt();
    Some((2.0 * (1.0 - normal_cdf(z))).clamp(0.0, 1.0))
}

/// Exact two-sided sign test on matched game seeds, ignoring ties.
/// This makes no symmetric-difference assumption required by Wilcoxon.
pub fn paired_sign_test_pvalue(first: &[u64], second: &[u64]) -> Option<f64> {
    if first.len() != second.len() || first.is_empty() {
        return None;
    }
    let (wins, losses) = first
        .iter()
        .zip(second)
        .fold((0_u64, 0_u64), |(wins, losses), (a, b)| match a.cmp(b) {
            std::cmp::Ordering::Greater => (wins + 1, losses),
            std::cmp::Ordering::Less => (wins, losses + 1),
            std::cmp::Ordering::Equal => (wins, losses),
        });
    let n = wins + losses;
    if n == 0 {
        return Some(1.0);
    }
    let smaller = wins.min(losses);
    Some((2.0 * binomial_lower_tail(n, smaller)).min(1.0))
}

/// P(X <= k) for X ~ Binomial(n, 1/2), accumulated in log space. A direct 0.5^n
/// underflows to zero for n > 1074, which would report p = 0 for any large paired sample.
fn binomial_lower_tail(n: u64, k: u64) -> f64 {
    let mut log_term = -(n as f64) * std::f64::consts::LN_2; // ln P(X = 0)
    let mut log_terms = Vec::with_capacity(k as usize + 1);
    log_terms.push(log_term);
    for j in 1..=k.min(n) {
        log_term += ((n - j + 1) as f64 / j as f64).ln();
        log_terms.push(log_term);
    }
    let peak = log_terms.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (peak + log_terms.iter().map(|t| (t - peak).exp()).sum::<f64>().ln())
        .exp()
        .min(1.0)
}

/// Holm step-down adjustment, returned in the same order as the input p-values.
pub fn holm_adjust(p_values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..p_values.len()).collect();
    order.sort_by(|&a, &b| p_values[a].total_cmp(&p_values[b]));
    let mut adjusted = vec![0.0; p_values.len()];
    let mut running_max: f64 = 0.0;
    for (rank, &index) in order.iter().enumerate() {
        let multiplier = (p_values.len() - rank) as f64;
        running_max = running_max.max((multiplier * p_values[index]).clamp(0.0, 1.0));
        adjusted[index] = running_max;
    }
    adjusted
}

pub fn cohens_d(first: &[u64], second: &[u64]) -> Option<f64> {
    if first.len() < 2 || second.len() < 2 {
        return None;
    }
    let first_mean = first.iter().map(|&x| x as f64).sum::<f64>() / first.len() as f64;
    let second_mean = second.iter().map(|&x| x as f64).sum::<f64>() / second.len() as f64;
    let first_var = first
        .iter()
        .map(|&x| (x as f64 - first_mean).powi(2))
        .sum::<f64>()
        / (first.len() - 1) as f64;
    let second_var = second
        .iter()
        .map(|&x| (x as f64 - second_mean).powi(2))
        .sum::<f64>()
        / (second.len() - 1) as f64;
    let pooled = (((first.len() - 1) as f64 * first_var + (second.len() - 1) as f64 * second_var)
        / (first.len() + second.len() - 2) as f64)
        .sqrt();
    (pooled > 0.0).then_some((first_mean - second_mean) / pooled)
}

/// Paired Cohen's dz: mean paired difference divided by the sample standard
/// deviation of those differences. Returns None for a zero-variance difference.
pub fn paired_cohens_dz(first: &[u64], second: &[u64]) -> Option<f64> {
    if first.len() < 2 || first.len() != second.len() {
        return None;
    }
    let differences: Vec<f64> = first
        .iter()
        .zip(second)
        .map(|(&a, &b)| a as f64 - b as f64)
        .collect();
    let mean = differences.iter().sum::<f64>() / differences.len() as f64;
    let variance = differences
        .iter()
        .map(|difference| (difference - mean).powi(2))
        .sum::<f64>()
        / (differences.len() - 1) as f64;
    (variance > 0.0).then_some(mean / variance.sqrt())
}

fn normal_cdf(value: f64) -> f64 {
    let x = value / std::f64::consts::SQRT_2;
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let erf = 1.0
        - (((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t)
            * (-x * x).exp();
    0.5 * (1.0 + sign * erf)
}

fn quantile_sorted(values: &[f64], probability: f64) -> f64 {
    if values.len() == 1 {
        return values[0];
    }
    let position = probability * (values.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let weight = position - lower as f64;
    values[lower] * (1.0 - weight) + values[upper] * weight
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_summary_and_bootstrap_are_reproducible() {
        let scores = [10, 20, 30, 40, 50];
        let a = summarize_scores(&scores, 42, 1000).unwrap();
        let b = summarize_scores(&scores, 42, 1000).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.mean, 30.0);
        assert_eq!(a.median, 30.0);
        assert_eq!(a.max, 50);
        assert!(a.mean_ci_95.0 <= a.mean && a.mean <= a.mean_ci_95.1);
    }

    #[test]
    fn nonparametric_test_and_holm_adjustment_are_sensible() {
        let low = [1, 2, 3, 4, 5, 6, 7, 8];
        let high = [20, 21, 22, 23, 24, 25, 26, 27];
        assert!(mann_whitney_u_pvalue(&low, &high).unwrap() < 0.01);
        let adjusted = holm_adjust(&[0.01, 0.04, 0.03]);
        assert!(adjusted.iter().all(|p| *p <= 1.0));
        assert_eq!(adjusted[0], 0.03);
        assert_eq!(adjusted[1], 0.06);
        assert_eq!(adjusted[2], 0.06);
        assert!(cohens_d(&low, &high).unwrap() < 0.0);
        assert!(
            (paired_sign_test_pvalue(&[1, 3, 2, 4], &[2, 2, 3, 5]).unwrap() - 0.625).abs() < 1e-12
        );
    }

    #[test]
    fn sign_test_does_not_underflow_for_large_paired_samples() {
        // Regression: 0.5^n underflowed to 0 for n > 1074, reporting p = 0 for any large sample.
        let n = 5_000_usize;
        let first: Vec<u64> = (0..n as u64).map(|i| 10 + (i % 2)).collect();
        let balanced: Vec<u64> = (0..n as u64).map(|i| 10 + ((i + 1) % 2)).collect();
        // exactly n/2 wins and n/2 losses -> p must be 1, not 0
        assert!((paired_sign_test_pvalue(&first, &balanced).unwrap() - 1.0).abs() < 1e-9);
        // 3,000 wins vs 2,000 losses: two-sided p is about 1e-44 from the normal approximation; must be positive
        let skewed: Vec<u64> = (0..n as u64)
            .map(|i| if i < 3_000 { 0 } else { 100 })
            .collect();
        let p = paired_sign_test_pvalue(&first, &skewed).unwrap();
        assert!(p > 0.0 && p < 1e-15, "{p}");
        // Reference values from exact integer arithmetic (Python fractions, scripts/recompute_sign_test_pvalues.py).
        assert!((p / 1.3002310005203771e-45 - 1.0).abs() < 1e-9, "{p}");
        // 5,016 wins and 4,955 losses (a committed adaboost vs naive_bayes comparison): p is not 0.
        let (wins, losses) = (5_016_usize, 4_955_usize);
        let first: Vec<u64> = (0..wins + losses)
            .map(|i| if i < wins { 2 } else { 0 })
            .collect();
        let second = vec![1_u64; wins + losses];
        let p = paired_sign_test_pvalue(&first, &second).unwrap();
        assert!((p / 0.547927450402981 - 1.0).abs() < 1e-9, "{p}");
    }

    #[test]
    fn paired_comparison_resamples_and_scales_matched_differences() {
        let first = [11, 22, 33, 44, 55];
        let second = [10, 20, 30, 40, 50];
        let interval = paired_bootstrap_mean_difference_ci(&first, &second, 42, 1_000).unwrap();
        assert_eq!(
            interval,
            paired_bootstrap_mean_difference_ci(&first, &second, 42, 1_000).unwrap()
        );
        assert!(interval.0 <= 3.0 && interval.1 >= 3.0);
        let dz = paired_cohens_dz(&first, &second).unwrap();
        assert!((dz - 3.0 / 2.5_f64.sqrt()).abs() < 1e-12);
        assert_eq!(
            paired_bootstrap_mean_difference_ci(&first, &[10, 20], 42, 10),
            None
        );
        assert_eq!(paired_cohens_dz(&[1, 2], &[0]), None);
        assert_eq!(paired_cohens_dz(&[2, 3], &[1, 2]), None);
    }
}
