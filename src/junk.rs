//! Detection of regenerable developer junk (dependency folders, build output, caches).

use crate::scan::Node;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A rule matching a directory name, optionally requiring a marker file next to it
/// (`siblings`) or inside it (`contains`). A marker starting with '*' is a suffix match.
pub struct Rule {
    pub dir: &'static str,
    pub kind: &'static str,
    pub siblings: &'static [&'static str],
    pub contains: &'static [&'static str],
}

const JS: &[&str] = &["package.json"];
pub const RULES: &[Rule] = &[
    Rule { dir: "node_modules", kind: "Node deps", siblings: &[], contains: &[] },
    Rule { dir: "target", kind: "Rust/Maven build", siblings: &["Cargo.toml", "pom.xml"], contains: &[] },
    Rule { dir: ".venv", kind: "Python venv", siblings: &[], contains: &["pyvenv.cfg"] },
    Rule { dir: "venv", kind: "Python venv", siblings: &[], contains: &["pyvenv.cfg"] },
    Rule { dir: "env", kind: "Python venv", siblings: &[], contains: &["pyvenv.cfg"] },
    Rule { dir: "__pycache__", kind: "Python cache", siblings: &[], contains: &[] },
    Rule { dir: ".pytest_cache", kind: "Python cache", siblings: &[], contains: &[] },
    Rule { dir: ".mypy_cache", kind: "Python cache", siblings: &[], contains: &[] },
    Rule { dir: ".ruff_cache", kind: "Python cache", siblings: &[], contains: &[] },
    Rule { dir: ".tox", kind: "Python tox", siblings: &[], contains: &[] },
    Rule { dir: ".gradle", kind: "Gradle cache", siblings: &[], contains: &[] },
    Rule {
        dir: "build",
        kind: "Build output",
        siblings: &["package.json", "build.gradle", "build.gradle.kts", "setup.py", "pyproject.toml", "CMakeLists.txt", "pubspec.yaml"],
        contains: &[],
    },
    Rule { dir: "dist", kind: "Build output", siblings: &["package.json", "setup.py", "pyproject.toml"], contains: &[] },
    Rule { dir: ".next", kind: "Next.js build", siblings: JS, contains: &[] },
    Rule { dir: ".nuxt", kind: "Nuxt build", siblings: JS, contains: &[] },
    Rule { dir: ".svelte-kit", kind: "SvelteKit build", siblings: JS, contains: &[] },
    Rule { dir: ".parcel-cache", kind: "Parcel cache", siblings: JS, contains: &[] },
    Rule { dir: ".turbo", kind: "Turborepo cache", siblings: JS, contains: &[] },
    Rule { dir: ".angular", kind: "Angular cache", siblings: JS, contains: &[] },
    Rule { dir: "Pods", kind: "CocoaPods", siblings: &["Podfile"], contains: &[] },
    Rule { dir: "DerivedData", kind: "Xcode DerivedData", siblings: &[], contains: &[] },
    Rule { dir: ".dart_tool", kind: "Dart tool", siblings: &["pubspec.yaml"], contains: &[] },
    Rule { dir: "_build", kind: "Elixir build", siblings: &["mix.exs"], contains: &[] },
    Rule { dir: "deps", kind: "Elixir deps", siblings: &["mix.exs"], contains: &[] },
    Rule { dir: ".stack-work", kind: "Haskell Stack", siblings: &[], contains: &[] },
    Rule { dir: "zig-cache", kind: "Zig cache", siblings: &[], contains: &[] },
    Rule { dir: ".zig-cache", kind: "Zig cache", siblings: &[], contains: &[] },
    Rule { dir: "zig-out", kind: "Zig output", siblings: &["build.zig"], contains: &[] },
    Rule { dir: "bin", kind: ".NET build", siblings: &["*.csproj", "*.fsproj", "*.vbproj"], contains: &[] },
    Rule { dir: "obj", kind: ".NET build", siblings: &["*.csproj", "*.fsproj", "*.vbproj"], contains: &[] },
    Rule { dir: "cmake-build-debug", kind: "CMake build", siblings: &["CMakeLists.txt"], contains: &[] },
    Rule { dir: "cmake-build-release", kind: "CMake build", siblings: &["CMakeLists.txt"], contains: &[] },
    Rule { dir: ".terraform", kind: "Terraform plugins", siblings: &[], contains: &[] },
];

#[derive(Debug, Clone, Serialize)]
pub struct JunkItem {
    pub path: PathBuf,
    pub kind: String,
    /// Name of the folder that owns the junk (the project).
    pub project: String,
    pub apparent: u64,
    pub allocated: u64,
    pub files: u64,
    /// Days since the junk folder was last modified.
    pub age_days: i64,
}

impl JunkItem {
    pub fn size(&self, apparent: bool) -> u64 {
        if apparent {
            self.apparent
        } else {
            self.allocated
        }
    }
}

fn has(names: &[&str], marker: &str) -> bool {
    match marker.strip_prefix('*') {
        Some(suffix) => names.iter().any(|n| n.ends_with(suffix)),
        None => names.contains(&marker),
    }
}

/// Which rule (if any) matches child directory `child` of a directory whose entries are `siblings`.
pub fn match_rule<'a>(child: &Node, siblings: &[&str]) -> Option<&'a Rule> {
    if !child.is_dir {
        return None;
    }
    let inner: Vec<&str> = child.children.iter().map(|c| c.name.as_str()).collect();
    RULES.iter().find(|r| {
        r.dir == child.name
            && (r.siblings.is_empty() || r.siblings.iter().any(|m| has(siblings, m)))
            && (r.contains.is_empty() || r.contains.iter().any(|m| has(&inner, m)))
    })
}

/// Find junk folders in a scanned tree. Matched folders are not descended into.
pub fn find_junk(root: &Node, root_path: &Path, now: i64) -> Vec<JunkItem> {
    let mut out = Vec::new();
    rec(root, root_path, now, None, &mut out);
    out.sort_by(|a, b| b.allocated.cmp(&a.allocated).then(a.path.cmp(&b.path)));
    out
}

/// Files that mark a folder as the root of a project.
const PROJECT_MARKERS: &[&str] = &[
    ".git", "package.json", "Cargo.toml", "pyproject.toml", "setup.py", "go.mod", "pom.xml", "build.gradle",
    "build.gradle.kts", "Podfile", "mix.exs", "pubspec.yaml", "CMakeLists.txt", "*.csproj", "*.xcodeproj", "build.zig",
];

fn rec(n: &Node, path: &Path, now: i64, inherited: Option<&str>, out: &mut Vec<JunkItem>) {
    let names: Vec<&str> = n.children.iter().map(|c| c.name.as_str()).collect();
    let here = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
    let is_project = PROJECT_MARKERS.iter().any(|m| has(&names, m));
    let project = if is_project || inherited.is_none() { here } else { inherited.unwrap_or_default().to_string() };
    for c in &n.children {
        if !c.is_dir || c.name == ".git" {
            continue;
        }
        let cp = path.join(&c.name);
        if let Some(rule) = match_rule(c, &names) {
            out.push(JunkItem {
                path: cp,
                kind: rule.kind.to_string(),
                project: project.clone(),
                apparent: c.apparent,
                allocated: c.allocated,
                files: c.files,
                age_days: if c.mtime > 0 { ((now - c.mtime) / 86400).max(0) } else { 0 },
            });
        } else {
            rec(c, &cp, now, if is_project || inherited.is_some() { Some(&project) } else { None }, out);
        }
    }
}
