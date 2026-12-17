// 짧게 읽어 주기 — tts 크레이트로 윈도우 음성을 쓴다. 답 전체가 아니라 안내 한 줄만 읽는다
use crate::chat_api::StreamEvent;
use std::sync::mpsc;

/// 읽을 글을 전용 스레드로 넘긴다(Tts는 만든 스레드에서만 쓴다).
#[derive(Clone)]
pub struct Speaker {
    tx: Option<mpsc::Sender<String>>,
}

impl Speaker {
    pub fn new(enabled: bool) -> Self {
        if !enabled {
            return Self { tx: None };
        }
        let (tx, rx) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let mut tts = match tts::Tts::default() {
                Ok(t) => t,
                Err(e) => return eprintln!("음성 출력을 못 켰어요: {e}"),
            };
            for text in rx {
                if let Err(e) = tts.speak(text, true) {
                    eprintln!("읽기 실패: {e}");
                }
            }
        });
        Self { tx: Some(tx) }
    }

    pub fn say(&self, text: &str) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(text.to_string());
        }
    }
}

/// 스트림 이벤트 중 소리로 알려 줄 것만 한 줄로 바꾼다
pub fn announcement(ev: &StreamEvent) -> Option<String> {
    match ev {
        StreamEvent::Route { created: true, .. } => Some("새 대화에서 물어볼게요".into()),
        StreamEvent::Route { title, .. } if !title.is_empty() => Some(format!("{title} 대화에서 물어볼게요")),
        StreamEvent::Done { status, .. } if status == "incomplete" => {
            Some("자료를 다 모으지 못했어요. 창을 보세요".into())
        }
        StreamEvent::Done { .. } => Some("답이 왔어요. 창을 보세요".into()),
        StreamEvent::Error { .. } => Some("답을 받지 못했어요".into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 고른_대화를_말한다() {
        let ev = StreamEvent::Route {
            conversation_id: "c".into(),
            title: "선박 빌드".into(),
            created: false,
            reason: "named".into(),
            confidence: 1.0,
        };
        assert_eq!(announcement(&ev).as_deref(), Some("선박 빌드 대화에서 물어볼게요"));
        assert_eq!(announcement(&StreamEvent::TextDelta { delta: "x".into() }), None);
    }
}
