// LAN server for QuestLens mobile/iPad companion (silent push, 10-shot history, 2-way AI Q&A, optional token protection).
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{IpAddr, TcpListener, TcpStream, UdpSocket},
    sync::{Arc, LazyLock, Mutex, MutexGuard},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;

const PAGE: &str = include_str!("../../dist/mobile.html");
const MAX_HISTORY: usize = 10;
const MAX_BODY: usize = 16384;

#[derive(Clone, Default)]
struct ShotState {
    image: String,
    game: String,
    area: String,
    topic: String,
    answer: String,
    chat: Vec<(String, String)>,
    manual: bool,
    region: Option<[f64; 4]>,
    time: u128,
    working: bool,
    ai_error: String,
    items: Option<Value>,
    failed: bool,
}

#[derive(Default)]
struct State {
    base_url: String,
    token: String,
    require_token: bool,
    key: String,
    latest: Option<Arc<String>>,
    shots: Vec<ShotState>,
    selected: usize,
    version: u64,
    listener: Option<Arc<TcpListener>>,
    app: Option<AppHandle>,
}

impl State {
    fn public_url(&self) -> String {
        if self.base_url.is_empty() {
            return String::new();
        }
        if self.require_token && !self.token.is_empty() {
            format!("{}/{}", self.base_url, self.token)
        } else {
            self.base_url.clone()
        }
    }

    fn current_shot(&self) -> Option<&ShotState> {
        self.shots.get(self.selected).or_else(|| self.shots.first())
    }

    fn current_shot_mut(&mut self) -> Option<&mut ShotState> {
        let idx = if self.selected < self.shots.len() {
            self.selected
        } else {
            0
        };
        self.shots.get_mut(idx)
    }

