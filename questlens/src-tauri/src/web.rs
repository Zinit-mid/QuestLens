// User-space Web Unlock module: local HTTP CONNECT proxy (127.0.0.1:41784) with
// DoH (1.1.1.1 / 8.8.8.8) + RFC-compliant TLS ClientHello record fragmentation +
// Windows per-user PAC (AutoConfigURL) so only selected domains go through the proxy.
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    sync::{LazyLock, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tauri::Manager;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};
use windows_sys::Win32::Networking::WinInet::{
    InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
};

const PROXY_PORT: u16 = 41784;
const PAC_URL: &str = "http://127.0.0.1:41784/proxy.pac";
const REG_INET: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

#[derive(Clone)]
struct WebConfig {
    domains: Vec<String>,
    all_sites: bool,
    doh: String,
    split_mode: String,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            domains: vec![],
            all_sites: false,
            doh: "cloudflare".into(),
            split_mode: "record".into(),
        }
    }
}

#[derive(Default)]
struct WebState {
    active: bool,
    config: WebConfig,
    prev_pac: Option<String>,
    shutdown: Option<oneshot::Sender<()>>,
}

static STATE: LazyLock<Mutex<WebState>> = LazyLock::new(Default::default);
static DNS_CACHE: LazyLock<Mutex<HashMap<String, (IpAddr, Instant)>>> =
    LazyLock::new(Default::default);
static DOH_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("DoH client")
});

fn lock_state() -> MutexGuard<'static, WebState> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn normalize_domain(raw: &str) -> Result<String, String> {
    let mut s = raw.trim().to_ascii_lowercase();
    for prefix in ["https://", "http://"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
        }
    }
    if let Some((host, _)) = s.split_once('/') {
        s = host.to_string();
    }
    if let Some((host, _)) = s.split_once('?') {
        s = host.to_string();
    }
    if let Some((host, _)) = s.split_once('#') {
        s = host.to_string();
    }
    if let Some((host, _)) = s.split_once(':') {
        s = host.to_string();
    }
    s = s.trim_matches('.').to_string();
    if let Some(stripped) = s.strip_prefix("www.") {
        if stripped.contains('.') {
            s = stripped.to_string();
        }
    }
    if s.len() < 3
        || s.len() > 253
        || !s.contains('.')
        || s.contains("..")
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
    {
        return Err("Tên miền không hợp lệ (ví dụ: example.com)".into());
    }
    if s.parse::<IpAddr>().is_ok() {
        return Err("Hãy nhập tên miền thay vì địa chỉ IP".into());
    }
    Ok(s)
}

fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("web-unlock.json"))
}

