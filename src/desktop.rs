use clap::Args;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::theme::atomic_write_bytes;
use crate::update::{cmd_exists, expand_target_path};

#[derive(Args, Debug, Clone)]
pub struct ScreenshotArgs {
    #[arg(short, long, help = "Select region interactively with slurp")]
    pub region: bool,
    #[arg(short, long, help = "Freeze screen with wayfreeze while selecting region")]
    pub freeze: bool,
    #[arg(short, long, help = "Capture active window via hyprctl activewindow")]
    pub window: bool,
    #[arg(long, help = "Open capture in swappy for annotation")]
    pub swappy: bool,
    #[arg(long, help = "Extract text from selected region using tesseract OCR")]
    pub ocr: bool,
    #[arg(short, long, help = "Output directory (default: ~/Pictures/Screenshots)")]
    pub output: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct RecordArgs {
    #[arg(short, long, help = "Record selected region with slurp")]
    pub region: bool,
    #[arg(short, long, help = "Include system audio (wf-recorder --audio)")]
    pub sound: bool,
    #[arg(short, long, help = "Toggle pause/resume on active recording (SIGUSR1)")]
    pub pause: bool,
    #[arg(short, long, help = "Copy output path to clipboard when stopped")]
    pub clipboard: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ClipboardArgs {
    #[arg(short, long, help = "Delete selected entry from cliphist")]
    pub delete: bool,
    #[arg(long, help = "Wipe entire cliphist history")]
    pub wipe: bool,
}

#[derive(Args, Debug, Clone)]
pub struct EmojiArgs {
    #[arg(short, long, help = "Open dmenu picker and copy selection to clipboard")]
    pub picker: bool,
    #[arg(short, long, help = "Fetch Unicode emoji catalog to ~/.local/share/twili/emojis.json")]
    pub fetch: bool,
}

fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn is_wf_recorder_pid(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .map(|c| c.trim() == "wf-recorder")
        .unwrap_or(false)
}

pub fn find_dmenu_launcher() -> Option<(&'static str, Vec<&'static str>)> {
    if cmd_exists("fuzzel") {
        Some(("fuzzel", vec!["--dmenu"]))
    } else if cmd_exists("rofi") {
        Some(("rofi", vec!["-dmenu"]))
    } else if cmd_exists("walker") {
        Some(("walker", vec!["--dmenu"]))
    } else {
        None
    }
}

fn run_dmenu(prompt: &str, input: &str) -> Result<String, String> {
    let (bin, mut args) = find_dmenu_launcher()
        .ok_or("No se encontró lanzador dmenu (fuzzel, rofi o walker)")?;
    if bin == "fuzzel" {
        args.push("--prompt");
        args.push(prompt);
    } else if bin == "rofi" {
        args.push("-p");
        args.push(prompt);
    }
    let mut child = Command::new(bin)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{bin}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| format!("{bin}: {e}"))?;
    if !out.status.success() {
        return Err("Selección cancelada".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn wl_copy(mime: Option<&str>, data: &[u8]) -> Result<(), String> {
    let mut cmd = Command::new("wl-copy");
    if let Some(m) = mime {
        cmd.args(["--type", m]);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("wl-copy: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(data).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("wl-copy falló".into());
    }
    Ok(())
}

fn select_slurp_region(freeze: bool) -> Result<String, String> {
    let mut freezer = if freeze && cmd_exists("wayfreeze") {
        Command::new("wayfreeze").spawn().ok()
    } else {
        None
    };
    let out = Command::new("slurp")
        .output()
        .map_err(|e| format!("slurp: {e}"));
    if let Some(ref mut f) = freezer {
        let _ = f.kill();
        let _ = f.wait();
    }
    let out = out?;
    if !out.status.success() {
        return Err("Selección de región cancelada".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn build_grim_args(region: Option<&str>, out_path: &Path) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(reg) = region {
        args.push("-g".into());
        args.push(reg.to_string());
    }
    args.push(out_path.to_string_lossy().to_string());
    args
}

pub fn parse_active_window_geometry(raw_json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(raw_json).ok()?;
    let at = v.get("at")?.as_array()?;
    let size = v.get("size")?.as_array()?;
    let x = at.first()?.as_i64()?;
    let y = at.get(1)?.as_i64()?;
    let w = size.first()?.as_i64()?;
    let h = size.get(1)?.as_i64()?;
    if w <= 0 || h <= 0 {
        return None;
    }
    Some(format!("{x},{y} {w}x{h}"))
}

fn active_window_region() -> Option<String> {
    let out = Command::new("hyprctl").args(["-j", "activewindow"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_active_window_geometry(&String::from_utf8_lossy(&out.stdout))
}

fn run_ocr(freeze: bool) -> Result<(), String> {
    if !cmd_exists("tesseract") {
        let _ = Command::new("notify-send")
            .args(["-a", "Twili", "-i", "dialog-warning", "OCR no disponible", "tesseract no está instalado."])
            .spawn();
        return Err("tesseract no está instalado".into());
    }
    let region = select_slurp_region(freeze)?;
    let grim_out = Command::new("grim")
        .args(["-g", &region, "-"])
        .output()
        .map_err(|e| format!("grim: {e}"))?;
    if !grim_out.status.success() {
        return Err("grim falló al capturar región para OCR".into());
    }

    let langs = Command::new("tesseract")
        .arg("--list-langs")
        .output()
        .ok()
        .filter(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim() == "spa"))
        .map(|_| "spa+eng")
        .unwrap_or("eng");

    let mut tess = Command::new("tesseract")
        .args(["-", "-", "-l", langs])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("tesseract: {e}"))?;
    if let Some(mut stdin) = tess.stdin.take() {
        let _ = stdin.write_all(&grim_out.stdout);
    }
    let tess_out = tess.wait_with_output().map_err(|e| format!("tesseract: {e}"))?;
    let text = String::from_utf8_lossy(&tess_out.stdout).trim().to_string();

    if text.is_empty() {
        let _ = Command::new("notify-send")
            .args(["-a", "Twili", "-i", "dialog-information", "OCR", "No se detectó texto en el área."])
            .spawn();
    } else {
        let _ = wl_copy(None, text.as_bytes());
        let preview: String = text.chars().take(120).collect();
        let _ = Command::new("notify-send")
            .args(["-a", "Twili", "-i", "accessories-text-editor", "Texto OCR copiado", &preview])
            .spawn();
        println!("{text}");
    }
    Ok(())
}

pub fn run_screenshot(args: ScreenshotArgs) -> Result<(), String> {
    if args.ocr {
        return run_ocr(args.freeze);
    }

    let region = if args.window {
        match active_window_region() {
            Some(r) => Some(r),
            None => Some(select_slurp_region(args.freeze)?),
        }
    } else if args.region {
        Some(select_slurp_region(args.freeze)?)
    } else {
        None
    };

    if args.swappy {
        let tmp_path = std::env::temp_dir().join(format!(
            "twili-swappy-{}-{}.png",
            epoch_secs(),
            std::process::id()
        ));
        let grim_args = build_grim_args(region.as_deref(), &tmp_path);
        let status = Command::new("grim")
            .args(&grim_args)
            .status()
            .map_err(|e| format!("grim: {e}"))?;
        if !status.success() {
            let _ = fs::remove_file(&tmp_path);
            return Err("grim falló al capturar pantalla".into());
        }
        if cmd_exists("swappy") {
            let _ = Command::new("swappy").args(["-f", &tmp_path.to_string_lossy()]).status();
        } else if let Ok(bytes) = fs::read(&tmp_path) {
            let _ = wl_copy(Some("image/png"), &bytes);
            let _ = Command::new("notify-send")
                .args(["-a", "Twili", "-i", "camera-photo", "Captura copiada", "Instala swappy para anotar."])
                .spawn();
        }
        let _ = fs::remove_file(&tmp_path);
        return Ok(());
    }

    let out_dir = args
        .output
        .unwrap_or_else(|| expand_target_path("$HOME/Pictures/Screenshots"));
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let dest = out_dir.join(format!(
        "screenshot-{}-{}.png",
        epoch_secs(),
        std::process::id()
    ));

    let grim_args = build_grim_args(region.as_deref(), &dest);
    let status = Command::new("grim")
        .args(&grim_args)
        .status()
        .map_err(|e| format!("grim: {e}"))?;
    if !status.success() {
        return Err("grim falló al capturar pantalla".into());
    }

    if let Ok(bytes) = fs::read(&dest) {
        let _ = wl_copy(Some("image/png"), &bytes);
    }

    let _ = Command::new("notify-send")
        .args([
            "-a",
            "Twili",
            "-i",
            dest.to_str().unwrap_or("camera-photo"),
            "Captura guardada",
            &format!("{} (copiada al portapapeles)", dest.display()),
        ])
        .spawn();

    println!("{}", dest.display());
    Ok(())
}

pub fn record_pid_path() -> PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(base).join("twili-record.pid")
}

pub fn write_record_pid(pid_file: &Path, pid: i32, out_path: &Path) -> Result<(), String> {
    let body = format!("{pid}\n{}\n", out_path.display());
    atomic_write_bytes(pid_file, body.as_bytes(), 0o644)
}

pub fn read_record_pid(pid_file: &Path) -> Option<(i32, PathBuf)> {
    let raw = fs::read_to_string(pid_file).ok()?;
    let mut lines = raw.lines();
    let pid: i32 = lines.next()?.trim().parse().ok()?;
    let path = PathBuf::from(lines.next().unwrap_or("").trim());
    Some((pid, path))
}

pub fn build_wf_recorder_args(region: Option<&str>, sound: bool, out_path: &Path) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(reg) = region {
        args.push("-g".into());
        args.push(reg.to_string());
    }
    if sound {
        args.push("--audio".into());
    }
    args.push("-f".into());
    args.push(out_path.to_string_lossy().to_string());
    args
}

pub fn run_record(args: RecordArgs) -> Result<(), String> {
    let pid_file = record_pid_path();

    if args.pause {
        let (pid, _) = read_record_pid(&pid_file)
            .ok_or("No hay ninguna grabación activa para pausar")?;
        if !is_wf_recorder_pid(pid) {
            let _ = fs::remove_file(&pid_file);
            return Err("El PID registrado ya no corresponde a wf-recorder".into());
        }
        unsafe { libc::kill(pid, libc::SIGUSR1) };
        return Ok(());
    }

    if let Some((pid, saved_path)) = read_record_pid(&pid_file) {
        if is_wf_recorder_pid(pid) && unsafe { libc::kill(pid, 0) } == 0 {
            unsafe { libc::kill(pid, libc::SIGINT) };
            let mut stopped = false;
            for _ in 0..40 {
                if !is_wf_recorder_pid(pid) {
                    stopped = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            if !stopped {
                return Err("wf-recorder no se detuvo tras SIGINT; la grabación sigue activa".into());
            }
            let _ = fs::remove_file(&pid_file);
            let _ = Command::new("quickshell").args(["ipc", "call", "capture", "syncRecord"]).spawn();
            if args.clipboard {
                let _ = wl_copy(None, saved_path.to_string_lossy().as_bytes());
            }
            let _ = Command::new("notify-send")
                .args([
                    "-a",
                    "Twili",
                    "-u",
                    "normal",
                    "-i",
                    "camera-video",
                    "Grabación detenida",
                    &format!("Guardada en {}", saved_path.display()),
                ])
                .spawn();
            println!("{}", saved_path.display());
            return Ok(());
        }
        let _ = fs::remove_file(&pid_file);
    }

    let rec_dir = expand_target_path("$HOME/Videos/Recordings");
    fs::create_dir_all(&rec_dir).map_err(|e| e.to_string())?;
    let out_path = rec_dir.join(format!(
        "recording-{}-{}.mp4",
        epoch_secs(),
        std::process::id()
    ));

    let region = if args.region {
        Some(select_slurp_region(false)?)
    } else {
        None
    };

    let wf_args = build_wf_recorder_args(region.as_deref(), args.sound, &out_path);
    let child = Command::new("wf-recorder")
        .args(&wf_args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("wf-recorder: {e}"))?;

    write_record_pid(&pid_file, child.id() as i32, &out_path)?;
    let _ = Command::new("quickshell").args(["ipc", "call", "capture", "syncRecord"]).spawn();
    println!("Grabando -> {} (PID {})", out_path.display(), child.id());
    Ok(())
}

pub fn run_clipboard(args: ClipboardArgs) -> Result<(), String> {
    if args.wipe {
        let status = Command::new("cliphist")
            .arg("wipe")
            .status()
            .map_err(|e| format!("cliphist wipe: {e}"))?;
        if !status.success() {
            return Err("cliphist wipe falló".into());
        }
        return Ok(());
    }

    let list_out = Command::new("cliphist")
        .arg("list")
        .output()
        .map_err(|e| format!("cliphist list: {e}"))?;
    if !list_out.status.success() {
        return Err("cliphist list falló".into());
    }
    let list_str = String::from_utf8_lossy(&list_out.stdout);
    let prompt = if args.delete { "del > " } else { "clip > " };
    let chosen = run_dmenu(prompt, &list_str)?;
    if chosen.is_empty() {
        return Ok(());
    }

    if args.delete {
        let mut child = Command::new("cliphist")
            .arg("delete")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cliphist delete: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(chosen.as_bytes());
        }
        let _ = child.wait();
    } else {
        let mut child = Command::new("cliphist")
            .arg("decode")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cliphist decode: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(chosen.as_bytes());
        }
        let decoded = child.wait_with_output().map_err(|e| e.to_string())?;
        if decoded.status.success() {
            wl_copy(None, &decoded.stdout)?;
        }
    }
    Ok(())
}

pub fn load_emoji_entries(emojis_json: &Path, glyphs_json: &Path) -> Vec<String> {
    let mut entries = Vec::new();

    if let Ok(raw) = fs::read_to_string(emojis_json) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        entries.push(s.to_string());
                    } else if let (Some(ch), Some(name)) = (item["char"].as_str(), item["name"].as_str()) {
                        entries.push(format!("{ch} {name}"));
                    }
                }
            } else if let Some(obj) = val.as_object() {
                for (ch, meta) in obj {
                    let name = meta["name"].as_str().unwrap_or("");
                    entries.push(format!("{ch} {name}").trim().to_string());
                }
            }
        }
    }

