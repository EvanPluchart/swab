<p align="center">
  <img src="assets/icon/swab.svg" alt="" width="112">
</p>

<h1 align="center">Swab</h1>

<p align="center">
  Mac 저장 공간을 안전하게 확보하세요.<br>
  지울 수 있는 것을 보여 주고, 체크한 것만 지웁니다. Rust로 만든 오픈 소스 앱입니다.
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.fr.md">Français</a> · <a href="README.es.md">Español</a> · <b>한국어</b>
</p>

<p align="center">
  <a href="https://evanpluchart.github.io/swab/?lang=ko">웹사이트와 체험 데모</a> ·
  <a href="https://github.com/EvanPluchart/swab/releases/latest">다운로드</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/v3-panel-dark.png">
  <img src="docs/screenshots/v3-panel-light.png" alt="Swab 패널: 메모리·CPU·GPU 게이지, 여유 공간과 지울 수 있는 용량, 체크할 카테고리, 가장 바쁜 앱" width="440">
</picture>

Swab은 메뉴 막대에 머물며 아이콘 옆에 여유 공간을 표시합니다. 클릭하면 패널이 열리고, 메모리·CPU·GPU
게이지, 남은 공간과 확보할 수 있는 공간, 그 공간이 어디서 나오는지 알려 주는 한 문장, 그리고 체크할 목록이
나옵니다. 확인하기 전에는 아무것도 지우지 않고, 열려 있는 앱의 파일은 건드리지 않습니다.

가볍습니다. 패널을 닫았을 때 CPU 0.03%, 메모리 31MB(최대 37MB), 열었을 때 CPU 0.95%, 메모리 72MB입니다. Apple 실리콘 MacBook Pro에서 release 빌드로 5분 동안 측정한 평균입니다.

## 목차