fn load_config(app: &tauri::AppHandle) -> WebConfig {
    let Ok(path) = config_path(app) else {
        return WebConfig::default();
    };
    let Ok(raw) = fs::read(path) else {
        return WebConfig::default();
    };
    let Ok(v) = serde_json::from_slice::<Value>(&raw) else {
        return WebConfig::default();
    };
    let domains = v["domains"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .filter_map(|s| normalize_domain(s).ok())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let all_sites = v["all_sites"].as_bool().unwrap_or(false);
    let doh = match v["doh"].as_str() {
        Some("google") => "google".into(),
        _ => "cloudflare".into(),
    };
    let split_mode = match v["split_mode"].as_str() {
        Some("tcp") => "tcp".into(),
        _ => "record".into(),
    };
    WebConfig {
        domains,
        all_sites,
        doh,
        split_mode,
    }
}

fn save_config(app: &tauri::AppHandle, cfg: &WebConfig) -> Result<(), String> {
    let path = config_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let body = json!({
        "domains": cfg.domains,
        "all_sites": cfg.all_sites,
        "doh": cfg.doh,
        "split_mode": cfg.split_mode,
    });
    fs::write(path, body.to_string()).map_err(|e| e.to_string())
}

fn reg_cmd() -> Command {
    let mut c = Command::new(r"C:\Windows\System32\reg.exe");
    c.creation_flags(0x08000000);
    c
}

fn read_windows_pac() -> Option<String> {
    let out = reg_cmd()
        .args(["query", REG_INET, "/v", "AutoConfigURL"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("AutoConfigURL") {
            let parts: Vec<&str> = trimmed.splitn(3, char::is_whitespace).collect();
            if let Some(val) = parts.last() {
                let v = val.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

fn notify_wininet() {
    unsafe {
        InternetSetOptionW(
            std::ptr::null(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null(),
            0,
        );
        InternetSetOptionW(
            std::ptr::null(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null(),
            0,
        );
    }
}

fn set_windows_pac(url: Option<&str>) -> Result<(), String> {
    match url {
        Some(u) => {
            let status = reg_cmd()
                .args([
                    "add",
                    REG_INET,
                    "/v",
                    "AutoConfigURL",
                    "/t",
                    "REG_SZ",
                    "/d",
                    u,
                    "/f",
                ])
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("Không thể ghi cấu hình PAC vào Windows".into());
            }
        }
        None => {
            let _ = reg_cmd()
                .args(["delete", REG_INET, "/v", "AutoConfigURL", "/f"])
                .status();
        }
    }
    notify_wininet();
    Ok(())
}

/// Clean up any stale PAC URL left behind if a previous session crashed unexpectedly.
pub fn cleanup_stale_pac() {
    if read_windows_pac().as_deref() == Some(PAC_URL) {
        let _ = set_windows_pac(None);
    }
}

pub fn stop_on_exit() {
    let (shutdown, prev) = {
        let mut g = lock_state();
        g.active = false;
        (g.shutdown.take(), g.prev_pac.take())
    };
    if let Some(tx) = shutdown {
        let _ = tx.send(());
    }
    if read_windows_pac().as_deref() == Some(PAC_URL) {
        let _ = set_windows_pac(prev.as_deref());
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_broadcast()
                && !v.is_unspecified()
                && !v.is_multicast()
        }
        IpAddr::V6(v) => !v.is_loopback() && !v.is_unspecified() && !v.is_multicast(),
    }
}

async fn resolve_doh(host: &str, prefer: &str) -> Result<IpAddr, String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_public_ip(ip) {
            return Ok(ip);
        }
        return Err("Từ chối kết nối địa chỉ nội bộ".into());
    }
    let key = host.to_ascii_lowercase();
    {
        let cache = DNS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ip, exp)) = cache.get(&key) {
            if *exp > Instant::now() {
                return Ok(*ip);
            }
        }
    }

    let providers = if prefer == "google" {
        [
            format!("https://8.8.8.8/resolve?name={key}&type=A"),
            format!("https://1.1.1.1/dns-query?name={key}&type=A"),
        ]
    } else {
        [
            format!("https://1.1.1.1/dns-query?name={key}&type=A"),
            format!("https://8.8.8.8/resolve?name={key}&type=A"),
        ]
    };

    for url in providers {
        let Ok(res) = DOH_CLIENT
            .get(&url)
            .header("accept", "application/dns-json")
            .send()
            .await
        else {
            continue;
        };
        if !res.status().is_success() {
            continue;
        }
        let Ok(body) = res.json::<Value>().await else {
            continue;
        };
        if let Some(answers) = body["Answer"].as_array() {
            for ans in answers {
                if ans["type"].as_u64() == Some(1) {
                    if let Some(data) = ans["data"].as_str() {
                        if let Ok(v4) = data.parse::<Ipv4Addr>() {
                            let ip = IpAddr::V4(v4);
                            if is_public_ip(ip) {
                                let mut cache =
                                    DNS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
                                cache.insert(key.clone(), (ip, Instant::now() + Duration::from_secs(300)));
                                return Ok(ip);
                            }
                        }
                    }
                }
            }
        }
    }
    Err(format!("Không phân giải được tên miền {host} qua DoH"))
}

/// Locate the byte range `(start, end)` of the SNI hostname inside a TLS ClientHello
/// handshake payload (`buf[5..5+rec_len]`).
fn find_sni_range(payload: &[u8]) -> Option<(usize, usize)> {
    // HandshakeType(1) + Length(3) + Version(2) + Random(32) = 38 bytes
    if payload.len() < 43 || payload[0] != 0x01 {
        return None;
    }
    let mut pos = 38usize;
    let sid_len = *payload.get(pos)? as usize;
    pos = pos.checked_add(1 + sid_len)?;
    let cs_len = u16::from_be_bytes([*payload.get(pos)?, *payload.get(pos + 1)?]) as usize;
    pos = pos.checked_add(2 + cs_len)?;
    let comp_len = *payload.get(pos)? as usize;
    pos = pos.checked_add(1 + comp_len)?;
    let ext_total = u16::from_be_bytes([*payload.get(pos)?, *payload.get(pos + 1)?]) as usize;
    pos = pos.checked_add(2)?;
    let ext_end = pos.checked_add(ext_total)?.min(payload.len());

    while pos + 4 <= ext_end {
        let ext_type = u16::from_be_bytes([payload[pos], payload[pos + 1]]);
        let ext_len = u16::from_be_bytes([payload[pos + 2], payload[pos + 3]]) as usize;
        let data_start = pos + 4;
        let data_end = data_start.checked_add(ext_len)?;
        if data_end > ext_end {
            break;
        }
        if ext_type == 0x0000 && ext_len >= 5 && payload[data_start + 2] == 0x00 {
            let name_len =
                u16::from_be_bytes([payload[data_start + 3], payload[data_start + 4]]) as usize;
            let name_start = data_start + 5;
            let name_end = name_start.checked_add(name_len)?;
            if name_len >= 2 && name_end <= data_end {
                return Some((name_start, name_end));
            }
        }
        pos = data_end;
    }
    None
}

/// Split a TLS ClientHello right through the middle of the SNI hostname so neither
/// packet/record contains the full hostname string.
/// - `record_mode == true`: two RFC-compliant TLS handshake records.
/// - `record_mode == false`: single TLS record split across two TCP segments.
pub fn split_tls_client_hello(buf: &[u8], record_mode: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    if buf.len() < 10 || buf[0] != 0x16 || buf[1] != 0x03 {
        return None;
    }
    let rec_len = u16::from_be_bytes([buf[3], buf[4]]) as usize;
    if rec_len < 40 || buf.len() < 5 + rec_len {
        return None;
    }
    let payload = &buf[5..5 + rec_len];
    if payload[0] != 0x01 {
        return None;
    }
    let cut = match find_sni_range(payload) {
        Some((start, end)) => start + (end - start) / 2,
        None => (rec_len / 2).clamp(2, rec_len - 1),
    };

    if !record_mode {
        let tcp_cut = 5 + cut;
        return Some((buf[..tcp_cut].to_vec(), buf[tcp_cut..].to_vec()));
    }

    let rem = rec_len - cut;
    let mut first = Vec::with_capacity(5 + cut);
    first.extend_from_slice(&[0x16, buf[1], buf[2], (cut >> 8) as u8, (cut & 0xff) as u8]);
    first.extend_from_slice(&payload[..cut]);

    let mut second = Vec::with_capacity(5 + rem + (buf.len() - 5 - rec_len));
    second.extend_from_slice(&[0x16, buf[1], buf[2], (rem >> 8) as u8, (rem & 0xff) as u8]);
    second.extend_from_slice(&payload[cut..]);
    second.extend_from_slice(&buf[5 + rec_len..]);

    Some((first, second))
}

fn find_http_host_midpoint(req: &str) -> Option<usize> {
    let lower = req.to_ascii_lowercase();
    let idx = lower.find("\r\nhost:")?;
    let line_start = idx + 2;
    let line_end = req[line_start..]
        .find("\r\n")
        .map(|o| line_start + o)
        .unwrap_or(req.len());
    let val_start = line_start + 5;
    let trimmed = req[val_start..line_end].trim();
    if trimmed.len() < 2 {
        return None;
    }
    let lead = req[val_start..line_end].len() - req[val_start..line_end].trim_start().len();
    Some(val_start + lead + trimmed.len() / 2)
}

fn build_pac_script(cfg: &WebConfig) -> String {
    if cfg.all_sites {
        return format!(
            "function FindProxyForURL(url, host) {{\n\
             host = host.toLowerCase();\n\
             if (isPlainHostName(host) || shExpMatch(host, \"*.local\") || host === \"localhost\" || host === \"127.0.0.1\" || shExpMatch(host, \"192.168.*\") || shExpMatch(host, \"10.*\") || shExpMatch(host, \"172.16.*\")) return \"DIRECT\";\n\
             return \"PROXY 127.0.0.1:{PROXY_PORT}; DIRECT\";\n\
             }}\n"
        );
    }
    let list = serde_json::to_string(&cfg.domains).unwrap_or_else(|_| "[]".into());
    format!(
        "function FindProxyForURL(url, host) {{\n\
         host = host.toLowerCase();\n\
         var domains = {list};\n\
         for (var i = 0; i < domains.length; i++) {{\n\
           var d = domains[i];\n\
           if (host === d || host.endsWith(\".\" + d)) {{\n\
             return \"PROXY 127.0.0.1:{PROXY_PORT}; DIRECT\";\n\
           }}\n\
         }}\n\
         return \"DIRECT\";\n\
         }}\n"
    )
}

async fn handle_client(mut client: TcpStream) {
    let _ = client.set_nodelay(true);
    let mut buf = vec![0u8; 8192];
    let mut n = 0usize;
    let header_end = loop {
        if n >= buf.len() {
            return;
        }
        let Ok(Ok(k)) =
            tokio::time::timeout(Duration::from_secs(5), client.read(&mut buf[n..])).await
        else {
            return;
        };
        if k == 0 {
            return;
        }
        n += k;
        if let Some(pos) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]);
    let mut first_line = head.lines().next().unwrap_or("").split_ascii_whitespace();
    let method = first_line.next().unwrap_or("");
    let target = first_line.next().unwrap_or("");

    if method == "GET" && (target == "/proxy.pac" || target.starts_with("/proxy.pac?")) {
        let pac = {
            let g = lock_state();
            build_pac_script(&g.config)
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            pac.len(),
            pac
        );
        let _ = client.write_all(resp.as_bytes()).await;
        return;
    }

    if method == "CONNECT" {
        let (host, port) = match target.rsplit_once(':') {
            Some((h, p)) => (h.trim_matches(['[', ']']), p.parse::<u16>().unwrap_or(443)),
            None => (target, 443),
        };
        if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
            let _ = client
                .write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n")
                .await;
            return;
        }
        let (doh, record_mode) = {
            let g = lock_state();
            (g.config.doh.clone(), g.config.split_mode != "tcp")
        };
        let Ok(ip) = resolve_doh(host, &doh).await else {
            let _ = client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                .await;
            return;
        };
        let Ok(Ok(mut upstream)) = tokio::time::timeout(
            Duration::from_secs(10),
            TcpStream::connect(SocketAddr::new(ip, port)),
        )
        .await
        else {
            let _ = client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                .await;
            return;
        };
        let _ = upstream.set_nodelay(true);
        if client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await
            .is_err()
        {
            return;
        }

        // Read initial TLS ClientHello and split right through the middle of SNI.
        let mut hello = vec![0u8; 16384];
        let initial = match tokio::time::timeout(Duration::from_secs(5), client.read(&mut hello)).await
        {
            Ok(Ok(k)) if k > 0 => &hello[..k],
            _ => return,
        };
        if let Some((part1, part2)) = split_tls_client_hello(initial, record_mode) {
            if upstream.write_all(&part1).await.is_err() || upstream.flush().await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(12)).await;
            if upstream.write_all(&part2).await.is_err() || upstream.flush().await.is_err() {
                return;
            }
        } else if upstream.write_all(initial).await.is_err() {
            return;
        }

        let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
        return;
    }

    // Plain HTTP proxy forwarding with mid-Host TCP split
    if let Some(rest) = target.strip_prefix("http://") {
        let (host_port, path) = match rest.split_once('/') {
            Some((hp, p)) => (hp, format!("/{p}")),
            None => (rest, "/".to_string()),
        };
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().unwrap_or(80)),
            None => (host_port, 80),
        };
        let doh = { lock_state().config.doh.clone() };
        let Ok(ip) = resolve_doh(host, &doh).await else {
            let _ = client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                .await;
            return;
        };
        let Ok(Ok(mut upstream)) = tokio::time::timeout(
            Duration::from_secs(10),
            TcpStream::connect(SocketAddr::new(ip, port)),
        )
        .await
        else {
            let _ = client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n")
                .await;
            return;
        };
        let _ = upstream.set_nodelay(true);
        let mut rebuilt = format!("{method} {path} HTTP/1.1\r\n");
        for line in head.lines().skip(1) {
            if line.is_empty() {
                break;
            }
            if !line.to_ascii_lowercase().starts_with("proxy-connection:") {
                rebuilt.push_str(line);
                rebuilt.push_str("\r\n");
            }
        }
        rebuilt.push_str("Connection: close\r\n\r\n");
        let bytes = rebuilt.as_bytes();
        if let Some(mid) = find_http_host_midpoint(&rebuilt) {
            if upstream.write_all(&bytes[..mid]).await.is_err() || upstream.flush().await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(12)).await;
            if upstream.write_all(&bytes[mid..]).await.is_err() || upstream.flush().await.is_err() {
                return;
            }
        } else if upstream.write_all(bytes).await.is_err() {
            return;
        }
        if n > header_end && upstream.write_all(&buf[header_end..n]).await.is_err() {
            return;
        }
        let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
        return;
    }

    let _ = client
        .write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n")
        .await;
}

