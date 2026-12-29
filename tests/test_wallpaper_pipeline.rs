use image::{ImageBuffer, Rgb};
use std::fs;
use std::sync::Mutex;
use tempfile::tempdir;
use twili::wallpaper::{compute_file_id, ingest_wallpapers, scan_wallpapers, WallpaperEntry};

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn test_wallpaper_compute_file_id_deterministic() {
    let p1 = std::path::Path::new("/tmp/sample_wall_a.png");
    let p2 = std::path::Path::new("/tmp/sample_wall_a.png");
    let p3 = std::path::Path::new("/tmp/sample_wall_b.png");

    assert_eq!(compute_file_id(p1), compute_file_id(p2));
    assert_ne!(compute_file_id(p1), compute_file_id(p3));
}

#[test]
fn test_wallpaper_scan_pipeline_and_catalog_json_structure() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp_cache = tempdir().expect("tempdir for cache failed");
    let temp_walls = tempdir().expect("tempdir for wallpapers failed");

    // Point XDG_CACHE_HOME to our temporary sandbox
    std::env::set_var("XDG_CACHE_HOME", temp_cache.path());

    // Generate two synthetic test images
    let img1_path = temp_walls.path().join("sapphire.png");
    let img1: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(200, 200, Rgb([30, 102, 245]));
    img1.save(&img1_path).expect("failed to save img1");

    let img2_path = temp_walls.path().join("peach.png");
    let img2: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(200, 200, Rgb([254, 100, 11]));
    img2.save(&img2_path).expect("failed to save img2");

    // Add an unsupported file that must be ignored
    let text_path = temp_walls.path().join("ignore.txt");
    fs::write(&text_path, "not a wallpaper").expect("failed to write text file");

    // 1. First scan (generates catalog & thumbnails)
    let scan_result = scan_wallpapers(Some(temp_walls.path()));
    assert!(scan_result.is_ok(), "scan_wallpapers failed: {:?}", scan_result.err());

    let entries = scan_result.unwrap();
    assert_eq!(entries.len(), 2, "Expected 2 wallpapers to be indexed");

    for entry in &entries {
        assert_eq!(entry.r#type, "image");
        assert!(entry.dominant_color.starts_with('#'), "dominant_color must be hex");
        assert_eq!(entry.dominant_color.len(), 7, "dominant_color must be 7 chars (#rrggbb)");
        assert!(
            entry.suggested_mode == "dark" || entry.suggested_mode == "light",
            "invalid suggested_mode: {}",
            entry.suggested_mode
        );
        assert!(!entry.suggested_scheme.is_empty(), "suggested_scheme must not be empty");

        // Verify generated thumbnail
        let thumb_path = std::path::Path::new(&entry.thumb);
        assert!(
            thumb_path.is_file(),
            "Thumbnail WebP file does not exist: {}",
            thumb_path.display()
        );
        let thumb_img = image::open(thumb_path);
        assert!(thumb_img.is_ok(), "Generated thumbnail is not a valid image");
    }

    // 2. Validate wallpapers.json catalog written to disk
    let catalog_path = temp_cache.path().join("twili").join("wallpapers.json");
    assert!(catalog_path.is_file(), "wallpapers.json catalog file must exist on disk");

    let catalog_content = fs::read_to_string(&catalog_path).expect("failed to read catalog");
    let catalog_entries: Vec<WallpaperEntry> =
        serde_json::from_str(&catalog_content).expect("catalog JSON parsing failed");
    assert_eq!(catalog_entries.len(), 2);
    assert_eq!(catalog_entries[0].id, entries[0].id);
    assert_eq!(catalog_entries[1].id, entries[1].id);

    // 3. Second scan (cache hit test)
    let cached_scan = scan_wallpapers(Some(temp_walls.path()));
    assert!(cached_scan.is_ok());
    let cached_entries = cached_scan.unwrap();
    assert_eq!(cached_entries.len(), 2);
    assert_eq!(cached_entries[0].id, entries[0].id);
}

#[test]
fn test_wallpaper_ingest_pipeline_contract() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let temp_cache = tempdir().expect("tempdir for cache failed");
    let temp_raw = tempdir().expect("tempdir for raw failed");
    let temp_dest = tempdir().expect("tempdir for dest failed");

    std::env::set_var("XDG_CACHE_HOME", temp_cache.path());

    let img_path = temp_raw.path().join("neon_city.png");
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(400, 300, Rgb([180, 80, 240]));
    img.save(&img_path).expect("failed to save raw image");

    let summary = ingest_wallpapers(Some(temp_raw.path()), Some(temp_dest.path()), true)
        .expect("ingest_wallpapers failed");

    assert_eq!(summary.total, 1, "Total files processed mismatch");
    assert_eq!(summary.imported, 1, "Imported files count mismatch");
    assert_eq!(summary.errors, 0, "Errors count mismatch");
    assert!(!img_path.exists(), "Raw file should be removed after ingest");
    assert!(
        temp_dest.path().join("neon_city.png").is_file(),
        "File should exist in the destination Wallpapers directory"
    );

    let catalog_file = temp_cache.path().join("twili").join("wallpapers.json");
    assert!(catalog_file.is_file(), "wallpapers.json must exist in cache");
    let content = fs::read_to_string(&catalog_file).expect("failed to read wallpapers.json");
    let entries: Vec<WallpaperEntry> =
        serde_json::from_str(&content).expect("failed to parse catalog JSON");
    assert_eq!(entries.len(), 1);
    assert!(
        std::path::Path::new(&entries[0].thumb).is_file(),
        "Generated WebP thumbnail must exist on disk"
    );
}

