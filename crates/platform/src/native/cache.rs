use std::path::{Path, PathBuf};

use crate::clock::{Duration, SystemTime};

#[derive(Debug, Clone)]
pub struct ResponseCache {
    root: PathBuf,
}

impl ResponseCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let _ = std::fs::create_dir_all(&root);
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, url: &str) -> PathBuf {
        let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
        for b in url.bytes() {
            h ^= b as u128;
            h = h.wrapping_mul(0x0000000001000000000000000000013B);
        }
        let name = format!("{h:032x}");
        self.root.join(&name[..2]).join(&name[2..])
    }

    pub async fn get(&self, url: &str, keep: Duration) -> Option<Vec<u8>> {
        let path = self.path(url);
        let meta = std::fs::metadata(&path).ok()?;
        if keep != Duration::MAX {
            let age = SystemTime::now().duration_since(meta.modified().ok()?).unwrap_or_default();
            if age > keep {
                return None;
            }
        }
        std::fs::read(path).ok()
    }

    pub async fn put(&self, url: &str, bytes: &[u8]) {
        let path = self.path(url);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("part");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses_are_kept_until_they_are_too_old() {
        let root = std::env::temp_dir().join(format!("response-cache-{}", std::process::id()));
        let cache = ResponseCache::new(&root);
        pollster::block_on(async {
            assert_eq!(cache.get("https://site.test/a", Duration::MAX).await, None);
            cache.put("https://site.test/a", b"body").await;
            assert_eq!(cache.get("https://site.test/a", Duration::MAX).await.as_deref(), Some(b"body".as_slice()));
            std::thread::sleep(Duration::from_millis(20));
            assert_eq!(cache.get("https://site.test/a", Duration::from_millis(1)).await, None);
        });
        let _ = std::fs::remove_dir_all(root);
    }
}
