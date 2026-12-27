//! dust — disk usage analyzer for SigmaOS (du/dust-style).
//!
//! Scans directories, aggregates sizes (allocated blocks by default,
//! apparent size with `--apparent`), and renders a sorted tree with
//! percentages — the "where did my disk go" tool that complements
//! SigmaOS-system-cleaner's junk scanner.
//!
//! Symlinks are never followed; unreadable entries are skipped.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Tunables for a scan/render.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Use apparent size (file length) instead of allocated blocks.
    pub apparent: bool,
    /// Maximum directory depth to descend (0 = unlimited).
    pub max_depth: usize,
    /// Hide entries smaller than this many bytes.
    pub min_size: u64,
    /// Keep only the N largest children per directory.
    pub top: Option<usize>,
    /// Sort smallest-first instead of largest-first.
    pub reverse: bool,
}

/// One filesystem node in the usage tree.
#[derive(Debug, Clone)]
pub struct Node {
    /// Display name (file name or the root path as given).
    pub name: String,
    /// Absolute-ish path as scanned.
    pub path: PathBuf,
    /// Total bytes (self + descendants).
    pub size: u64,
    /// Direct children, largest first (or smallest if `reverse`).
    pub children: Vec<Node>,
}

/// Size of one filesystem entry: blocks*512 (du semantics) or len.
fn entry_size(meta: &fs::Metadata, apparent: bool) -> u64 {
    if apparent {
        meta.len()
    } else {
        // st_blocks is 512-byte units on Linux; fall back to len.
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let blocks = meta.blocks();
            if blocks > 0 {
                return blocks.saturating_mul(512);
            }
        }
        meta.len()
    }
}

/// Scan `path` into a usage tree. Missing/unreadable roots error;
/// unreadable children are skipped silently (like `du`).
pub fn scan(path: &Path, opts: &Options) -> io::Result<Node> {
    let meta = fs::metadata(path)?;
    scan_node(path, &meta, opts, 0)
}

fn scan_node(path: &Path, meta: &fs::Metadata, opts: &Options, depth: usize) -> io::Result<Node> {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let mut node = Node {
        name,
        path: path.to_path_buf(),
        size: 0,
        children: Vec::new(),
    };

    if meta.is_dir() {
        // Dir itself occupies a block.
        node.size = entry_size(meta, opts.apparent);
        let descend = opts.max_depth == 0 || depth < opts.max_depth;
        if descend {
            if let Ok(rd) = fs::read_dir(path) {
                for entry in rd.flatten() {
                    // Never follow symlinks — use symlink_metadata.
                    let Ok(em) = fs::symlink_metadata(entry.path()) else {
                        continue;
                    };
                    // Symlinks are leaves: count the link itself, never follow.
                    if em.file_type().is_symlink() {
                        let link = Node {
                            name: entry.file_name().to_string_lossy().into_owned(),
                            path: entry.path(),
                            size: entry_size(&em, opts.apparent),
                            children: Vec::new(),
                        };
                        node.size = node.size.saturating_add(link.size);
                        node.children.push(link);
                        continue;
                    }
                    if let Ok(child) = scan_node(&entry.path(), &em, opts, depth + 1) {
                        node.size = node.size.saturating_add(child.size);
                        node.children.push(child);
                    }
                }
            }
        }
    } else {
        node.size = entry_size(meta, opts.apparent);
    }

    sort_children(&mut node.children, opts);
    if let Some(n) = opts.top {
        node.children.truncate(n);
    }
    Ok(node)
}

fn sort_children(children: &mut [Node], opts: &Options) {
    if opts.reverse {
        children.sort_by_key(|c| c.size);
    } else {
        children.sort_by_key(|c| std::cmp::Reverse(c.size));
    }
}

