//! Parallel directory walker that builds a size tree.

use globset::{Glob, GlobSet, GlobSetBuilder};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// One file or directory in the scanned tree. Directory sizes include all descendants.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Node {
    pub name: String,
    /// Apparent size in bytes (file length).
    pub apparent: u64,
    /// Bytes actually allocated on disk.
    pub allocated: u64,
    #[serde(default)]
    pub is_dir: bool,
    /// Number of files (non-directories) at or below this node.
    #[serde(default)]
    pub files: u64,
    /// Modification time, seconds since the Unix epoch.
    #[serde(default)]
    pub mtime: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

impl Node {
    pub fn size(&self, apparent: bool) -> u64 {
        if apparent {
            self.apparent
        } else {
            self.allocated
        }
    }

    /// Sort children (recursively) by size, largest first.
    pub fn sort(&mut self, apparent: bool) {
        self.children
            .sort_by(|a, b| b.size(apparent).cmp(&a.size(apparent)).then(a.name.cmp(&b.name)));
        for c in &mut self.children {
            c.sort(apparent);
        }
    }

    /// Recompute aggregate fields of directories from their children.
    pub fn recompute(&mut self) {
        if !self.is_dir {
            return;
        }
        let (mut a, mut l, mut f) = (0, 0, 0);
        for c in &mut self.children {
            c.recompute();
            a += c.apparent;
            l += c.allocated;
            f += if c.is_dir { c.files } else { 1 };
        }
        self.apparent = a;
        self.allocated = l;
        self.files = f;
    }

    /// Remove descendants smaller than `min` bytes (their size stays counted in the parent).
    pub fn prune(&mut self, min: u64, apparent: bool) {
        self.children.retain(|c| c.size(apparent) >= min);
        for c in &mut self.children {
            c.prune(min, apparent);
        }
    }

    /// Visit every file (not directory) with its path relative to the root.
    pub fn for_each_file<F: FnMut(&str, &Node)>(&self, prefix: &str, f: &mut F) {
        for c in &self.children {
            let p = join_rel(prefix, &c.name);
            if c.is_dir {
                c.for_each_file(&p, f);
            } else {
                f(&p, c);
            }
        }
    }
}

pub fn join_rel(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub exclude: Vec<String>,
    pub one_file_system: bool,
    /// Count every hard link separately instead of deduplicating by inode.
    pub count_links: bool,
}

pub struct ScanResult {
    pub root: Node,
    pub root_path: PathBuf,
    pub errors: u64,
}

struct Ctx {
    exclude: GlobSet,
    one_fs: bool,
    root_dev: u64,
    count_links: bool,
    seen: Mutex<HashSet<(u64, u64)>>,
    errors: AtomicU64,
}

pub fn build_globset(patterns: &[String]) -> anyhow::Result<GlobSet> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        b.add(Glob::new(p)?);
    }
    Ok(b.build()?)
}

/// Scan `path` recursively in parallel.
pub fn scan(path: &Path, opts: &ScanOptions) -> anyhow::Result<ScanResult> {
    let root_path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let meta = fs::symlink_metadata(&root_path)?;
    let ctx = Ctx {
        exclude: build_globset(&opts.exclude)?,
        one_fs: opts.one_file_system,
        root_dev: dev_of(&meta),
        count_links: opts.count_links,
        seen: Mutex::new(HashSet::new()),
        errors: AtomicU64::new(0),
    };
    let name = root_path.display().to_string();
    let root = if meta.is_dir() {
        let mut n = scan_dir(&root_path, "", &ctx);
        n.name = name;
        n.mtime = mtime_of(&meta);
        n
    } else {
        let mut n = file_node(&meta, name, &ctx);
        n.files = 1;
        n
    };
    Ok(ScanResult { root, root_path, errors: ctx.errors.load(Ordering::Relaxed) })
}

fn scan_dir(dir: &Path, rel: &str, ctx: &Ctx) -> Node {
    let mut node = Node {
        name: String::new(),
        apparent: 0,
        allocated: 0,
        is_dir: true,
        files: 0,
        mtime: 0,
        children: Vec::new(),
    };
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => {
            ctx.errors.fetch_add(1, Ordering::Relaxed);
            return node;
        }
    };
    let mut subdirs: Vec<(PathBuf, String, String, Metadata)> = Vec::new();
    for entry in rd {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                ctx.errors.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let child_rel = join_rel(rel, &name);
        if !ctx.exclude.is_empty() && (ctx.exclude.is_match(&name) || ctx.exclude.is_match(&child_rel)) {
            continue;
        }
        let meta = match fs::symlink_metadata(entry.path()) {
            Ok(m) => m,
            Err(_) => {
                ctx.errors.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        if meta.is_dir() {
            if ctx.one_fs && dev_of(&meta) != ctx.root_dev {
                continue;
            }
            subdirs.push((entry.path(), name, child_rel, meta));
        } else {
            node.children.push(file_node(&meta, name, ctx));
        }
    }
    let dirs: Vec<Node> = subdirs
        .into_par_iter()
        .map(|(p, name, child_rel, meta)| {
            let mut n = scan_dir(&p, &child_rel, ctx);
            n.name = name;
            n.mtime = mtime_of(&meta);
            // the directory entry itself occupies some space
            n.allocated += allocated_of(&meta);
            n
        })
        .collect();
    node.children.extend(dirs);
    for c in &node.children {
        node.apparent += c.apparent;
        node.allocated += c.allocated;
        node.files += if c.is_dir { c.files } else { 1 };
    }
    node
}

fn file_node(meta: &Metadata, name: String, ctx: &Ctx) -> Node {
    let mut apparent = meta.len();
    let mut allocated = allocated_of(meta);
    if !ctx.count_links && nlink_of(meta) > 1 {
        let key = (dev_of(meta), ino_of(meta));
        let mut seen = ctx.seen.lock().unwrap();
        if !seen.insert(key) {
            apparent = 0;
            allocated = 0;
        }
    }
    Node { name, apparent, allocated, is_dir: false, files: 0, mtime: mtime_of(meta), children: Vec::new() }
}

pub fn mtime_of(meta: &Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(unix)]
fn allocated_of(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.blocks() * 512
}
#[cfg(not(unix))]
fn allocated_of(meta: &Metadata) -> u64 {
    // No portable allocation info: round the length up to a 4 KiB cluster.
    if meta.is_dir() {
        0
    } else {
        meta.len().div_ceil(4096) * 4096
    }
}

#[cfg(unix)]
fn dev_of(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.dev()
}
#[cfg(not(unix))]
fn dev_of(_meta: &Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn ino_of(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.ino()
}
#[cfg(not(unix))]
fn ino_of(_meta: &Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn nlink_of(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.nlink()
}
#[cfg(not(unix))]
fn nlink_of(_meta: &Metadata) -> u64 {
    1
}
