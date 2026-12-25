use hickory_proto::{
    op::{Message, Query},
    rr::{Name, RData, RecordType},
};
use serde_json::{json, Value};
use std::{
    net::{IpAddr, Ipv4Addr},
    time::{Duration, Instant},
};

pub const STORE: &str = "store.steampowered.com";
pub const DNS: [(&str, &str); 5] = [
    ("Cloudflare", "1.1.1.1"),
    ("Google", "8.8.8.8"),
    ("Quad9", "9.9.9.9"),
    ("AdGuard", "94.140.14.14"),
    ("OpenDNS", "208.67.222.222"),
];

pub fn pair(ip: &str) -> (&'static str, &'static str) {
    match ip {
        "208.67.222.222" => ("208.67.220.220", "2620:119:35::35,2620:119:53::53"),
        "8.8.8.8" => ("8.8.4.4", "2001:4860:4860::8888,2001:4860:4860::8844"),
        "1.1.1.1" => ("1.0.0.1", "2606:4700:4700::1111,2606:4700:4700::1001"),
        "9.9.9.9" => ("149.112.112.112", "2620:fe::fe,2620:fe::9"),
        "94.140.14.14" => ("94.140.15.15", "2a10:50c0::ad1:ff,2a10:50c0::ad2:ff"),
        _ => ("", ""),
    }
}

pub fn valid(ip: &str) -> bool {
    ip.parse::<Ipv4Addr>().is_ok_and(|a| {
        !a.is_unspecified()
            && !a.is_loopback()
            && !a.is_multicast()
            && !a.is_broadcast()
            && a.to_string() == ip
    })
}

fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_unspecified() || v4.is_private() || v4.is_link_local()
        }
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
    }
}

fn hosts_has_steam(content: &str) -> bool {
    content.lines().any(|line| {
        let active = line.split('#').next().unwrap_or("").trim();
        if active.is_empty() {
            return false;
        }
        let mut parts = active.split_whitespace();
        let Some(_ip) = parts.next() else {
            return false;
        };
        parts.any(|host| {
            let h = host.to_ascii_lowercase();
            h == "steampowered.com"
                || h.ends_with(".steampowered.com")
                || h == "steamcommunity.com"
                || h.ends_with(".steamcommunity.com")
        })
    })
}

fn hosts_blocked() -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let path = std::path::PathBuf::from(root).join(r"System32\drivers\etc\hosts");
    std::fs::read_to_string(path)
        .map(|text| hosts_has_steam(&text))
        .unwrap_or(false)
}

fn page(body: &str) -> bool {
    body.contains("store.steampowered.com")
        && (body.contains("store_nav")
            || body.contains("game_area")
            || body.contains("store_header")
            || body.contains("store_capsule"))
}

pub async fn probe(label: &str, url: &str, addr: Option<IpAddr>, family: u8) -> Value {
    let start = Instant::now();
    let mut b = reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(2500))
        .timeout(Duration::from_secs(4))
        .no_proxy()
        .user_agent("Mozilla/5.0 SteamConnec/0.2")
        .redirect(reqwest::redirect::Policy::limited(3));
    if let Some(ip) = addr {
        b = b.resolve(STORE, (ip, 443).into())
    }
    if family != 0 {
        b = b.local_address(if family == 4 {
            IpAddr::from([0u8; 4])
        } else {
            IpAddr::from([0u16; 8])
        })
    }
    let (ok, msg) = match b.build().unwrap().get(url).send().await {
        Ok(r) => {
            let code = r.status().as_u16();
            let host_ok = r
                .url()
                .host_str()
                .is_some_and(|h| h == STORE || h.ends_with(".steampowered.com"));
            if url == format!("https://{STORE}/") && code == 200 {
                if host_ok && page(&r.text().await.unwrap_or_default()) {
                    (true, "HTTP 200".into())
                } else {
                    (false, "200 · chưa nhận diện Store".into())
                }
            } else {
                (
                    (200..400).contains(&code) && url != "https://store.steampowered.com/",
                    format!("HTTP {code}"),
                )
            }
        }
        Err(e) => (false, classify(&e, e.is_timeout()).into()),
    };
    json!({"name":label,"ok":ok,"msg":msg,"ms":start.elapsed().as_millis()})
}

