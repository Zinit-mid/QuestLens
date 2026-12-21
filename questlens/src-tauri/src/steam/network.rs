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
pub fn valid(ip: &str) -> bool {
    ip.parse::<Ipv4Addr>().is_ok_and(|a| {
        !a.is_unspecified()
            && !a.is_loopback()
            && !a.is_multicast()
            && !a.is_broadcast()
            && a.to_string() == ip
    })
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
        .timeout(Duration::from_secs(7))
        .no_proxy()
        .user_agent("Mozilla/5.0 SteamConnec/0.2")
        .redirect(reqwest::redirect::Policy::none());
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
            if url == format!("https://{STORE}/") && code == 200 {
                if page(&r.text().await.unwrap_or_default()) {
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
        Err(e) => (false, classify(&e,e.is_timeout()).into()),
    };
    json!({"name":label,"ok":ok,"msg":msg,"ms":start.elapsed().as_millis()})
}
fn classify(e:&(dyn std::error::Error+'static), timeout:bool)->&'static str {
    let mut next=Some(e);
    let mut detail=String::new();
    while let Some(x)=next {
        if let Some(io)=x.downcast_ref::<std::io::Error>() {
            match io.kind() {
                std::io::ErrorKind::ConnectionReset=>return "Reset kết nối (-101)",
                std::io::ErrorKind::ConnectionRefused=>return "TCP bị từ chối",
                std::io::ErrorKind::ConnectionAborted=>return "Kết nối bị hủy",
                _=>{}
            }
        }
        detail.push_str(&x.to_string().to_lowercase());
        next=x.source();
    }
    if detail.contains("10054")||detail.contains("connection reset") { "Reset kết nối (-101)" }
    else if detail.contains("dns error")||detail.contains("lookup address") {"Lỗi DNS"}
    else if timeout {"Hết thời gian"}
    else if ["tls","certificate","schannel","ssl"].iter().any(|s|detail.contains(*s)) {"Lỗi TLS / chứng chỉ"}
    else {"Lỗi kết nối HTTPS"}
}
#[test]
fn reset_is_not_dns(){
    let e=std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    assert_eq!(classify(&e,false),"Reset kết nối (-101)");
}
async fn stage(tcp:bool)->Value {
    let start=Instant::now();
    let result=tokio::time::timeout(Duration::from_secs(5),async {
        if tcp {tokio::net::TcpStream::connect((STORE,443)).await.is_ok()}
        else {tokio::net::lookup_host((STORE,443)).await.is_ok_and(|mut r|r.next().is_some())}
    }).await;
    let ok=matches!(result,Ok(true));
    let name=if tcp {"TCP Store 443"}else{"DNS Store"};
    let msg=if ok {"Thành công"}else if result.is_err() {"Quá 5 giây"}else if tcp {"Không kết nối"}else{"Không có IP"};
    json!({"name":name,"ok":ok,"msg":msg,"ms":start.elapsed().as_millis()})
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
    let addrs = tokio::time::timeout(Duration::from_secs(4), resolve(ip, doh))
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut row = json!({"name":label,"ok":false,"msg":"Không có IPv4"});
    for a in addrs
        .into_iter()
        .filter(|a| {
            valid(&a.to_string()) && !matches!(a,IpAddr::V4(x) if x.is_private()||x.is_link_local())
        })
        .take(4)
    {
        row = probe(label, "https://store.steampowered.com/", Some(a), 0).await;
        row["resolved"]=json!(true);
        if row["ok"] == true {
            break;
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
        (
            "Trang đăng nhập",
            "https://store.steampowered.com/login/",
            0,
        ),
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
    rows
}
#[test]
fn validation() {
    assert!(valid("1.1.1.1"));
    assert!(!valid("1.1.1.1; whoami"));
    assert!(!page("Not Found"));
    assert!(page("store.steampowered.com store_nav"));
}
