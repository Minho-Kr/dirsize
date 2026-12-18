[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dirsize — 看清是什么占满了磁盘、本周发生了什么变化、哪些可以放心删除

dirsize 是一款快速的并行终端磁盘占用分析工具。它会按大小排序绘制带条形图的目录树，生成可在任何浏览器中打开的单文件交互式树状图，保存快照以回答"上周以来是什么吃掉了我的磁盘？"，还能找出可重新生成的开发垃圾（node_modules、target、虚拟环境、缓存）并帮你移到回收站。

## 杀手级功能

- **单文件交互式 HTML 树状图** — `dirsize html -o usage.html` 在 Rust 中计算 squarified 树状图，并与一个小巧的内联 SVG/JS 查看器一起嵌入：点击文件夹放大，用面包屑导航或 Backspace 返回上级，悬停显示完整路径、大小和占比。无需 CDN、无需服务器、可离线使用，方便附加到工单中。
- **快照与对比** — 用 `dirsize snap -o before.json` 记录占用情况，之后运行 `dirsize compare before.json`（或 `compare before.json after.json`），以树形显示哪些增长或缩小、变化了多少，并列出最大的新增、增长和已删除文件。
- **开发垃圾查找** — `dirsize junk ~/code` 列出 node_modules、Rust/Maven 的 `target`、Python 虚拟环境和缓存、`.gradle`、位于项目文件旁的 build/dist 文件夹、`.next`、`Pods`、`DerivedData` 等，并显示大小、项目名称和闲置天数。默认只是演练（dry run）；`--clean` 只有在你确认后才会把文件夹移到系统回收站。

## 功能

- 基于 rayon 的并行目录遍历，大型目录树也能快速处理
- 实际分配的磁盘占用（默认）或表观大小（`-a`）
- 硬链接只计算一次（按设备 + inode），用 `--count-links` 分别计算
- 带条形图和百分比的排序目录树，深度限制（`-d`），每个文件夹显示数量（`-n`），`--min-percent`
- 最大文件 Top-N（`dirsize top`，或与目录树一起使用 `-t N`）
- 按名称或相对路径的排除 glob（`-e '*.log' -e node_modules`）
- 限定在同一文件系统内（`-x`）
- tree、top、compare、junk 的 JSON 输出（`--json`）
- 输出到终端时显示颜色，可用 `--no-color` 或 `NO_COLOR` 关闭

## 安装

```sh
cargo build --release
# binary: target/release/dirsize  (dirsize.exe on Windows)
```

## 用法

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

### 树状图

```sh
dirsize html ~ -o usage.html
# wrote usage.html (421.4 KiB) — open it in a browser
```

非常小的条目会合并为"(N smaller items)"方块，因此即使是大磁盘，生成的文件也很小。

### 快照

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

### 开发垃圾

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

`build/`、`dist/`、`target/` 这类文件夹只有在旁边存在对应的项目文件（package.json、Cargo.toml、CMakeLists.txt 等）时才会报告，虚拟环境只有包含 `pyvenv.cfg` 时才会报告。不带 `--yes` 的 `--clean` 在无法通过终端询问你时会拒绝执行。

注意：在 Windows 上，"分配"大小通过将每个文件向上取整到 4 KiB 来估算；硬链接检测和 `-x` 在类 Unix 系统上可用。

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT) 使用。
