use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use dirsize::junk::{find_junk, JunkItem};
use dirsize::render::{human, human_delta, parse_size, render_tree, top_files, Style, TreeOpts};
use dirsize::scan::{scan, ScanOptions, ScanResult};
use dirsize::snapshot::{diff_tree, file_changes, prune_both, render_diff, summary_counts, Snapshot};
use dirsize::treemap::html_report;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Parser)]
#[command(name = "dirsize", version, about = "Disk usage analyzer: tree, HTML treemap, snapshots and dev-junk cleanup")]
#[command(args_conflicts_with_subcommands = true)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    #[command(flatten)]
    tree: TreeArgs,
}

#[derive(Args, Clone)]
struct ScanArgs {
    /// Directory to analyze
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Use apparent size (file length) instead of allocated disk usage
    #[arg(short = 'a', long)]
    apparent: bool,
    /// Exclude entries whose name or relative path matches this glob (repeatable)
    #[arg(short = 'e', long = "exclude", value_name = "GLOB")]
    exclude: Vec<String>,
    /// Stay on the file system of PATH (skip mount points)
    #[arg(short = 'x', long)]
    one_file_system: bool,
    /// Count hard-linked files every time instead of once
    #[arg(long)]
    count_links: bool,
    /// Disable colors
    #[arg(long)]
    no_color: bool,
}

#[derive(Args)]
struct TreeArgs {
    #[command(flatten)]
    scan: ScanArgs,
    /// Maximum depth to display
    #[arg(short = 'd', long, default_value_t = 2)]
    depth: usize,
    /// Maximum children shown per directory
    #[arg(short = 'n', long, default_value_t = 12)]
    limit: usize,
    /// Hide entries smaller than this percentage of the total
    #[arg(long, default_value_t = 0.0)]
    min_percent: f64,
    /// Also list the N largest files
    #[arg(short = 't', long, value_name = "N")]
    top: Option<usize>,
    /// Print JSON instead of the tree
    #[arg(long)]
    json: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the largest files
    Top {
        #[command(flatten)]
        scan: ScanArgs,
        #[arg(short = 'n', long, default_value_t = 20)]
        count: usize,
        #[arg(long)]
        json: bool,
    },
    /// Write a self-contained interactive treemap (HTML)
    Html {
        #[command(flatten)]
        scan: ScanArgs,
        #[arg(short = 'o', long, default_value = "dirsize.html")]
        output: PathBuf,
    },
    /// Save a snapshot of current usage for later comparison
    Snap {
        #[command(flatten)]
        scan: ScanArgs,
        #[arg(short = 'o', long, default_value = "dirsize-snapshot.json")]
        output: PathBuf,
        /// Fold entries smaller than this into their parent (e.g. 0, 64K, 1M)
        #[arg(long, default_value = "256K")]
        min_size: String,
    },
    /// Compare a snapshot with another snapshot or with the disk right now
    Compare {
        /// Earlier snapshot
        before: PathBuf,
        /// Later snapshot file, or "now" to rescan
        #[arg(default_value = "now")]
        after: String,
        #[arg(short = 'd', long, default_value_t = 3)]
        depth: usize,
        #[arg(short = 'n', long, default_value_t = 8)]
        limit: usize,
        /// Number of individual files to list
        #[arg(short = 'f', long, default_value_t = 10)]
        files: usize,
        #[arg(short = 'a', long)]
        apparent: bool,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        no_color: bool,
    },
    /// Find developer junk (node_modules, target, venvs, caches, build output)
    Junk {
        #[command(flatten)]
        scan: ScanArgs,
        /// Move the found folders to the trash (asks first)
        #[arg(long)]
        clean: bool,
        /// Do not ask for confirmation with --clean
        #[arg(short = 'y', long)]
        yes: bool,
        /// Only folders at least this big (e.g. 10M)
        #[arg(long, default_value = "0")]
        min_size: String,
        /// Only folders untouched for at least this many days
        #[arg(long, default_value_t = 0)]
        older_than: i64,
        #[arg(long)]
        json: bool,
    },
}

fn opts(s: &ScanArgs) -> ScanOptions {
    ScanOptions { exclude: s.exclude.clone(), one_file_system: s.one_file_system, count_links: s.count_links }
}

fn style(no_color: bool) -> Style {
    Style { color: !no_color && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal() }
}

