// config.toml을 읽어 서버 주소·API 키·호출 문구·모델 경로 설정을 담는다
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// 설정 파일 위치를 알려 주는 환경 변수. 없으면 현재 폴더의 `config.toml`.
pub const CONFIG_ENV: &str = "DHO_ASSISTANT_CONFIG";

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    #[serde(default)]
    pub wake: WakeConfig,
    #[serde(default)]
    pub recorder: RecorderConfig,
    #[serde(default)]
    pub stt: SttConfig,
    #[serde(default)]
    pub speech: SpeechConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    /// 예: `https://example.com` (뒤에 `/chat/api/...`가 붙는다)
    pub base_url: String,
    /// 웹앱에서 쓰임새 "챗봇"으로 발급한 키
    pub api_key: String,
    /// 스트림 전체 제한 시간(초)
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WakeConfig {
    pub phrase: String,
    /// Vosk 한국어 소형 모델 폴더
    pub vosk_model: PathBuf,
    /// 자모 단위 유사도가 이 값 이상이면 호출로 본다(0~1)
    pub threshold: f32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RecorderConfig {
    /// 이만큼 조용하면 말이 끝난 걸로 본다
    pub silence_ms: u32,
    /// 호출 뒤 말을 시작하지 않으면 포기하는 시간
    pub start_timeout_ms: u32,
    /// 질문 최대 길이
    pub max_ms: u32,
    /// 소음 바닥의 몇 배를 말소리로 볼지
    pub speech_ratio: f32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SttConfig {
    /// whisper ggml 모델 파일(large-v3-turbo 권장)
    pub whisper_model: PathBuf,
    pub language: String,
    pub use_gpu: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SpeechConfig {
    pub enabled: bool,
}

fn default_timeout() -> u64 {
    90
}

impl Default for WakeConfig {
    fn default() -> Self {
        Self {
            phrase: "컴퓨터야".into(),
            vosk_model: "models/vosk-model-small-ko-0.22".into(),
            threshold: 0.75,
        }
    }
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self { silence_ms: 1000, start_timeout_ms: 5000, max_ms: 15000, speech_ratio: 3.0 }
    }
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            whisper_model: "models/ggml-large-v3-turbo.bin".into(),
            language: "ko".into(),
            use_gpu: true,
        }
    }
}

impl Default for SpeechConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let mut cfg: Config = toml::from_str(text).context("config.toml 형식이 잘못됐어요")?;
        cfg.server.base_url = cfg.server.base_url.trim_end_matches('/').to_string();
        if cfg.server.base_url.is_empty() {
            bail!("server.base_url이 비었어요");
        }
        if cfg.server.api_key.trim().is_empty() {
            bail!("server.api_key가 비었어요");
        }
        Ok(cfg)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("설정 파일을 못 읽었어요: {}", path.display()))?;
        Self::parse(&text)
    }

    pub fn load() -> Result<Self> {
        let path = std::env::var_os(CONFIG_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("config.toml"));
        Self::load_from(&path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 최소_설정은_기본값을_채운다() {
        let cfg = Config::parse(
            "[server]\nbase_url = \"https://x.test/\"\napi_key = \"k\"\n",
        )
        .unwrap();
        assert_eq!(cfg.server.base_url, "https://x.test");
        assert_eq!(cfg.server.timeout_secs, 90);
        assert_eq!(cfg.wake.phrase, "컴퓨터야");
        assert_eq!(cfg.recorder.silence_ms, 1000);
    }

    #[test]
    fn 키가_비면_오류() {
        assert!(Config::parse("[server]\nbase_url = \"https://x.test\"\napi_key = \"\"\n").is_err());
    }

    #[test]
    fn 예시_설정_파일을_읽을_수_있다() {
        let text = include_str!("../config.example.toml");
        Config::parse(text).unwrap();
    }
}