fn classify(e: &(dyn std::error::Error + 'static), timeout: bool) -> &'static str {
    let mut next = Some(e);
    let mut detail = String::new();
    while let Some(x) = next {
        if let Some(io) = x.downcast_ref::<std::io::Error>() {
            match io.kind() {
                std::io::ErrorKind::ConnectionReset => return "Reset kết nối (-101)",
                std::io::ErrorKind::ConnectionRefused => return "TCP bị từ chối",
                std::io::ErrorKind::ConnectionAborted => return "Kết nối bị hủy",
                _ => {}
            }
        }
        detail.push_str(&x.to_string().to_lowercase());
        next = x.source();
    }
    if detail.contains("10054") || detail.contains("connection reset") {
        "Reset kết nối (-101)"
    } else if detail.contains("dns error") || detail.contains("lookup address") {
        "Lỗi DNS"
    } else if timeout {
        "Hết thời gian"
    } else if ["tls", "certificate", "schannel", "ssl"]
        .iter()
        .any(|s| detail.contains(*s))
    {
        "Lỗi TLS / chứng chỉ"
    } else {
        "Lỗi kết nối HTTPS"
    }
}

async fn stage(tcp: bool) -> Value {
    let start = Instant::now();
    if tcp {
        let result = tokio::time::timeout(
            Duration::from_secs(3),
            tokio::net::TcpStream::connect((STORE, 443)),
        )
        .await;
        let ok = matches!(result, Ok(Ok(_)));
        let msg = if ok {
            "Thành công"
        } else if result.is_err() {
            "Quá 3 giây"
        } else {
            "Không kết nối"
        };
        return json!({"name":"TCP Store 443","ok":ok,"msg":msg,"ms":start.elapsed().as_millis()});
    }

    let result = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host((STORE, 443)),
    )
    .await;
    let (ok, msg) = match result {
        Err(_) => (false, "Quá 3 giây".to_string()),
        Ok(Err(_)) => (false, "Không có IP".to_string()),
        Ok(Ok(addrs)) => {
            let mut ips: Vec<IpAddr> = vec![];
            for sa in addrs {
                let ip = sa.ip();
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
            if ips.is_empty() {
                (false, "Không có IP".to_string())
            } else {
                let shown = ips
                    .iter()
                    .take(3)
                    .map(|ip| ip.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                if ips.iter().any(|ip| is_blocked_ip(*ip)) {
                    (false, format!("Bị chuyển hướng ({shown})"))
                } else {
                    (true, format!("Thành công ({shown})"))
                }
            }
        }
    };
    json!({"name":"DNS Store","ok":ok,"msg":msg,"ms":start.elapsed().as_millis()})
}

async fn resolve(ip: &str, doh: bool) -> Option<Vec<IpAddr>> {
    if doh {
        let data = reqwest::Client::builder()
            .no_proxy()
            .build()
            .ok()?
            .get("https://dns.google/resolve?name=store.steampowered.com&type=A")
            .send()
            .await
            .ok()?
            .json::<Value>()
            .await
            .ok()?;
        return Some(
            data["Answer"]
                .as_array()?
                .iter()
                .filter_map(|x| x["data"].as_str()?.parse().ok())
                .collect(),
        );
    }
    let s = tokio::net::UdpSocket::bind("0.0.0.0:0").await.ok()?;
    s.connect(format!("{ip}:53")).await.ok()?;
    let mut m = Message::new();
    m.set_id(s.local_addr().ok()?.port())
        .set_recursion_desired(true)
        .add_query(Query::query(Name::from_ascii(STORE).ok()?, RecordType::A));
    s.send(&m.to_vec().ok()?).await.ok()?;
    let mut buf = [0; 4096];
    let n = s.recv(&mut buf).await.ok()?;
    let a = Message::from_vec(&buf[..n]).ok()?;
    if a.id() != m.id() || a.queries() != m.queries() {
        return None;
    }
    Some(
        a.answers()
            .iter()
            .filter_map(|r| match r.data()? {
                RData::A(v) => Some(IpAddr::V4(v.0)),
                _ => None,
            })
            .collect(),
    )
}

pub async fn candidate(label: &str, ip: &str, doh: bool) -> Value {
    let start = Instant::now();
    let addrs = tokio::time::timeout(Duration::from_secs(2), resolve(ip, doh))
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut row = json!({"name":label,"ok":false,"msg":"Không có IPv4"});
    let mut set = tokio::task::JoinSet::new();
    for a in addrs
        .into_iter()
        .filter(|a| valid(&a.to_string()) && !is_blocked_ip(*a))
        .take(3)
    {
        let label = label.to_string();
        set.spawn(async move { probe(&label, "https://store.steampowered.com/", Some(a), 0).await });
    }
    while let Some(res) = set.join_next().await {
        if let Ok(mut r) = res {
            r["resolved"] = json!(true);
            row = r;
            if row["ok"] == true {
                set.abort_all();
                break;
            }
        }
    }
    row["ms"] = json!(start.elapsed().as_millis());
    row["ip"] = json!(ip);
    row
}

pub async fn scan(custom: String) -> Vec<Value> {
    let mut jobs = vec![];
    for (name, url, f) in [
        ("Store", "https://store.steampowered.com/", 0),
        ("IPv4", "https://store.steampowered.com/", 4),
        ("IPv6", "https://store.steampowered.com/", 6),
        ("Community", "https://steamcommunity.com/", 0),
        ("Trang đăng nhập", "https://store.steampowered.com/login/", 0),
        (
            "CDN",
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/570/header.jpg",
            0,
        ),
        ("Internet", "https://www.microsoft.com/", 0),
    ] {
        jobs.push(tokio::spawn(probe(name, url, None, f)));
    }
    jobs.push(tokio::spawn(stage(false)));
    jobs.push(tokio::spawn(stage(true)));
    for (name, ip) in DNS {
        jobs.push(tokio::spawn(candidate(name, ip, false)))
    }
    jobs.push(tokio::spawn(candidate("Google DoH", "", true)));
    if valid(&custom) {
        jobs.push(tokio::spawn(async move {
            candidate("Tùy chỉnh", &custom, false).await
        }))
    }
    let mut rows = vec![];
    for j in jobs {
        if let Ok(v) = j.await {
            rows.push(v)
        }
    }
    if hosts_blocked() {
        rows.push(json!({
            "name": "File hosts",
            "ok": false,
            "msg": "Có dòng trỏ Steam trong hosts",
            "ms": 0
        }));
    }
    rows
}

#[test]
fn reset_is_not_dns() {
    let e = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    assert_eq!(classify(&e, false), "Reset kết nối (-101)");
}

#[test]
fn validation() {
    assert!(valid("1.1.1.1"));
    assert!(!valid("1.1.1.1; whoami"));
    assert!(!page("Not Found"));
    assert!(page("store.steampowered.com store_nav"));
    assert!(is_blocked_ip("127.0.0.1".parse().unwrap()));
    assert!(is_blocked_ip("::1".parse().unwrap()));
    assert!(!is_blocked_ip("23.212.1.1".parse().unwrap()));
    assert_eq!(
        pair("208.67.222.222"),
        ("208.67.220.220", "2620:119:35::35,2620:119:53::53")
    );
    assert_eq!(pair("8.8.8.8").0, "8.8.4.4");
    assert_eq!(pair("4.2.2.1"), ("", ""));
    assert!(hosts_has_steam("127.0.0.1 store.steampowered.com\n"));
    assert!(!hosts_has_steam("# 127.0.0.1 store.steampowered.com\n"));
}
