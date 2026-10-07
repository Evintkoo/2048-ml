//! Immutable, content-addressed dataset registry and catalog.
//!
//! A dataset is the pair (training table, metadata sidecar). Its ID is
//! `SHA-256("<schema>\n<training sha256>\n<metadata sha256>")`, so the same
//! bytes always map to the same ID and different bytes never collide with it.
//! Each entry is a JSON manifest stored as `<registry>/entries/<id>.json`,
//! created once (`create_new`) and made read-only; re-registering identical
//! bytes is a no-op and entries are never rewritten.

use crate::parquet_io;
use anyhow::{bail, ensure, Context};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const DATASET_SCHEMA: &str = "2048-action-policy-v2";

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct FileDigest {
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RegistryEntry {
    pub schema_version: u32,
    pub dataset_id: String,
    pub dataset_schema: String,
    pub format: String,
    pub training: FileDigest,
    pub metadata: FileDigest,
    pub rows: usize,
    pub games: usize,
    /// Collection manifest cross-checked at registration time, if supplied.
    pub source_manifest: Option<FileDigest>,
    pub registered_utc: String,
    pub source_revision: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Registration {
    Created(RegistryEntry),
    AlreadyRegistered(RegistryEntry),
}

pub fn sha256_file(path: &Path) -> anyhow::Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn dataset_id(training_sha256: &str, metadata_sha256: &str) -> String {
    let text = format!("{DATASET_SCHEMA}\n{training_sha256}\n{metadata_sha256}");
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn entry_path(registry: &Path, id: &str) -> PathBuf {
    registry.join("entries").join(format!("{id}.json"))
}

pub struct RegisterRequest<'a> {
    pub training: &'a Path,
    pub metadata: &'a Path,
    pub collection_manifest: Option<&'a Path>,
    pub source_revision: Option<String>,
    pub note: Option<String>,
}

pub fn register(registry: &Path, request: RegisterRequest<'_>) -> anyhow::Result<Registration> {
    let rows = parquet_io::validate_dataset(request.training)
        .with_context(|| format!("{} is not a valid dataset", request.training.display()))?;
    // Reading the sidecar also checks that it is row-aligned with the table.
    let samples = parquet_io::read_samples(request.training, request.metadata)?;
    ensure!(
        samples.len() == rows,
        "metadata and training row counts differ"
    );
    let games = samples
        .iter()
        .map(|sample| sample.game_id)
        .collect::<BTreeSet<_>>()
        .len();
    let training_sha256 = sha256_file(request.training)?;
    let metadata_sha256 = sha256_file(request.metadata)?;

    let source_manifest = match request.collection_manifest {
        None => None,
        Some(path) => {
            let manifest: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
            for (key, actual) in [
                ("training_csv_sha256", &training_sha256),
                ("metadata_csv_sha256", &metadata_sha256),
            ] {
                ensure!(
                    manifest[key].as_str() == Some(actual.as_str()),
                    "collection manifest {key} does not match the registered file"
                );
            }
            ensure!(
                manifest["training_rows"].as_u64() == Some(rows as u64),
                "collection manifest training_rows does not match the registered file"
            );
            Some(FileDigest {
                path: path.to_owned(),
                sha256: sha256_file(path)?,
            })
        }
    };

    let id = dataset_id(&training_sha256, &metadata_sha256);
    let path = entry_path(registry, &id);
    if path.exists() {
        return Ok(Registration::AlreadyRegistered(read_entry(&path)?));
    }
    let entry = RegistryEntry {
        schema_version: 1,
        dataset_id: id,
        dataset_schema: DATASET_SCHEMA.to_owned(),
        format: if parquet_io::is_parquet(request.training) {
            "parquet"
        } else {
            "csv"
        }
        .to_owned(),
        training: FileDigest {
            path: request.training.to_owned(),
            sha256: training_sha256,
        },
        metadata: FileDigest {
            path: request.metadata.to_owned(),
            sha256: metadata_sha256,
        },
        rows,
        games,
        source_manifest,
        registered_utc: chrono::Utc::now().to_rfc3339(),
        source_revision: request.source_revision,
        note: request.note,
    };
    fs::create_dir_all(path.parent().expect("entry path has a parent"))?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .with_context(|| format!("entry {} already exists", path.display()))?;
    file.write_all(&serde_json::to_vec_pretty(&entry)?)?;
    file.sync_all()?;
    let mut permissions = file.metadata()?.permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions)?;
    Ok(Registration::Created(entry))
}

fn read_entry(path: &Path) -> anyhow::Result<RegistryEntry> {
    serde_json::from_slice(&fs::read(path)?)
        .with_context(|| format!("invalid registry entry {}", path.display()))
}

/// All entries, oldest first (the catalog).
pub fn catalog(registry: &Path) -> anyhow::Result<Vec<RegistryEntry>> {
    let dir = registry.join("entries");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            entries.push(read_entry(&path)?);
        }
    }
    entries.sort_by(|a, b| {
        (&a.registered_utc, &a.dataset_id).cmp(&(&b.registered_utc, &b.dataset_id))
    });
    Ok(entries)
}

