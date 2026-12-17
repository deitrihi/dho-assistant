// 2단계 마이크 입력(cpal) — 16kHz 모노로 바꿔 채널로 보내고, 호출 확인용 '삑' 소리를 낸다
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc;

/// vosk와 whisper가 받는 표본 빈도
pub const SAMPLE_RATE: u32 = 16_000;

/// 마이크를 열어 16kHz 모노 조각을 보낸다. 돌려받은 Stream을 쥐고 있는 동안만 듣는다.
pub fn start_capture(tx: mpsc::Sender<Vec<f32>>) -> Result<cpal::Stream> {
    let device = cpal::default_host().default_input_device().ok_or_else(|| anyhow!("마이크가 없어요"))?;
    let config = device.default_input_config()?;
    let channels = config.channels() as usize;
    let mut resampler = Resampler::new(config.sample_rate().0, SAMPLE_RATE);
    let err_fn = |e| eprintln!("마이크 오류: {e}");

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &config.into(),
            move |data: &[f32], _| {
                let _ = tx.send(resampler.process(&downmix(data, channels)));
            },
            err_fn,
            None,
        )?,
        cpal::SampleFormat::I16 => device.build_input_stream(
            &config.into(),
            move |data: &[i16], _| {
                let f: Vec<f32> = data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                let _ = tx.send(resampler.process(&downmix(&f, channels)));
            },
            err_fn,
            None,
        )?,
        other => return Err(anyhow!("지원하지 않는 마이크 형식: {other:?}")),
    };
    stream.play()?;
    Ok(stream)
}

fn downmix(data: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return data.to_vec();
    }
    data.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect()
}

/// 선형 보간 표본 빈도 변환. 음성 인식용이라 단순하게 둔다.
pub struct Resampler {
    step: f64,
    pos: f64,
    last: f32,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Self { step: from as f64 / to as f64, pos: 0.0, last: 0.0 }
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 1);
        // pos는 직전 조각 마지막 표본(last)을 -1번으로 보는 위치
        while self.pos < input.len() as f64 {
            let i = self.pos.floor() as isize;
            let frac = (self.pos - i as f64) as f32;
            let a = if i < 0 { self.last } else { input[i as usize] };
            let b = input.get((i + 1) as usize).copied().unwrap_or(a);
            out.push(a + (b - a) * frac);
            self.pos += self.step;
        }
        self.pos -= input.len() as f64;
        if let Some(&l) = input.last() {
            self.last = l;
        }
        out
    }
}

pub fn to_i16(samples: &[f32]) -> Vec<i16> {
    samples.iter().map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect()
}

/// 호출 문구를 들었다는 '삑'(880Hz, 0.15초). 끝날 때까지 기다린다.
pub fn beep() -> Result<()> {
    let device = cpal::default_host().default_output_device().ok_or_else(|| anyhow!("스피커가 없어요"))?;
    let config = device.default_output_config()?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Err(anyhow!("삑 소리는 f32 출력만 지원해요"));
    }
    let rate = config.sample_rate().0 as f32;
    let channels = config.channels() as usize;
    let total = (rate * 0.15) as usize;
    let mut n = 0usize;
    let stream = device.build_output_stream(
        &config.into(),
        move |out: &mut [f32], _| {
            for frame in out.chunks_mut(channels) {
                let v = if n < total { (n as f32 * 880.0 * std::f32::consts::TAU / rate).sin() * 0.2 } else { 0.0 };
                frame.fill(v);
                n += 1;
            }
        },
        |e| eprintln!("스피커 오류: {e}"),
        None,
    )?;
    stream.play()?;
    std::thread::sleep(std::time::Duration::from_millis(200));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 빈도_변환_길이() {
        let mut r = Resampler::new(48_000, 16_000);
        let total: usize = (0..10).map(|_| r.process(&vec![0.5; 480]).len()).sum();
        assert_eq!(total, 1600);
    }

    #[test]
    fn 스테레오를_모노로() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }
}
