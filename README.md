# dho-assistant

대항해시대 chat.ai 전용 PC 음성 비서(Rust + Tauri 2).

호출 문구(vosk) → 녹음(cpal, 에너지 말끝 판단) → 음성 인식(whisper-rs) → chat.ai `/chat/api/ask` 스트림(reqwest) → 앱 창 + 짧은 읽기(tts)

- 설계: Claude Doc "chat.ai 음성 비서 설계 정리"
- API: dho_web_ai `chat/VOICE_API.md`

## 설정

`config.example.toml`을 `config.toml`로 복사하고 `server.base_url`, `server.api_key`를 채운다.
키는 웹앱 설정 > 사이트 관리 > API 키에서 쓰임새 **"챗봇"**으로 발급한다.
다른 위치의 설정 파일은 `DHO_ASSISTANT_CONFIG` 환경 변수로 지정한다.

## 빌드

| 명령 | 내용 | 필요한 것 |
|---|---|---|
| `cargo run` | 창 + 입력칸으로 묻기 | Rust, WebView2 |
| `cargo run --features voice` | 호출 문구·녹음·인식까지 | + libvosk, cmake, LLVM(`LIBCLANG_PATH`) |
| `cargo run --features voice,cuda` | whisper를 GPU로 | + CUDA Toolkit |

모델은 `models/`에 둔다(git 제외).
- Vosk 한국어 소형 모델: `models/vosk-model-small-ko-0.22`
- whisper: `models/ggml-large-v3-turbo.bin`

`--features wake`를 쓰면 `libvosk.lib`를 링크 경로에, `libvosk.dll`을 실행 파일 옆에 둔다.

## 구조

| 파일 | 단계 |
|---|---|
| `src/wake.rs` | 1. 호출 문구(자모 비교 + vosk) |
| `src/audio.rs`, `src/recorder.rs` | 2. 마이크, 말끝 판단, 삑 |
| `src/stt.rs` | 3. whisper 인식, 환각 문장 거르기 |
| `src/chat_api.rs` | 4. chat.ai API 스트림 |
| `src/main.rs`, `ui/` | 5. 앱 창 |
| `src/speech.rs` | 짧게 읽어 주기 |
| `src/pipeline.rs` | 1~3을 잇는 음성 루프 |

## 테스트

```powershell
cargo test
```