async fn start_server() -> Result<oneshot::Sender<()>, String> {
    let listener = TcpListener::bind(("127.0.0.1", PROXY_PORT))
        .await
        .map_err(|e| format!("Không mở được cổng proxy nội bộ {PROXY_PORT}: {e}"))?;
    let (tx, mut rx) = oneshot::channel::<()>();
    tauri::async_runtime::spawn(async move {
        loop {
            if rx.try_recv().is_ok()
                || matches!(rx.try_recv(), Err(oneshot::error::TryRecvError::Closed))
            {
                break;
            }
            if let Ok(Ok((stream, _))) =
                tokio::time::timeout(Duration::from_millis(120), listener.accept()).await
            {
                tauri::async_runtime::spawn(handle_client(stream));
            }
        }
    });
    Ok(tx)
}

fn status_json(g: &WebState) -> Value {
    json!({
        "active": g.active,
        "domains": g.config.domains,
        "all_sites": g.config.all_sites,
        "doh": g.config.doh,
        "split_mode": g.config.split_mode,
        "pac_url": PAC_URL,
        "port": PROXY_PORT,
    })
}

fn build_probe_client_hello(host: &str) -> Vec<u8> {
    let host_bytes = host.as_bytes();
    let sni_name_len = host_bytes.len();
    let sni_list_len = sni_name_len + 3;
    let sni_ext_len = sni_list_len + 2;

    let mut exts = Vec::new();
    // SNI extension (0x0000)
    exts.extend_from_slice(&0x0000u16.to_be_bytes());
    exts.extend_from_slice(&(sni_ext_len as u16).to_be_bytes());
    exts.extend_from_slice(&(sni_list_len as u16).to_be_bytes());
    exts.push(0x00); // host_name
    exts.extend_from_slice(&(sni_name_len as u16).to_be_bytes());
    exts.extend_from_slice(host_bytes);
    // supported_versions (TLS 1.3 + 1.2)
    exts.extend_from_slice(&[0x00, 0x2b, 0x00, 0x05, 0x04, 0x03, 0x04, 0x03, 0x03]);
    // ec_point_formats
    exts.extend_from_slice(&[0x00, 0x0b, 0x00, 0x02, 0x01, 0x00]);
    // supported_groups (x25519, secp256r1)
    exts.extend_from_slice(&[0x00, 0x0a, 0x00, 0x06, 0x00, 0x04, 0x00, 0x1d, 0x00, 0x17]);
    // signature_algorithms
    exts.extend_from_slice(&[
        0x00, 0x0d, 0x00, 0x08, 0x00, 0x06, 0x04, 0x03, 0x08, 0x04, 0x04, 0x01,
    ]);

    let mut body = Vec::new();
    body.extend_from_slice(&[0x03, 0x03]); // TLS 1.2 legacy version
    body.extend_from_slice(&[0x42u8; 32]); // Random
    body.push(0x00); // Session ID length
    let ciphers: [u8; 10] = [
        0x13, 0x01, 0x13, 0x03, 0xc0, 0x2f, 0xc0, 0x2b, 0xcc, 0xa8,
    ];
    body.extend_from_slice(&(ciphers.len() as u16).to_be_bytes());
    body.extend_from_slice(&ciphers);
    body.extend_from_slice(&[0x01, 0x00]); // Compression: null
    body.extend_from_slice(&(exts.len() as u16).to_be_bytes());
    body.extend_from_slice(&exts);

    let mut hs = Vec::with_capacity(4 + body.len());
    hs.push(0x01); // ClientHello
    let blen = body.len();
    hs.extend_from_slice(&[(blen >> 16) as u8, (blen >> 8) as u8, (blen & 0xff) as u8]);
    hs.extend_from_slice(&body);

    let mut rec = Vec::with_capacity(5 + hs.len());
    rec.extend_from_slice(&[0x16, 0x03, 0x01]);
    rec.extend_from_slice(&(hs.len() as u16).to_be_bytes());
    rec.extend_from_slice(&hs);
    rec
}