    fn push_shot(&mut self, shot: ShotState) {
        self.shots.insert(0, shot);
        if self.shots.len() > MAX_HISTORY {
            self.shots.truncate(MAX_HISTORY);
        }
        self.selected = 0;
    }
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn lock_state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn attach(app: AppHandle) {
    let mut g = lock_state();
    g.app = Some(app);
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn clean_answer(raw: &str) -> String {
    let cleaned = raw
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.to_ascii_uppercase().starts_with("TARGET:")
                && !trimmed.to_ascii_uppercase().starts_with("KIND:")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
    if cleaned.is_empty() {
        raw.trim().to_string()
    } else {
        cleaned
    }
}

fn extract_tag(raw: &str, prefix: &str) -> Option<String> {
    for line in raw.lines() {
        let stripped = line.replace(['*', '`', '#'], "");
        let trimmed = stripped.trim();
        if trimmed.len() > prefix.len()
            && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix)
        {
            let val = trimmed[prefix.len()..].trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn sync_latest(g: &mut State) {
    let Some(shot) = g.current_shot().cloned() else {
        g.latest = None;
        return;
    };
    g.version += 1;
    let chat_json: Vec<Value> = shot
        .chat
        .iter()
        .map(|(role, text)| json!({"role": role, "text": text}))
        .collect();
    let history_json: Vec<Value> = g
        .shots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let label = if !s.area.is_empty() {
                s.area.clone()
            } else if !s.game.is_empty() {
                s.game.clone()
            } else {
                format!("Ảnh #{}", g.shots.len() - i)
            };
            json!({
                "index": i,
                "time": s.time,
                "label": label,
                "hasAnswer": !s.answer.is_empty() || !s.chat.is_empty(),
            })
        })
        .collect();
    let mut payload = json!({
        "version": g.version.to_string(),
        "index": g.selected,
        "history": history_json,
        "image": shot.image,
        "game": shot.game,
        "area": shot.area,
        "topic": if shot.topic.is_empty() { "Tự nhận diện" } else { &shot.topic },
        "answer": shot.answer,
        "chat": chat_json,
        "manual": shot.manual,
        "time": shot.time,
        "working": shot.working,
        "aiError": shot.ai_error,
        "failed": shot.failed,
        "missing": g.key.is_empty(),
    });
    if let Some(items) = shot.items {
        payload["items"] = items;
    }
    g.latest = Some(Arc::new(payload.to_string()));
}

fn spawn_mobile_ai(
    app: AppHandle,
    expected_time: u128,
    image: String,
    game: String,
    area: String,
    topic: String,
    question: String,
    user_label: Option<String>,
    history: Vec<(String, String)>,
) {
    tauri::async_runtime::spawn(async move {
        let res = crate::ai::ask_from_mobile(
            app,
            image,
            game,
            area,
            topic,
            question,
            history,
        )
        .await;
        let mut g = lock_state();
        let Some(shot) = g.shots.iter_mut().find(|s| s.time == expected_time) else {
            return;
        };
        shot.working = false;
        match res {
            Ok(raw) => {
                let cleaned = clean_answer(&raw);
                if let Some(target) = extract_tag(&raw, "TARGET:") {
                    let lower = target.to_ascii_lowercase();
                    if !lower.contains("http")
                        && !lower.contains("unknown")
                        && !lower.contains("none")
                        && !lower.contains("không rõ")
                        && !lower.contains("chưa rõ")
                        && shot.area.is_empty()
                    {
                        shot.area = target;
                    }
                }
                if let Some(kind) = extract_tag(&raw, "KIND:") {
                    if matches!(
                        kind.as_str(),
                        "Rương"
                            | "Hang động"
                            | "Nhiệm vụ"
                            | "Câu đố"
                            | "Đường đi"
                            | "Vật phẩm"
                            | "Boss"
                    ) && (shot.topic.is_empty() || shot.topic == "Tự nhận diện")
                    {
                        shot.topic = kind;
                    }
                }
                if let Some(u) = user_label {
                    if shot.chat.last().map(|(r, t)| (r.as_str(), t.as_str()))
                        != Some(("user", u.as_str()))
                    {
                        shot.chat.push(("user".into(), u));
                    }
                }
                shot.chat.push(("assistant".into(), cleaned.clone()));
                shot.answer = cleaned;
                shot.ai_error.clear();
            }
            Err(e) => {
                shot.ai_error = e;
            }
        }
        sync_latest(&mut g);
    });
}

pub fn publish_capture(
    app: &AppHandle,
    image_b64: String,
    game: String,
    manual: bool,
    region: [f64; 4],
    auto_translate: bool,
) {
    let time = now_ms();
    {
        let mut g = lock_state();
        let _ = start(&mut g, "");
        g.push_shot(ShotState {
            image: image_b64.clone(),
            game: game.clone(),
            area: String::new(),
            topic: "Tự nhận diện".into(),
            answer: String::new(),
            chat: vec![],
            manual,
            region: Some(region),
            time,
            working: auto_translate,
            ai_error: String::new(),
            items: None,
            failed: false,
        });
        sync_latest(&mut g);
    }
    if auto_translate {
        spawn_mobile_ai(
            app.clone(),
            time,
            image_b64,
            game,
            String::new(),
            "Tự nhận diện".into(),
            "Dịch toàn bộ chữ, hội thoại hoặc mô tả nhiệm vụ trong ảnh sang tiếng Việt tự nhiên, ngắn gọn. Giữ nguyên tên riêng địa danh hoặc nhân vật.".into(),
            Some("Dịch sang tiếng Việt".into()),
            vec![],
        );
    }
}

fn reply(s: &mut TcpStream, status: &str, kind: &str, data: &str) {
    let _ = write!(
        s,
        "HTTP/1.1 {status}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        data.len(),
        data
    );
}

fn handle(mut s: TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(8)));
    let mut buf = [0u8; 24576];
    let mut n = 0;
    let mut header_end = None;
    let mut content_len = 0usize;
    while n < buf.len() {
        match s.read(&mut buf[n..]) {
            Ok(0) | Err(_) => {
                if header_end.is_some() {
                    break;
                }
                return;
            }
            Ok(k) => n += k,
        }
        if header_end.is_none() {
            if let Some(pos) = buf[..n].windows(4).position(|x| x == b"\r\n\r\n") {
                let end = pos + 4;
                header_end = Some(end);
                let head = String::from_utf8_lossy(&buf[..end]);
                content_len = head
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse::<usize>().ok())
                            .flatten()
                    })
                    .unwrap_or(0)
                    .min(MAX_BODY);
                if n >= end + content_len {
                    break;
                }
            }
        } else if let Some(end) = header_end {
            if n >= end + content_len {
                break;
            }
        }
    }
    let Some(end) = header_end else { return };
    let head = String::from_utf8_lossy(&buf[..end]);
    let mut fields = head.split_ascii_whitespace();
    let method = fields.next().unwrap_or("");
    let raw_path = fields.next().unwrap_or("");
    let (clean_path, query) = raw_path.split_once('?').unwrap_or((raw_path, ""));
    let (active, token, require_token, version, data, app) = {
        let g = lock_state();
        (
            g.listener.is_some(),
            g.token.clone(),
            g.require_token,
            g.version,
            g.latest.clone(),
            g.app.clone(),
        )
    };
    if !active {
        return reply(&mut s, "404 Not Found", "text/plain", "");
    }

    let allow_open = !require_token || token.is_empty();
    let token_prefix = if token.is_empty() {
        String::new()
    } else {
        format!("/{token}")
    };

    if method == "POST" {
        let is_token_action =
            !token_prefix.is_empty() && clean_path == format!("{token_prefix}/action");
        let is_open_action = clean_path == "/action";
        if !is_token_action && !(allow_open && is_open_action) {
            let status = if is_open_action && !allow_open {
                "403 Forbidden"
            } else {
                "404 Not Found"
            };
            return reply(&mut s, status, "text/plain", "");
        }
        let body_end = (end + content_len).min(n);
        let Ok(payload) = serde_json::from_slice::<Value>(&buf[end..body_end]) else {
            return reply(
                &mut s,
                "400 Bad Request",
                "application/json",
                r#"{"error":"Dữ liệu không hợp lệ"}"#,
            );
        };
        let cmd = payload["cmd"].as_str().unwrap_or("");
        if cmd == "select" {
            let Some(idx) = payload["index"].as_u64().map(|v| v as usize) else {
                return reply(
                    &mut s,
                    "400 Bad Request",
                    "application/json",
                    r#"{"error":"Chỉ mục lịch sử không hợp lệ"}"#,
                );
            };
            let mut g = lock_state();
            if idx >= g.shots.len() {
                return reply(
                    &mut s,
                    "404 Not Found",
                    "application/json",
                    r#"{"error":"Ảnh không còn trong lịch sử"}"#,
                );
            }
            g.selected = idx;
            sync_latest(&mut g);
            return reply(&mut s, "200 OK", "application/json", r#"{"ok":true}"#);
        }
        let Some(app) = app else {
            return reply(
                &mut s,
                "503 Service Unavailable",
                "application/json",
                r#"{"error":"Ứng dụng PC chưa sẵn sàng"}"#,
            );
        };
        match cmd {
            "quick" | "translate" => match crate::lens::trigger(&app, cmd) {
                Ok(()) => {
                    return reply(&mut s, "200 OK", "application/json", r#"{"ok":true}"#);
                }
                Err(e) => {
                    return reply(
                        &mut s,
                        "409 Conflict",
                        "application/json",
                        &json!({"error": e}).to_string(),
                    );
                }
            },
            "pin" | "pin_subtitle" => {
                let region = {
                    let g = lock_state();
                    g.current_shot().and_then(|sh| sh.region)
                };
                let Some(r) = region else {
                    return reply(
                        &mut s,
                        "409 Conflict",
                        "application/json",
                        r#"{"error":"Chưa có vùng chụp để ghim."}"#,
                    );
                };
                match crate::lens::save_region(&app, cmd == "pin_subtitle", r) {
                    Ok(()) => {
                        return reply(&mut s, "200 OK", "application/json", r#"{"ok":true}"#);
                    }
                    Err(e) => {
                        return reply(
                            &mut s,
                            "400 Bad Request",
                            "application/json",
                            &json!({"error": e}).to_string(),
                        );
                    }
                }
            }
            "translate_current" | "analyze" | "ask" => {
                let req_game = payload["game"].as_str().unwrap_or("").trim().to_string();
                let req_area = payload["area"].as_str().unwrap_or("").trim().to_string();
                let req_topic = payload["topic"].as_str().unwrap_or("").trim().to_string();
                let req_q = payload["question"].as_str().unwrap_or("").trim().to_string();
                if cmd == "ask" && (req_q.is_empty() || req_q.chars().count() > 500) {
                    return reply(
                        &mut s,
                        "400 Bad Request",
                        "application/json",
                        r#"{"error":"Câu hỏi không hợp lệ"}"#,
                    );
                }
                let job = {
                    let mut g = lock_state();
                    let Some(shot) = g.current_shot_mut() else {
                        return reply(
                            &mut s,
                            "409 Conflict",
                            "application/json",
                            r#"{"error":"Chưa có ảnh nào. Hãy chụp màn hình game trước."}"#,
                        );
                    };
                    if !req_game.is_empty() {
                        shot.game = req_game.clone();
                    }
                    if !req_area.is_empty() {
                        shot.area = req_area.clone();
                    }
                    if !req_topic.is_empty() {
                        shot.topic = req_topic.clone();
                    }
                    let (question, label) = match cmd {
                        "translate_current" => (
                            "Dịch toàn bộ chữ, hội thoại hoặc mô tả nhiệm vụ trong ảnh sang tiếng Việt tự nhiên, ngắn gọn. Giữ nguyên tên riêng địa danh hoặc nhân vật.".to_string(),
                            Some("Dịch sang tiếng Việt".to_string()),
                        ),
                        "analyze" => (
                            "Phân tích ảnh và hướng dẫn chi tiết mục tiêu trong ảnh.".to_string(),
                            Some("Phân tích ảnh".to_string()),
                        ),
                        _ => (req_q.clone(), Some(req_q.clone())),
                    };
                    let history = shot.chat.clone();
                    if let Some(ref u) = label {
                        shot.chat.push(("user".into(), u.clone()));
                    }
                    shot.working = true;
                    shot.ai_error.clear();
                    let data = (
                        shot.time,
                        shot.image.clone(),
                        shot.game.clone(),
                        shot.area.clone(),
                        shot.topic.clone(),
                        question,
                        label,
                        history,
                    );
                    sync_latest(&mut g);
                    data
                };
                spawn_mobile_ai(app, job.0, job.1, job.2, job.3, job.4, job.5, job.6, job.7);
                return reply(&mut s, "200 OK", "application/json", r#"{"ok":true}"#);
            }
            _ => {
                return reply(
                    &mut s,
                    "400 Bad Request",
                    "application/json",
                    r#"{"error":"Lệnh không hỗ trợ"}"#,
                );
            }
        }
    }

    if method != "GET" && method != "HEAD" {
        return reply(&mut s, "405 Method Not Allowed", "text/plain", "");
    }

    if clean_path == "/favicon.ico" {
        return reply(&mut s, "204 No Content", "text/plain", "");
    }
    let is_open_root = clean_path == "/" || clean_path == "/index.html";
    let is_token_root = !token_prefix.is_empty()
        && (clean_path == token_prefix || clean_path == format!("{token_prefix}/"));
    if is_token_root || (allow_open && is_open_root) {
        return reply(
            &mut s,
            "200 OK",
            "text/html",
            if method == "HEAD" { "" } else { PAGE },
        );
    }
    if is_open_root && !allow_open {
        return reply(
            &mut s,
            "403 Forbidden",
            "text/plain",
            "Liên kết này cần mã truy cập riêng. Hãy quét lại mã QR trên QuestLens PC.",
        );
    }
    let is_open_latest = clean_path == "/latest";
    let is_token_latest =
        !token_prefix.is_empty() && clean_path == format!("{token_prefix}/latest");
    if is_token_latest || (allow_open && is_open_latest) {
        let v = query
            .split('&')
            .find_map(|p| p.strip_prefix("v="))
            .unwrap_or("");
        if v == version.to_string() || (v == "empty" && data.is_none()) {
            return reply(&mut s, "204 No Content", "application/json", "");
        }
        let body = if method == "HEAD" {
            ""
        } else {
            data.as_ref().map(|d| d.as_str()).unwrap_or("null")
        };
        return reply(&mut s, "200 OK", "application/json", body);
    }
    if is_open_latest && !allow_open {
        return reply(&mut s, "403 Forbidden", "text/plain", "");
    }
    reply(&mut s, "404 Not Found", "text/plain", "")
}

fn start(g: &mut State, t: &str) -> Result<(), String> {
    if !t.is_empty() {
        g.token = t.into();
    }
    if g.listener.is_some() {
        return Ok(());
    }
    let ip = (|| -> std::io::Result<_> {
        let s = UdpSocket::bind("0.0.0.0:0")?;
        s.connect("192.0.2.1:80")?;
        Ok(s.local_addr()?.ip())
    })()
    .map_err(|_| "Chưa kết nối mạng nội bộ")?;
    if !matches!(ip, IpAddr::V4(v) if v.is_private()) {
        return Err("Cần mạng riêng IPv4".into());
    }
    let l = Arc::new(TcpListener::bind(("0.0.0.0", 41783)).map_err(|e| e.to_string())?);
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    g.base_url = format!("http://{ip}:41783");
    g.listener = Some(l.clone());
    let weak = Arc::downgrade(&l);
    thread::spawn(move || {
        let mut jobs: Vec<thread::JoinHandle<()>> = vec![];
        loop {
            jobs.retain(|j| !j.is_finished());
            let Some(server) = weak.upgrade() else { break };
            if jobs.len() < 8 {
                if let Ok((s, addr)) = server.accept() {
                    if matches!(addr.ip(), IpAddr::V4(v) if v.is_private() || v.is_loopback() || v.is_link_local()) {
                        jobs.push(thread::spawn(move || handle(s)))
                    }
                    continue;
                }
            }
            drop(server);
            thread::sleep(Duration::from_millis(60));
        }
    });
    Ok(())
}

pub fn autostart() {
    let mut g = lock_state();
    let _ = start(&mut g, "");
}

pub fn command(encoded: &str) -> Result<String, String> {
    let mut d: Value =
        serde_json::from_slice(&STANDARD.decode(encoded).map_err(|_| "Dữ liệu web lỗi")?)
            .map_err(|_| "Lệnh web lỗi")?;
    let mut g = lock_state();
    let t = d["token"].as_str().unwrap_or("");
    match d["cmd"].as_str().unwrap_or("") {
        "status" => {}
        "start" => start(&mut g, t)?,
        "protect" => {
            let enabled = d["enabled"].as_bool().unwrap_or(false);
            if !t.is_empty() {
                g.token = t.into();
            }
            g.require_token = enabled && !g.token.is_empty();
        }
        "stop" => {
            g.listener = None;
            g.token.clear();
            g.require_token = false;
            g.base_url.clear();
            g.latest = None;
            g.shots.clear();
            g.selected = 0;
        }
        "publish" => {
            start(&mut g, t)?;
            let data = d["data"].take();
            if !data.is_object() || !data["image"].is_string() {
                return Err("Thiếu ảnh".into());
            }
            let shot = ShotState {
                image: data["image"].as_str().unwrap_or("").to_string(),
                game: data["game"].as_str().unwrap_or("").to_string(),
                area: data["area"].as_str().unwrap_or("").to_string(),
                topic: data["topic"].as_str().unwrap_or("Tự nhận diện").to_string(),
                answer: data["answer"].as_str().unwrap_or("").to_string(),
                chat: vec![],
                manual: false,
                region: None,
                time: data["time"].as_u64().map(u128::from).unwrap_or_else(now_ms),
                working: data["working"].as_bool().unwrap_or(false),
                ai_error: String::new(),
                items: data.get("items").cloned(),
                failed: data["failed"].as_bool().unwrap_or(false),
            };
            g.push_shot(shot);
            sync_latest(&mut g);
        }
        "api" => g.key = d["api"].as_str().unwrap_or("").trim().to_owned(),
        "lookup" => {
            if g.key.is_empty() {
                return Ok(json!({"missing":true}).to_string());
            }
            let query = d["query"].as_str().unwrap_or("").to_string();
            if query.is_empty() || query.len() > 1024 {
                return Err("Từ khóa không hợp lệ".into());
            }
            let key = g.key.clone();
            drop(g);
            return Ok(
                crate::ai::youtube_search_blocking(&query, &key)
                    .ok()
                    .filter(|v| v["items"].is_array())
                    .map(|v| json!({"items":v["items"]}))
                    .unwrap_or_else(|| json!({"failed":true}))
                    .to_string(),
            );
        }
        _ => return Err("Lệnh web không hợp lệ".into()),
    }
    Ok(json!({"url":g.public_url(),"api":!g.key.is_empty(),"protected":g.require_token}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn send_raw(req: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        client.write_all(req.as_bytes()).unwrap();
        handle(listener.accept().unwrap().0);
        let mut out = String::new();
        client.read_to_string(&mut out).unwrap();
        out
    }
    fn get(path: &str) -> String {
        send_raw(&format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n"))
    }
    #[test]
    fn share_and_revoke() {
        let t = "0123456789abcdef0123456789abcdef";
        let call = |data: Value| command(&STANDARD.encode(data.to_string())).unwrap();
        assert!(command("bad!").is_err());
        {
            let mut s = lock_state();
            s.token = t.into();
            s.base_url = "http://127.0.0.1:41783".into();
            s.require_token = false;
            s.shots.clear();
            s.selected = 0;
            s.listener = Some(Arc::new(TcpListener::bind("127.0.0.1:0").unwrap()));
        }
        assert!(get("/wrong").contains("404 Not Found"));
        assert!(get("/").contains("QuestLens"));
        assert!(get(&format!("/{t}")).contains("QuestLens"));
        assert!(!call(json!({"cmd":"api","api":"mock-key"})).contains("mock-key"));
        call(json!({"cmd":"publish","token":t,"data":{"image":"img1","area":"Everfrost","time":1001}}));
        call(json!({"cmd":"publish","token":t,"data":{"image":"img2","area":"Frostclaw Cave","time":1002}}));
        let data = get("/latest?v=");
        assert!(data.contains("Frostclaw Cave") && data.contains("Everfrost") && !data.contains("mock-key"));
        // Switch back to older shot via history select
        let sel = send_raw(
            "POST /action HTTP/1.1\r\nHost: localhost\r\nContent-Length: 27\r\n\r\n{\"cmd\":\"select\",\"index\":1}",
        );
        assert!(sel.contains("200 OK"));
        let older = get("/latest?v=");
        assert!(older.contains("\"area\":\"Everfrost\""));
        // Enable token protection
        let prot = call(json!({"cmd":"protect","enabled":true,"token":t}));
        assert!(prot.contains(t) && prot.contains("\"protected\":true"));
        assert!(get("/").contains("403 Forbidden"));
        assert!(get("/latest?v=").contains("403 Forbidden"));
        assert!(get(&format!("/{t}")).contains("QuestLens"));
        assert!(get(&format!("/{t}/latest?v=")).contains("Everfrost"));
        call(json!({"cmd":"stop"}));
        assert!(get("/").contains("404 Not Found"));
        assert!(get(&format!("/{t}")).contains("404 Not Found"));
    }
}
