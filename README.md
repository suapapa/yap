<img src="packaging/macos/app-icon.svg" alt="YAP" width="96" height="96" />

# YAP — Your Audio Prompt

macOS용 **로컬 우선(local-first) 음성 → 텍스트** 데스크톱 앱입니다.  
핫키로 말하고, STT로 받아 적은 뒤 LLM으로 다듬어 현재 앱에 바로 넣습니다. SaaS 계정·클라우드 동기화 없이 동작하며, 필요하면 본인 API 키(BYOK)만 씁니다.

기본 스택은 **Apple Speech(STT) + Ollama(LLM)** 입니다. API 키 없이 바로 시작할 수 있습니다.

## 무엇을 하나요

| 모드 | 설명 |
| --- | --- |
| **Dictation** | 받아쓰기 → (선택) LLM polish → 커서/클립보드로 출력 |
| **Ask** | 음성 질문 → 스트리밍 답변 패널 |
| **Translate** | 지정 언어로 번역해 삽입 |

추가로 이런 것들을 지원합니다.

- 앱/맥락별 **Scene**(문체·프롬프트 템플릿)
- 사용자 **사전**·교정 규칙
- 선택 영역 캡처 후 편집·번역
- 플로팅 캡슐 UI, 메뉴바 트레이, 전역 핫키
- UI 언어: 한국어 / English

## 요구 사항

- **macOS 13+**
- **Rust ≥ 1.88** (개발·빌드 시)
- (선택) 로컬 LLM: [Ollama](https://ollama.com) 등 OpenAI 호환 서버
- (선택) 로컬 Whisper: OpenAI-compatible `/v1/audio/transcriptions` 엔드포인트

권한은 필요할 때만 요청합니다. 마이크·음성 인식·접근성·입력 모니터링이 없어도 앱이 죽지 않고, 가능하면 클립보드 등으로 우회합니다.

## 설치 (Homebrew)

Homebrew 6+는 비공식 탭의 Ruby 코드를 평가하기 전에 [tap trust](https://docs.brew.sh/Tap-Trust)가 필요합니다. cask만 신뢰하는 방식을 권장합니다.

```sh
brew tap suapapa/tools
brew trust --cask suapapa/tools/yap
brew install --cask yap
```

한 줄로도 가능합니다(완전 수식명 설치가 해당 cask만 신뢰합니다).

```sh
brew install --cask suapapa/tools/yap
```

탭 전체를 자주 쓰는 경우에만:

```sh
brew tap suapapa/tools
brew trust suapapa/tools
brew install --cask yap
```

업데이트:

```sh
brew upgrade --cask suapapa/tools/yap
```

신뢰 목록 확인·철회:

```sh
brew trust
brew untrust --cask suapapa/tools/yap
```

`v*` 태그를 push하면 GitHub Actions가 DMG를 빌드·공증하고 [`suapapa/homebrew-tools`](https://github.com/suapapa/homebrew-tools)의 `Casks/yap.rb`를 갱신합니다.

## 빠르게 실행

```sh
make dev      # 디버그 실행 (cargo run -p yap-app)
```

릴리스 바이너리 / `.app` / DMG:

```sh
make build    # target/release/yap
make app      # dist/Yap.app (코드사인 포함)
make package  # dist/Yap-<version>-<arch>.dmg
make install  # /Applications 에 설치
```

검증:

```sh
make check    # fmt + clippy (-D warnings)
make test     # 워크스페이스 테스트
```

자세한 패키징·공증은 [`docs/build-and-packaging.md`](docs/build-and-packaging.md)를 보세요.

## 모델 설정 (요약)

앱의 **Models** 탭에서 STT / LLM을 고릅니다.

**STT (로컬·키 없음)**

- `apple-speech` — 기본값, macOS Speech.framework
- `custom-whisper` — 예: `http://localhost:8000/v1`

**LLM (로컬·키 없음)**

- `ollama` — 기본값, `http://localhost:11434/v1`
- `local-openai` — LM Studio 등 `http://localhost:1234/v1`

OpenAI, Groq, Gemini, Claude 등은 BYOK입니다. 키는 **macOS Keychain** (`io.yap.desktop`)에만 저장하고, `config.json`에는 넣지 않습니다.

프리셋 전체 표는 [`docs/providers.md`](docs/providers.md)에 있습니다.

## 저장소 구조

```text
yap/
├── crates/
│   ├── yap-scenes/   # Scene, 숏컷 규칙, 파형/히트맵, ko/en i18n
│   ├── yap-core/     # 엔진: 오디오, STT/LLM, SQLite, Keychain, 핫키/출력
│   └── yap-app/      # GPUI UI, 트레이, 메인/캡슐/Ask 창 (`yap` 바이너리)
├── packaging/macos/  # Info.plist, Entitlements, 아이콘
├── docs/             # 서브시스템 가이드
└── Makefile
```

의존 방향은 `yap-scenes` ← `yap-core` ← `yap-app` 입니다.

## 문서

| 문서 | 내용 |
| --- | --- |
| [`docs/architecture.md`](docs/architecture.md) | 크레이트 경계, 스레딩, 파이프라인 |
| [`docs/providers.md`](docs/providers.md) | STT/LLM 프리셋, 프롬프트, Scene/사전 |
| [`docs/ui-gpui.md`](docs/ui-gpui.md) | GPUI / gpui-kit UI |
| [`docs/macos-platform.md`](docs/macos-platform.md) | CGEvent, Apple Speech, 권한 |
| [`docs/build-and-packaging.md`](docs/build-and-packaging.md) | 빌드·사인·공증 |
| [`AGENTS.md`](AGENTS.md) | 코딩 에이전트용 요약 규칙 |

## 라이선스

[MIT](LICENSE)