async fn probe_tls(ip: IpAddr, host: &str, record_mode: bool) -> Result<u64, String> {
    let t0 = Instant::now();
    let hello = build_probe_client_hello(host);
    let (p1, p2) = split_tls_client_hello(&hello, record_mode)
        .ok_or_else(|| "Không tạo được gói kiểm tra TLS".to_string())?;
    let mut stream = tokio::time::timeout(
        Duration::from_secs(7),
        TcpStream::connect(SocketAddr::new(ip, 443)),
    )
    .await
    .map_err(|_| format!("Hết thời gian kết nối tới {ip}:443 (có thể bị chặn IP)."))?
    .map_err(|e| format!("Không kết nối được TCP tới {ip}:443: {e}"))?;
    let _ = stream.set_nodelay(true);
    stream.write_all(&p1).await.map_err(|e| e.to_string())?;
    stream.flush().await.map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(12)).await;
    stream.write_all(&p2).await.map_err(|e| e.to_string())?;
    stream.flush().await.map_err(|e| e.to_string())?;
    let mut resp = [0u8; 64];
    let k = tokio::time::timeout(Duration::from_secs(6), stream.read(&mut resp))
        .await
        .map_err(|_| "Máy chủ không phản hồi (chặn sâu ở lớp IP — cần Cloudflare WARP/VPN).".to_string())?
        .map_err(|_| "Kết nối bị đặt lại (ERR_CONNECTION_RESET).".to_string())?;
    let ms = t0.elapsed().as_millis() as u64;
    if k >= 2 && resp[0] == 0x16 && resp[1] == 0x03 {
        Ok(ms)
    } else {
        Err("Kết nối bị ngắt trước khi bắt tay TLS.".into())
    }
}

