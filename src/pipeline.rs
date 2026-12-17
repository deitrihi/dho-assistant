// 음성 루프 — 호출 문구 감지 → 삑 → 녹음 → 인식 → 질문 콜백을 한 스레드에서 차례로 돈다
use crate::audio::{self, SAMPLE_RATE};
use crate::config::Config;
use crate::recorder::{self, Recorder, Status};
use crate::stt::Transcriber;
use crate::wake::WakeDetector;
use anyhow::Result;
use std::sync::mpsc;

/// 창에 보여 줄 음성 루프 상태
#[derive(Debug, Clone, Copy)]
pub enum VoiceState {
    Idle,
    Listening,
    Transcribing,
}

impl VoiceState {
    pub fn as_str(self) -> &'static str {
        match self {
            VoiceState::Idle => "idle",
            VoiceState::Listening => "listening",
            VoiceState::Transcribing => "transcribing",
        }
    }
}

/// 돌아가는 동안 돌아오지 않는다. 별도 스레드에서 부른다.
pub fn run(
    cfg: Config,
    on_state: impl Fn(VoiceState),
    on_question: impl Fn(String),
) -> Result<()> {
    let mut wake = WakeDetector::new(&cfg.wake, SAMPLE_RATE)?;
    let stt = Transcriber::new(&cfg.stt)?;
    let (tx, rx) = mpsc::channel();
    let _stream = audio::start_capture(tx)?;
    let mut noise = 0.01f32;
    on_state(VoiceState::Idle);

    // 1. 호출 문구 기다리기
    while let Ok(chunk) = rx.recv() {
        noise = noise * 0.9 + recorder::noise_level(&chunk) * 0.1;
        if !wake.feed(&audio::to_i16(&chunk)) {
            continue;
        }

        // 2. 삑 하고 질문 녹음
        if let Err(e) = audio::beep() {
            eprintln!("{e}");
        }
        while rx.try_recv().is_ok() {} // 삑 소리가 녹음에 섞이지 않게 버린다
        on_state(VoiceState::Listening);
        let mut rec = Recorder::new(cfg.recorder.clone(), noise);
        let mut status = Status::Listening;
        while status == Status::Listening {
            match rx.recv() {
                Ok(chunk) => status = rec.push(&chunk),
                Err(_) => return Ok(()),
            }
        }

        // 3. 인식해서 질문으로 넘기기
        if status == Status::Finished {
            on_state(VoiceState::Transcribing);
            match stt.transcribe(&rec.into_audio()) {
                Ok(Some(text)) => on_question(text),
                Ok(None) => {}
                Err(e) => eprintln!("인식 실패: {e}"),
            }
        }
        while rx.try_recv().is_ok() {} // 인식하는 동안 쌓인 소리는 버린다
        on_state(VoiceState::Idle);
    }
    Ok(())
}