// ── 40.1 mpvpaper: un solo proceso vivo por socket ───────────────

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

const FAKE_MPVPAPER_PY: &str = r#"#!/usr/bin/env python3
import os, signal, socket, sys, time
sock_path = None
for arg in sys.argv[1:]:
    for tok in arg.split():
        if tok.startswith("input-ipc-server="):
            sock_path = tok.split("=", 1)[1]
pid_file = os.environ.get("FAKE_MPVPAPER_PIDFILE")
if pid_file:
    with open(pid_file, "a") as f:
        f.write(str(os.getpid()) + "\n")
if os.environ.get("FAKE_MPVPAPER_IGNORE_TERM") == "1":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
delay = float(os.environ.get("FAKE_MPVPAPER_DELAY", "0"))
time.sleep(delay)
if sock_path:
    try:
        os.unlink(sock_path)
    except FileNotFoundError:
        pass
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(sock_path)
    srv.listen(8)
    while True:
        conn, _ = srv.accept()
        try:
            conn.settimeout(0.2)
            conn.recv(4096)
        except Exception:
            pass
        conn.close()
"#;

struct FakeMpvpaperEnv {
    _runtime: tempfile::TempDir,
    _bin: tempfile::TempDir,
    fake_path: PathBuf,
    pid_file: PathBuf,
    socket: PathBuf,
    saved: Vec<(&'static str, Option<String>)>,
}

impl FakeMpvpaperEnv {
    fn new(delay: &str) -> Self {
        let runtime = tempfile::tempdir().expect("runtime tempdir");
        let bin = tempfile::tempdir().expect("bin tempdir");
        let fake_path = bin.path().join("mpvpaper");
        fs::write(&fake_path, FAKE_MPVPAPER_PY).expect("write fake mpvpaper");
        fs::set_permissions(&fake_path, fs::Permissions::from_mode(0o755)).expect("chmod fake");
        let pid_file = runtime.path().join("fake-pids.txt");
        let socket = runtime.path().join("twili-mpvpaper.sock");

        let keys = [
            "PATH",
            "XDG_RUNTIME_DIR",
            "FAKE_MPVPAPER_DELAY",
            "FAKE_MPVPAPER_PIDFILE",
            "FAKE_MPVPAPER_IGNORE_TERM",
        ];
        let mut saved = Vec::new();
        for k in keys {
            saved.push((k, std::env::var(k).ok()));
        }
        let orig_path = saved[0].1.clone().unwrap_or_default();
        std::env::set_var("PATH", format!("{}:{}", bin.path().display(), orig_path));
        std::env::set_var("XDG_RUNTIME_DIR", runtime.path());
        std::env::set_var("FAKE_MPVPAPER_DELAY", delay);
        std::env::set_var("FAKE_MPVPAPER_PIDFILE", &pid_file);
        std::env::remove_var("FAKE_MPVPAPER_IGNORE_TERM");

        Self {
            _runtime: runtime,
            _bin: bin,
            fake_path,
            pid_file,
            socket,
            saved,
        }
    }

    fn pids(&self) -> Vec<i32> {
        fs::read_to_string(&self.pid_file)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.trim().parse::<i32>().ok())
            .collect()
    }

    fn cleanup(&self) {
        for pid in self.pids() {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
        }
    }
}

impl Drop for FakeMpvpaperEnv {
    fn drop(&mut self) {
        self.cleanup();
        for (k, v) in &self.saved {
            match v {
                Some(val) => std::env::set_var(k, val),
                None => std::env::remove_var(k),
            }
        }
    }
}

fn pid_running(pid: i32) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{}/stat", pid)) else {
        return false;
    };
    let state = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.trim_start().chars().next());
    matches!(state, Some(c) if c != 'Z' && c != 'X')
}

fn live_pids(pids: &[i32]) -> Vec<i32> {
    pids.iter().copied().filter(|&p| pid_running(p)).collect()
}

fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    cond()
}

fn fake_wall(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    fs::write(&p, b"fake").unwrap();
    p
}

