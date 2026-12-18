[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dirsize — see what fills your disk, what changed this week, and what you can safely throw away

dirsize is a fast, parallel disk usage analyzer for the terminal. It draws a sorted tree with bar graphs, writes a single-file interactive treemap you can open in any browser, remembers snapshots so you can ask "what ate my disk since last week?", and finds regenerable developer junk (node_modules, target, virtualenvs, caches) that it can move to the trash for you.

## Killer features

- **Interactive HTML treemap in one file** — `dirsize html -o usage.html` computes a squarified treemap in Rust and embeds it with a small inline SVG/JS viewer: click a folder to zoom in, use the breadcrumb or Backspace to go up, hover for full path, size and share. No CDN, no server, works offline, easy to attach to a ticket.
- **Snapshots and compare** — `dirsize snap -o before.json` records usage; later `dirsize compare before.json` (or `compare before.json after.json`) shows a tree of what grew or shrank and by how much, plus the biggest new, grown and deleted files.
- **Developer junk finder** — `dirsize junk ~/code` lists node_modules, Rust/Maven `target`, Python venvs and caches, `.gradle`, build/dist folders that sit next to a project file, `.next`, `Pods`, `DerivedData` and more, with size, project name and age. It is a dry run by default; `--clean` moves the folders to the OS trash only after you confirm.

## Features

- Parallel directory walk (rayon), handles large trees quickly
- Allocated disk usage (default) or apparent size (`-a`)
- Hard links counted once (by device + inode); `--count-links` to count each
- Sorted tree with bar graphs and percentages, depth limit (`-d`), children per folder (`-n`), `--min-percent`
- Top-N largest files (`dirsize top`, or `-t N` with the tree)
- Exclude globs on names or relative paths (`-e '*.log' -e node_modules`)
- Stay on one file system (`-x`)
- JSON output for tree, top, compare and junk (`--json`)
- Colors when writing to a terminal; `--no-color` or `NO_COLOR` to disable

## Install

```sh
cargo build --release
# binary: target/release/dirsize  (dirsize.exe on Windows)
```

## Usage

```sh
dirsize                      # current folder, depth 2
dirsize ~/Downloads -d 1 -t 5
dirsize top / -x -n 20
dirsize ~/code --json > usage.json
```

```text
  24.5 MiB 100.0% ████████████████████ /tmp/dsz/
  11.4 MiB  46.6% █████████▍░░░░░░░░░░ ├─ media/
   7.7 MiB  31.2% ██████▎░░░░░░░░░░░░░ ├─ rusty/
   7.6 MiB  31.1% ██████▎░░░░░░░░░░░░░ │  ├─ target/
   8.0 KiB   0.0% ░░░░░░░░░░░░░░░░░░░░ │  ├─ src/
   3.4 MiB  13.7% ██▊░░░░░░░░░░░░░░░░░ ├─ proj-web/
   2.9 MiB  11.7% ██▍░░░░░░░░░░░░░░░░░ │  ├─ node_modules/
   2.0 MiB   8.0% █▋░░░░░░░░░░░░░░░░░░ ├─ py/
 108.0 KiB   0.4% ▏░░░░░░░░░░░░░░░░░░░ └─ lonely/
```

### Treemap

```sh
dirsize html ~ -o usage.html
# wrote usage.html (421.4 KiB) — open it in a browser
```

Very small entries are folded into "(N smaller items)" tiles so the file stays small even for big disks.

### Snapshots

```sh
dirsize snap ~ -o monday.json          # entries < 256 KiB are folded (--min-size)
dirsize compare monday.json            # compare with the disk right now
dirsize compare monday.json friday.json -d 2 -f 5
```

```text
/tmp/dsz  2026-12-17 18:19  →  2026-12-17 18:19
total 24.5 MiB → 28.8 MiB  (+4.3 MiB)   2 new, 1 gone, 4 grew, 2 shrank  [entries < 0 B folded]

   +4.3 MiB    24.5 MiB → 28.8 MiB   /tmp/dsz/
   +2.9 MiB     7.7 MiB → 10.5 MiB   ├─ rusty/
   +2.9 MiB     7.6 MiB → 10.5 MiB   │  └─ target/
   +1.9 MiB    11.4 MiB → 13.4 MiB   ├─ media/
   +1.9 MiB           - → 1.9 MiB    │  └─ new.iso (new)
 -492.0 KiB     3.4 MiB → 2.9 MiB    └─ proj-web/
 -492.0 KiB   492.0 KiB → -                └─ app.js (gone)

Biggest file changes:
   +2.9 MiB  rusty/target/debug/more.rlib (new)
   +1.9 MiB  media/new.iso (new)
 -492.0 KiB  proj-web/dist/app.js (gone)
```

### Developer junk

```sh
dirsize junk ~/code                       # dry run, nothing is changed
dirsize junk ~/code --min-size 50M --older-than 30
dirsize junk ~/code --clean               # asks, then moves to the trash
```

```text
      SIZE  KIND               PROJECT                 AGE  PATH
   7.6 MiB  Rust/Maven build   rusty                    0d  rusty/target
   2.9 MiB  Node deps          proj-web                 0d  proj-web/node_modules
   1.9 MiB  Python venv        py                       0d  py/.venv
 496.0 KiB  Build output       proj-web                 0d  proj-web/dist
  44.0 KiB  Python cache       py                       0d  py/pkg/__pycache__

5 folders, 13.0 MiB reclaimable
Dry run: nothing was changed. Re-run with --clean to move these folders to the trash.
```

Folders like `build/`, `dist/` or `target/` are only reported when a matching project file (package.json, Cargo.toml, CMakeLists.txt, …) sits next to them, and a venv only when it contains `pyvenv.cfg`. `--clean` without `--yes` refuses to run when it cannot ask you in a terminal.

Notes: on Windows, "allocated" size is estimated by rounding each file up to 4 KiB; hard-link detection and `-x` work on Unix-like systems.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
