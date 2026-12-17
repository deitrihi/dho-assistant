# 2026-12-17 | 음성비서-rust-뼈대

## 요청
- dho-assistant를 git 저장소로 만들고 deitrihi/dho-assistant를 origin으로 연결
- chat.ai 전용 음성 비서 Rust 앱 뼈대(호출 문구 → 녹음 → 인식 → chat.ai API → 앱 창), 서버 주소·키는 설정 파일로

## 행동
- `git init -b main`, origin 추가, 작업 브랜치 `2026-12-17`
- 설계 Claude Doc과 dho_web_ai `claude/project-thread-bslq63`의 `chat/VOICE_API.md` 읽음
- Cargo 프로젝트(Tauri 2) 생성: config, chat_api, wake, audio, recorder, stt, speech, pipeline, main, ui/
- `cargo test` 20개 통과, `cargo build` 통과, `cargo check --features wake` 통과
- node 시험 서버로 창에서 질문 → 스트림 → 표 렌더링 확인

## 결정
- vosk·whisper-rs를 기능 플래그 뒤에 둠: 이 PC에 CUDA·cmake·LLVM·libvosk가 없어서. 기본 빌드는 입력칸 질문만.
- Tauri 2 안정판, 번들러 없는 정적 UI
- `config.toml`은 git 제외, `config.example.toml`만 커밋

## 미해결
- `--features voice,cuda` 빌드 미확인(whisper·pipeline 코드 컴파일 미확인)
- 실제 chat.ai 서버·챗봇 키로 시험 안 함
- origin에 push 안 함(요청은 연결까지)

## 추가
- origin에 2026-12-17 브랜치 push. 저장소에 main이 없어 GitHub 기본 브랜치가 2026-12-17이 됨

- 사용자가 GitHub에서 main을 만들어 기본 브랜치로 지정. 2026-12-17을 main에 fast-forward 병합

