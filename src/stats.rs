use serde::Serialize;
use std::fs;

#[derive(Serialize)]
pub struct DiskStats {
    pub mount: String,
    pub used: String,
    pub total: String,
    pub pct: u32,
}

#[derive(Serialize)]
pub struct HardwareStats {
    pub cpu_total: u64,
    pub cpu_idle: u64,
    pub cpu_temp: u32,
    pub temp: u32,
    pub igpu_temp: u32,
    pub nvme_temp: u32,
    pub fan1: u32,
    pub fan2: u32,
    pub igpu_pct: u32,
    pub igpu_freq: String,
    pub freq: String,
    pub mem_total: u64,
    pub mem_avail: u64,
    pub rx: u64,
    pub tx: u64,
    pub iface: String,
    pub profile: String,
    pub disks: Vec<DiskStats>,
}

fn read_proc_stat() -> (u64, u64) {
    if let Ok(content) = fs::read_to_string("/proc/stat") {
        if let Some(line) = content.lines().next() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 8 {
                let user: u64 = parts[1].parse().unwrap_or(0);
                let nice: u64 = parts[2].parse().unwrap_or(0);
                let system: u64 = parts[3].parse().unwrap_or(0);
                let idle: u64 = parts[4].parse().unwrap_or(0);
                let iowait: u64 = parts[5].parse().unwrap_or(0);
                let irq: u64 = parts[6].parse().unwrap_or(0);
                let softirq: u64 = parts[7].parse().unwrap_or(0);
                let steal: u64 = parts.get(8).and_then(|v| v.parse().ok()).unwrap_or(0);

                let total = user + nice + system + idle + iowait + irq + softirq + steal;
                let idle_all = idle + iowait;
                return (total, idle_all);
            }
        }
    }
    (0, 0)
}

fn read_temp(path: &str) -> u32 {
    if let Ok(s) = fs::read_to_string(path) {
        if let Ok(mut t) = s.trim().parse::<u32>() {
            if t > 200 {
                t /= 1000;
            }
            return t;
        }
    }
    0
}

fn find_hwmon_temp(name_hint: &str) -> u32 {
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(name) = fs::read_to_string(path.join("name")) {
                if name.trim().contains(name_hint) {
                    let temp = read_temp(path.join("temp1_input").to_str().unwrap_or(""));
                    if temp > 0 {
                        return temp;
                    }
                }
            }
        }
    }
    0
}

fn find_fan_rpm() -> u32 {
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let fan_file = entry.path().join("fan1_input");
            if let Ok(s) = fs::read_to_string(fan_file) {
                if let Ok(rpm) = s.trim().parse::<u32>() {
                    if rpm > 0 {
                        return rpm;
                    }
                }
            }
        }
    }
    0
}

fn read_igpu_stats() -> (u32, String) {
    let mut pct = 0;
    let mut freq_mhz = 0;

    if let Ok(s) = fs::read_to_string("/sys/class/drm/card1/device/gpu_busy_percent") {
        pct = s.trim().parse::<u32>().unwrap_or(0);
    }

    if let Ok(entries) = fs::read_dir("/sys/class/drm/card1/device/hwmon") {
        for entry in entries.flatten() {
            let freq_path = entry.path().join("freq1_input");
            if let Ok(s) = fs::read_to_string(freq_path) {
                if let Ok(mut raw) = s.trim().parse::<u32>() {
                    if raw > 1_000_000 {
                        raw /= 1_000_000;
                    }
                    freq_mhz = raw;
                    break;
                }
            }
        }
    }

    (pct, format!("{} MHz", freq_mhz))
}

fn read_cpu_freq() -> String {
    if let Ok(content) = fs::read_to_string("/proc/cpuinfo") {
        let mut sum = 0.0;
        let mut count = 0;
        for line in content.lines() {
            if line.starts_with("cpu MHz") {
                if let Some(val_str) = line.split(':').nth(1) {
                    if let Ok(mhz) = val_str.trim().parse::<f64>() {
                        sum += mhz;
                        count += 1;
                    }
                }
            }
        }
        if count > 0 {
            return format!("{:.2} GHz", (sum / count as f64) / 1000.0);
        }
    }
    "0 GHz".into()
}

