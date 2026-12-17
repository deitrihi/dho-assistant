# plan — dho-assistant 뼈대

## 무엇을
대항해시대 chat.ai 전용 PC 음성 비서 Rust 앱의 뼈대. 단계별 모듈로 나눈다.

호출 문구(vosk) → 녹음(cpal + 에너지 말끝 판단) → 음성 인식(whisper-rs CUDA) → chat.ai API(reqwest 스트리밍) → 앱 창(Tauri) + 짧은 읽기(tts)

## 근거
- 설계: Claude Doc "chat.ai 음성 비서 설계 정리" (https://claude.ai/artifact/AKTPbmrmqqxJMurHJBph97)
- API: dho_web_ai `claude/project-thread-bslq63` 브랜치 `chat/VOICE_API.md`

## 구조
| 파일 | 단계 |
|---|---|
| `src/config.rs` | 설정 파일(`config.toml`) — 서버 주소, API 키, 호출 문구, 모델 경로 |
| `src/wake.rs` | 1. 호출 문구 — 자모 비교(순수) + vosk 인식기(`wake` 기능) |
| `src/audio.rs` | 2. 마이크(cpal) 16kHz 모노 변환, '삑' 소리 |
| `src/recorder.rs` | 2. 에너지 방식 말끝 판단(순수) |
| `src/stt.rs` | 3. whisper-rs 인식(`stt` 기능) + 환각 문장 거르기(순수) |
| `src/chat_api.rs` | 4. `/chat/api/ask` 스트림, 대화 목록, 옮기기 |
| `src/speech.rs` | 짧게 읽어 주기(tts) |
| `src/pipeline.rs` | 1~4를 잇는 음성 루프(`voice` 기능) |
| `src/main.rs` | 5. Tauri 창, 명령, 이벤트 |
| `ui/` | 창 화면(빌드 도구 없는 HTML/JS) |

## 기능 플래그
- 기본 빌드: 창 + 입력칸 질문 + chat.ai 스트림 + tts. 네이티브 라이브러리 없이 빌드된다.
- `wake`: vosk(libvosk 필요), `stt`: whisper-rs(cmake, LLVM 필요), `cuda`: whisper CUDA, `voice` = wake + stt.

## 범위 밖(다음 단계)
- 아이템 이름 눌러 상세 조회, 웹앱 링크
- "아니, 새 대화로" 음성 명령 → `/ask/{id}/move` (API 함수만 있음)
- 답 내용을 요약해 읽기
