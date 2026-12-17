// 3단계 질문 인식 — whisper-rs(CUDA)로 한국어를 글로 바꾸고, 조용한 소리를 잘못 적은 문장을 거른다

/// Whisper가 조용하거나 짧은 소리를 이렇게 잘못 적는 일이 있다
const HALLUCINATIONS: &[&str] = &[
    "시청해 주셔서 감사합니다",
    "시청해주셔서 감사합니다",
    "구독과 좋아요",
    "다음 영상에서 만나요",
    "MBC 뉴스",
    "자막 제공",
];

/// 인식 결과를 다듬는다. 쓸 만한 질문이 없으면 None.
pub fn clean_transcript(text: &str) -> Option<String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let core: String = t.chars().filter(|c| c.is_alphanumeric()).collect();
    if core.is_empty() {
        return None;
    }
    let squashed: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    if HALLUCINATIONS.iter().any(|h| squashed.contains(&h.replace(' ', ""))) {
        return None;
    }
    Some(t)
}

#[cfg(feature = "stt")]
pub use engine::Transcriber;

#[cfg(feature = "stt")]
mod engine {
    use super::clean_transcript;
    use crate::config::SttConfig;
    use anyhow::{Context, Result};
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    pub struct Transcriber {
        ctx: WhisperContext,
        language: String,
    }

    impl Transcriber {
        pub fn new(cfg: &SttConfig) -> Result<Self> {
            let mut params = WhisperContextParameters::default();
            params.use_gpu(cfg.use_gpu);
            let ctx = WhisperContext::new_with_params(&cfg.whisper_model, params)
                .with_context(|| format!("whisper 모델을 못 열었어요: {}", cfg.whisper_model.display()))?;
            Ok(Self { ctx, language: cfg.language.clone() })
        }

        /// 16kHz 모노 f32를 글로 바꾼다. 쓸 만한 질문이 없으면 None.
        pub fn transcribe(&self, audio: &[f32]) -> Result<Option<String>> {
            let mut state = self.ctx.create_state()?;
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some(&self.language));
            params.set_no_context(true);
            params.set_single_segment(true);
            params.set_suppress_blank(true);
            params.set_suppress_nst(true);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_special(false);
            params.set_print_timestamps(false);
            state.full(params, audio)?;
            let mut text = String::new();
            for segment in state.as_iter() {
                text.push_str(&segment.to_str_lossy()?);
            }
            Ok(clean_transcript(&text))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 정상_질문은_다듬어_남긴다() {
        assert_eq!(clean_transcript("  대포   재료 알려줘 ").as_deref(), Some("대포 재료 알려줘"));
    }

    #[test]
    fn 환각_문장과_빈_결과는_버린다() {
        assert_eq!(clean_transcript("시청해주셔서 감사합니다."), None);
        assert_eq!(clean_transcript(" ... "), None);
    }
}
