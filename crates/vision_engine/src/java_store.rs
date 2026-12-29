//! Keeps the list of Java runtimes in one JSON file
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use vision_java::{JavaRuntime, JavaStore, StoreError, StoreResult};

pub struct FileJavaStore {
    path: PathBuf,
    runtimes: Mutex<Vec<JavaRuntime>>,
}

impl FileJavaStore {
    /// A missing or damaged file is an empty list: runtimes are found again by scanning
    pub fn load(path: PathBuf) -> Self {
        let runtimes = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            runtimes: Mutex::new(runtimes),
        }
    }

    fn read<T>(&self, read: impl FnOnce(&[JavaRuntime]) -> T) -> T {
        read(&self.runtimes.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn change(&self, change: impl FnOnce(&mut Vec<JavaRuntime>)) -> StoreResult<()> {
        let mut runtimes = self.runtimes.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut runtimes);
        write_json(&self.path, &*runtimes).map_err(StoreError::new)
    }
}

/// Writes beside the file and renames, so a crash never leaves half a file
pub fn write_json(path: &Path, value: &impl serde::Serialize) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("json.partial");
    std::fs::write(&partial, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&partial, path)
}

#[async_trait::async_trait]
impl JavaStore for FileJavaStore {
    async fn upsert(&self, runtime: &JavaRuntime) -> StoreResult<JavaRuntime> {
        self.change(|runtimes| {
            runtimes.retain(|known| known.absolute_path != runtime.absolute_path);
            runtimes.push(runtime.clone());
        })?;
        Ok(runtime.clone())
    }

    async fn get_by_path(&self, path: &str) -> StoreResult<Option<JavaRuntime>> {
        Ok(self.read(|all| all.iter().find(|r| r.absolute_path == path).cloned()))
    }

    async fn latest_by_major(&self, major: u32) -> StoreResult<Option<JavaRuntime>> {
        Ok(self.read(|all| {
            all.iter()
                .filter(|r| r.major == major)
                .max_by(|a, b| a.version.cmp(&b.version))
                .cloned()
        }))
    }

    async fn delete_by_path(&self, path: &str) -> StoreResult<()> {
        self.change(|runtimes| runtimes.retain(|r| r.absolute_path != path))
    }

    async fn list(&self) -> StoreResult<Vec<JavaRuntime>> {
        let mut all = self.read(<[JavaRuntime]>::to_vec);
        all.sort_by(|a, b| {
            b.major
                .cmp(&a.major)
                .then_with(|| b.version.cmp(&a.version))
        });
        Ok(all)
    }
}
