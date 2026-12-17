//! Snapshots of a scanned tree and the "what grew / what shrank" comparison.

use crate::render::{human, human_delta};
use crate::scan::Node;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub tool: String,
    pub version: u32,
    /// Seconds since the Unix epoch.
    pub created: i64,
    /// Absolute path that was scanned.
    pub root: String,
    /// Entries smaller than this were folded into their parent.
    pub min_size: u64,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub one_file_system: bool,
    pub tree: Node,
}

impl Snapshot {
    pub fn new(mut tree: Node, root: String, min_size: u64, exclude: Vec<String>, one_fs: bool) -> Self {
        prune_both(&mut tree, min_size);
        Snapshot {
            tool: "dirsize".into(),
            version: 1,
            created: chrono::Utc::now().timestamp(),
            root,
            min_size,
            exclude,
            one_file_system: one_fs,
            tree,
        }
    }
}

/// Drop descendants whose apparent AND allocated sizes are both below `min`.
pub fn prune_both(n: &mut Node, min: u64) {
    n.children.retain(|c| c.apparent >= min || c.allocated >= min);
    for c in &mut n.children {
        prune_both(c, min);
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Change {
    pub path: String,
    pub is_dir: bool,
    pub before: Option<u64>,
    pub after: Option<u64>,
    pub delta: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffNode {
    pub name: String,
    pub is_dir: bool,
    pub before: Option<u64>,
    pub after: Option<u64>,
    pub delta: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<DiffNode>,
}

fn sz(n: Option<&Node>, apparent: bool) -> Option<u64> {
    n.map(|n| n.size(apparent))
}

/// Merge two trees into a diff tree. Children with no change are dropped.
pub fn diff_tree(old: Option<&Node>, new: Option<&Node>, apparent: bool) -> DiffNode {
    let name = new.or(old).map(|n| n.name.clone()).unwrap_or_default();
    let is_dir = new.or(old).map(|n| n.is_dir).unwrap_or(false);
    let before = sz(old, apparent);
    let after = sz(new, apparent);
    let delta = after.unwrap_or(0) as i64 - before.unwrap_or(0) as i64;
    let mut names: BTreeMap<&str, (Option<&Node>, Option<&Node>)> = BTreeMap::new();
    if let Some(o) = old {
        for c in &o.children {
            names.entry(c.name.as_str()).or_default().0 = Some(c);
        }
    }
    if let Some(n) = new {
        for c in &n.children {
            names.entry(c.name.as_str()).or_default().1 = Some(c);
        }
    }
    let mut children: Vec<DiffNode> = names
        .into_values()
        .map(|(o, n)| diff_tree(o, n, apparent))
        .filter(|d| d.delta != 0)
        .collect();
    children.sort_by(|a, b| b.delta.abs().cmp(&a.delta.abs()).then(a.name.cmp(&b.name)));
    DiffNode { name, is_dir, before, after, delta, children }
}

/// Flat list of file-level changes, largest absolute change first.
pub fn file_changes(old: &Node, new: &Node, apparent: bool) -> Vec<Change> {
    let mut a: HashMap<String, u64> = HashMap::new();
    old.for_each_file("", &mut |p, f| {
        a.insert(p.to_string(), f.size(apparent));
    });
    let mut out = Vec::new();
    new.for_each_file("", &mut |p, f| {
        let after = f.size(apparent);
        let before = a.remove(p);
        let delta = after as i64 - before.unwrap_or(0) as i64;
        if delta != 0 {
            out.push(Change { path: p.to_string(), is_dir: false, before, after: Some(after), delta });
        }
    });
    for (p, b) in a {
        if b > 0 {
            out.push(Change { path: p, is_dir: false, before: Some(b), after: None, delta: -(b as i64) });
        }
    }
    out.sort_by(|x, y| y.delta.abs().cmp(&x.delta.abs()).then(x.path.cmp(&y.path)));
    out
}

pub fn render_diff(d: &DiffNode, depth: usize, limit: usize, color: bool) -> String {
    let mut out = String::new();
    out.push_str(&diff_line(d, "", "", color));
    walk(&mut out, d, "", 1, depth, limit, color);
    out
}

fn status(before: Option<u64>, after: Option<u64>) -> &'static str {
    match (before, after) {
        (None, Some(_)) => " (new)",
        (Some(_), None) => " (gone)",
        _ => "",
    }
}

fn diff_line(d: &DiffNode, prefix: &str, branch: &str, color: bool) -> String {
    let ds = human_delta(d.delta);
    let ds = if color {
        if d.delta > 0 {
            format!("\x1b[31m{ds:>11}\x1b[0m")
        } else {
            format!("\x1b[32m{ds:>11}\x1b[0m")
        }
    } else {
        format!("{ds:>11}")
    };
    let from = d.before.map(human).unwrap_or_else(|| "-".into());
    let to = d.after.map(human).unwrap_or_else(|| "-".into());
    let name = if d.is_dir { format!("{}/", d.name.trim_end_matches('/')) } else { d.name.clone() };
    format!("{ds}  {from:>10} → {to:<10} {prefix}{branch}{name}{}\n", status(d.before, d.after))
}

fn walk(out: &mut String, d: &DiffNode, prefix: &str, level: usize, depth: usize, limit: usize, color: bool) {
    if level > depth {
        return;
    }
    let n = d.children.len().min(limit);
    for (i, c) in d.children.iter().take(n).enumerate() {
        let last = i + 1 == n && d.children.len() <= limit;
        out.push_str(&diff_line(c, prefix, if last { "└─ " } else { "├─ " }, color));
        let next = format!("{prefix}{}", if last { "   " } else { "│  " });
        walk(out, c, &next, level + 1, depth, limit, color);
    }
    if d.children.len() > limit {
        let rest: i64 = d.children[limit..].iter().map(|c| c.delta).sum();
        out.push_str(&format!("{:>11}  {:>10}   {:<10} {prefix}└─ … {} more changed\n", human_delta(rest), "", "", d.children.len() - limit));
    }
}

/// Count of new / removed / grown / shrunk entries in the whole diff tree.
pub fn summary_counts(d: &DiffNode) -> [usize; 4] {
    let mut c = [0usize; 4];
    fn rec(d: &DiffNode, c: &mut [usize; 4], top: bool) {
        if !top {
            match (d.before, d.after) {
                (None, Some(_)) => c[0] += 1,
                (Some(_), None) => c[1] += 1,
                _ if d.delta > 0 => c[2] += 1,
                _ if d.delta < 0 => c[3] += 1,
                _ => {}
            }
        }
        for ch in &d.children {
            rec(ch, c, false);
        }
    }
    rec(d, &mut c, true);
    c
}
