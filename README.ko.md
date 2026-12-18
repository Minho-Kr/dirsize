[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# dirsize — 디스크를 무엇이 채우는지, 이번 주에 무엇이 바뀌었는지, 무엇을 안전하게 지워도 되는지 보여줘요

dirsize는 터미널용 고속 병렬 디스크 사용량 분석기예요. 크기순으로 정렬된 트리를 막대그래프와 함께 그려 주고, 어떤 브라우저에서나 열 수 있는 단일 파일 인터랙티브 트리맵을 만들어 주며, 스냅샷을 저장해 두었다가 "지난주부터 무엇이 디스크를 먹었지?"에 답해 줘요. 또 다시 만들 수 있는 개발용 찌꺼기(node_modules, target, 가상환경, 캐시)를 찾아 휴지통으로 옮겨 줄 수도 있어요.

## 핵심 기능

- **파일 하나로 된 인터랙티브 HTML 트리맵** — `dirsize html -o usage.html`은 Rust에서 squarified 트리맵을 계산하고 작은 인라인 SVG/JS 뷰어와 함께 담아요. 폴더를 클릭하면 확대되고, 브레드크럼이나 Backspace로 위로 올라가며, 마우스를 올리면 전체 경로·크기·비율이 보여요. CDN도 서버도 필요 없고 오프라인에서도 동작해서 티켓에 첨부하기도 쉬워요.
- **스냅샷과 비교** — `dirsize snap -o before.json`으로 사용량을 기록해 두고, 나중에 `dirsize compare before.json`(또는 `compare before.json after.json`)을 실행하면 무엇이 얼마나 늘고 줄었는지 트리로 보여 주고, 가장 크게 새로 생기거나 커지거나 삭제된 파일도 알려 줘요.
- **개발 찌꺼기 찾기** — `dirsize junk ~/code`는 node_modules, Rust/Maven `target`, Python 가상환경과 캐시, `.gradle`, 프로젝트 파일 옆에 있는 build/dist 폴더, `.next`, `Pods`, `DerivedData` 등을 크기·프로젝트 이름·경과 일수와 함께 보여 줘요. 기본은 미리보기(dry run)이고, `--clean`은 확인을 받은 뒤에만 폴더를 OS 휴지통으로 옮겨요.

## 기능

- rayon 기반 병렬 디렉터리 탐색으로 큰 트리도 빠르게 처리해요
- 실제 할당된 디스크 사용량(기본) 또는 겉보기 크기(`-a`)
- 하드 링크는 한 번만 계산해요(장치 + inode 기준), 각각 세려면 `--count-links`
- 막대그래프와 비율이 있는 정렬된 트리, 깊이 제한(`-d`), 폴더당 표시 개수(`-n`), `--min-percent`
- 가장 큰 파일 Top-N(`dirsize top`, 또는 트리와 함께 `-t N`)
- 이름이나 상대 경로에 대한 제외 glob(`-e '*.log' -e node_modules`)
- 하나의 파일 시스템 안에서만 탐색(`-x`)
- tree, top, compare, junk의 JSON 출력(`--json`)
- 터미널에 출력할 때 색상 표시, `--no-color` 또는 `NO_COLOR`로 끌 수 있어요

## 설치

```sh
cargo build --release
# binary: target/release/dirsize  (dirsize.exe on Windows)
```

## 사용법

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

### 트리맵

```sh
dirsize html ~ -o usage.html
# wrote usage.html (421.4 KiB) — open it in a browser
```

아주 작은 항목은 "(N smaller items)" 타일로 합쳐지기 때문에 큰 디스크에서도 파일 크기가 작게 유지돼요.

### 스냅샷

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

### 개발 찌꺼기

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

`build/`, `dist/`, `target/` 같은 폴더는 짝이 맞는 프로젝트 파일(package.json, Cargo.toml, CMakeLists.txt 등)이 옆에 있을 때만 보고하고, 가상환경은 `pyvenv.cfg`가 들어 있을 때만 보고해요. `--yes` 없이 `--clean`을 쓰면 터미널에서 물어볼 수 없는 경우 실행을 거부해요.

참고: Windows에서는 "할당" 크기를 각 파일을 4 KiB 단위로 올림해서 추정해요. 하드 링크 감지와 `-x`는 유닉스 계열 시스템에서 동작해요.

## 라이선스

[Apache License 2.0](LICENSE-APACHE)과 [MIT 라이선스](LICENSE-MIT) 중 원하는 쪽을 골라 쓸 수 있어요.
