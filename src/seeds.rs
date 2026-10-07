//! Central seed derivation for repeatable game, training, and analysis runs.

/// Derives component seeds from one user-visible global seed.
///
/// The AutoML final-fit seed remains equal to the global seed, matching the
/// training configuration contract. Other stochastic components use fixed
/// additive offsets documented by `plans/02-Environment/03-Simulation-Engine/02-randomness.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedManager {
    global_seed: u64,
}

impl SeedManager {
    pub const fn new(global_seed: u64) -> Self {
        Self { global_seed }
    }

    pub const fn global_seed(self) -> u64 {
        self.global_seed
    }

    pub fn game_seed(self, game_id: u64) -> u64 {
        self.global_seed.wrapping_add(game_id)
    }

    pub const fn training_seed(self) -> u64 {
        self.global_seed
    }

    pub fn hyperopt_seed(self) -> u64 {
        self.global_seed.wrapping_add(2)
    }

    pub fn data_sampling_seed(self) -> u64 {
        self.global_seed.wrapping_add(3)
    }

    pub fn cross_validation_seed(self) -> u64 {
        self.global_seed.wrapping_add(4)
    }

    pub fn score_summary_seed(self) -> u64 {
        self.global_seed.wrapping_add(1)
    }

    pub fn action_frequency_seed(self) -> u64 {
        self.global_seed.wrapping_add(2)
    }

    pub fn comparison_seed(self, pair_index: usize) -> u64 {
        self.global_seed
            .wrapping_add(6)
            .wrapping_add(pair_index as u64)
    }

    /// Load the global seed from a JSON seed file; component seeds still come
    /// from the documented offsets, so a file cannot desynchronize them.
    pub fn from_file(path: impl AsRef<std::path::Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let file: SeedFile = serde_json::from_slice(&std::fs::read(path)?)
            .map_err(|error| anyhow::anyhow!("invalid seed file {}: {error}", path.display()))?;
        anyhow::ensure!(
            file.schema_version == 1,
            "unsupported seed file schema_version {}",
            file.schema_version
        );
        Ok(Self::new(file.global_seed))
    }
}

/// Versioned JSON seed file: `{"schema_version": 1, "global_seed": 42}`.
/// Unknown fields are rejected so typos cannot silently fall back to a default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedFile {
    pub schema_version: u32,
    pub global_seed: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_global_seed_from_file_and_rejects_bad_files() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("seed.json");
        std::fs::write(&good, r#"{"schema_version":1,"global_seed":90728}"#).unwrap();
        let seeds = SeedManager::from_file(&good).unwrap();
        assert_eq!(seeds, SeedManager::new(90728));
        assert_eq!(seeds.hyperopt_seed(), 90730);

        for (name, body) in [
            ("version.json", r#"{"schema_version":2,"global_seed":1}"#),
            ("typo.json", r#"{"schema_version":1,"global_seeds":1}"#),
            ("missing.json", r#"{"schema_version":1}"#),
            ("negative.json", r#"{"schema_version":1,"global_seed":-1}"#),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, body).unwrap();
            assert!(SeedManager::from_file(&path).is_err(), "{name}");
        }
        assert!(SeedManager::from_file(dir.path().join("absent.json")).is_err());
    }
}
