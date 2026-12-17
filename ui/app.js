// 앱 창 동작 — 명령을 부르고 chat-event 스트림을 받아 대화에 쌓는다
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
const log = $("log");
let current = null; // 답을 받는 중인 말풍선
let lastQuestionId = null;

function add(kind, html) {
  const div = document.createElement("div");
  div.className = "msg " + kind;
  div.innerHTML = html;
  log.appendChild(div);
  log.scrollTop = log.scrollHeight;
  return div;
}

function targetValue() {
  const v = $("target").value;
  return v === "auto" || v === "new" ? v : { id: v };
}

async function refreshConversations() {
  try {
    const list = await invoke("list_conversations");
    const sel = $("target");
    const keep = sel.value;
    sel.querySelectorAll("option.conv").forEach((o) => o.remove());
    for (const c of list) {
      const o = document.createElement("option");
      o.className = "conv";
      o.value = c.id;
      o.textContent = c.title;
      sel.appendChild(o);
    }
    sel.value = keep;
    if (!sel.value) sel.value = "auto";
  } catch (e) {
    console.warn("대화 목록 실패", e);
  }
}

function startAnswer(question) {
  add("user", escapeHtml(question));
  current = { div: add("bot pending", ""), text: "" };
}

async function send(question) {
  startAnswer(question);
  try {
    await invoke("ask", { question, target: targetValue() });
  } catch (e) {
    failCurrent(e);
  }
}

function failCurrent(e) {
  if (!current) current = { div: add("bot", ""), text: "" };
  current.div.className = "msg error";
  current.div.textContent = "오류: " + e;
  current = null;
}

listen("chat-event", ({ payload: ev }) => {
  if (!current) current = { div: add("bot pending", ""), text: "" };
  switch (ev.kind) {
    case "route":
      add("meta", escapeHtml(ev.created ? "새 대화" : `${ev.title} 대화`) + ` · ${ev.reason}`);
      log.appendChild(current.div); // 안내 아래로 답 말풍선을 옮긴다
      break;
    case "text_reset":
      current.text = "";
      break;
    case "text_delta":
      current.text += ev.delta;
      current.div.innerHTML = renderMarkdown(current.text);
      log.scrollTop = log.scrollHeight;
      break;
    case "done": {
      current.div.classList.remove("pending");
      if (ev.status === "incomplete") add("meta", "자료를 다 모으지 못한 답이에요");
      lastQuestionId = ev.question_id;
      const meta = add("meta", "");
      const btn = document.createElement("button");
      btn.className = "link";
      btn.textContent = "새 대화로 다시 묻기";
      btn.onclick = async () => {
        btn.disabled = true;
        current = { div: add("bot pending", ""), text: "" };
        try {
          await invoke("move_to_new", { questionId: lastQuestionId });
        } catch (e) {
          failCurrent(e);
        }
      };
      meta.appendChild(btn);
      current = null;
      refreshConversations();
      break;
    }
    case "error":
      failCurrent(ev.message);
      break;
  }
});

listen("voice-question", ({ payload }) => startAnswer(payload));

const stateNames = { idle: "호출 대기", listening: "듣는 중", transcribing: "알아듣는 중" };
listen("voice-state", ({ payload }) => {
  const b = $("voice-state");
  b.textContent = stateNames[payload] || payload;
  b.className = "badge " + payload;
});

$("ask-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const q = $("question").value.trim();
  if (!q) return;
  $("question").value = "";
  send(q);
});

$("on-top").addEventListener("change", (e) => invoke("set_on_top", { on: e.target.checked }));

(async () => {
  const st = await invoke("app_status");
  if (st.config_error) {
    $("notice").hidden = false;
    $("notice").textContent = "설정 오류: " + st.config_error;
    return;
  }
  if (!st.voice) $("voice-state").textContent = "음성 기능 없이 빌드됨";
  refreshConversations();
})();
