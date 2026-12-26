// LAN server for QuestLens mobile/iPad companion (read latest share + 2-way remote trigger/follow-up).
use crate::system::{ps, run};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{IpAddr, TcpListener, TcpStream, UdpSocket},
    sync::{Arc, LazyLock, Mutex},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

const PAGE: &str = include_str!("../../dist/mobile.html");

#[derive(Default)]
struct State {
    url: String,
    token: String,
    key: String,
    latest: Option<Arc<String>>,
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
                    return reply(
                        &mut s,
                        "200 OK",
                        "application/json",
                        r#"{"ok":true}"#,
                    );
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
            "ask" => {
                let q = payload["question"].as_str().unwrap_or("").trim();
                if q.is_empty() || q.len() > 500 {
                    return reply(
                        &mut s,
                        "400 Bad Request",
                        "application/json",
                        r#"{"error":"Câu hỏi không hợp lệ"}"#,
                    );
                }
                if let Some(hud) = app.get_webview_window("hud") {
                    let _ = hud.emit("mobile-ask", q);
                    return reply(
                        &mut s,
                        "200 OK",
                        "application/json",
                        r#"{"ok":true}"#,
                    );
                }
                return reply(
                    &mut s,
                    "409 Conflict",
                    "application/json",
                    r#"{"error":"Hãy chụp ảnh trên PC trước rồi hỏi tiếp."}"#,
                );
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
        }
        "publish" => {
            start(&mut g, t)?;
            let mut data = d["data"].take();
            if !data.is_object() || !data["image"].is_string() {
                return Err("Thiếu ảnh".into());
            }
            g.version += 1;
            data["version"] = json!(g.version.to_string());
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
