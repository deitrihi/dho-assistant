// 2단계 녹음 — 주변 소음 크기를 따라가는 에너지 방식으로 말의 시작과 끝을 판단한다
use crate::audio::SAMPLE_RATE;
use crate::config::RecorderConfig;

/// 한 번에 판단하는 길이(30ms)
pub const FRAME: usize = SAMPLE_RATE as usize * 30 / 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// 아직 듣는 중
    Listening,
    /// 말이 끝남
    Finished,
    /// 말을 시작하지 않아 포기
    NoSpeech,
}

fn rms(frame: &[f32]) -> f32 {
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32).sqrt()
}

/// 호출 뒤 질문 하나를 모은다.
pub struct Recorder {
    cfg: RecorderConfig,
    noise: f32,
    pending: Vec<f32>,
    audio: Vec<f32>,
    started: bool,
    silent_ms: u32,
    elapsed_ms: u32,
}

impl Recorder {
    /// `noise_floor`: 호출 전 조용할 때의 RMS. 모르면 0.01 정도.
    pub fn new(cfg: RecorderConfig, noise_floor: f32) -> Self {
        Self {
            cfg,
            noise: noise_floor.max(1e-4),
            pending: Vec::new(),
            audio: Vec::new(),
            started: false,
            silent_ms: 0,
            elapsed_ms: 0,
        }
    }

    pub fn push(&mut self, samples: &[f32]) -> Status {
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= FRAME {
            let frame: Vec<f32> = self.pending.drain(..FRAME).collect();
            let status = self.step(&frame);
            if status != Status::Listening {
                return status;
            }
        }
        Status::Listening
    }

    fn step(&mut self, frame: &[f32]) -> Status {
        let level = rms(frame);
        let speech = level > self.noise * self.cfg.speech_ratio;
        self.elapsed_ms += 30;
        if !speech {
            // 말소리가 아닌 동안만 소음 바닥을 천천히 따라간다
            self.noise = self.noise * 0.95 + level * 0.05;
        }
        if speech {
            self.started = true;
            self.silent_ms = 0;
        } else if self.started {
            self.silent_ms += 30;
        }
        if self.started {
            self.audio.extend_from_slice(frame);
        }

        if !self.started && self.elapsed_ms >= self.cfg.start_timeout_ms {
            Status::NoSpeech
        } else if self.started && (self.silent_ms >= self.cfg.silence_ms || self.elapsed_ms >= self.cfg.max_ms) {
            Status::Finished
        } else {
            Status::Listening
        }
    }

    pub fn into_audio(self) -> Vec<f32> {
        self.audio
    }
}

/// 호출 문구를 기다리는 동안 소음 바닥을 재 둔다
pub fn noise_level(samples: &[f32]) -> f32 {
    rms(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> RecorderConfig {
        RecorderConfig { silence_ms: 300, start_timeout_ms: 600, max_ms: 3000, speech_ratio: 3.0 }
    }

    fn tone(ms: usize, amp: f32) -> Vec<f32> {
        (0..SAMPLE_RATE as usize * ms / 1000).map(|i| (i as f32 * 0.3).sin() * amp).collect()
    }

    #[test]
    fn 말하고_조용하면_끝난다() {
        let mut r = Recorder::new(cfg(), 0.01);
        assert_eq!(r.push(&tone(300, 0.001)), Status::Listening);
        assert_eq!(r.push(&tone(600, 0.3)), Status::Listening);
        assert_eq!(r.push(&tone(400, 0.001)), Status::Finished);
        assert!(r.into_audio().len() >= SAMPLE_RATE as usize * 600 / 1000);
    }

    #[test]
    fn 말이_없으면_포기한다() {
        let mut r = Recorder::new(cfg(), 0.01);
        assert_eq!(r.push(&tone(700, 0.001)), Status::NoSpeech);
    }

    #[test]
    fn 계속_말하면_최대_길이에서_끊는다() {
        let mut r = Recorder::new(cfg(), 0.01);
        assert_eq!(r.push(&tone(3100, 0.3)), Status::Finished);
    }
}
