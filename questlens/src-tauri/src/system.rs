use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
};
use tauri::Manager;
pub fn ps(script: &str) -> Result<Command, String> {
    let root = std::env::var_os("SystemRoot").ok_or("Thiếu SystemRoot")?;
    let mut c =
        Command::new(PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    c.creation_flags(0x08000000).args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        script,
    ]);
    Ok(c)
}
pub fn run(cmd: &mut Command, input: &str) -> Result<String, String> {
    let mut p = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let write = p.stdin.take().unwrap().write_all(input.as_bytes());
    let out = p.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    write.map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn read_text(image: String) -> Result<String, String> {
    blocking(move || {
        if image.len() > 64 * 1024 * 1024 {
            return Err("Ảnh quá lớn".into());
        }
        if let Some(s) = image.strip_prefix("WEB:") {
            return crate::phone::command(s);
        }
        run(&mut ps(include_str!("../scripts/ocr.ps1"))?, &image)
    })
    .await
}
#[tauri::command]
pub async fn update(app: tauri::AppHandle, want: Option<String>) -> Result<String, String> {
    blocking(move || {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _busy = LOCK.try_lock().map_err(|_| "Đang cập nhật")?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let want = want.unwrap_or_default();
        if !want.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Err("Phiên bản không hợp lệ".into());
        }
        let res = run(
            ps(include_str!("../scripts/check.ps1"))?
                .env("QL_CURRENT", env!("CARGO_PKG_VERSION"))
                .env("QL_WANT", &want)
                .env("QL_EXE", &exe),
            "",
        )?;
        if want.is_empty() || res == "current" {
            return Ok(res);
        }
        let (stage, hash) = res.split_once('|').ok_or("Cập nhật không hợp lệ")?;
        if std::path::Path::new(stage).parent() != exe.parent()
            || !std::path::Path::new(stage)
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(".questlens-"))
            || hash.len() != 64
        {
            return Err("Thư mục cập nhật không hợp lệ".into());
        }
        ps(include_str!("../scripts/apply.ps1"))?
            .env("QUESTLENS_APP", exe)
            .env("QL_PID", std::process::id().to_string())
            .env("QL_STAGE", stage)
            .env("QL_HASH", hash)
            .spawn()
            .map_err(|e| e.to_string())?;
        crate::web::stop_on_exit();
        app.state::<tay_cam_viet::Controller>().stop();
        app.exit(0);
        Ok("restart".into())
    })
    .await
}
