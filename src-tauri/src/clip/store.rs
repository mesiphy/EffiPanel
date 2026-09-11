//! Clipboard history store: JSON meta + image files under a data directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Kind of clipboard entry.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClipKind {
    Text,
    Image,
    File,
}

/// One clipboard history item (newest-first in store list).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipItem {
    pub id: String,
    pub kind: ClipKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_paths: Option<Vec<String>>,
    pub created_at: i64,
    pub favorite: bool,
    /// Content fingerprint for consecutive-duplicate skip.
    #[serde(default)]
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ClipPersist {
    items: Vec<ClipItem>,
}

/// On-disk + in-memory clipboard history.
pub struct ClipStore {
    dir: PathBuf,
    /// Pin the resolved store root when opening, rather than trusting metadata paths.
    canonical_dir: PathBuf,
    limit: usize,
    items: Vec<ClipItem>,
}

impl ClipStore {
    /// Open (or create) store under `dir`. `limit` is max items (min 1).
    pub fn open(dir: impl AsRef<Path>, limit: usize) -> Result<Self, String> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir).map_err(|e| format!("创建剪贴目录失败: {e}"))?;
        let canonical_dir = fs::canonicalize(&dir).map_err(|e| format!("解析剪贴目录失败: {e}"))?;
        let limit = limit.max(1);
        let mut store = Self {
            dir,
            canonical_dir,
            limit,
            items: Vec::new(),
        };
        store.load()?;
        Ok(store)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
    }

    fn meta_path(&self) -> PathBuf {
        self.dir.join("clipboard.json")
    }

    fn load(&mut self) -> Result<(), String> {
        let path = self.meta_path();
        if !path.exists() {
            self.items.clear();
            return Ok(());
        }
        let content = fs::read_to_string(&path).map_err(|e| format!("读取剪贴历史失败: {e}"))?;
        let persist: ClipPersist =
            serde_json::from_str(&content).map_err(|e| format!("解析剪贴历史失败: {e}"))?;
        self.items = persist.items;
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        let persist = ClipPersist {
            items: self.items.clone(),
        };
        let json = serde_json::to_string_pretty(&persist)
            .map_err(|e| format!("序列化剪贴历史失败: {e}"))?;
        fs::write(self.meta_path(), json).map_err(|e| format!("写入剪贴历史失败: {e}"))
    }

    /// All items, newest first.
    pub fn list_all(&self) -> &[ClipItem] {
        &self.items
    }

    /// Filter + optional text query (case-insensitive substring on text only).
    pub fn list(&self, filter: &str, query: &str) -> Vec<ClipItem> {
        let q = query.trim().to_lowercase();
        let filter = filter.trim().to_lowercase();
        self.items
            .iter()
            .filter(|item| match filter.as_str() {
                "" | "all" => true,
                "text" => item.kind == ClipKind::Text,
                "image" => item.kind == ClipKind::Image,
                "file" => item.kind == ClipKind::File,
                "favorite" => item.favorite,
                _ => true,
            })
            .filter(|item| {
                if q.is_empty() {
                    return true;
                }
                item.text
                    .as_ref()
                    .map(|t| t.to_lowercase().contains(&q))
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<&ClipItem> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Insert text at front. Skips if identical to newest. Returns whether inserted.
    pub fn push_text(&mut self, text: &str) -> Result<bool, String> {
        let hash = hash_str(&format!("text:{text}"));
        if self.is_dup(&hash) {
            return Ok(false);
        }
        let item = ClipItem {
            id: new_id(),
            kind: ClipKind::Text,
            text: Some(text.to_string()),
            image_path: None,
            file_paths: None,
            created_at: now_secs(),
            favorite: false,
            content_hash: hash,
        };
        self.insert(item)
    }

    /// Store PNG bytes as `{id}.png` and insert. Skips if hash matches newest.
    pub fn push_image_png_bytes(&mut self, png: &[u8]) -> Result<bool, String> {
        let hash = hash_bytes(b"image:", png);
        if self.is_dup(&hash) {
            return Ok(false);
        }
        let id = new_id();
        let file_name = format!("{id}.png");
        let path = self.dir.join(&file_name);
        fs::write(&path, png).map_err(|e| format!("保存剪贴图片失败: {e}"))?;
        let item = ClipItem {
            id,
            kind: ClipKind::Image,
            text: None,
            image_path: Some(path.to_string_lossy().into_owned()),
            file_paths: None,
            created_at: now_secs(),
            favorite: false,
            content_hash: hash,
        };
        self.insert(item)
    }

    /// Insert file-list entry. Skips if same paths as newest.
    pub fn push_files(&mut self, paths: &[String]) -> Result<bool, String> {
        if paths.is_empty() {
            return Ok(false);
        }
        let joined = paths.join("\n");
        let hash = hash_str(&format!("file:{joined}"));
        if self.is_dup(&hash) {
            return Ok(false);
        }
        let item = ClipItem {
            id: new_id(),
            kind: ClipKind::File,
            text: Some(joined),
            image_path: None,
            file_paths: Some(paths.to_vec()),
            created_at: now_secs(),
            favorite: false,
            content_hash: hash,
        };
        self.insert(item)
    }

    pub fn toggle_favorite(&mut self, id: &str) -> Result<bool, String> {
        let item = self
            .items
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or_else(|| format!("未找到剪贴项: {id}"))?;
        item.favorite = !item.favorite;
        let fav = item.favorite;
        self.save()?;
        Ok(fav)
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let pos = self
            .items
            .iter()
            .position(|i| i.id == id)
            .ok_or_else(|| format!("未找到剪贴项: {id}"))?;
        let removed = self.items.remove(pos);
        self.remove_image_file(&removed);
        self.save()
    }

    /// Clear non-favorites only when `keep_favorites` is true; otherwise clear all.
    pub fn clear(&mut self, keep_favorites: bool) -> Result<(), String> {
        let removed: Vec<ClipItem> = if keep_favorites {
            let (keep, drop): (Vec<_>, Vec<_>) = self.items.drain(..).partition(|i| i.favorite);
            self.items = keep;
            drop
        } else {
            self.items.drain(..).collect()
        };
        for item in &removed {
            self.remove_image_file(item);
        }
        self.save()
    }

    fn is_dup(&self, hash: &str) -> bool {
        self.items
            .first()
            .map(|n| n.content_hash == hash)
            .unwrap_or(false)
    }

    fn insert(&mut self, item: ClipItem) -> Result<bool, String> {
        self.items.insert(0, item);
        self.evict_if_needed()?;
        self.save()?;
        Ok(true)
    }

    /// Drop oldest non-favorite until `len <= limit`. Favorites are never auto-evicted.
    fn evict_if_needed(&mut self) -> Result<(), String> {
        while self.items.len() > self.limit {
            let Some(idx) = self
                .items
                .iter()
                .enumerate()
                .rev()
                .find(|(_, i)| !i.favorite)
                .map(|(i, _)| i)
            else {
                // All remaining over-limit items are favorites — stop.
                break;
            };
            let removed = self.items.remove(idx);
            self.remove_image_file(&removed);
        }
        Ok(())
    }

    fn remove_image_file(&self, item: &ClipItem) {
        let Some(path) = self.managed_image_path(item) else {
            return;
        };
        let _ = fs::remove_file(path);
    }

    /// Metadata is editable: it must never authorize deleting an arbitrary file.
    fn managed_image_path(&self, item: &ClipItem) -> Option<PathBuf> {
        // All versions of new_id() use a lowercase hexadecimal u128 timestamp.
        // Requiring the matching generated filename also excludes ordinary files
        // (including clipboard.json) that happen to live inside this directory.
        if item.kind != ClipKind::Image
            || item.id.is_empty()
            || item.id.len() > 32
            || !item
                .id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return None;
        }
        let path = Path::new(item.image_path.as_deref()?);
        let expected_name = format!("{}.png", item.id);
        if path.file_name()? != std::ffi::OsStr::new(&expected_name) {
            return None;
        }

        let metadata = fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return None;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return None;
            }
        }

        // Resolve absolute legacy/migrated paths as well as current paths. Exact
        // parent equality rejects traversal, sibling prefixes and junction escapes.
        let resolved = fs::canonicalize(path).ok()?;
        if resolved.parent()? != self.canonical_dir.as_path()
            || resolved.file_name()? != std::ffi::OsStr::new(&expected_name)
        {
            return None;
        }
        Some(resolved)
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn new_id() -> String {
    // Time + random-ish counter from address entropy; no uuid dep required.
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{t:x}")
}

fn hash_str(s: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn hash_bytes(prefix: &[u8], data: &[u8]) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    prefix.hash(&mut h);
    data.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Default store directory: `%APPDATA%\EffiPanel\clipboard\`.
pub fn default_clip_dir() -> PathBuf {
    crate::core::config_io::config_dir().join("clipboard")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    enum Cleanup {
        Delete,
        Clear,
        ClearNonFavorites,
        Evict,
    }

    const CLEANUPS: [Cleanup; 4] = [
        Cleanup::Delete,
        Cleanup::Clear,
        Cleanup::ClearNonFavorites,
        Cleanup::Evict,
    ];

    fn cleanup(store: &mut ClipStore, id: &str, operation: Cleanup) {
        match operation {
            Cleanup::Delete => store.delete(id).unwrap(),
            Cleanup::Clear => store.clear(false).unwrap(),
            Cleanup::ClearNonFavorites => store.clear(true).unwrap(),
            Cleanup::Evict => {
                store.set_limit(1);
                store.push_text("new clipboard entry").unwrap();
            }
        }
        assert!(store.get(id).is_none(), "{operation:?} removes metadata");
    }

    fn store_with_metadata(dir: &Path, id: &str, kind: ClipKind, path: &Path) -> ClipStore {
        let mut store = ClipStore::open(dir, 10).unwrap();
        store.items.push(ClipItem {
            id: id.into(),
            kind,
            text: None,
            image_path: Some(path.to_string_lossy().into_owned()),
            file_paths: None,
            created_at: 0,
            favorite: false,
            content_hash: String::new(),
        });
        store.save().unwrap();
        // Exercise the real editable on-disk metadata boundary.
        ClipStore::open(dir, 10).unwrap()
    }

    #[test]
    fn cleanup_only_removes_managed_images() {
        for operation in CLEANUPS {
            let temp = tempfile::tempdir().unwrap();
            let mut store = ClipStore::open(temp.path(), 10).unwrap();
            store.push_image_png_bytes(b"stored PNG bytes").unwrap();
            let item = store.list_all()[0].clone();
            let path = PathBuf::from(item.image_path.unwrap());
            let mut reopened = ClipStore::open(temp.path(), 10).unwrap();

            cleanup(&mut reopened, &item.id, operation);

            assert!(!path.exists(), "{operation:?} deletes its own image");
        }
    }

    #[test]
    fn cleanup_preserves_files_targeted_by_forged_metadata() {
        for operation in CLEANUPS {
            for attack in [
                "outside",
                "sibling",
                "traversal",
                "nested",
                "ordinary",
                "ordinary_png",
                "wrong_id",
                "non_image",
            ] {
                let temp = tempfile::tempdir().unwrap();
                let dir = temp.path().join("clipboard");
                fs::create_dir(&dir).unwrap();
                let id = "123456789abcdef0";
                let filename = format!("{id}.png");
                let target = match attack {
                    "outside" | "traversal" => temp.path().join(&filename),
                    "sibling" => temp.path().join("clipboard-other").join(&filename),
                    "nested" => dir.join("subdirectory").join(&filename),
                    "ordinary" => dir.join("document.txt"),
                    "ordinary_png" => dir.join("manual.png"),
                    _ => dir.join(&filename),
                };
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(&target, b"must remain unchanged").unwrap();
                let recorded = if attack == "traversal" {
                    dir.join("..").join(&filename)
                } else {
                    target.clone()
                };
                let metadata_id = match attack {
                    "wrong_id" => "abcdef0123456789",
                    "ordinary_png" => "manual",
                    _ => id,
                };
                let kind = if attack == "non_image" {
                    ClipKind::File
                } else {
                    ClipKind::Image
                };
                let mut store = store_with_metadata(&dir, metadata_id, kind, &recorded);

                cleanup(&mut store, metadata_id, operation);

                assert_eq!(
                    fs::read(&target).unwrap(),
                    b"must remain unchanged",
                    "{operation:?} must preserve {attack} target"
                );
            }
        }
    }

    #[test]
    fn clear_non_favorites_preserves_favorite_image() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = ClipStore::open(temp.path(), 10).unwrap();
        store.push_image_png_bytes(b"favorite image").unwrap();
        let favorite = store.list_all()[0].clone();
        store.toggle_favorite(&favorite.id).unwrap();
        store.push_image_png_bytes(b"ordinary image").unwrap();
        let ordinary = store.list_all()[0].clone();

        store.clear(true).unwrap();

        assert!(Path::new(favorite.image_path.as_ref().unwrap()).exists());
        assert!(!Path::new(ordinary.image_path.as_ref().unwrap()).exists());
        assert_eq!(store.list_all().len(), 1);
        assert_eq!(store.list_all()[0].id, favorite.id);
    }

    #[test]
    fn cleanup_preserves_directories_named_like_managed_images() {
        for operation in CLEANUPS {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("clipboard");
            let id = "123456789abcdef0";
            let target = dir.join(format!("{id}.png"));
            fs::create_dir_all(&target).unwrap();
            fs::write(target.join("keep.txt"), b"ordinary directory content").unwrap();
            let mut store = store_with_metadata(&dir, id, ClipKind::Image, &target);

            cleanup(&mut store, id, operation);

            assert_eq!(
                fs::read(target.join("keep.txt")).unwrap(),
                b"ordinary directory content"
            );
        }
    }

    #[test]
    fn migrated_absolute_image_path_is_still_managed() {
        let temp = tempfile::tempdir().unwrap();
        let legacy_dir = temp.path().join("EffiPanel-backup").join("clipboard");
        let mut legacy = ClipStore::open(&legacy_dir, 10).unwrap();
        legacy.push_image_png_bytes(b"legacy image").unwrap();
        let item = legacy.list_all()[0].clone();
        let legacy_path = PathBuf::from(item.image_path.unwrap());
        let dir = temp.path().join("EffiPanel").join("clipboard");
        fs::create_dir_all(&dir).unwrap();
        let migrated_path = dir.join(format!("{}.png", item.id));
        fs::copy(&legacy_path, &migrated_path).unwrap();
        let mut migrated = store_with_metadata(&dir, &item.id, ClipKind::Image, &migrated_path);

        migrated.delete(&item.id).unwrap();

        assert!(!migrated_path.exists());
        assert_eq!(fs::read(legacy_path).unwrap(), b"legacy image");
    }

    #[cfg(unix)]
    fn directory_link(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    #[cfg(windows)]
    fn directory_link(target: &Path, link: &Path) {
        use std::os::windows::process::CommandExt;
        // Junction creation needs no administrator or Developer Mode privileges.
        let output = std::process::Command::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "New-Item -ItemType Junction -Path $env:EFFIPANEL_TEST_LINK -Value $env:EFFIPANEL_TEST_TARGET -ErrorAction Stop | Out-Null",
            ])
            .env("EFFIPANEL_TEST_LINK", link)
            .env("EFFIPANEL_TEST_TARGET", target)
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .output()
            .unwrap();
        assert!(output.status.success(), "could not create test junction");
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn cleanup_rejects_directory_link_escape() {
        for operation in CLEANUPS {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("clipboard");
            let outside = temp.path().join("outside");
            fs::create_dir_all(&outside).unwrap();
            fs::create_dir(&dir).unwrap();
            let id = "123456789abcdef0";
            let target = outside.join(format!("{id}.png"));
            fs::write(&target, b"outside linked directory").unwrap();
            let link = dir.join("linked");
            directory_link(&outside, &link);
            let mut store =
                store_with_metadata(&dir, id, ClipKind::Image, &link.join(format!("{id}.png")));

            cleanup(&mut store, id, operation);

            assert_eq!(fs::read(&target).unwrap(), b"outside linked directory");
            #[cfg(windows)]
            fs::remove_dir(&link).unwrap();
            #[cfg(unix)]
            fs::remove_file(&link).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_rejects_file_symlink() {
        for operation in CLEANUPS {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("clipboard");
            fs::create_dir(&dir).unwrap();
            let id = "123456789abcdef0";
            let target = temp.path().join("ordinary.png");
            fs::write(&target, b"outside symlink target").unwrap();
            let link = dir.join(format!("{id}.png"));
            std::os::unix::fs::symlink(&target, &link).unwrap();
            let mut store = store_with_metadata(&dir, id, ClipKind::Image, &link);

            cleanup(&mut store, id, operation);

            assert_eq!(fs::read(target).unwrap(), b"outside symlink target");
            assert!(fs::symlink_metadata(link).is_ok());
        }
    }

    #[test]
    fn evicts_oldest_non_favorite() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ClipStore::open(dir.path(), 2).unwrap();
        store.push_text("a").unwrap();
        store.push_text("b").unwrap();
        // list_all is newest-first: [b, a]
        assert_eq!(store.list_all().len(), 2);
        assert_eq!(store.list_all()[0].text.as_deref(), Some("b"));
        // favorite newest "b"
        store
            .toggle_favorite(&store.list_all()[0].id.clone())
            .unwrap();
        store.push_text("c").unwrap();
        // limit 2: should evict non-favorite "a", keep favorite "b" and new "c"
        let texts: Vec<_> = store
            .list_all()
            .iter()
            .map(|i| i.text.clone().unwrap_or_default())
            .collect();
        assert_eq!(store.list_all().len(), 2);
        assert!(
            texts.contains(&"b".to_string()),
            "favorite b kept: {texts:?}"
        );
        assert!(texts.contains(&"c".to_string()), "new c present: {texts:?}");
        assert!(
            !texts.contains(&"a".to_string()),
            "old a evicted: {texts:?}"
        );
        assert!(
            store
                .list_all()
                .iter()
                .any(|i| i.text.as_deref() == Some("b") && i.favorite),
            "b still favorite"
        );
    }

    #[test]
    fn skips_duplicate_newest_text() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ClipStore::open(dir.path(), 10).unwrap();
        assert!(store.push_text("same").unwrap());
        assert!(!store.push_text("same").unwrap());
        assert_eq!(store.list_all().len(), 1);
    }

    #[test]
    fn list_filter_and_query() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ClipStore::open(dir.path(), 10).unwrap();
        store.push_text("Hello World").unwrap();
        store.push_text("other").unwrap();
        store.push_files(&["C:\\a.txt".into()]).unwrap();
        assert_eq!(store.list("text", "").len(), 2);
        assert_eq!(store.list("file", "").len(), 1);
        assert_eq!(store.list("all", "hello").len(), 1);
    }
}
