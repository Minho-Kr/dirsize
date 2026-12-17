//! Terminal rendering: human sizes, bar graphs, tree view and top-N file lists.

use crate::scan::Node;

pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// Signed human size, e.g. "+1.2 GiB" / "-3.0 MiB".
pub fn human_delta(d: i64) -> String {
    let s = human(d.unsigned_abs());
    if d >= 0 {
        format!("+{s}")
    } else {
        format!("-{s}")
    }
}

/// Parse sizes like "10M", "1.5G", "500k", "123".
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let idx = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let (num, unit) = s.split_at(idx);
    let n: f64 = num.trim().parse().ok()?;
    let mult = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1u64,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        "t" | "tb" | "tib" => 1 << 40,
        _ => return None,
    };
    Some((n * mult as f64) as u64)
}

/// A bar of `width` cells, filled proportionally with eighth-blocks.
pub fn bar(frac: f64, width: usize) -> String {
    let frac = frac.clamp(0.0, 1.0);
    let eighths = (frac * width as f64 * 8.0).round() as usize;
    let full = eighths / 8;
    let rem = eighths % 8;
    let parts = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
    let mut s = "█".repeat(full);
    if full < width {
        if rem > 0 {
            s.push(parts[rem]);
            s.push_str(&"░".repeat(width - full - 1));
        } else {
            s.push_str(&"░".repeat(width - full));
        }
    }
    s
}

pub struct Style {
    pub color: bool,
}

impl Style {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
}

pub struct TreeOpts {
    pub depth: usize,
    pub limit: usize,
    pub apparent: bool,
    pub bar_width: usize,
    pub min_frac: f64,
}

/// Render the tree, largest first, with bars relative to the root size.
pub fn render_tree(root: &Node, o: &TreeOpts, st: &Style) -> String {
    let mut out = String::new();
    let total = root.size(o.apparent).max(1);
    line(&mut out, root, "", "", total, o, st);
    walk(&mut out, root, "", 1, total, o, st);
    out
}

fn line(out: &mut String, n: &Node, prefix: &str, branch: &str, total: u64, o: &TreeOpts, st: &Style) {
    let sz = n.size(o.apparent);
    let frac = sz as f64 / total as f64;
    let name = if n.is_dir { st.paint("1;34", &format!("{}/", n.name.trim_end_matches('/'))) } else { n.name.clone() };
    let barc = if frac > 0.5 { "31" } else if frac > 0.1 { "33" } else { "32" };
    out.push_str(&format!(
        "{:>10} {:>5.1}% {} {}{}{}\n",
        human(sz),
        frac * 100.0,
        st.paint(barc, &bar(frac, o.bar_width)),
        st.paint("2", prefix),
        st.paint("2", branch),
        name
    ));
}

fn walk(out: &mut String, n: &Node, prefix: &str, level: usize, total: u64, o: &TreeOpts, st: &Style) {
    if level > o.depth {
        return;
    }
    let shown: Vec<&Node> = n
        .children
        .iter()
        .filter(|c| (c.size(o.apparent) as f64 / total as f64) >= o.min_frac)
        .take(o.limit)
        .collect();
    let hidden = &n.children[shown.len().min(n.children.len())..];
    let hidden_count = n.children.len() - shown.len();
    for (i, c) in shown.iter().enumerate() {
        let last = i + 1 == shown.len() && hidden_count == 0;
        let branch = if last { "└─ " } else { "├─ " };
        line(out, c, prefix, branch, total, o, st);
        if c.is_dir && !c.children.is_empty() {
            let next = format!("{prefix}{}", if last { "   " } else { "│  " });
            walk(out, c, &next, level + 1, total, o, st);
        }
    }
    if hidden_count > 0 {
        let rest: u64 = hidden.iter().map(|c| c.size(o.apparent)).sum();
        let txt = format!("… {hidden_count} more ({})", human(rest));
        out.push_str(&format!("{:>10} {:>6} {} {}{}\n", "", "", " ".repeat(o.bar_width), st.paint("2", prefix), st.paint("2", &format!("└─ {txt}"))));
    }
}

/// The N largest files below `root`, as (relative path, node).
pub fn top_files(root: &Node, n: usize, apparent: bool) -> Vec<(String, Node)> {
    let mut all: Vec<(String, Node)> = Vec::new();
    root.for_each_file("", &mut |p, f| all.push((p.to_string(), f.clone())));
    all.sort_by(|a, b| b.1.size(apparent).cmp(&a.1.size(apparent)).then(a.0.cmp(&b.0)));
    all.truncate(n);
    all
}
