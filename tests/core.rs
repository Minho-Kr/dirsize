use dirsize::junk::find_junk;
use dirsize::render::{bar, human, parse_size, top_files};
use dirsize::scan::{scan, Node, ScanOptions};
use dirsize::snapshot::{diff_tree, file_changes, summary_counts, Snapshot};
use dirsize::treemap::{html_report, squarify, view_tree, Rect};
use std::fs;
use std::path::Path;

fn write(p: &Path, len: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![7u8; len]).unwrap();
}

fn file(name: &str, size: u64) -> Node {
    Node { name: name.into(), apparent: size, allocated: size, is_dir: false, files: 0, mtime: 0, children: vec![] }
}
fn dir(name: &str, children: Vec<Node>) -> Node {
    let mut n = Node { name: name.into(), apparent: 0, allocated: 0, is_dir: true, files: 0, mtime: 0, children };
    n.recompute();
    n
}

#[test]
fn sizes_format_and_parse() {
    assert_eq!(human(512), "512 B");
    assert_eq!(human(1536), "1.5 KiB");
    assert_eq!(human(3 * 1024 * 1024 * 1024), "3.0 GiB");
    assert_eq!(parse_size("10M"), Some(10 << 20));
    assert_eq!(parse_size("1.5k"), Some(1536));
    assert_eq!(parse_size("42"), Some(42));
    assert_eq!(parse_size("abc"), None);
}

#[test]
fn bar_has_fixed_width() {
    for f in [0.0, 0.13, 0.5, 0.999, 1.0] {
        assert_eq!(bar(f, 20).chars().count(), 20, "frac {f}");
    }
    assert_eq!(bar(1.0, 4), "████");
}

#[test]
fn scan_counts_sizes_and_excludes() {
    let t = tempfile::tempdir().unwrap();
    write(&t.path().join("a/one.bin"), 1000);
    write(&t.path().join("a/b/two.bin"), 2000);
    write(&t.path().join("c.log"), 300);
    let r = scan(t.path(), &ScanOptions::default()).unwrap();
    assert_eq!(r.root.apparent, 3300);
    assert_eq!(r.root.files, 3);
    let a = r.root.children.iter().find(|c| c.name == "a").unwrap();
    assert_eq!(a.apparent, 3000);
    assert_eq!(a.files, 2);

    let opts = ScanOptions { exclude: vec!["*.log".into(), "a/b".into()], ..Default::default() };
    let r = scan(t.path(), &opts).unwrap();
    assert_eq!(r.root.apparent, 1000);
}

#[cfg(unix)]
#[test]
fn hard_links_counted_once() {
    let t = tempfile::tempdir().unwrap();
    write(&t.path().join("x/big.bin"), 50_000);
    fs::hard_link(t.path().join("x/big.bin"), t.path().join("x/link.bin")).unwrap();
    let r = scan(t.path(), &ScanOptions::default()).unwrap();
    assert_eq!(r.root.apparent, 50_000);
    assert_eq!(r.root.files, 2);
    let r = scan(t.path(), &ScanOptions { count_links: true, ..Default::default() }).unwrap();
    assert_eq!(r.root.apparent, 100_000);
}

#[test]
fn squarify_tiles_the_rectangle() {
    let sizes = [500.0, 250.0, 120.0, 80.0, 30.0, 15.0, 5.0];
    let r = Rect { x: 0.0, y: 0.0, w: 600.0, h: 400.0 };
    let rects = squarify(&sizes, r);
    assert_eq!(rects.len(), sizes.len());
    let total: f64 = sizes.iter().sum();
    let mut area = 0.0;
    for (s, q) in sizes.iter().zip(&rects) {
        let expect = s / total * r.area();
        assert!((q.area() - expect).abs() < 1e-6 * r.area(), "area mismatch");
        assert!(q.x >= -1e-9 && q.y >= -1e-9 && q.x + q.w <= 600.0 + 1e-6 && q.y + q.h <= 400.0 + 1e-6);
        area += q.area();
    }
    assert!((area - r.area()).abs() < 1e-6);
    // no two rectangles overlap
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            let (a, b) = (rects[i], rects[j]);
            let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            assert!(ox <= 1e-6 || oy <= 1e-6, "rects {i} and {j} overlap");
        }
    }
    // squarified: the biggest item should not be a sliver
    let big = rects[0];
    assert!(big.w.max(big.h) / big.w.min(big.h) < 3.0);
}

