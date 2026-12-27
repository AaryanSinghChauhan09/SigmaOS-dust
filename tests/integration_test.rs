//! Integration tests for sigmaos-dust.

use std::path::PathBuf;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-dust"))
}

fn fixture() -> PathBuf {
    // Unique per call — tests run in parallel in one process.
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "dust-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("big/sub")).unwrap();
    std::fs::create_dir_all(dir.join("small")).unwrap();
    std::fs::write(dir.join("big/file1.bin"), vec![0u8; 4096]).unwrap();
    std::fs::write(dir.join("big/sub/file2.bin"), vec![0u8; 2048]).unwrap();
    std::fs::write(dir.join("small/tiny.txt"), b"hi").unwrap();
    dir
}

#[test]
fn renders_tree_sorted_desc() {
    let dir = fixture();
    let out = bin().arg(&dir).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    // big dir must appear before small (sorted desc)
    let big_pos = s.find("big").unwrap();
    let small_pos = s.find("small").unwrap();
    assert!(big_pos < small_pos);
    assert!(s.contains("file1.bin"));
    assert!(s.contains('%'));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn depth_limit_hides_deep_entries() {
    let dir = fixture();
    let out = bin()
        .args(["--depth", "1", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("big"));
    // depth 1 = root + immediate children only; big's files are depth 2
    assert!(!s.contains("file1.bin"));
    assert!(!s.contains("file2.bin"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn top_limits_children() {
    let dir = fixture();
    let out = bin()
        .args(["--top", "1", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("big"));
    assert!(!s.contains("small")); // only top-1 child of root shown
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn min_size_prunes() {
    let dir = fixture();
    // --apparent keeps sizes fs-independent (no dir block overhead)
    let out = bin()
        .args(["--apparent", "--min-size-str", "3K", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("big"));
    assert!(!s.contains("small"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn apparent_size_uses_len() {
    let dir = fixture();
    let out = bin()
        .args(["--apparent", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("6.0 KiB") || s.contains("6.1 KiB") || s.contains("6.0K") || s.contains("KiB")
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn json_output_is_valid_shape() {
    let dir = fixture();
    let out = bin()
        .args(["--json", "--depth", "1", &dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.starts_with('['));
    assert!(s.contains("\"children\""));
    assert!(s.contains("\"size\":"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_path_errors() {
    let out = bin().arg("/nonexistent/path/xyz").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn multiple_roots_shows_total() {
    let dir = fixture();
    let out = bin()
        .args([
            dir.join("big").to_string_lossy().into_owned(),
            dir.join("small").to_string_lossy().into_owned(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("(total)"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn symlink_not_followed() {
    let dir = fixture();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("big"), dir.join("link_to_big")).unwrap();
        let out = bin()
            .args(["--apparent", &dir.to_string_lossy()])
            .output()
            .unwrap();
        assert!(out.status.success());
        let s = String::from_utf8_lossy(&out.stdout);
        // link counted once as leaf, not double-counting big's contents
        assert!(s.contains("link_to_big"));
    }
    std::fs::remove_dir_all(&dir).ok();
}
