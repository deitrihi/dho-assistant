# CHANGELOG

## 2026-12-17 | fb3f5f4

- 저장소 — git 초기화, origin(deitrihi/dho-assistant) 연결
- Cargo.toml, build.rs, tauri.conf.json, capabilities/, icons/ — Tauri 2 앱 뼈대, 기능 플래그(wake/stt/cuda/voice)
- src/config.rs, config.example.toml — 서버 주소·키·호출 문구·모델 경로 설정 파일
- src/chat_api.rs — VOICE_API.md 클라이언트(질문 스트림, 대화 목록·메시지, 새 대화로 옮기기)
- src/wake.rs — 자모 단위 호출 문구 비교, vosk 감지기
- src/audio.rs, src/recorder.rs — cpal 16kHz 모노 입력, 삑 소리, 에너지 방식 말끝 판단
- src/stt.rs — whisper-rs 인식, 환각 문장 거르기
- src/speech.rs — tts 안내 한 줄 읽기
- src/pipeline.rs — 호출→녹음→인식 음성 루프
- src/main.rs, ui/ — 창, 명령, 스트림 표시(표 렌더링), 늘 위에 두기
- README.md, plan.md, checklist.md, context-notes.md — 문서
