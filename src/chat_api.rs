// chat.ai 음성 비서 API(VOICE_API.md) 클라이언트 — 질문 스트림, 대화 목록, 새 대화로 옮기기
use crate::config::ServerConfig;
use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// 앱 창과 음성 루프가 받는 스트림 이벤트
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StreamEvent {
    /// 서버가 고른 대화
    Route { conversation_id: String, title: String, created: bool, reason: String, confidence: f64 },
    /// 새 글 덩어리가 시작됨. 앞 글은 버린다(마지막 답만 보여 준다).
    TextReset,
    TextDelta { delta: String },
    /// 답 저장 완료
    Done { question_id: String, answer_id: String, status: String },
    /// 스트림 중 오류(질문은 남고 답은 저장되지 않음)
    Error { message: String },
}

/// 질문을 보낼 대화
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    Auto,
    New,
    Id(String),
}

impl Target {
    fn as_json(&self) -> Value {
        match self {
            Target::Auto => "auto".into(),
            Target::New => "new".into(),
            Target::Id(id) => id.clone().into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub last_used_at: Option<String>,
    #[serde(default)]
    pub message_count: u32,
}

/// 스트림 시작 전 서버 오류 `{"error":{"code","message"}}`
#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub status: u16,
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}: {}", self.status, self.code, self.message)
    }
}
impl std::error::Error for ApiError {}

#[derive(Clone)]
pub struct ChatClient {
    http: reqwest::Client,
    base: String,
    key: String,
}

impl ChatClient {
    pub fn new(cfg: &ServerConfig) -> Result<Self> {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(cfg.timeout_secs)).build()?;
        Ok(Self { http, base: cfg.base_url.clone(), key: cfg.api_key.clone() })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/chat/api{}", self.base, path)
    }

    pub async fn conversations(&self) -> Result<Vec<Conversation>> {
        #[derive(Deserialize)]
        struct Body {
            conversations: Vec<Conversation>,
        }
        let res = self.http.get(self.url("/conversations")).bearer_auth(&self.key).send().await?;
        let res = check(res).await?;
        Ok(res.json::<Body>().await?.conversations)
    }

    /// 대화 하나의 메시지. 모양이 UIMessage라 창에 그대로 넘긴다.
    pub async fn messages(&self, conversation_id: &str) -> Result<Value> {
        let res = self
            .http
            .get(self.url(&format!("/conversations/{conversation_id}/messages")))
            .bearer_auth(&self.key)
            .send()
            .await?;
        Ok(check(res).await?.json().await?)
    }

    /// 질문하기. `via`는 "voice" 또는 "web".
    pub async fn ask(
        &self,
        question: &str,
        target: &Target,
        via: &str,
        on_event: impl FnMut(StreamEvent),
    ) -> Result<()> {
        let body = serde_json::json!({
            "question": question,
            "conversation": target.as_json(),
            "client_msg_id": uuid::Uuid::new_v4().to_string(),
            "via": via,
        });
        let res = self.http.post(self.url("/ask")).bearer_auth(&self.key).json(&body).send().await?;
        read_stream(check(res).await?, on_event).await
    }

    /// 그 질문(과 바로 뒤 답)을 새 대화로 옮겨 다시 답하기
    pub async fn move_to_new(&self, question_id: &str, on_event: impl FnMut(StreamEvent)) -> Result<()> {
        let res = self
            .http
            .post(self.url(&format!("/ask/{question_id}/move")))
            .bearer_auth(&self.key)
            .send()
            .await?;
        read_stream(check(res).await?, on_event).await
    }
}

async fn check(res: reqwest::Response) -> Result<reqwest::Response> {
    if res.status().is_success() {
        return Ok(res);
    }
    let status = res.status().as_u16();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    let err = &body["error"];
    Err(ApiError {
        status,
        code: err["code"].as_str().unwrap_or("server_error").into(),
        message: err["message"].as_str().unwrap_or("알 수 없는 오류").into(),
    }
    .into())
}

