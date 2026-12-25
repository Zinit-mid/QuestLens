mod network;

use base64::{engine::general_purpose::STANDARD, Engine};
use network::*;
use serde_json::{json, Value};
use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

type R<T> = Result<T, String>;

fn err(e: impl ToString) -> String {
    e.to_string()
}

fn ps(script: &str) -> R<String> {
    let out = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.Encoding]::UTF8;{script}"
            ),
        ])
        .output()
        .map_err(err)?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let lower = stderr.to_lowercase();
        if lower.contains("canceled by the user") || lower.contains("1223") {
            return Err("Bạn đã hủy xác nhận quyền quản trị (UAC).".into());
        }
        if !stderr.is_empty() {
            return Err(format!("Lệnh Windows thất bại: {stderr}"));
        }
        return Err("Lệnh Windows thất bại hoặc bạn đã hủy UAC.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn rule(ip: &str) -> R<String> {
    if !ip.is_empty() && !valid(ip) {
        return Err("IPv4 không hợp lệ".into());
    }
    let (ip2, ip6) = if ip.is_empty() { ("", "") } else { pair(ip) };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let log_path: PathBuf = std::env::temp_dir().join(format!(
        "questlens-steam-{}-{stamp}.txt",
        std::process::id()
    ));
    let log_escaped = log_path.display().to_string().replace('\'', "''");
    let script = include_str!("../../scripts/steam-rule.ps1")
        .replace("__IP__", ip)
        .replace("__IP2__", ip2)
        .replace("__IP6__", ip6)
        .replace("__LOG__", &log_escaped);
    let payload = STANDARD.encode(
        script
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let run = ps(&format!(
        r#"$p=Start-Process -WorkingDirectory "$PSHOME" -FilePath "$PSHOME\powershell.exe" -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile -NonInteractive -EncodedCommand {payload}' -PassThru;if(!$p.WaitForExit(35000)){{throw 'Quá thời gian áp dụng DNS (35 giây).'}};if($p.ExitCode -ne 0){{throw ('EXIT:'+$p.ExitCode)}}"#
    ));
    let logged = std::fs::read_to_string(&log_path).unwrap_or_default();
    let _ = std::fs::remove_file(&log_path);
    let logged = logged.trim();

    if let Some(msg) = logged.strip_prefix("ERR|") {
        return Err(msg.to_string());
    }
    if let Some(rest) = logged.strip_prefix("OK|") {
        let msg = rest.split_once('|').map(|(_, m)| m).unwrap_or(rest);
        return Ok(msg.to_string());
    }
    match run {
        Ok(_) => Ok(if ip.is_empty() {
            "Đã khôi phục DNS về trạng thái ban đầu.".into()
        } else {
            format!("Đã áp dụng DNS {ip}.")
        }),
        Err(e) => Err(e),
    }
}

fn db(app: &AppHandle) -> R<rusqlite::Connection> {
    let dir = app.path().app_local_data_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let c = rusqlite::Connection::open(dir.join("steam-history.db")).map_err(err)?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS checks(id INTEGER PRIMARY KEY,stamp TEXT DEFAULT(datetime('now','localtime')), body TEXT)",
    )
    .map_err(err)?;
    Ok(c)
}

#[tauri::command]
pub async fn steam_check(app: AppHandle, custom: String) -> R<Vec<Value>> {
    let rows = scan(custom).await;
    let c = db(&app)?;
    c.execute(
        "INSERT INTO checks(body) VALUES(?)",
        [json!(rows).to_string()],
    )
    .map_err(err)?;
    c.execute(
        "DELETE FROM checks WHERE id <= (SELECT MAX(id)-100 FROM checks)",
        [],
    )
    .map_err(err)?;
    Ok(rows)
}

fn open_store(refresh_web: bool) -> R<String> {
    let mut refreshed = false;
    if refresh_web {
        if let Ok(out) = Command::new(r"C:\Windows\System32\taskkill.exe")
            .creation_flags(0x08000000)
            .args(["/F", "/IM", "steamwebhelper.exe"])
            .output()
        {
            if out.status.success() {
                refreshed = true;
                std::thread::sleep(std::time::Duration::from_millis(700));
            }
        }
    }
    let status = Command::new(r"C:\Windows\System32\cmd.exe")
        .creation_flags(0x08000000)
        .args(["/C", "start", "", "steam://openurl/https://store.steampowered.com/"])
        .status()
        .map_err(err)?;
    if !status.success() {
        return Err("Không gửi được lệnh mở Store tới Steam.".into());
    }
    if refreshed {
        Ok("Đã làm mới trình duyệt Steam và gửi lệnh mở Store.".into())
    } else {
        Ok("Đã gửi lệnh mở Store. Hãy kiểm tra trong Steam.".into())
    }
}