    if let Ok(raw) = fs::read_to_string(glyphs_json) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(cats) = val["categories"].as_array() {
                for cat in cats {
                    if let Some(items) = cat["items"].as_array() {
                        for item in items {
                            if let Some(ch) = item["glyph"].as_str().or_else(|| item["char"].as_str()) {
                                let name = item["name"].as_str().unwrap_or("");
                                entries.push(format!("{ch} {name}").trim().to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    if entries.is_empty() {
        entries.extend(
            [
                "😀 grinning face",
                "🔥 fire",
                "🚀 rocket",
                "✔ check mark",
                "⚠ warning",
                "󰣇 arch linux",
                "󰖨 sun",
                "󰖔 moon",
            ]
            .into_iter()
            .map(String::from),
        );
    }

    entries
}

pub fn run_emoji(args: EmojiArgs) -> Result<(), String> {
    let emojis_path = expand_target_path("$XDG_DATA_HOME/twili/emojis.json");
    let glyphs_path = expand_target_path("$XDG_CONFIG_HOME/quickshell/data/glyphs.json");

    if args.fetch {
        let out = Command::new("curl")
            .args([
                "-fsSL",
                "https://unpkg.com/unicode-emoji-json@0.6.0/data-by-emoji.json",
            ])
            .output()
            .map_err(|e| format!("curl: {e}"))?;
        if !out.status.success() {
            return Err("No se pudo descargar el catálogo de emojis".into());
        }
        atomic_write_bytes(&emojis_path, &out.stdout, 0o644)?;
        println!("Catálogo guardado en {}", emojis_path.display());
        if !args.picker {
            return Ok(());
        }
    }

    let entries = load_emoji_entries(&emojis_path, &glyphs_path);
    if args.picker || !args.fetch {
        let chosen = run_dmenu("emoji > ", &entries.join("\n"))?;
        if let Some(token) = chosen.split_whitespace().next() {
            wl_copy(None, token.as_bytes())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_grim_and_wf_recorder_args() {
        let img = Path::new("/tmp/shot.png");
        assert_eq!(build_grim_args(None, img), vec!["/tmp/shot.png"]);
        assert_eq!(
            build_grim_args(Some("10,20 300x200"), img),
            vec!["-g", "10,20 300x200", "/tmp/shot.png"]
        );

        let vid = Path::new("/tmp/rec.mp4");
        assert_eq!(
            build_wf_recorder_args(Some("0,0 1280x720"), true, vid),
            vec!["-g", "0,0 1280x720", "--audio", "-f", "/tmp/rec.mp4"]
        );
        assert_eq!(
            build_wf_recorder_args(None, false, vid),
            vec!["-f", "/tmp/rec.mp4"]
        );
    }

    #[test]
    fn test_record_pid_state_roundtrip_and_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let pid_file = tmp.path().join("twili-record.pid");
        let rec_path = tmp.path().join("recording-1.mp4");

        write_record_pid(&pid_file, 4242, &rec_path).unwrap();
        let (pid, parsed_path) = read_record_pid(&pid_file).unwrap();
        assert_eq!(pid, 4242);
        assert_eq!(parsed_path, rec_path);

        fs::remove_file(&pid_file).unwrap();
        assert!(read_record_pid(&pid_file).is_none());
    }

    #[test]
    fn test_load_emoji_entries_from_glyphs_and_emojis_json() {
        let tmp = tempfile::tempdir().unwrap();
        let emojis = tmp.path().join("emojis.json");
        let glyphs = tmp.path().join("glyphs.json");

        fs::write(&emojis, r#"{"🚀":{"name":"rocket"}}"#).unwrap();
        fs::write(
            &glyphs,
            r#"{"categories":[{"items":[{"glyph":"󰣇","name":"arch"}]}]}"#,
        )
        .unwrap();

        let entries = load_emoji_entries(&emojis, &glyphs);
        assert!(entries.contains(&"🚀 rocket".to_string()));
        assert!(entries.contains(&"󰣇 arch".to_string()));
    }

    #[test]
    fn test_is_wf_recorder_pid_rejects_non_matching_proc() {
        let self_pid = std::process::id() as i32;
        assert!(!is_wf_recorder_pid(self_pid));
        assert!(!is_wf_recorder_pid(-1));
    }

    #[test]
    fn test_parse_active_window_geometry_and_screenshot_flags() {
        assert_eq!(
            parse_active_window_geometry(r#"{"at":[100,200],"size":[800,600]}"#),
            Some("100,200 800x600".to_string())
        );
        assert_eq!(parse_active_window_geometry(r#"{"at":[0,0],"size":[0,600]}"#), None);
        assert_eq!(parse_active_window_geometry("invalid"), None);

        use clap::Parser;
        #[derive(Parser)]
        struct TestCli {
            #[command(flatten)]
            args: ScreenshotArgs,
        }
        let parsed = TestCli::try_parse_from(["twili", "-w", "--swappy", "--ocr", "-r", "-f"]).unwrap();
        assert!(parsed.args.window);
        assert!(parsed.args.swappy);
        assert!(parsed.args.ocr);
        assert!(parsed.args.region);
        assert!(parsed.args.freeze);
    }
}