fn do_scan(s: &ScanArgs) -> Result<ScanResult> {
    let t = Instant::now();
    let mut r = scan(&s.path, &opts(s)).with_context(|| format!("cannot scan {}", s.path.display()))?;
    r.root.sort(s.apparent);
    if std::io::stderr().is_terminal() {
        eprintln!(
            "scanned {} files in {:.2}s{}",
            r.root.files,
            t.elapsed().as_secs_f64(),
            if r.errors > 0 { format!(" ({} unreadable entries skipped)", r.errors) } else { String::new() }
        );
    }
    Ok(r)
}

fn main() -> Result<()> {
    reset_sigpipe();
    let cli = Cli::parse();
    match cli.cmd {
        None => cmd_tree(cli.tree),
        Some(Cmd::Top { scan, count, json }) => {
            let r = do_scan(&scan)?;
            let top = top_files(&r.root, count, scan.apparent);
            if json {
                let v: Vec<_> = top
                    .iter()
                    .map(|(p, n)| serde_json::json!({"path": p, "apparent": n.apparent, "allocated": n.allocated}))
                    .collect();
                println!("{}", serde_json::to_string_pretty(&v)?);
            } else {
                print_top(&top, r.root.size(scan.apparent), scan.apparent);
            }
            Ok(())
        }
        Some(Cmd::Html { scan, output }) => {
            let r = do_scan(&scan)?;
            let html = html_report(&r.root, scan.apparent);
            std::fs::write(&output, html).with_context(|| format!("cannot write {}", output.display()))?;
            println!("wrote {} ({}) — open it in a browser", output.display(), human(std::fs::metadata(&output)?.len()));
            Ok(())
        }
        Some(Cmd::Snap { scan, output, min_size }) => {
            let min = parse_size(&min_size).context("invalid --min-size")?;
            let r = do_scan(&scan)?;
            let total = r.root.size(scan.apparent);
            let snap = Snapshot::new(r.root, r.root_path.display().to_string(), min, scan.exclude.clone(), scan.one_file_system);
            std::fs::write(&output, serde_json::to_vec(&snap)?)?;
            println!("snapshot of {} ({}) saved to {}", snap.root, human(total), output.display());
            Ok(())
        }
        Some(Cmd::Compare { before, after, depth, limit, files, apparent, json, no_color }) => {
            cmd_compare(&before, &after, depth, limit, files, apparent, json, no_color)
        }
        Some(Cmd::Junk { scan, clean, yes, min_size, older_than, json }) => {
            cmd_junk(&scan, clean, yes, &min_size, older_than, json)
        }
    }
}

fn cmd_tree(t: TreeArgs) -> Result<()> {
    let r = do_scan(&t.scan)?;
    if t.json {
        let mut root = r.root.clone();
        trim_depth(&mut root, t.depth);
        println!("{}", serde_json::to_string_pretty(&root)?);
        return Ok(());
    }
    let o = TreeOpts {
        depth: t.depth,
        limit: t.limit,
        apparent: t.scan.apparent,
        bar_width: 20,
        min_frac: t.min_percent / 100.0,
    };
    print!("{}", render_tree(&r.root, &o, &style(t.scan.no_color)));
    if let Some(n) = t.top {
        println!();
        print_top(&top_files(&r.root, n, t.scan.apparent), r.root.size(t.scan.apparent), t.scan.apparent);
    }
    Ok(())
}

fn trim_depth(n: &mut dirsize::scan::Node, depth: usize) {
    if depth == 0 {
        n.children.clear();
    }
    for c in &mut n.children {
        trim_depth(c, depth.saturating_sub(1));
    }
}

fn print_top(top: &[(String, dirsize::scan::Node)], total: u64, apparent: bool) {
    println!("Largest files:");
    for (i, (p, n)) in top.iter().enumerate() {
        let s = n.size(apparent);
        println!("{:>3}. {:>10} {:>5.1}%  {}", i + 1, human(s), 100.0 * s as f64 / total.max(1) as f64, p);
    }
}

fn load_snapshot(p: &Path) -> Result<Snapshot> {
    let data = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    serde_json::from_slice(&data).with_context(|| format!("{} is not a dirsize snapshot", p.display()))
}

