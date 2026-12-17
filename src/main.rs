// 앱 시작점 — Tauri 창을 띄우고 질문 명령과 음성 루프를 chat.ai 스트림에 잇는다
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// 음성 기능을 끈 빌드에서는 녹음·인식 코드를 안 쓴다
#![cfg_attr(not(feature = "voice"), allow(dead_code, unused_imports))]

mod audio;
mod chat_api;
mod config;
#[cfg(feature = "voice")]
mod pipeline;
mod recorder;
mod speech;
mod stt;
mod wake;

use chat_api::{ChatClient, Conversation, StreamEvent, Target};
use serde::Serialize;
use speech::Speaker;
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    client: Option<ChatClient>,
    config_error: Option<String>,
    speaker: Speaker,
}

#[derive(Serialize)]
struct Status {
    config_error: Option<String>,
    voice: bool,
}

fn client<'a>(state: &'a State<AppState>) -> Result<&'a ChatClient, String> {
    state.client.as_ref().ok_or_else(|| state.config_error.clone().unwrap_or_default())
}

/// 질문을 보내고 스트림 이벤트를 창("chat-event")과 스피커에 나눈다.
/// 음성으로 온 질문(via = "voice")만 소리로 알린다.
async fn run_ask(app: &AppHandle, question: String, target: Target, via: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    let client = client(&state)?.clone();
    let speaker = state.speaker.clone();
    let voice = via == "voice";
    client
        .ask(&question, &target, via, |ev: StreamEvent| {
            if voice {
                if let Some(line) = speech::announcement(&ev) {
                    speaker.say(&line);
                }
            }
            let _ = app.emit("chat-event", &ev);
        })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn app_status(state: State<AppState>) -> Status {
    Status { config_error: state.config_error.clone(), voice: cfg!(feature = "voice") }
}

#[tauri::command]
async fn ask(app: AppHandle, question: String, target: Option<Target>) -> Result<(), String> {
    run_ask(&app, question, target.unwrap_or_default(), "web").await
}

#[tauri::command]
async fn list_conversations(state: State<'_, AppState>) -> Result<Vec<Conversation>, String> {
    client(&state)?.conversations().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_messages(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    client(&state)?.messages(&id).await.map_err(|e| e.to_string())
}

/// 방금 질문을 새 대화로 옮겨 다시 답하기
#[tauri::command]
async fn move_to_new(app: AppHandle, question_id: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let client = client(&state)?.clone();
    client
        .move_to_new(&question_id, |ev| {
            let _ = app.emit("chat-event", &ev);
        })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_on_top(window: tauri::WebviewWindow, on: bool) -> Result<(), String> {
    window.set_always_on_top(on).map_err(|e| e.to_string())
}

#[cfg(feature = "voice")]
fn start_voice(app: AppHandle, cfg: config::Config) {
    std::thread::spawn(move || {
        let state_app = app.clone();
        let result = pipeline::run(
            cfg,
            move |s| {
                let _ = state_app.emit("voice-state", s.as_str());
            },
            move |question| {
                let _ = app.emit("voice-question", &question);
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = run_ask(&app, question, Target::Auto, "voice").await {
                        let _ = app.emit("chat-event", StreamEvent::Error { message: e });
                    }
                });
            },
        );
        if let Err(e) = result {
            eprintln!("음성 루프를 멈췄어요: {e:#}");
        }
    });
}

fn main() {
    let (cfg, config_error) = match config::Config::load() {
        Ok(c) => (Some(c), None),
        Err(e) => (None, Some(format!("{e:#}"))),
    };
    let client = cfg.as_ref().and_then(|c| ChatClient::new(&c.server).ok());
    let speaker = Speaker::new(cfg.as_ref().map(|c| c.speech.enabled).unwrap_or(false));

    tauri::Builder::default()
        .manage(AppState { client, config_error, speaker })
        .setup(move |_app| {
            #[cfg(feature = "voice")]
            if let Some(cfg) = cfg {
                start_voice(_app.handle().clone(), cfg);
            }
            #[cfg(not(feature = "voice"))]
            let _ = cfg;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_status,
            ask,
            list_conversations,
            get_messages,
            move_to_new,
            set_on_top
        ])
        .run(tauri::generate_context!())
        .expect("앱을 띄우지 못했어요");
}
