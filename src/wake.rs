// 1단계 호출 문구 감지 — vosk로 들은 글자를 자모 단위로 호출 문구와 비교한다

/// 한글 음절을 초성·중성·종성 자모 번호로 푼다. 한글이 아니면 글자 그대로 둔다.
/// 공백과 문장 부호는 버린다.
pub fn to_jamo(text: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for c in text.chars() {
        let code = c as u32;
        if (0xAC00..=0xD7A3).contains(&code) {
            let s = code - 0xAC00;
            out.push(0x1100 + s / 588); // 초성
            out.push(0x1161 + (s % 588) / 28); // 중성
            if s % 28 != 0 {
                out.push(0x11A7 + s % 28); // 종성
            }
        } else if c.is_alphanumeric() {
            out.extend(c.to_lowercase().map(|l| l as u32));
        }
    }
    out
}

fn edit_distance(a: &[u32], b: &[u32]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(x != y)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// 들은 글 안에서 호출 문구와 가장 닮은 구간의 유사도(0~1).
/// 모델 단어장에 없는 문구가 비슷한 다른 말로 적혀도 잡히도록 자모로 비교한다.
pub fn similarity(heard: &str, phrase: &str) -> f32 {
    let h = to_jamo(heard);
    let p = to_jamo(phrase);
    if p.is_empty() || h.is_empty() {
        return 0.0;
    }
    // 문구 길이 ±2 자모 창을 밀면서 가장 가까운 거리를 찾는다
    let mut best = usize::MAX;
    for len in p.len().saturating_sub(2).max(1)..=p.len() + 2 {
        if len > h.len() {
            best = best.min(edit_distance(&h, &p));
            break;
        }
        for start in 0..=h.len() - len {
            best = best.min(edit_distance(&h[start..start + len], &p));
        }
    }
    1.0 - best as f32 / p.len() as f32
}

#[cfg(feature = "wake")]
pub use detector::WakeDetector;

#[cfg(feature = "wake")]
mod detector {
    use super::similarity;
    use crate::config::WakeConfig;
    use anyhow::{anyhow, Result};
    use vosk::{DecodingState, Model, Recognizer};

    pub struct WakeDetector {
        recognizer: Recognizer,
        phrase: String,
        threshold: f32,
    }

    impl WakeDetector {
        pub fn new(cfg: &WakeConfig, sample_rate: u32) -> Result<Self> {
            let path = cfg.vosk_model.to_string_lossy().to_string();
            let model = Model::new(path.as_str()).ok_or_else(|| anyhow!("Vosk 모델을 못 열었어요: {path}"))?;
            let recognizer =
                Recognizer::new(&model, sample_rate as f32).ok_or_else(|| anyhow!("Vosk 인식기를 못 만들었어요"))?;
            Ok(Self { recognizer, phrase: cfg.phrase.clone(), threshold: cfg.threshold })
        }

        /// 16bit 소리 조각을 넣는다. 호출 문구가 들리면 true를 돌려주고 인식기를 비운다.
        pub fn feed(&mut self, samples: &[i16]) -> bool {
            let state = self.recognizer.accept_waveform(samples).unwrap_or(DecodingState::Failed);
            let heard = match state {
                DecodingState::Finalized => {
                    self.recognizer.result().single().map(|r| r.text.to_string()).unwrap_or_default()
                }
                _ => self.recognizer.partial_result().partial.to_string(),
            };
            let hit = similarity(&heard, &self.phrase) >= self.threshold;
            if hit {
                self.recognizer.reset();
            }
            hit
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 음절을_자모로_푼다() {
        // 각 = ㄱ ㅏ ㄱ
        assert_eq!(to_jamo("각"), vec![0x1100, 0x1161, 0x11A8]);
        assert_eq!(to_jamo("가 !"), vec![0x1100, 0x1161]);
    }

    #[test]
    fn 같은_문구는_1() {
        assert_eq!(similarity("컴퓨터야", "컴퓨터야"), 1.0);
    }

    #[test]
    fn 문장_안의_문구를_찾는다() {
        assert_eq!(similarity("어 컴퓨터야 오늘", "컴퓨터야"), 1.0);
    }

    #[test]
    fn 비슷하게_적힌_문구도_잡는다() {
        assert!(similarity("컴퓨타야", "컴퓨터야") >= 0.75);
    }

    #[test]
    fn 다른_말은_낮다() {
        assert!(similarity("오늘 날씨 어때", "컴퓨터야") < 0.5);
        assert_eq!(similarity("", "컴퓨터야"), 0.0);
    }
}