fn read_mem_info() -> (u64, u64) {
    let mut total = 0;
    let mut avail = 0;
    if let Ok(content) = fs::read_to_string("/proc/meminfo") {
        for line in content.lines() {
            if line.starts_with("MemTotal:") {
                total = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if line.starts_with("MemAvailable:") {
                avail = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
    }
    (total, avail)
}

fn read_network() -> (u64, u64, String) {
    if let Ok(content) = fs::read_to_string("/proc/net/dev") {
        for line in content.lines().skip(2) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if !parts.is_empty() {
                let iface = parts[0].trim_end_matches(':');
                if iface != "lo" && parts.len() >= 10 {
                    let rx: u64 = parts[1].parse().unwrap_or(0);
                    let tx: u64 = parts[9].parse().unwrap_or(0);
                    return (rx, tx, iface.to_string());
                }
            }
        }
    }
    (0, 0, "wlan0".into())
}

fn read_power_profile() -> String {
    if let Ok(content) = fs::read_to_string("/var/lib/power-profiles-daemon/state.ini") {
        for line in content.lines() {
            if line.starts_with("Profile=") {
                return line.trim_start_matches("Profile=").trim().to_string();
            }
        }
    }
    "balanced".into()
}

fn read_disks() -> Vec<DiskStats> {
    let mounts = ["/", "/home", "/boot"];
    let mut disks = Vec::new();

    for &mount in &mounts {
        unsafe {
            let mut stat: libc::statvfs = std::mem::zeroed();
            let c_mount = std::ffi::CString::new(mount).unwrap();
            if libc::statvfs(c_mount.as_ptr(), &mut stat) == 0 {
                let total_bytes = stat.f_blocks as u64 * stat.f_frsize as u64;
                let free_bytes = stat.f_bfree as u64 * stat.f_frsize as u64;
                let used_bytes = total_bytes.saturating_sub(free_bytes);

                let pct = if total_bytes > 0 {
                    ((used_bytes as f64 / total_bytes as f64) * 100.0).round() as u32
                } else {
                    0
                };

                let format_size = |bytes: u64| -> String {
                    if bytes >= 1_073_741_824 {
                        format!("{:.1}G", bytes as f64 / 1_073_741_824.0)
                    } else {
                        format!("{}M", bytes / 1_048_576)
                    }
                };

                disks.push(DiskStats {
                    mount: mount.to_string(),
                    used: format_size(used_bytes),
                    total: format_size(total_bytes),
                    pct,
                });
            }
        }
    }
    disks
}

pub fn collect_stats() -> HardwareStats {
    let (cpu_total, cpu_idle) = read_proc_stat();
    let cpu_temp = find_hwmon_temp("k10temp").max(read_temp("/sys/class/hwmon/hwmon5/temp1_input"));
    let igpu_temp = find_hwmon_temp("amdgpu").max(read_temp("/sys/class/hwmon/hwmon4/temp1_input"));
    let nvme_temp = find_hwmon_temp("nvme").max(read_temp("/sys/class/hwmon/hwmon3/temp1_input"));
    let fan1 = find_fan_rpm();
    let (igpu_pct, igpu_freq) = read_igpu_stats();
    let freq = read_cpu_freq();
    let (mem_total, mem_avail) = read_mem_info();
    let (rx, tx, iface) = read_network();
    let profile = read_power_profile();
    let disks = read_disks();

    HardwareStats {
        cpu_total,
        cpu_idle,
        cpu_temp,
        temp: cpu_temp,
        igpu_temp,
        nvme_temp,
        fan1,
        fan2: 0,
        igpu_pct,
        igpu_freq,
        freq,
        mem_total,
        mem_avail,
        rx,
        tx,
        iface,
        profile,
        disks,
    }
}