#[tauri::command]
pub async fn steam_action(app: AppHandle, key: String, arg: String) -> R<String> {
    match key.as_str() {
        "watch" => {
            let p = watch_path(&app)?;
            if arg == "on" {
                std::fs::write(p, b"1").map_err(err)?
            } else if p.exists() {
                std::fs::remove_file(p).map_err(err)?
            }
            Ok("Đã lưu theo dõi Steam.".into())
        }
        "watching" => Ok(if watch_path(&app)?.exists() {
            "on"
        } else {
            "off"
        }
        .into()),
        "repair" => {
            if !valid(&arg) || candidate("DNS", &arg, false).await["ok"] != true {
                return Err("DNS chưa vượt qua kiểm tra Store.".into());
            }
            let applied_msg = tauri::async_runtime::spawn_blocking(move || rule(&arg))
                .await
                .map_err(err)??;
            let check = probe("Store", "https://store.steampowered.com/", None, 0).await;
            if check["ok"] != true {
                let _ = tauri::async_runtime::spawn_blocking(|| rule("")).await;
                return Err(format!(
                    "Store vẫn lỗi ({}). Đã tự khôi phục DNS.",
                    check["msg"].as_str().unwrap_or("Không rõ lỗi")
                ));
            }
            let open_msg = tauri::async_runtime::spawn_blocking(|| open_store(true))
                .await
                .map_err(err)??;
            Ok(format!("{applied_msg} {open_msg}"))
        }
        "undo" => tauri::async_runtime::spawn_blocking(|| rule(""))
            .await
            .map_err(err)?,
        "open" => {
            let r = probe("Store", "https://store.steampowered.com/", None, 0).await;
            if r["ok"] == true {
                tauri::async_runtime::spawn_blocking(|| open_store(false))
                    .await
                    .map_err(err)?
            } else {
                Err(format!(
                    "Store chưa truy cập được ({}). Chưa gửi lệnh mở.",
                    r["msg"].as_str().unwrap_or("Lỗi kết nối")
                ))
            }
        }
        "wifi" => {
            ps("Start-Process 'ms-settings:network-wifi'")?;
            Ok("Kết nối điểm phát 4G/5G rồi chọn Thử lại và mở Store.".into())
        }
        "status" => tauri::async_runtime::spawn_blocking(|| {
            ps(
                r#"$x=Get-ItemProperty HKCU:\Software\Valve\Steam -ErrorAction SilentlyContinue;if(Get-Process steam -ErrorAction SilentlyContinue){'Steam đang chạy'}elseif($x.SteamExe){'Đã cài Steam'}else{'Chưa tìm thấy Steam'};if(Get-DnsClientNrptRule -ErrorAction SilentlyContinue | Where-Object { $_.Comment -in @('SteamConnec.v2','QuestLens.Steam') }){'DNS Steam (NRPT) đang bật'};if(Test-Path -LiteralPath (Join-Path $env:ProgramData 'QuestLens\steam-dns-backup.json')){'DNS Steam (Card mạng) đang bật'};if(Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name QuestLens -ErrorAction SilentlyContinue){'Tự khởi động'}"#,
            )
        })
        .await
        .map_err(err)?,
        "startup" => {
            let path = std::env::current_exe()
                .map_err(err)?
                .display()
                .to_string()
                .replace('\'', "''");
            let cmd = if arg == "on" {
                format!(
                    r#"New-Item -Path HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -ErrorAction SilentlyContinue | Out-Null;Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name QuestLens -Value '"{path}"'"#
                )
            } else {
                r#"Remove-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name QuestLens -ErrorAction SilentlyContinue"#.into()
            };
            ps(&cmd)?;
            Ok("Đã lưu tùy chọn khởi động.".into())
        }
        "history" | "export" => {
            let c = db(&app)?;
            let mut q = c
                .prepare("SELECT stamp,body FROM checks ORDER BY id DESC")
                .map_err(err)?;
            let data = q
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(err)?;
            if key == "history" {
                return Ok(json!(data).to_string());
            }
            let path = app.path().download_dir().map_err(err)?.join(format!(
                "QuestLens-Steam-{}.json",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
            ));
            std::fs::write(&path, serde_json::to_string_pretty(&data).unwrap()).map_err(err)?;
            Ok(path.display().to_string())
        }
        _ => Err("Thao tác không hợp lệ".into()),
    }
}

fn watch_path(app: &AppHandle) -> R<PathBuf> {
    let dir = app.path().app_local_data_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir.join("steam-monitor.enabled"))
}

// The hub WebView is destroyed on minimize. Keep only the opt-in timer in Rust.
pub fn monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Ok(path) = watch_path(&app) else { return };
        let mut last: Option<std::time::Instant> = None;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            if !path.exists() {
                last = None;
                continue;
            }
            let active = tauri::async_runtime::spawn_blocking(|| {
                ps("if(Get-Process steam -ErrorAction SilentlyContinue){'on'}")
                    .unwrap_or_default()
                    == "on"
            })
            .await
            .unwrap_or(false);
            if !active {
                last = None;
                continue;
            }
            if last.is_none_or(|at| at.elapsed().as_secs() >= 900) {
                last = Some(std::time::Instant::now());
                let _ = steam_check(app.clone(), String::new()).await;
            }
        }
    });
}