/// Scan several roots (like `dust dir1 dir2`).
pub fn scan_forest(paths: &[PathBuf], opts: &Options) -> io::Result<Vec<Node>> {
    let mut out = Vec::new();
    for p in paths {
        match scan(p, opts) {
            Ok(n) => out.push(n),
            Err(e) => {
                // Report per-root failures on stderr-like channel: keep the
                // error visible by returning it only if ALL roots fail.
                if out.is_empty() && paths.len() == 1 {
                    return Err(e);
                }
                eprintln!("dust: {}: {e}", p.display());
            }
        }
    }
    if out.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no readable paths"));
    }
    Ok(out)
}

/// Human-readable byte size (`1.5 MiB`, dust-style).
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1} {}", UNITS[u])
}

/// Percentage of `part` within `total`, 0.0–100.0.
pub fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 * 100.0 / total as f64
    }
}

/// Total size across a forest.
pub fn forest_total(nodes: &[Node]) -> u64 {
    nodes.iter().map(|n| n.size).sum()
}

/// Render the forest as dust-style text tree.
///
/// Format per line: `{size:>9} {tree} {name} ({pct}%)` where tree glyphs
/// are `├──`/`└──`/`│   `/`    `. The last line is the grand total.
pub fn render(nodes: &[Node], min_size: u64) -> String {
    let total = forest_total(nodes);
    let mut out = String::new();
    for (i, node) in nodes.iter().enumerate() {
        let last_root = i + 1 == nodes.len();
        render_node(node, total, min_size, "", last_root, true, &mut out);
    }
    if nodes.len() > 1 {
        out.push_str(&format!("{:>9} {}\n", human(total), "(total)"));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_node(
    node: &Node,
    total: u64,
    min_size: u64,
    prefix: &str,
    is_last: bool,
    is_root: bool,
    out: &mut String,
) {
    if !is_root && node.size < min_size {
        return;
    }
    let connector = if is_root {
        ""
    } else if is_last {
        "└── "
    } else {
        "├── "
    };
    let pct = percent(node.size, total);
    out.push_str(&format!(
        "{:>9} {}{}{} ({:.1}%)\n",
        human(node.size),
        prefix,
        connector,
        node.name,
        pct
    ));

    let child_prefix = if is_root {
        prefix.to_string()
    } else if is_last {
        format!("{prefix}    ")
    } else {
        format!("{prefix}│   ")
    };
    let visible: Vec<&Node> = node
        .children
        .iter()
        .filter(|c| c.size >= min_size)
        .collect();
    for (i, child) in visible.iter().enumerate() {
        render_node(
            child,
            total,
            min_size,
            &child_prefix,
            i + 1 == visible.len(),
            false,
            out,
        );
    }
}

/// JSON representation of a forest (for `--json`).
pub fn to_json(nodes: &[Node]) -> String {
    fn node_json(n: &Node, out: &mut String) {
        out.push_str("{\"name\":");
        out.push_str(&serde_json_str(&n.name));
        out.push_str(",\"path\":");
        out.push_str(&serde_json_str(&n.path.display().to_string()));
        out.push_str(&format!(",\"size\":{}", n.size));
        out.push_str(",\"children\":[");
        for (i, c) in n.children.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            node_json(c, out);
        }
        out.push_str("]}");
    }
    let mut s = String::from("[");
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        node_json(n, &mut s);
    }
    s.push(']');
    s
}

fn serde_json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_sizes() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(512), "512 B");
        assert_eq!(human(2048), "2.0 KiB");
        assert_eq!(human(5 * 1024 * 1024), "5.0 MiB");
        assert_eq!(human(3 * 1024 * 1024 * 1024), "3.0 GiB");
    }

    #[test]
    fn percent_math() {
        assert_eq!(percent(50, 200), 25.0);
        assert_eq!(percent(1, 0), 0.0);
    }

    #[test]
    fn forest_total_and_json() {
        let n = Node {
            name: "x".into(),
            path: PathBuf::from("/x"),
            size: 10,
            children: vec![Node {
                name: "y".into(),
                path: PathBuf::from("/x/y"),
                size: 4,
                children: vec![],
            }],
        };
        assert_eq!(forest_total(std::slice::from_ref(&n)), 10);
        let j = to_json(&[n]);
        assert!(j.contains("\"size\":10"));
        assert!(j.contains("\"name\":\"y\""));
    }
}