#[allow(clippy::too_many_arguments)]
fn cmd_compare(before: &Path, after: &str, depth: usize, limit: usize, files: usize, apparent: bool, json: bool, no_color: bool) -> Result<()> {
    let old = load_snapshot(before)?;
    let new = if after == "now" {
        let s = ScanArgs {
            path: PathBuf::from(&old.root),
            apparent,
            exclude: old.exclude.clone(),
            one_file_system: old.one_file_system,
            count_links: false,
            no_color,
        };
        let r = do_scan(&s)?;
        Snapshot::new(r.root, old.root.clone(), old.min_size, old.exclude.clone(), old.one_file_system)
    } else {
        load_snapshot(Path::new(after))?
    };
    let mut new_tree = new.tree.clone();
    prune_both(&mut new_tree, old.min_size);
    let mut old_tree = old.tree.clone();
    prune_both(&mut old_tree, new.min_size);
    // the roots may have been given different display names; compare them as the same node
    new_tree.name = old_tree.name.clone();
    let d = diff_tree(Some(&old_tree), Some(&new_tree), apparent);
    let fc = file_changes(&old_tree, &new_tree, apparent);
    if json {
        let v = serde_json::json!({"before": old.created, "after": new.created, "root": old.root,
            "delta": d.delta, "tree": d, "files": fc.iter().take(files).collect::<Vec<_>>()});
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }
    let fmt_t = |t: i64| {
        chrono::DateTime::from_timestamp(t, 0)
            .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default()
    };
    let st = style(no_color);
    let [n_new, n_gone, n_grew, n_shrank] = summary_counts(&d);
    println!("{}  {}  →  {}", old.root, fmt_t(old.created), fmt_t(new.created));
    println!(
        "total {} → {}  ({})   {} new, {} gone, {} grew, {} shrank  [entries < {} folded]",
        human(d.before.unwrap_or(0)),
        human(d.after.unwrap_or(0)),
        human_delta(d.delta),
        n_new,
        n_gone,
        n_grew,
        n_shrank,
        human(old.min_size.max(new.min_size))
    );
    println!();
    if d.children.is_empty() {
        println!("No changes.");
        return Ok(());
    }
    print!("{}", render_diff(&d, depth, limit, st.color));
    if files > 0 && !fc.is_empty() {
        println!("\nBiggest file changes:");
        for c in fc.iter().take(files) {
            let tag = match (c.before, c.after) {
                (None, _) => " (new)",
                (_, None) => " (gone)",
                _ => "",
            };
            println!("{:>11}  {}{}", human_delta(c.delta), c.path, tag);
        }
    }
    Ok(())
}

fn cmd_junk(s: &ScanArgs, clean: bool, yes: bool, min_size: &str, older_than: i64, json: bool) -> Result<()> {
    let min = parse_size(min_size).context("invalid --min-size")?;
    let r = do_scan(s)?;
    let now = chrono::Utc::now().timestamp();
    let items: Vec<JunkItem> = find_junk(&r.root, &r.root_path, now)
        .into_iter()
        .filter(|j| j.size(s.apparent) >= min && j.age_days >= older_than)
        .collect();
    let total: u64 = items.iter().map(|j| j.size(s.apparent)).sum();
    if json {
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({"total": total, "items": items}))?);
        if !clean {
            return Ok(());
        }
    } else {
        if items.is_empty() {
            println!("No developer junk found under {}.", r.root_path.display());
            return Ok(());
        }
        let st = style(s.no_color);
        println!("{:>10}  {:<18} {:<20} {:>6}  PATH", "SIZE", "KIND", "PROJECT", "AGE");
        for j in &items {
            let path = j.path.strip_prefix(&r.root_path).unwrap_or(&j.path);
            println!(
                "{:>10}  {:<18} {:<20} {:>5}d  {}",
                human(j.size(s.apparent)),
                j.kind,
                truncate(&j.project, 20),
                j.age_days,
                path.display()
            );
        }
        let line = format!("{} folders, {} reclaimable", items.len(), human(total));
        println!("\n{}", if st.color { format!("\x1b[1m{line}\x1b[0m") } else { line });
    }
    if !clean {
        println!("Dry run: nothing was changed. Re-run with --clean to move these folders to the trash.");
        return Ok(());
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            bail!("refusing to clean without confirmation; run in a terminal or pass --yes");
        }
        print!("Move {} folders ({}) to the trash? [y/N] ", items.len(), human(total));
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            println!("Cancelled.");
            return Ok(());
        }
    }
    let mut moved = 0;
    let mut freed = 0;
    for j in &items {
        match trash::delete(&j.path) {
            Ok(()) => {
                moved += 1;
                freed += j.size(s.apparent);
            }
            Err(e) => eprintln!("could not trash {}: {e}", j.path.display()),
        }
    }
    println!("Moved {moved} folders ({}) to the trash.", human(freed));
    Ok(())
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

/// Exit quietly when stdout is closed early (e.g. piped into `head`).
#[cfg(unix)]
fn reset_sigpipe() {
    // SAFETY: restoring the default signal disposition before any output is written.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}
#[cfg(not(unix))]
fn reset_sigpipe() {}
