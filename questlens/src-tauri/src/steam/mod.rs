
mod network;

use base64::{engine::general_purpose::STANDARD, Engine};
use network::*;
use serde_json::{json, Value};
use std::{os::windows::process::CommandExt, process::Command};
use tauri::{AppHandle, Manager};
type R<T> = Result<T, String>;
fn err(e: impl ToString) -> String {
    e.to_string()
}
fn ps(script: &str) -> R<String> {
    let out=Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").creation_flags(0x08000000).args(["-NoProfile","-NonInteractive","-Command",&format!("$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.Encoding]::UTF8;{script}")]).output().map_err(err)?;
    if !out.status.success() {
        return Err("Lệnh Windows thất bại hoặc bạn đã hủy UAC.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn rule(ip: &str) -> R<String> {
    if !ip.is_empty() && !valid(ip) {
        return Err("IPv4 không hợp lệ".into());
    }
    let payload = STANDARD.encode(
        include_str!("../../scripts/steam-rule.ps1")
            .replace("__IP__", ip)
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    ps(&format!(
        r#"$p=Start-Process -WorkingDirectory "$PSHOME" -FilePath "$PSHOME\powershell.exe" -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile -NonInteractive -EncodedCommand {payload}' -PassThru;if($p.WaitForExit(16000) -and $p.ExitCode -ne 0){{throw 'NRPT'}}"#
    ))
}
fn db(app: &AppHandle) -> R<rusqlite::Connection> {
    let dir = app.path().app_local_data_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let c = rusqlite::Connection::open(dir.join("steam-history.db")).map_err(err)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS checks(id INTEGER PRIMARY KEY,stamp TEXT DEFAULT(datetime('now','localtime')), body TEXT)").map_err(err)?;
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
fn open_store() -> R<String> {
    ps("Start-Process 'steam://openurl/https://store.steampowered.com/'")?;
    Ok("Đã gửi lệnh mở Store. Hãy kiểm tra trong Steam.".into())
}
#[tauri::command]
pub async fn steam_action(app: AppHandle, key: String, arg: String) -> R<String> {
    match key.as_str() {
        "watch" => {
            let p=watch_path(&app)?;
            if arg=="on"{std::fs::write(p,b"1").map_err(err)?}
            else if p.exists(){std::fs::remove_file(p).map_err(err)?}
            Ok("Đã lưu theo dõi Steam.".into())
        },
        "watching"=>Ok(if watch_path(&app)?.exists(){"on"}else{"off"}.into()),
        "repair" => {
            if !valid(&arg) || candidate("DNS", &arg, false).await["ok"] != true {
                return Err("DNS chưa vượt qua kiểm tra Store.".into());
            }
            rule(&arg).map_err(|_|"Không thể áp dụng DNS hoặc kiểm tra lại thất bại. Kiểm tra quyền quản trị và chính sách mạng.".to_string())?;
            if probe("Store", "https://store.steampowered.com/", None, 0).await["ok"] != true {
                rule("")?;
                return Err("Store vẫn lỗi. Đã yêu cầu khôi phục.".into());
            }
            open_store()
        }
        "undo" => {
            rule("")?;
            Ok("Đã gỡ quy tắc DNS của SteamConnec.".into())
        }
        "open" => {
            let r=probe("Store","https://store.steampowered.com/",None,0).await;
            if r["ok"]==true {open_store()} else {
                Err(format!("Store chưa truy cập được ({}). Chưa gửi lệnh mở.",r["msg"]))
            }
        },
        "wifi"=>{ps("Start-Process 'ms-settings:network-wifi'")?;Ok("Kết nối điểm phát 4G/5G rồi chọn Thử lại và mở Store.".into())},
        "status" => ps(
            r#"$x=Get-ItemProperty HKCU:\Software\Valve\Steam -ErrorAction SilentlyContinue;if(Get-Process steam -ErrorAction SilentlyContinue){'Steam đang chạy'}elseif($x.SteamExe){'Đã cài Steam'}else{'Chưa tìm thấy Steam'};if(Get-DnsClientNrptRule -ErrorAction SilentlyContinue | Where-Object Comment -eq 'SteamConnec.v2'){'DNS tạm đang bật'};if(Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name QuestLens -ErrorAction SilentlyContinue){'Tự khởi động'}"#,
        ),
        "startup" => {
            let path = std::env::current_exe()
                .map_err(err)?
                .display()
                .to_string()
                .replace("'", "''");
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
                std::time::UNIX_EPOCH.elapsed().unwrap().as_millis()
            ));
            std::fs::write(&path, serde_json::to_string_pretty(&data).unwrap()).map_err(err)?;
            Ok(path.display().to_string())
        }
        _ => Err("Thao tác không hợp lệ".into()),
    }
}

fn watch_path(app:&AppHandle)->R<std::path::PathBuf>{
    let dir=app.path().app_local_data_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir.join("steam-monitor.enabled"))
}

// The hub WebView is destroyed on minimize. Keep only the opt-in timer in Rust.
pub fn monitor(app:AppHandle){
    tauri::async_runtime::spawn(async move {
        let Ok(path)=watch_path(&app) else{return};
        let mut last:Option<std::time::Instant>=None;
        loop{
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            if !path.exists(){last=None;continue}
            let active=tauri::async_runtime::spawn_blocking(||{
                ps("if(Get-Process steam -ErrorAction SilentlyContinue){'on'}").unwrap_or_default()=="on"
            }).await.unwrap_or(false);
            if !active{last=None;continue}
            if last.is_none_or(|at|at.elapsed().as_secs()>=900){
                last=Some(std::time::Instant::now());
                let _=steam_check(app.clone(),String::new()).await;
            }
        }
    });
}