async fn read_stream(res: reqwest::Response, mut on_event: impl FnMut(StreamEvent)) -> Result<()> {
    let mut sse = SseDecoder::default();
    let mut bytes = res.bytes_stream();
    while let Some(chunk) = bytes.next().await {
        for data in sse.push(&chunk?) {
            if data == "[DONE]" {
                return Ok(());
            }
            if let Some(ev) = parse_event(&data) {
                let is_error = matches!(ev, StreamEvent::Error { .. });
                on_event(ev);
                if is_error {
                    return Ok(());
                }
            }
        }
    }
    Err(anyhow!("스트림이 [DONE] 없이 끊겼어요"))
}

/// SSE 바이트를 받아 `data:` 줄의 내용을 꺼낸다. 줄이 덩어리 사이에 잘려도 이어 붙인다.
#[derive(Default)]
pub struct SseDecoder {
    buf: Vec<u8>,
}

impl SseDecoder {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches(['\r', '\n']);
            if let Some(data) = line.strip_prefix("data:") {
                out.push(data.trim_start().to_string());
            }
        }
        out
    }
}

/// UI 메시지 스트림 JSON 한 줄을 앱 이벤트로 바꾼다. 앱이 안 쓰는 종류는 None.
pub fn parse_event(data: &str) -> Option<StreamEvent> {
    let v: Value = serde_json::from_str(data).ok()?;
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    match v["type"].as_str()? {
        "data-route" => {
            let d = &v["data"];
            Some(StreamEvent::Route {
                conversation_id: s(&d["conversation_id"]),
                title: s(&d["title"]),
                created: d["created"].as_bool().unwrap_or(false),
                reason: s(&d["reason"]),
                confidence: d["confidence"].as_f64().unwrap_or(0.0),
            })
        }
        "text-start" => Some(StreamEvent::TextReset),
        "text-delta" => Some(StreamEvent::TextDelta { delta: s(&v["delta"]) }),
        "data-done" => {
            let d = &v["data"];
            Some(StreamEvent::Done {
                question_id: s(&d["question_id"]),
                answer_id: s(&d["answer_id"]),
                status: s(&d["status"]),
            })
        }
        "error" => Some(StreamEvent::Error { message: s(&v["errorText"]) }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 잘린_줄을_이어_붙인다() {
        let mut d = SseDecoder::default();
        assert!(d.push(b"data: {\"type\":\"st").is_empty());
        assert_eq!(d.push(b"art\"}\r\n\r\ndata: [DONE]\n"), vec!["{\"type\":\"start\"}", "[DONE]"]);
    }

    #[test]
    fn 한글이_덩어리_사이에_잘려도_깨지지_않는다() {
        let line = "data: 가나\n".as_bytes();
        let mut d = SseDecoder::default();
        assert!(d.push(&line[..7]).is_empty());
        assert_eq!(d.push(&line[7..]), vec!["가나"]);
    }

    #[test]
    fn 문서의_스트림_순서를_해석한다() {
        let lines = [
            r#"{"type":"start","messageId":"a_1"}"#,
            r#"{"type":"data-route","data":{"conversation_id":"c1","title":"선박 빌드","created":false,"reason":"recent","confidence":1,"candidates":[]},"transient":true}"#,
            r#"{"type":"tool-input-start","toolCallId":"t","toolName":"x"}"#,
            r#"{"type":"text-start","id":"x"}"#,
            r#"{"type":"text-delta","id":"x","delta":"재료는"}"#,
            r#"{"type":"text-end","id":"x"}"#,
            r#"{"type":"data-done","data":{"question_id":"q_1","answer_id":"a_1","status":"complete"},"transient":true}"#,
            r#"{"type":"finish"}"#,
        ];
        let evs: Vec<_> = lines.iter().filter_map(|l| parse_event(l)).collect();
        assert_eq!(
            evs,
            vec![
                StreamEvent::Route {
                    conversation_id: "c1".into(),
                    title: "선박 빌드".into(),
                    created: false,
                    reason: "recent".into(),
                    confidence: 1.0
                },
                StreamEvent::TextReset,
                StreamEvent::TextDelta { delta: "재료는".into() },
                StreamEvent::Done { question_id: "q_1".into(), answer_id: "a_1".into(), status: "complete".into() },
            ]
        );
    }

    #[test]
    fn 오류_이벤트() {
        assert_eq!(
            parse_event(r#"{"type":"error","errorText":"서버 에러가 발생했습니다."}"#),
            Some(StreamEvent::Error { message: "서버 에러가 발생했습니다.".into() })
        );
    }
}
