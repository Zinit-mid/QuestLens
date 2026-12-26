// LAN server for QuestLens mobile/iPad companion (silent push + full 2-way AI Q&A without PC overlay).
use crate::system::{ps, run};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{IpAddr, TcpListener, TcpStream, UdpSocket},
    sync::{Arc, LazyLock, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;

const PAGE: &str = include_str!("../../dist/mobile.html");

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
}

#[derive(Default)]
struct State {
    url: String,
    token: String,
    key: String,
    latest: Option<Arc<String>>,
    shot: Option<ShotState>,
    version: u64,
    listener: Option<Arc<TcpListener>>,
    app: Option<AppHandle>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

pub fn attach(app: AppHandle) {
    if let Ok(mut g) = STATE.lock() {
        g.app = Some(app);
    }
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
    let Some(shot) = g.shot.as_ref() else {
        g.latest = None;
        return;
    };
    g.version += 1;
    let chat_json: Vec<Value> = shot
        .chat
        .iter()
        .map(|(role, text)| json!({"role": role, "text": text}))
        .collect();
    let payload = json!({
        "version": g.version.to_string(),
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
        "missing": g.key.is_empty(),
    });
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
        if let Ok(mut g) = STATE.lock() {
            let Some(shot) = g.shot.as_mut() else { return };
            if shot.time != expected_time {
                return;
            }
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
        }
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
    let mut should_translate = false;
    if let Ok(mut g) = STATE.lock() {
        let _ = start(&mut g, "");
        g.shot = Some(ShotState {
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
        });
        sync_latest(&mut g);
        should_translate = auto_translate;
    }
    if should_translate {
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
    let mut buf = [0u8; 8192];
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
                    .min(2048);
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
    let (active, token, version, data, app) = {
        let g = STATE.lock().unwrap();
        (
            g.listener.is_some(),
            g.token.clone(),
            g.version,
            g.latest.clone(),
            g.app.clone(),
        )
    };
    if !active {
        return reply(&mut s, "404 Not Found", "text/plain", "");
    }

    if method == "POST" {
        let is_action = clean_path == "/action"
            || (!token.is_empty() && clean_path == format!("/{token}/action"));
        if !is_action {
            return reply(&mut s, "404 Not Found", "text/plain", "");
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
                    let g = STATE.lock().unwrap();
                    g.shot.as_ref().and_then(|sh| sh.region)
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
                if cmd == "ask" && (req_q.is_empty() || req_q.len() > 500) {
                    return reply(
                        &mut s,
                        "400 Bad Request",
                        "application/json",
                        r#"{"error":"Câu hỏi không hợp lệ"}"#,
                    );
                }
                let job = {
                    let mut g = STATE.lock().unwrap();
                    let Some(shot) = g.shot.as_mut() else {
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
    let is_root = clean_path == "/"
        || clean_path == "/index.html"
        || (!token.is_empty()
            && (clean_path == format!("/{token}") || clean_path == format!("/{token}/")));
    if is_root {
        return reply(
            &mut s,
            "200 OK",
            "text/html",
            if method == "HEAD" { "" } else { PAGE },
        );
    }
    let is_latest = clean_path == "/latest"
        || (!token.is_empty() && clean_path == format!("/{token}/latest"));
    if is_latest {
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
    reply(&mut s, "404 Not Found", "text/plain", "")
}

fn start(g: &mut State, t: &str) -> Result<(), String> {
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
    g.token = t.into();
    g.url = format!("http://{ip}:41783");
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
    if let Ok(mut g) = STATE.lock() {
        let _ = start(&mut g, "");
    }
}

pub fn command(encoded: &str) -> Result<String, String> {
    let mut d: Value =
        serde_json::from_slice(&STANDARD.decode(encoded).map_err(|_| "Dữ liệu web lỗi")?)
            .map_err(|_| "Lệnh web lỗi")?;
    let mut g = STATE.lock().map_err(|_| "Chia sẻ bị gián đoạn")?;
    let t = d["token"].as_str().unwrap_or("");
    match d["cmd"].as_str().unwrap_or("") {
        "status" => {}
        "start" => start(&mut g, t)?,
        "stop" => {
            g.listener = None;
            g.token.clear();
            g.url.clear();
            g.latest = None;
            g.shot = None;
        }
        "publish" => {
            start(&mut g, t)?;
            let mut data = d["data"].take();
            if !data.is_object() || !data["image"].is_string() {
                return Err("Thiếu ảnh".into());
            }
            g.version += 1;
            data["version"] = json!(g.version.to_string());
            g.shot = Some(ShotState {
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
            });
            g.latest = Some(Arc::new(data.to_string()));
        }
        "api" => g.key = d["api"].as_str().unwrap_or("").trim().to_owned(),
        "lookup" => {
            if g.key.is_empty() {
                return Ok(json!({"missing":true}).to_string());
            }
            let query = d["query"].as_str().unwrap_or("");
            if query.is_empty() || query.len() > 1024 {
                return Err("Từ khóa không hợp lệ".into());
            }
            let payload = json!({"q":query,"key":g.key}).to_string();
            drop(g);
            return Ok(
                run(&mut ps(include_str!("../scripts/youtube.ps1"))?, &payload)
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .filter(|v| v["items"].is_array())
                    .map(|v| json!({"items":v["items"]}))
                    .unwrap_or_else(|| json!({"failed":true}))
                    .to_string(),
            );
        }
        _ => return Err("Lệnh web không hợp lệ".into()),
    }
    Ok(json!({"url":g.url,"api":!g.key.is_empty()}).to_string())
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
            let mut s = STATE.lock().unwrap();
            s.token = t.into();
            s.listener = Some(Arc::new(TcpListener::bind("127.0.0.1:0").unwrap()));
        }
        assert!(get("/wrong").contains("404 Not Found"));
        assert!(get("/").contains("QuestLens"));
        assert!(get(&format!("/{t}")).contains("QuestLens"));
        assert!(!call(json!({"cmd":"api","api":"mock-key"})).contains("mock-key"));
        call(json!({"cmd":"publish","token":t,"data":{"image":"img","area":"Everfrost"}}));
        let data = get("/latest?v=");
        assert!(data.contains("Everfrost") && !data.contains("mock-key"));
        assert!(get("/latest?v=1").contains("204 No Content"));
        assert!(get(&format!("/{t}/latest?v=1")).contains("204 No Content"));
        let post_bad = send_raw(
            "POST /action HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert!(post_bad.contains("503 Service Unavailable") || post_bad.contains("400 Bad Request"));
        call(json!({"cmd":"stop"}));
        assert!(get("/").contains("404 Not Found"));
        assert!(get(&format!("/{t}")).contains("404 Not Found"));
    }
}
