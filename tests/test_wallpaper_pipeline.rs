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
    let _env_lock = ENV_LOCK.lock().expect("environment lock poisoned");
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
    let _env_lock = ENV_LOCK.lock().expect("environment lock poisoned");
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