/// Re-derive every claim of one entry from the bytes on disk. Relative file
/// paths in the entry resolve against `root`.
pub fn verify_entry(registry: &Path, id: &str, root: &Path) -> anyhow::Result<RegistryEntry> {
    let entry = read_entry(&entry_path(registry, id))?;
    ensure!(
        entry.dataset_id == id,
        "entry file name does not match its dataset_id"
    );
    ensure!(
        dataset_id(&entry.training.sha256, &entry.metadata.sha256) == id,
        "dataset_id is not the hash of the recorded training/metadata digests"
    );
    for (label, digest) in [("training", &entry.training), ("metadata", &entry.metadata)] {
        let actual = sha256_file(&root.join(&digest.path))?;
        ensure!(
            actual == digest.sha256,
            "{label} file {} changed: sha256 {actual} != recorded {}",
            digest.path.display(),
            digest.sha256
        );
    }
    let training = root.join(&entry.training.path);
    let rows = parquet_io::validate_dataset(&training)?;
    ensure!(
        rows == entry.rows,
        "row count {rows} != recorded {}",
        entry.rows
    );
    if let Some(manifest) = &entry.source_manifest {
        let actual = sha256_file(&root.join(&manifest.path))?;
        ensure!(actual == manifest.sha256, "source manifest changed");
    }
    Ok(entry)
}

/// Verify one entry (`id`) or all entries; returns the verified IDs or fails
/// on the first mismatch.
pub fn verify(registry: &Path, id: Option<&str>, root: &Path) -> anyhow::Result<Vec<String>> {
    let ids: Vec<String> = match id {
        Some(id) => vec![id.to_owned()],
        None => catalog(registry)?
            .into_iter()
            .map(|e| e.dataset_id)
            .collect(),
    };
    if ids.is_empty() {
        bail!("registry {} has no entries", registry.display());
    }
    for id in &ids {
        verify_entry(registry, id, root).with_context(|| format!("dataset {id}"))?;
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_engine::collect_random_game;

    fn write_dataset(dir: &Path, name: &str, seed: u64) -> (PathBuf, PathBuf) {
        let samples: Vec<_> = (0..3)
            .flat_map(|g| collect_random_game(g, seed + g, 0.1, 8).samples)
            .collect();
        let (train, meta) = (
            dir.join(format!("{name}.csv")),
            dir.join(format!("{name}.metadata.csv")),
        );
        parquet_io::write_samples(&train, &meta, &samples).unwrap();
        (train, meta)
    }

    fn request<'a>(train: &'a Path, meta: &'a Path) -> RegisterRequest<'a> {
        RegisterRequest {
            training: train,
            metadata: meta,
            collection_manifest: None,
            source_revision: None,
            note: None,
        }
    }

    #[test]
    fn registers_idempotently_is_content_addressed_and_detects_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let registry = dir.path().join("registry");
        let (train, meta) = write_dataset(dir.path(), "a", 10);
        let Registration::Created(entry) = register(&registry, request(&train, &meta)).unwrap()
        else {
            panic!("first registration must create an entry");
        };
        assert_eq!(
            entry.dataset_id,
            dataset_id(&entry.training.sha256, &entry.metadata.sha256)
        );
        assert_eq!((entry.games, entry.format.as_str()), (3, "csv"));
        assert!(matches!(
            register(&registry, request(&train, &meta)).unwrap(),
            Registration::AlreadyRegistered(_)
        ));
        assert!(fs::metadata(entry_path(&registry, &entry.dataset_id))
            .unwrap()
            .permissions()
            .readonly());

        // Different bytes get a different ID; the catalog lists both.
        let (train_b, meta_b) = write_dataset(dir.path(), "b", 500);
        let Registration::Created(other) = register(&registry, request(&train_b, &meta_b)).unwrap()
        else {
            panic!("second dataset must create an entry");
        };
        assert_ne!(other.dataset_id, entry.dataset_id);
        assert_eq!(catalog(&registry).unwrap().len(), 2);
        assert_eq!(verify(&registry, None, Path::new("")).unwrap().len(), 2);

        // Tampering with a registered file is detected, even if still valid.
        let original = fs::read_to_string(&train).unwrap();
        let tampered = original
            .replacen(",0\n", ",1\n", 1)
            .replacen(",2\n", ",3\n", 1);
        assert_ne!(original, tampered);
        fs::write(&train, tampered).unwrap();
        let error = verify(&registry, Some(&entry.dataset_id), Path::new("")).unwrap_err();
        assert!(format!("{error:#}").contains("changed"), "{error:#}");
        assert!(verify(&registry, Some(&other.dataset_id), Path::new("")).is_ok());
        // A renamed/forged entry whose name is not the hash of its digests fails.
        let forged = entry_path(&registry, &"0".repeat(64));
        fs::copy(entry_path(&registry, &other.dataset_id), &forged).unwrap();
        assert!(verify_entry(&registry, &"0".repeat(64), Path::new("")).is_err());
    }

    #[test]
    fn collection_manifest_must_match_registered_files() {
        let dir = tempfile::tempdir().unwrap();
        let (train, meta) = write_dataset(dir.path(), "c", 77);
        let manifest = dir.path().join("c.manifest.json");
        let good = serde_json::json!({
            "training_csv_sha256": sha256_file(&train).unwrap(),
            "metadata_csv_sha256": sha256_file(&meta).unwrap(),
            "training_rows": parquet_io::validate_dataset(&train).unwrap(),
        });
        fs::write(&manifest, good.to_string()).unwrap();
        let mut with_manifest = request(&train, &meta);
        with_manifest.collection_manifest = Some(&manifest);
        assert!(register(&dir.path().join("r1"), with_manifest).is_ok());

        let mut bad = good;
        bad["training_rows"] = 1.into();
        fs::write(&manifest, bad.to_string()).unwrap();
        let mut with_bad = request(&train, &meta);
        with_bad.collection_manifest = Some(&manifest);
        assert!(register(&dir.path().join("r2"), with_bad).is_err());
    }
}