#[test]
fn view_tree_folds_small_items_and_html_is_self_contained() {
    let mut kids = vec![file("huge", 1_000_000)];
    for i in 0..50 {
        kids.push(file(&format!("tiny{i}"), 10));
    }
    let root = dir("root", kids);
    let v = view_tree(&root, true, 1000, 200, 10);
    assert_eq!(v.children.len(), 2);
    assert_eq!(v.children[1].name, "(50 smaller items)");
    assert_eq!(v.children[1].apparent, 500);
    let html = html_report(&root, true);
    assert!(html.contains("\"layouts\""));
    assert!(!html.contains("src=\"http"), "no external scripts");
    assert!(html.starts_with("<!DOCTYPE html>"));
}

#[test]
fn diff_reports_new_gone_and_growth() {
    let old = dir("r", vec![dir("logs", vec![file("a.log", 100), file("old.log", 50)]), file("keep", 10)]);
    let new = dir("r", vec![dir("logs", vec![file("a.log", 400), file("new.log", 70)]), file("keep", 10)]);
    let d = diff_tree(Some(&old), Some(&new), true);
    assert_eq!(d.delta, 320);
    assert_eq!(d.children.len(), 1, "unchanged 'keep' is dropped");
    let logs = &d.children[0];
    assert_eq!(logs.children[0].name, "a.log");
    assert_eq!(logs.children[0].delta, 300);
    assert_eq!(summary_counts(&d), [1, 1, 2, 0]);
    let fc = file_changes(&old, &new, true);
    assert_eq!(fc[0].path, "logs/a.log");
    assert!(fc.iter().any(|c| c.path == "logs/old.log" && c.after.is_none() && c.delta == -50));
    assert!(fc.iter().any(|c| c.path == "logs/new.log" && c.before.is_none()));
}

#[test]
fn snapshot_prunes_and_roundtrips() {
    let tree = dir("r", vec![file("big", 5000), file("small", 10), dir("d", vec![file("x", 3000)])]);
    let s = Snapshot::new(tree, "/r".into(), 1000, vec![], false);
    assert_eq!(s.tree.children.len(), 2);
    assert_eq!(s.tree.apparent, 8010, "pruned entries stay counted");
    let json = serde_json::to_string(&s).unwrap();
    let back: Snapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(back.tree, s.tree);
    let top = top_files(&back.tree, 1, true);
    assert_eq!(top[0].0, "big");
}

#[test]
fn junk_detection_needs_project_context() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    write(&p.join("web/package.json"), 10);
    write(&p.join("web/node_modules/lib/index.js"), 4000);
    write(&p.join("web/dist/app.js"), 900);
    write(&p.join("crate/Cargo.toml"), 10);
    write(&p.join("crate/target/debug/bin"), 8000);
    write(&p.join("crate/src/deep/__pycache__/x.pyc"), 100);
    write(&p.join("notes/target/keep.txt"), 500); // no Cargo.toml: not junk
    write(&p.join("notes/build/keep.txt"), 500); // no project file: not junk
    write(&p.join("py/venv/pyvenv.cfg"), 5);
    write(&p.join("py/venv/lib.so"), 700);
    write(&p.join("py/env/data.csv"), 700); // "env" without pyvenv.cfg: not junk
    let r = scan(p, &ScanOptions::default()).unwrap();
    let junk = find_junk(&r.root, &r.root_path, 0);
    let mut found: Vec<(String, String)> = junk
        .iter()
        .map(|j| (j.path.strip_prefix(&r.root_path).unwrap().to_string_lossy().replace('\\', "/"), j.project.clone()))
        .collect();
    found.sort();
    assert_eq!(
        found,
        vec![
            ("crate/src/deep/__pycache__".to_string(), "crate".to_string()),
            ("crate/target".into(), "crate".into()),
            ("py/venv".into(), "py".into()),
            ("web/dist".into(), "web".into()),
            ("web/node_modules".into(), "web".into()),
        ]
    );
    assert_eq!(junk[0].path.file_name().unwrap(), "target", "sorted by size");
}
