use quicklook_cache::{CacheDir, cache_key, content_hash, write_atomic};
use std::path::PathBuf;

fn unique_root(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "quicklook-cache-test-{name}-{}",
        std::process::id()
    ))
}

// ---------- CacheDir ----------

#[test]
fn clear_removes_files_and_dirs() {
    let root = unique_root("clear");
    let cache = CacheDir::with_root(&root, "images");
    cache.ensure().unwrap();

    std::fs::write(cache.file_path("a.png"), b"a").unwrap();
    std::fs::create_dir_all(cache.path().join("sub")).unwrap();
    std::fs::write(cache.path().join("sub/b.bin"), b"b").unwrap();

    assert_eq!(cache.clear().unwrap(), 2);
    assert!(cache.path().exists());
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clear_dirs_with_prefix_only_removes_matching_dirs() {
    let root = unique_root("prefix");
    let cache = CacheDir::with_root(&root, "videos");
    cache.ensure().unwrap();

    std::fs::create_dir_all(cache.path().join("quicklook_hls_a")).unwrap();
    std::fs::create_dir_all(cache.path().join("quicklook_hls_b")).unwrap();
    std::fs::create_dir_all(cache.path().join("keep")).unwrap();
    std::fs::write(cache.file_path("note.txt"), b"x").unwrap();

    assert_eq!(cache.clear_dirs_with_prefix("quicklook_hls_").unwrap(), 2);
    assert!(!cache.path().join("quicklook_hls_a").exists());
    assert!(!cache.path().join("quicklook_hls_b").exists());
    assert!(cache.path().join("keep").exists());
    assert!(cache.file_path("note.txt").exists());

    let _ = std::fs::remove_dir_all(&root);
}

// ---------- content_hash / cache_key ----------

#[test]
fn content_hash_is_deterministic() {
    let root = unique_root("det");
    let cache = CacheDir::with_root(&root, "files");
    cache.ensure().unwrap();
    let file = cache.file_path("stable.txt");
    std::fs::write(&file, b"same content").unwrap();

    let path = file.to_string_lossy();
    let first = content_hash(path.as_ref()).unwrap();
    let second = content_hash(path.as_ref()).unwrap();
    assert_eq!(first, second);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn content_hash_changes_with_file_content() {
    let root = unique_root("key");
    let cache = CacheDir::with_root(&root, "files");
    cache.ensure().unwrap();
    let file = cache.file_path("source.txt");

    std::fs::write(&file, b"a").unwrap();
    let first = content_hash(file.to_string_lossy().as_ref()).unwrap();
    std::fs::write(&file, b"changed content").unwrap();
    let second = content_hash(file.to_string_lossy().as_ref()).unwrap();

    assert_ne!(first, second);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn content_hash_changes_with_same_size_and_mtime() {
    let root = unique_root("same-meta");
    let cache = CacheDir::with_root(&root, "files");
    cache.ensure().unwrap();
    let file = cache.file_path("source.txt");
    std::fs::write(&file, b"aaaa").unwrap();
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    let path = file.to_string_lossy().to_string();

    let first = content_hash(&path).unwrap();
    std::fs::write(&file, b"bbbb").unwrap();
    let handle = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
    handle.set_modified(modified).unwrap();
    drop(handle);
    let second = content_hash(&path).unwrap();

    assert_eq!(std::fs::metadata(&file).unwrap().len(), 4);
    assert_ne!(first, second);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn content_hash_is_content_addressed_across_paths() {
    let root = unique_root("path");
    let cache = CacheDir::with_root(&root, "files");
    cache.ensure().unwrap();
    let a = cache.file_path("a.txt");
    let b = cache.file_path("b.txt");
    std::fs::write(&a, b"same").unwrap();
    std::fs::write(&b, b"same").unwrap();

    assert_eq!(
        content_hash(a.to_string_lossy().as_ref()).unwrap(),
        content_hash(b.to_string_lossy().as_ref()).unwrap()
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn content_hash_errors_for_missing_file() {
    let missing = std::env::temp_dir().join("quicklook-cache-test-definitely-missing.txt");
    assert!(!missing.exists());
    assert!(content_hash(missing.to_string_lossy().as_ref()).is_err());
}

#[test]
fn cache_key_avoids_concatenation_ambiguity() {
    assert_ne!(cache_key(&[b"ab", b"c"]), cache_key(&[b"a", b"bc"]));
    assert_eq!(cache_key(&[b"v1", b"data"]), cache_key(&[b"v1", b"data"]));
    assert_ne!(cache_key(&[b"v1", b"data"]), cache_key(&[b"v2", b"data"]));
}

#[test]
fn write_atomic_writes_and_replaces_file() {
    let root = unique_root("atomic");
    let cache = CacheDir::with_root(&root, "files");
    let target = cache.file_path("result.bin");

    write_atomic(&target, b"first").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"first");

    write_atomic(&target, b"second").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"second");
    assert_eq!(
        std::fs::read_dir(cache.path()).unwrap().count(),
        1,
        "temporary files should be renamed away"
    );

    let _ = std::fs::remove_dir_all(&root);
}
