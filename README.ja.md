[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dirsize — ディスクを何が占めているか、今週何が変わったか、何を安全に捨てられるかが分かる

dirsize はターミナル向けの高速な並列ディスク使用量アナライザーです。サイズ順に並んだツリーを棒グラフ付きで表示し、どのブラウザでも開ける単一ファイルのインタラクティブなツリーマップを書き出し、スナップショットを保存して「先週から何がディスクを食ったのか？」に答えます。さらに再生成できる開発用のゴミ（node_modules、target、仮想環境、キャッシュ）を見つけ、ゴミ箱へ移すこともできます。

## キラー機能

- **1 ファイルで完結するインタラクティブ HTML ツリーマップ** — `dirsize html -o usage.html` は Rust で squarified ツリーマップを計算し、小さなインライン SVG/JS ビューアと一緒に埋め込みます。フォルダをクリックするとズームイン、パンくずリストか Backspace で上の階層へ戻り、ホバーでフルパス・サイズ・割合を表示します。CDN もサーバーも不要でオフラインでも動作し、チケットへの添付も簡単です。
- **スナップショットと比較** — `dirsize snap -o before.json` で使用量を記録し、後で `dirsize compare before.json`（または `compare before.json after.json`）を実行すると、何がどれだけ増減したかをツリーで表示し、新規・増加・削除の大きいファイルも一覧にします。
- **開発ゴミの検出** — `dirsize junk ~/code` は node_modules、Rust/Maven の `target`、Python の仮想環境とキャッシュ、`.gradle`、プロジェクトファイルの隣にある build/dist フォルダ、`.next`、`Pods`、`DerivedData` などを、サイズ・プロジェクト名・経過日数とともに表示します。既定はドライランで、`--clean` は確認を取ってからフォルダを OS のゴミ箱へ移動します。

## 機能

- rayon による並列ディレクトリ走査で、大きなツリーも高速に処理
- 実際の割り当てディスク使用量（既定）または見かけのサイズ（`-a`）
- ハードリンクは 1 回だけ計上（デバイス + inode）、個別に数えるには `--count-links`
- 棒グラフと割合付きのソート済みツリー、深さ制限（`-d`）、フォルダごとの表示数（`-n`）、`--min-percent`
- 最大ファイルの Top-N（`dirsize top`、またはツリーと一緒に `-t N`）
- 名前または相対パスに対する除外 glob（`-e '*.log' -e node_modules`）
- 1 つのファイルシステム内に限定（`-x`）
- tree・top・compare・junk の JSON 出力（`--json`）
- ターミナル出力時はカラー表示、`--no-color` または `NO_COLOR` で無効化

## インストール

```sh
cargo build --release
# binary: target/release/dirsize  (dirsize.exe on Windows)
```

## 使い方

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

### ツリーマップ

```sh
dirsize html ~ -o usage.html
# wrote usage.html (421.4 KiB) — open it in a browser
```

非常に小さな項目は「(N smaller items)」タイルにまとめられるので、大きなディスクでもファイルは小さく保たれます。

### スナップショット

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

### 開発ゴミ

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

`build/`、`dist/`、`target/` のようなフォルダは、対応するプロジェクトファイル（package.json、Cargo.toml、CMakeLists.txt など）が隣にある場合にのみ報告し、仮想環境は `pyvenv.cfg` を含む場合にのみ報告します。`--yes` なしの `--clean` は、ターミナルで確認できない場合は実行を拒否します。

注意: Windows では「割り当て」サイズを各ファイルを 4 KiB 単位に切り上げて推定します。ハードリンク検出と `-x` は Unix 系システムで動作します。

## ライセンス

[Apache License 2.0](LICENSE-APACHE) または [MIT License](LICENSE-MIT) のいずれかを選んで利用できます。
