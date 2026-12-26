use crate::system::{blocking, ps, run};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use tauri::Manager;
type R<T> = Result<T, String>;
fn endpoints(p: &str) -> R<(&'static str, &'static str)> {
    Ok(match p {
        "router" => (
            "https://openrouter.ai/api/v1/chat/completions",
            "https://openrouter.ai/settings/keys",
        ),
        "groq" => (
            "https://api.groq.com/openai/v1/chat/completions",
            "https://console.groq.com/keys",
        ),
        "claude" => (
            "https://api.anthropic.com/v1/messages",
            "https://platform.claude.com/keys/api-keys",
        ),
        "openai" => (
            "https://api.openai.com/v1/chat/completions",
            "https://platform.openai.com/api-keys",
        ),
        "mistral" => (
            "https://api.mistral.ai/v1/chat/completions",
            "https://console.mistral.ai/api-keys",
        ),
        "gemini" => (
            "https://generativelanguage.googleapis.com/v1beta/interactions",
            "https://aistudio.google.com/apikey",
        ),
        "ollama" => (
            "http://127.0.0.1:11434/v1/chat/completions",
            "https://ollama.com/",
        ),
        _ => return Err("Hãng không hợp lệ".into()),
    })
}
static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(100))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("HTTP client")
});
static LOCAL_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(100))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("Local HTTP client")
});
#[tauri::command]
pub fn open_key_page(provider: String) -> R<()> {
    let url = endpoints(&provider)?.1;
    open_url(url.into())
}
#[tauri::command]
pub fn open_url(url: String) -> R<()> {
    let url = url.trim();
    if !url.starts_with("https://")
        || url.len() > 2048
        || url.bytes().any(|b| b < 0x21 || b == b'"' || b == b'\'' || b == b'\r' || b == b'\n')
    {
        return Err("Liên kết không hợp lệ".into());
    }
    std::process::Command::new(r"C:\Windows\explorer.exe")
        .arg(url)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[derive(Clone)]
struct Slot {
    id: u64,
    key: String,
    saved: bool,
    until: Option<Instant>,
}
#[derive(Default, Clone)]
struct Pool {
    slots: Vec<Slot>,
    active: u64,
    next: u64,
}
static KEYS: LazyLock<Mutex<HashMap<String, Pool>>> = LazyLock::new(Default::default);
fn protect(data: &[u8], save: bool) -> R<Vec<u8>> {
    let input = json!({"save":save,"data":STANDARD.encode(data)});
    let out = run(
        &mut ps(include_str!("../scripts/vault.ps1"))?,
        &input.to_string(),
    )
    .map_err(|_| "Windows không xử lý được kho khóa. Dữ liệu cũ được giữ nguyên.")?;
    STANDARD
        .decode(out)
        .map_err(|_| "Dữ liệu kho khóa không hợp lệ".into())
}
impl Pool {
    fn add(&mut self, key: &str, saved: bool) -> R<()> {
        let key = key.trim();
        if key.len() < 6 || key.len() > 4096 || !key.bytes().all(|x| x.is_ascii_graphic()) {
            return Err("Kiểm tra lại khóa API".into());
        }
        if let Some(s) = self.slots.iter_mut().find(|s| s.key == key) {
            s.saved = saved;
            return Ok(());
        }
        if self.slots.len() >= 100 {
            return Err("Tối đa 100 khóa mỗi hãng".into());
        }
        self.next += 1;
        self.slots.push(Slot {
            id: self.next,
            key: key.into(),
            saved,
            until: None,
        });
        if self.active == 0 {
            self.active = self.next
        }
        Ok(())
    }
    fn load(path: &Path) -> R<Self> {
        let mut p = Self::default();
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(p);
        }
        let raw = protect(&fs::read(path).map_err(|e| e.to_string())?, false)?;
        let v: Value = serde_json::from_slice(&raw).map_err(|_| "Không nhận diện được kho khóa")?;
        let list = v
            .as_array()
            .or_else(|| v["keys"].as_array())
            .ok_or("Không đọc được danh sách khóa")?;
        for k in list {
            p.add(k.as_str().ok_or("Sai định dạng khóa")?, true)?
        }
        Ok(p)
    }
    fn save(&self, path: &Path) -> R<()> {
        let mut saved: Vec<_> = self.slots.iter().filter(|s| s.saved).collect();
        saved.sort_by_key(|s| s.id != self.active);
        if saved.is_empty() {
            return match fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            };
        }
        let encrypted = protect(
            json!(saved.iter().map(|s| &s.key).collect::<Vec<_>>())
                .to_string()
                .as_bytes(),
            true,
        )?;
        let tmp = path.with_extension("tmp");
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| fs::write(&tmp, encrypted))
            .and_then(|_| fs::rename(tmp, path))
            .map_err(|e| e.to_string())
    }
    fn info(&self) -> Value {
        json!({"active":self.active,"slots":self.slots.iter().map(|s|json!({"id":s.id,"saved":s.saved,"hint":format!("••••{}",&s.key[s.key.len()-3..]),"pause":s.until.and_then(|u|u.checked_duration_since(Instant::now())).map_or(0,|d|d.as_secs()+1)})).collect::<Vec<_>>()})
    }
    fn select(&mut self, id: u64) -> R<&mut Slot> {
        self.slots
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| "Khóa không còn tồn tại".into())
    }
}
fn access<T>(dir: PathBuf, p: &str, f: impl FnOnce(&mut Pool, &Path) -> R<T>) -> R<T> {
    endpoints(p)?;
    let mut g = KEYS.lock().map_err(|_| "Kho khóa bị khóa")?;
    let path = dir.join("keys").join(format!("{p}.dpapi"));
    if !g.contains_key(p) {
        g.insert(p.to_owned(), Pool::load(&path)?);
    }
    f(g.get_mut(p).unwrap(), &path)
}
#[tauri::command]
pub async fn ai_key(
    app: tauri::AppHandle,
    provider: String,
    keys: Option<Vec<String>>,
    choose: Option<u64>,
    toggle: Option<u64>,
    remove: Option<u64>,
    persist: Option<bool>,
) -> Result<Value, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    blocking(move || {
        access(dir, &provider, |pool, path| {
            if keys.is_none() && choose.is_none() && toggle.is_none() && remove.is_none() {
                return Ok(pool.info());
            }
            let mut p = pool.clone();
            let save = persist.unwrap_or(false);
            for key in keys.unwrap_or_default() {
                p.add(&key, save)?
            }
            if let Some(id) = choose {
                p.select(id)?;
                p.active = id
            }
            if let Some(id) = toggle {
                p.select(id)?.saved = save
            }
            if let Some(id) = remove {
                p.select(id)?;
                p.slots.retain(|s| s.id != id);
                if id == p.active {
                    p.active = p.slots.first().map_or(0, |s| s.id)
                }
            }
            p.save(path)?;
            *pool = p;
            Ok(pool.info())
        })
    })
    .await
}
#[tauri::command]
pub async fn vision(
    app: tauri::AppHandle,
    provider: String,
    slot: u64,
    body: Value,
) -> Result<Value, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let url = endpoints(&provider)?.0;
    let model = body["model"].as_str().ok_or("Thiếu mô hình")?;
    if model.is_empty()
        || model.len() > 160
        || (provider == "ollama" && model.to_ascii_lowercase().contains("cloud"))
    {
        return Err("Mô hình không hợp lệ".into());
    }
    let body_str = body.to_string();
    if body_str.len() > 48 * 1024 * 1024 {
        return Err("Ảnh quá lớn".into());
    }
    let key = if provider == "ollama" {
        String::new()
    } else {
        let dir_clone = dir.clone();
        let provider_clone = provider.clone();
        blocking(move || {
            access(dir_clone, &provider_clone, |p, _| {
                let s = p.select(slot)?;
                if s.until.is_some_and(|u| u > Instant::now()) {
                    return Err("QUOTA:429".into());
                }
                Ok(s.key.clone())
            })
        })
        .await?
    };

    let client = if provider == "ollama" {
        &*LOCAL_CLIENT
    } else {
        &*HTTP_CLIENT
    };
    let mut req = client
        .post(url)
        .header("content-type", "application/json")
        .body(body_str);
    match provider.as_str() {
        "claude" => {
            req = req
                .header("x-api-key", &key)
                .header("anthropic-version", "2023-06-01");
        }
        "gemini" => {
            req = req
                .header("x-goog-api-key", &key)
                .header("Api-Revision", "2026-05-20");
        }
        "ollama" => {}
        _ => {
            req = req.header("authorization", format!("Bearer {key}"));
        }
    }

    let res = req
        .send()
        .await
        .map_err(|_| "Không gọi được AI. Kiểm tra kết nối và dịch vụ.".to_string())?;
    let status = res.status().as_u16();
    if !(200..300).contains(&status) {
        if matches!(status, 402 | 429) {
            let wait = res
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(60)
                .clamp(1, 86400);
            if provider != "ollama" {
                let _ = blocking(move || {
                    access(dir, &provider, |p, _| {
                        p.select(slot)?.until = Some(Instant::now() + Duration::from_secs(wait));
                        Ok(())
                    })
                })
                .await;
            }
            return Err(format!("QUOTA:{status}"));
        }
        return Err(match status {
            401 | 403 => "Kiểm tra khóa và quyền sử dụng",
            404 | 400 => "Kiểm tra mô hình và khả năng nhận ảnh",
            _ => "Không gọi được AI. Kiểm tra kết nối và dịch vụ.",
        }
        .into());
    }

    let bytes = res
        .bytes()
        .await
        .map_err(|_| "Không đọc được phản hồi từ AI.".to_string())?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("Phản hồi AI quá lớn".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "Dữ liệu AI không hợp lệ".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots() {
        let mut p = Pool::default();
        p.add("secret-test-a", true).unwrap();
        p.add("secret-test-a", false).unwrap();
        assert_eq!(p.slots.len(), 1);
        assert!(!p.slots[0].saved);
        assert!(!p.info().to_string().contains("secret"));
        assert!(endpoints("../keys").is_err());
    }
}

#[cfg(test)]
#[test]
fn dpapi_round_trip() {
    let dir = std::env::temp_dir().join(format!(
        "QuestLens-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("test.dpapi");
    let mut pool = Pool::default();
    pool.add("saved-test-001", true).unwrap();
    pool.add("session-test-002", false).unwrap();
    pool.add("saved-test-003", true).unwrap();
    pool.active = 3;
    pool.save(&file).unwrap();
    let raw = fs::read(&file).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("saved-test"));
    let restored = Pool::load(&file).unwrap();
    assert_eq!(restored.slots.len(), 2);
    assert_eq!(restored.slots[0].key, "saved-test-003");
    assert_eq!(restored.slots[1].key, "saved-test-001");
    fs::write(&file, b"invalid").unwrap();
    assert!(Pool::load(&file).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"invalid");
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
