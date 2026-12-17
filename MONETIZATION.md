# Monetization — dirsize

## English

**Who pays:** developers whose laptops fill up with build output and dependencies, IT/ops staff who clean shared servers and build agents, and power users who want a clear picture of their disk without installing a heavy GUI.

**Model:** free CLI (core tree, top, junk dry run) to build reach, plus a paid **dirsize Pro** one-time license sold on Gumroad or itch.io (and later the Microsoft Store for a GUI build). Optional GitHub Sponsors for individuals who just want to support it.

**Suggested price:** USD 19 one-time per user for Pro; USD 99 for a team pack (up to 10 seats). Store/payment fees vary and must be checked on each platform before setting the final price.

**Pro ideas:**
1. Scheduled snapshots with a weekly "what grew" email or desktop notification, and a history view across many snapshots.
2. Desktop GUI (tray app) with the treemap built in, drag-to-trash and one-click junk cleanup rules per project.
3. Server/fleet mode: scan many machines or build agents and merge them into one HTML report with alerts above a threshold.

**To do before launch (your steps):**
- [ ] Decide which features stay free and which are Pro; add a license-key check to the Pro build.
- [ ] Create the Gumroad / itch.io product pages, write the description and take screenshots of the treemap.
- [ ] Check the current fees and tax handling of the chosen store(s).
- [ ] Build and sign release binaries for Windows, macOS and Linux; test `junk --clean` on each OS's trash.
- [ ] Prepare a short demo GIF and a landing page section in the README.
- [ ] Set up a support email and a simple refund policy.

## 한국어

**누가 돈을 내나요:** 빌드 결과물과 의존성 폴더로 노트북 디스크가 가득 차는 개발자, 공용 서버와 빌드 에이전트를 정리하는 IT/운영 담당자, 무거운 GUI 없이 디스크 상황을 한눈에 보고 싶은 파워 유저예요.

**모델:** 무료 CLI(기본 트리, top, junk 미리보기)로 사용자를 넓히고, 유료 **dirsize Pro** 일회성 라이선스를 Gumroad나 itch.io에서 판매해요(나중에 GUI 버전은 Microsoft Store도 고려해요). 그냥 응원하고 싶은 개인을 위해 GitHub Sponsors도 선택적으로 열어 둘 수 있어요.

**추천 가격:** Pro는 사용자당 일회성 19달러, 팀 팩(최대 10석)은 99달러예요. 스토어/결제 수수료는 플랫폼마다 다르니 최종 가격을 정하기 전에 꼭 확인해야 해요.

**Pro 아이디어:**
1. 예약 스냅샷과 매주 "무엇이 늘었는지" 이메일 또는 데스크톱 알림, 여러 스냅샷에 걸친 기록 보기.
2. 트리맵이 내장된 데스크톱 GUI(트레이 앱), 드래그로 휴지통 보내기, 프로젝트별 원클릭 찌꺼기 정리 규칙.
3. 서버/플릿 모드: 여러 머신이나 빌드 에이전트를 스캔해 하나의 HTML 보고서로 합치고, 임계값을 넘으면 알림.

**출시 전 할 일 (직접 하실 단계):**
- [ ] 무료로 남길 기능과 Pro 기능을 정하고, Pro 빌드에 라이선스 키 확인을 넣어요.
- [ ] Gumroad / itch.io 상품 페이지를 만들고, 설명을 쓰고 트리맵 스크린샷을 찍어요.
- [ ] 선택한 스토어의 현재 수수료와 세금 처리를 확인해요.
- [ ] Windows, macOS, Linux용 릴리스 바이너리를 빌드·서명하고, 각 OS 휴지통에서 `junk --clean`을 테스트해요.
- [ ] 짧은 데모 GIF와 README 소개 섹션을 준비해요.
- [ ] 지원용 이메일과 간단한 환불 정책을 마련해요.