#[tauri::command]
pub async fn web_unlock(
    app: tauri::AppHandle,
    cmd: String,
    domain: Option<String>,
    all_sites: Option<bool>,
    doh: Option<String>,
    split_mode: Option<String>,
) -> Result<Value, String> {
    // Hydrate persisted config on first call
    {
        let mut g = lock_state();
        if !g.active && g.config.domains.is_empty() && !g.config.all_sites {
            g.config = load_config(&app);
        }
    }

    match cmd.as_str() {
        "status" => {
            let g = lock_state();
            Ok(status_json(&g))
        }
        "add" => {
            let d = normalize_domain(domain.as_deref().unwrap_or(""))?;
            let mut g = lock_state();
            if g.config.domains.len() >= 100 {
                return Err("Tối đa 100 tên miền".into());
            }
            if !g.config.domains.iter().any(|x| x == &d) {
                g.config.domains.push(d);
                save_config(&app, &g.config)?;
            }
            if g.active {
                notify_wininet();
            }
            Ok(status_json(&g))
        }
        "remove" => {
            let d = normalize_domain(domain.as_deref().unwrap_or(""))?;
            let mut g = lock_state();
            g.config.domains.retain(|x| x != &d);
            save_config(&app, &g.config)?;
            if g.active {
                notify_wininet();
            }
            Ok(status_json(&g))
        }
        "config" => {
            let mut g = lock_state();
            if let Some(all) = all_sites {
                g.config.all_sites = all;
            }
            if let Some(p) = doh {
                g.config.doh = if p == "google" {
                    "google".into()
                } else {
                    "cloudflare".into()
                };
                DNS_CACHE.lock().unwrap_or_else(|e| e.into_inner()).clear();
            }
            if let Some(m) = split_mode {
                g.config.split_mode = if m == "tcp" {
                    "tcp".into()
                } else {
                    "record".into()
                };
            }
            save_config(&app, &g.config)?;
            if g.active {
                notify_wininet();
            }
            Ok(status_json(&g))
        }
        "start" => {
            {
                let g = lock_state();
                if g.active {
                    return Ok(status_json(&g));
                }
                if !g.config.all_sites && g.config.domains.is_empty() {
                    return Err("Hãy thêm ít nhất 1 tên miền (hoặc bật chế độ tất cả web) trước khi bật.".into());
                }
            }
            let prev = read_windows_pac().filter(|u| u != PAC_URL);
            let tx = start_server().await?;
            if let Err(e) = set_windows_pac(Some(PAC_URL)) {
                let _ = tx.send(());
                return Err(e);
            }
            let mut g = lock_state();
            g.prev_pac = prev;
            g.shutdown = Some(tx);
            g.active = true;
            Ok(status_json(&g))
        }
        "stop" => {
            stop_on_exit();
            let g = lock_state();
            Ok(status_json(&g))
        }
        "test" => {
            let host = normalize_domain(domain.as_deref().unwrap_or(""))?;
            let doh_pref = { lock_state().config.doh.clone() };
            let ip = resolve_doh(&host, &doh_pref).await?;
            // Try TLS Record mid-SNI split first, then TCP segment mid-SNI split.
            if let Ok(ms) = probe_tls(ip, &host, true).await {
                return Ok(json!({
                    "ok": true,
                    "host": host,
                    "ip": ip.to_string(),
                    "ms": ms,
                    "mode": "record",
                    "msg": format!("Thông suốt! Tách bản ghi TLS giữa SNI (DoH {ip}) thành công trong {ms} ms.")
                }));
            }
            if let Ok(ms) = probe_tls(ip, &host, false).await {
                // Auto-switch to TCP split mode if record split failed but TCP split succeeded
                {
                    let mut g = lock_state();
                    g.config.split_mode = "tcp".into();
                    let _ = save_config(&app, &g.config);
                }
                return Ok(json!({
                    "ok": true,
                    "host": host,
                    "ip": ip.to_string(),
                    "ms": ms,
                    "mode": "tcp",
                    "msg": format!("Thông suốt! Đã tự chuyển sang chế độ Tách gói TCP giữa SNI (DoH {ip}) thành công trong {ms} ms.")
                }));
            }
            Ok(json!({
                "ok": false,
                "host": host,
                "ip": ip.to_string(),
                "ms": 0,
                "msg": "Cả 2 chế độ tách SNI (TLS Record & TCP) đều bị nhà mạng ngắt kết nối. Nhà mạng đang chặn sâu theo IP/DPI ghép gói — trang này cần Cloudflare WARP (1.1.1.1) hoặc VPN."
            }))
        }
        _ => Err("Lệnh không hợp lệ".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_domains() {
        assert_eq!(normalize_domain("https://www.Example.com/search?a=1").unwrap(), "example.com");
        assert_eq!(normalize_domain("  sub.domain.org:443/path ").unwrap(), "sub.domain.org");
        assert!(normalize_domain("127.0.0.1").is_err());
        assert!(normalize_domain("not a domain").is_err());
    }

    #[test]
    fn splits_right_through_sni_hostname() {
        let hello = build_probe_client_hello("example.com");
        let (r1, r2) = split_tls_client_hello(&hello, true).unwrap();
        assert_eq!(r1[0], 0x16);
        assert_eq!(r2[0], 0x16);
        let len1 = u16::from_be_bytes([r1[3], r1[4]]) as usize;
        let len2 = u16::from_be_bytes([r2[3], r2[4]]) as usize;
        assert_eq!(len1, r1.len() - 5);
        assert_eq!(len2, r2.len() - 5);
        // Neither record may contain the full unbroken hostname!
        assert!(!r1.windows(11).any(|w| w == b"example.com"));
        assert!(!r2.windows(11).any(|w| w == b"example.com"));
        let mut combined = Vec::new();
        combined.extend_from_slice(&r1[5..]);
        combined.extend_from_slice(&r2[5..]);
        assert_eq!(combined, &hello[5..]);

        // TCP mode also splits right through SNI
        let (t1, t2) = split_tls_client_hello(&hello, false).unwrap();
        assert!(!t1.windows(11).any(|w| w == b"example.com"));
        assert!(!t2.windows(11).any(|w| w == b"example.com"));
        assert_eq!([t1, t2].concat(), hello);
    }

    #[test]
    fn splits_http_host_header() {
        let req = "GET / HTTP/1.1\r\nHost: example.com\r\nConnection: close\r\n\r\n";
        let mid = find_http_host_midpoint(req).unwrap();
        assert!(!req[..mid].contains("example.com"));
        assert!(!req[mid..].contains("example.com"));
    }
}