#[test]
fn test_mpvpaper_socket_tarda_3s_y_queda_uno() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let env = FakeMpvpaperEnv::new("3");
    let wall = fake_wall(env._runtime.path(), "wall.png");

    let start = Instant::now();
    twili::wallpaper::apply_mpvpaper(&wall, false).expect("debe esperar al socket");
    let elapsed = start.elapsed();

    assert!(
        elapsed >= Duration::from_millis(2800),
        "debe esperar a que el socket acepte conexión; elapsed={:?}",
        elapsed
    );
    assert!(elapsed < Duration::from_secs(10), "elapsed={:?}", elapsed);
    assert!(env.socket.exists(), "el socket debe existir");
    assert!(twili::wallpaper::is_mpvpaper_alive());
    assert_eq!(live_pids(&env.pids()).len(), 1, "pids={:?}", env.pids());
}

#[test]
fn test_mpvpaper_dos_lanzamientos_simultaneos_dejan_uno() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let env = FakeMpvpaperEnv::new("0.5");
    let wall_a = fake_wall(env._runtime.path(), "a.png");
    let wall_b = fake_wall(env._runtime.path(), "b.png");

    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = [wall_a, wall_b]
        .into_iter()
        .map(|wall| {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                twili::wallpaper::apply_mpvpaper(&wall, false)
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap().expect("lanzamiento simultáneo");
    }

    let pids = env.pids();
    assert_eq!(
        live_pids(&pids).len(),
        1,
        "debe quedar un solo mpvpaper vivo; pids={:?}",
        pids
    );
    assert_eq!(pids.len(), 1, "no debe lanzarse un segundo proceso");
}

#[test]
fn test_mpvpaper_termina_huerfano_mismo_socket_y_respeta_ajenos() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let env = FakeMpvpaperEnv::new("0.2");

    let sock_arg = format!("input-ipc-server={}", env.socket.display());
    let mut orphan = Command::new(&env.fake_path)
        .args(["-o", &sock_arg, "*", "/tmp/old.png"])
        .env("FAKE_MPVPAPER_DELAY", "60")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn orphan");
    let orphan_pid = orphan.id() as i32;
    assert!(wait_until(Duration::from_secs(3), || {
        env.pids().contains(&orphan_pid)
    }));

    let other_sock = format!("input-ipc-server={}", env._runtime.path().join("otro.sock").display());
    let mut foreign_mpv = Command::new(&env.fake_path)
        .args(["-o", &other_sock, "*", "/tmp/other.png"])
        .env("FAKE_MPVPAPER_DELAY", "60")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn foreign mpvpaper");
    let foreign_mpv_pid = foreign_mpv.id() as i32;
    assert!(wait_until(Duration::from_secs(3), || {
        env.pids().contains(&foreign_mpv_pid)
    }));

    let mut foreign_other = Command::new("python3")
        .args([
            "-c",
            "import time; time.sleep(60)",
            &env.socket.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn foreign process");
    let foreign_other_pid = foreign_other.id() as i32;

    let wall = fake_wall(env._runtime.path(), "new.png");
    twili::wallpaper::apply_mpvpaper(&wall, false).expect("lanzar mpvpaper nuevo");

    assert!(
        wait_until(Duration::from_secs(2), || !pid_running(orphan_pid)),
        "el huérfano del mismo socket debe terminar"
    );
    assert!(orphan.try_wait().unwrap().is_some(), "huérfano reapeado");
    assert!(
        pid_running(foreign_mpv_pid),
        "otro mpvpaper con otro socket debe sobrevivir"
    );
    assert!(
        pid_running(foreign_other_pid),
        "un proceso ajeno con el socket como argumento debe sobrevivir"
    );

    let live = live_pids(&env.pids());
    assert_eq!(
        live.len(),
        2,
        "deben quedar el mpvpaper nuevo y el ajeno: {:?}",
        live
    );
    assert!(live.iter().any(|&p| p != foreign_mpv_pid), "falta el nuevo");
    assert!(twili::wallpaper::is_mpvpaper_alive());

    unsafe {
        libc::kill(foreign_mpv_pid, libc::SIGKILL);
        libc::kill(foreign_other_pid, libc::SIGKILL);
    }
    let _ = foreign_mpv.wait();
    let _ = foreign_other.wait();
}

#[test]
fn test_mpvpaper_sin_socket_en_10s_lo_termina_y_devuelve_error() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let env = FakeMpvpaperEnv::new("60");
    let wall = fake_wall(env._runtime.path(), "wall.png");

    let start = Instant::now();
    let result = twili::wallpaper::apply_mpvpaper(&wall, false);
    let elapsed = start.elapsed();

    assert!(result.is_err(), "debe devolver error si no hay socket");
    assert!(
        elapsed >= Duration::from_secs(9) && elapsed < Duration::from_secs(12),
        "debe esperar ~10 s; elapsed={:?}",
        elapsed
    );
    let pids = env.pids();
    assert_eq!(live_pids(&pids).len(), 0, "no debe quedar proceso suelto: {:?}", pids);
}