- [설치](#설치)
- [하는 일](#하는-일)
- [정리 대상](#정리-대상)
- [안전](#안전)
- [소스에서 빌드하기](#소스에서-빌드하기)
- [라이선스](#라이선스)

## 설치

[최신 릴리스](https://github.com/EvanPluchart/swab/releases/latest)에서 `Swab-<version>-macos-arm64.dmg`를 받으세요(첫 버전은 2026.11.1입니다).
Apple 실리콘 Mac과 macOS 11 이상이 필요합니다.

1. `.dmg`를 열고 Swab을 응용 프로그램 폴더로 드래그합니다.
2. 처음 열 때 macOS가 앱을 확인할 수 없다고 알립니다. Apple 공증을 받지 않은 빌드이기 때문입니다. 시스템
   설정 ▸ 개인정보 보호 및 보안에서 **그래도 열기**를 클릭하세요. 터미널에서는
   `xattr -dr com.apple.quarantine /Applications/Swab.app`을 실행하면 됩니다.
3. Swab은 Dock에 아이콘이 없습니다. 메뉴 막대의 여유 공간 옆에 있고, 패널이 바로 열립니다.
4. 휴지통 안을 보려면 macOS에서 전체 디스크 접근 권한이 필요합니다. Swab이 한 줄로 알려 주고, 설정 방법과
   Swab을 다시 여는 버튼을 함께 보여 줍니다.

## 하는 일

1. 패널을 열면 디스크를 읽기만 하는 검사를 시작합니다(마지막 검사가 5분 이내라면 생략). 카테고리는 찾는
   대로 나타납니다.
2. 답부터 알려 줍니다. 남은 공간, 확보할 수 있는 공간, 가장 큰 카테고리, 그리고 정리 버튼 하나.
3. 카테고리마다 쉬운 이름, 항목 수, 마지막 사용 시점, 크기를 보여 줍니다. (i)를 누르면 무엇인지, 지우면
   어떻게 되는지 설명합니다. 카테고리를 펼치면 앱마다 이름과 아이콘으로 보이고, **Show in Finder**로
   위치를 확인할 수 있습니다.
4. 열려 있는 앱의 파일은 건드리지 않고, 먼저 앱을 종료하라고 알려 줍니다.
5. 지우기 전에 묻습니다. 몇 개의 항목인지, 얼마만큼인지, 무엇이 되돌릴 수 없는지. Return과 Esc는 취소이고,
   **Clean Up**을 클릭하거나 ⌘⌫를 눌러야만 정리합니다.
6. 정리 과정을 **Stop** 버튼과 함께 보여 주고, 끝나면 확보한 공간, macOS가 측정한 정리 전후의 여유 공간,
   휴지통으로 간 것과 남은 것을 쉬운 말로 알려 줍니다.
7. 메모리·CPU·GPU 사용량과, 메모리나 CPU를 가장 많이 쓰는 앱 다섯 개를 보여 줍니다(보기 전용). 그래픽 드라이버가 사용량을 알려 주지 않으면 GPU 게이지에 그렇게 표시됩니다.

키보드: ↑/↓ 이동, Space 체크, →/Return 펼치기, ← 접기, ⌘R 다시 검사, ⌘⌫ 정리, Esc 패널 닫기, ⌘Q 종료.

| 검사 중 | 앱 카테고리 | 확인 | 정리 중 | 결과 |
| --- | --- | --- | --- | --- |
| ![](docs/screenshots/v2-scanning-light.png) | ![](docs/screenshots/v2-expanded-light.png) | ![](docs/screenshots/v2-confirmation-light.png) | ![](docs/screenshots/v2-cleaning-light.png) | ![](docs/screenshots/v2-result-light.png) |

앱 화면은 영어로 되어 있습니다.

## 정리 대상

| 카테고리 (앱에 표시되는 이름) | 위치 | 수준 | 처리 |
| --- | --- | --- | --- |
| 휴지통 (Trash) | `~/.Trash` | 먼저 확인 | 완전히 삭제 |
| 앱 임시 파일 (App temporary files) | `~/Library/Caches/*` | 안전 | 완전히 삭제 |
| 활동 기록과 충돌 보고서 (Activity and crash reports) | `~/Library/Logs/*` | 안전 | 완전히 삭제 |
| Xcode 빌드 파일 (Xcode build files) | DerivedData, iOS/watchOS/tvOS/visionOS DeviceSupport, CoreSimulator 캐시 | 안전 | 완전히 삭제 |
| 보관된 Xcode 빌드 (Saved Xcode builds) | `~/Library/Developer/Xcode/Archives/*` | 먼저 확인 | 휴지통으로 이동 |
| 개발 도구 다운로드 (Developer downloads) | npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle, Cargo | 안전 | 내용만 비우고 폴더는 유지 |
| 오래된 설치 파일 (Old installers) | `~/Downloads`에서 30일 동안 손대지 않은 `.dmg`, `.pkg`, `.zip` | 먼저 확인 | 휴지통으로 이동 |

'안전' 항목은 저절로 다시 생기므로 미리 체크되어 있고, '먼저 확인' 항목은 내 파일이므로 체크되어 있지 않습니다.

Swab은 이 폴더 밖의 것은 지우지 않고, 폴더 자체도 지우지 않으며, 심볼릭 링크를 따라가지 않고, 체크하지
않은 항목은 건드리지 않습니다. 앱을 제거하거나 종료하지 않으며, 스스로 정리하는 일도 없습니다.

## 안전

- **체크한 것만, 확인을 거친 뒤에.** 엔진은 규칙에 정해진 폴더 밖의 경로와 심볼릭 링크를 모두 거부하며,
  각 검사마다 테스트가 있습니다.
- **열려 있는 앱은 건드리지 않습니다.** 그 캐시는 체크가 해제되어 있고 체크할 수도 없으며, 다른 방법으로
  체크되더라도 건너뜁니다.
- **내 파일은 휴지통으로.** 다시 생기는 것은 완전히 지우고, 설치 파일과 Xcode 아카이브는 휴지통으로 보내므로
  되살릴 수 있습니다.
- **용량은 지웠을 때 실제로 생기는 공간입니다.** 항목 밖에 하드 링크나 복제본(pnpm이 패키지를 설치하는
  방식)이 있는 파일은 세지 않습니다. 결과 화면은 Swab의 수치를 macOS가 보고하는 여유 공간과 비교합니다.
- **Mac의 정보는 밖으로 나가지 않습니다.** 계정도, 원격 수집도 없습니다. 유일한 네트워크 요청은 업데이트
  확인입니다. 패널을 열 때, 최대 6시간에 한 번, Swab은 자신의 버전만 알리고 GitHub에 최신 릴리스를
  묻습니다.

## 소스에서 빌드하기

`rust-toolchain.toml`에 고정된 Rust 툴체인(rustup이 설치합니다)과 Xcode 명령어 도구가 필요합니다.

```sh
cargo run --release -p swab        # 실행
cargo test                         # 엔진과 창 테스트, 임시 폴더에서만
scripts/bundle-macos.sh            # dist/Swab.app (release-lto 프로필), 열리는지 한 번 실행해 확인
scripts/timing.sh                  # release 바이너리의 첫 화면과 검사 시간
scripts/capture.sh out.png         # 이 Mac을 검사(읽기 전용)하고 창을 캡처
```

설계 결정은 [docs/DECISIONS.md](docs/DECISIONS.md), 측정 결과는 [docs/BENCH.md](docs/BENCH.md)에
있습니다(영어). 웹사이트는 [`site/`](site/)에 있으며, 순수 HTML, CSS, JavaScript로 되어 있습니다.

## 라이선스

MIT 또는 Apache-2.0 중 원하는 쪽을 따릅니다: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
카테고리 아이콘은 [Lucide](https://lucide.dev)(ISC)에서 가져왔습니다.
