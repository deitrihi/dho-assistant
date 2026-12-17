# context-notes

## 2026-12-17
- 이 PC에는 CUDA, cmake, LLVM(libclang), libvosk가 없다. 그래서 vosk·whisper-rs를 기능 플래그 뒤에 두고, 기본 빌드는 네이티브 라이브러리 없이 되게 했다. 기본 빌드에서는 창 입력칸으로만 묻는다(설계의 "만드는 순서" 3단계와 같다).
- Tauri는 2.x 안정판을 쓴다(crates.io 최신은 3.0 알파).
- 창 화면은 번들러 없이 `ui/`의 정적 HTML/JS. Node 빌드 단계를 두지 않는다.
- API 키는 `Authorization: Bearer`. 웹앱에서 쓰임새 "챗봇"으로 발급한 키여야 한다(VOICE_API.md).
- 설정 파일은 `config.toml`(git 제외). `config.example.toml`만 커밋. 위치는 `DHO_ASSISTANT_CONFIG` 환경 변수, 없으면 실행 폴더의 `config.toml`.
- 스트림에 `text-start`가 여러 번 오면 앞 글을 버리고 마지막 글만 보여 준다(설계: "마지막 답만 모아서").
- tts는 전용 스레드에서만 쓴다(Tts 값을 스레드 사이로 옮기지 않으려고).
- 소리 안내는 음성으로 온 질문에만 한다. 입력칸 질문은 조용히.
- whisper(`stt`) 코드는 이 PC에서 컴파일 확인을 못 했다(libclang 없음). whisper-rs 0.16 소스를 읽고 맞춰 썼다. `pipeline.rs`도 같은 이유로 미확인.
- vosk(`wake`)는 `cargo check --features wake`로 타입 확인만 했다(링크는 libvosk 필요).
- 시험 서버(node)로 기본 빌드를 띄워 질문 → route → 표 답 → done → "새 대화로 다시 묻기" 버튼까지 확인했다.
- 대화 고르기는 서버가 한다(`conversation: "auto"`). 앱은 `data-route`의 제목을 받아 "OO 대화에서 물어볼게요"라고 말한다.
