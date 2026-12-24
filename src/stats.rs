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
    pub mem_used: u64,
    pub mem_pct: u32,
    pub rx: u64,
    pub tx: u64,
    pub iface: String,
    pub profile: String,
    pub disks: Vec<DiskStats>,
}

pub fn parse_proc_stat(content: &str) -> (u64, u64) {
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
    (0, 0)
}

fn read_proc_stat() -> (u64, u64) {
    if let Ok(content) = fs::read_to_string("/proc/stat") {
        return parse_proc_stat(&content);
    }
    (0, 0)
}

pub fn parse_temp(content: &str) -> u32 {
    if let Ok(mut t) = content.trim().parse::<u32>() {
        if t > 200 {
            t /= 1000;
        }
        return t;
    }
    0
}

fn read_temp(path: &str) -> u32 {
    if let Ok(s) = fs::read_to_string(path) {
        return parse_temp(&s);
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

fn find_fans() -> (u32, u32) {
    let mut fan1 = 0;
    let mut fan2 = 0;
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let path = entry.path();
            if fan1 == 0 {
                if let Ok(s) = fs::read_to_string(path.join("fan1_input")) {
                    fan1 = s.trim().parse::<u32>().unwrap_or(0);
                }
            }
            if fan2 == 0 {
                if let Ok(s) = fs::read_to_string(path.join("fan2_input")) {
                    fan2 = s.trim().parse::<u32>().unwrap_or(0);
                }
            }
            if fan1 > 0 && fan2 > 0 {
                break;
            }
        }
    }
    (fan1, fan2)
}

pub fn parse_dpm_sclk(content: &str) -> Option<u32> {
    for line in content.lines() {
        if line.contains('*') {
            let trimmed = line.trim();
            if let Some(mhz_part) = trimmed.split_whitespace().find(|p| p.to_lowercase().ends_with("mhz")) {
                let num_str = mhz_part.trim_end_matches(|c: char| !c.is_ascii_digit());
                if let Ok(num) = num_str.parse::<u32>() {
                    return Some(num);
                }
            }
        }
    }
    None
}

fn read_igpu_stats_with_pct(igpu_pct_override: Option<u32>) -> (u32, String) {
    let mut pct = 0;
    let mut freq_mhz = 0;

    let card_candidates = ["card1", "card0"];
    for card in &card_candidates {
        let dev_dir = format!("/sys/class/drm/{}/device", card);
        let busy_path = format!("{}/gpu_busy_percent", dev_dir);
        if let Ok(s) = fs::read_to_string(&busy_path) {
            pct = igpu_pct_override.unwrap_or_else(|| s.trim().parse::<u32>().unwrap_or(0));

            let sclk_path = format!("{}/pp_dpm_sclk", dev_dir);
            if let Ok(sclk_content) = fs::read_to_string(&sclk_path) {
                if let Some(mhz) = parse_dpm_sclk(&sclk_content) {
                    freq_mhz = mhz;
                }
            }

            if freq_mhz == 0 {
                let hwmon_dir = format!("{}/hwmon", dev_dir);
                if let Ok(entries) = fs::read_dir(&hwmon_dir) {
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
            }
            break;
        }
    }

    (pct, format!("{} MHz", freq_mhz))
}

pub fn read_gpu_busy_percent() -> Option<u32> {
    for card in ["card1", "card0"] {
        let busy_path = format!("/sys/class/drm/{}/device/gpu_busy_percent", card);
        if let Ok(s) = fs::read_to_string(&busy_path) {
            return Some(s.trim().parse::<u32>().unwrap_or(0));
        }
    }
    None
}

pub fn average_gpu_pct<F: FnOnce() -> u32>(samples: &[u32], single: F) -> u32 {
    if samples.is_empty() {
        return single();
    }
    let sum: u64 = samples.iter().map(|&v| v as u64).sum();
    (sum / samples.len() as u64) as u32
}

fn read_cpu_freq() -> String {
    if let Ok(s) = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq") {
        if let Ok(khz) = s.trim().parse::<f64>() {
            return format!("{:.2} GHz", khz / 1_000_000.0);
        }
    }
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

pub fn parse_mem_info(content: &str) -> (u64, u64, u64, u32) {
    let mut total: u64 = 0;
    let mut avail: u64 = 0;
    for line in content.lines() {
        if line.starts_with("MemTotal:") {
            total = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if line.starts_with("MemAvailable:") {
            avail = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    let used = total.saturating_sub(avail);
    let pct = if total > 0 {
        ((used as f64 / total as f64) * 100.0).round() as u32
    } else {
        0
    };
    (total, avail, used, pct)
}

fn read_mem_info() -> (u64, u64, u64, u32) {
    if let Ok(content) = fs::read_to_string("/proc/meminfo") {
        return parse_mem_info(&content);
    }
    (0, 0, 0, 0)
}

pub fn parse_network(content: &str) -> (u64, u64, String) {
    parse_network_with(content, default_route_iface().as_deref())
}

fn default_route_iface() -> Option<String> {
    let content = fs::read_to_string("/proc/net/route").ok()?;
    for line in content.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() > 2 && parts[1] == "00000000" {
            return Some(parts[0].to_string());
        }
    }
    None
}

fn parse_network_with(content: &str, preferred: Option<&str>) -> (u64, u64, String) {
    let mut fallback = None;
    for line in content.lines().skip(2) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 10 {
            continue;
        }
        let iface = parts[0].trim_end_matches(':');
        if iface == "lo" {
            continue;
        }
        let rx: u64 = parts[1].parse().unwrap_or(0);
        let tx: u64 = parts[9].parse().unwrap_or(0);
        if preferred == Some(iface) {
            return (rx, tx, iface.to_string());
        }
        if fallback.is_none() {
            fallback = Some((rx, tx, iface.to_string()));
        }
    }
    fallback.unwrap_or((0, 0, "wlan0".into()))
}

fn read_network() -> (u64, u64, String) {
    if let Ok(content) = fs::read_to_string("/proc/net/dev") {
        return parse_network(&content);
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

fn mount_device(mounts_content: &str, mount: &str) -> Option<String> {
    mounts_content.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let source = fields.next()?;
        let target = fields.next()?;
        (target == mount).then(|| source.to_string())
    })
}

fn group_disks_by_device(entries: Vec<(String, DiskStats)>) -> Vec<DiskStats> {
    let mut grouped: Vec<(String, DiskStats)> = Vec::new();
    for (device, disk) in entries {
        if let Some((_, existing)) = grouped.iter_mut().find(|(d, _)| *d == device) {
            existing.mount.push_str(" · ");
            existing.mount.push_str(&disk.mount);
        } else {
            grouped.push((device, disk));
        }
    }
    grouped.into_iter().map(|(_, disk)| disk).collect()
}

fn read_disks() -> Vec<DiskStats> {
    let mounts = ["/", "/home", "/boot"];
    let mounts_content = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let mut entries = Vec::new();

    for &mount in &mounts {
        unsafe {
            let mut stat: libc::statvfs = std::mem::zeroed();
            let c_mount = std::ffi::CString::new(mount).unwrap();
            if libc::statvfs(c_mount.as_ptr(), &mut stat) == 0 {
                let device = mount_device(&mounts_content, mount).unwrap_or_else(|| {
                    let fsid = [stat.f_fsid as i32, (stat.f_fsid >> 32) as i32];
                    format!("fsid:{}:{}", fsid[0], fsid[1])
                });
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

                entries.push((
                    device,
                    DiskStats {
                        mount: mount.to_string(),
                        used: format_size(used_bytes),
                        total: format_size(total_bytes),
                        pct,
                    },
                ));
            }
        }
    }
    group_disks_by_device(entries)
}

pub fn collect_stats() -> HardwareStats {
    collect_stats_with_igpu_pct(None)
}

pub fn collect_stats_with_igpu_pct(igpu_pct_override: Option<u32>) -> HardwareStats {
    let (cpu_total, cpu_idle) = read_proc_stat();
    let cpu_temp = find_hwmon_temp("k10temp");
    let igpu_temp = find_hwmon_temp("amdgpu");
    let nvme_temp = find_hwmon_temp("nvme");
    let (fan1, fan2) = find_fans();
    let (igpu_pct, igpu_freq) = read_igpu_stats_with_pct(igpu_pct_override);
    let freq = read_cpu_freq();
    let (mem_total, mem_avail, mem_used, mem_pct) = read_mem_info();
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
        fan2,
        igpu_pct,
        igpu_freq,
        freq,
        mem_total,
        mem_avail,
        mem_used,
        mem_pct,
        rx,
        tx,
        iface,
        profile,
        disks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_proc_stat() {
        let sample = "cpu  12345 678 9101 23456 789 12 34 56 0 0\ncpu0 100 200 300 400 500 0 0 0\n";
        let (total, idle) = parse_proc_stat(sample);
        // user=12345, nice=678, system=9101, idle=23456, iowait=789, irq=12, softirq=34, steal=56
        assert_eq!(idle, 23456 + 789);
        assert_eq!(total, 12345 + 678 + 9101 + 23456 + 789 + 12 + 34 + 56);
    }

    #[test]
    fn test_parse_mem_info_simulated() {
        let sample = "\
MemTotal:       16384000 kB
MemFree:         4096000 kB
MemAvailable:    8192000 kB
Buffers:          500000 kB
Cached:          3000000 kB
";
        let (total, avail, used, pct) = parse_mem_info(sample);
        assert_eq!(total, 16384000);
        assert_eq!(avail, 8192000);
        assert_eq!(used, 16384000 - 8192000);
        assert_eq!(pct, 50);
    }

    #[test]
    fn test_parse_network_simulated() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 123456       10    0    0    0     0          0         0   123456       10    0    0    0     0       0          0
wlp1s0: 987654321   1000    0    0    0     0          0         0 123456789    500    0    0    0     0       0          0
";
        let (rx, tx, iface) = parse_network(sample);
        assert_eq!(iface, "wlp1s0");
        assert_eq!(rx, 987654321);
        assert_eq!(tx, 123456789);
    }

    #[test]
    fn test_parse_network_prefers_default_route_over_bridges() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 1 1 0 0 0 0 0 0 1 1 0 0 0 0 0 0
docker0: 111 1 0 0 0 0 0 0 222 2 0 0 0 0 0 0
wlp1s0: 333 1 0 0 0 0 0 0 444 2 0 0 0 0 0 0
";
        let (rx, tx, iface) = parse_network_with(sample, Some("wlp1s0"));
        assert_eq!((rx, tx, iface.as_str()), (333, 444, "wlp1s0"));

        // Without a default route, the old behaviour (first non-lo) is kept.
        let (_, _, iface) = parse_network_with(sample, None);
        assert_eq!(iface, "docker0");
    }

    #[test]
    fn test_parse_temp_hwmon() {
        assert_eq!(parse_temp("48000\n"), 48);
        assert_eq!(parse_temp("55\n"), 55);
        assert_eq!(parse_temp("invalid"), 0);
    }

    #[test]
    fn test_parse_dpm_sclk() {
        let sample = "\
0: 200Mhz 
1: 400Mhz *
2: 1200Mhz 
";
        assert_eq!(parse_dpm_sclk(sample), Some(400));
    }

    #[test]
    fn test_group_disks_by_device() {
        let mounts = "\
/dev/sda2 / btrfs rw,noatime 0 0
/dev/sda2 /home btrfs rw,noatime 0 0
/dev/sda1 /boot vfat rw,relatime 0 0
";
        let disk = |mount: &str| DiskStats {
            mount: mount.to_string(),
            used: "50G".into(),
            total: "100G".into(),
            pct: 50,
        };

        let same = group_disks_by_device(vec![
            (mount_device(mounts, "/").unwrap(), disk("/")),
            (mount_device(mounts, "/home").unwrap(), disk("/home")),
        ]);
        assert_eq!(same.len(), 1);
        assert_eq!(same[0].mount, "/ · /home");
        assert_eq!(same[0].used, "50G");
        assert_eq!(same[0].total, "100G");
        assert_eq!(same[0].pct, 50);

        let distinct = group_disks_by_device(vec![
            (mount_device(mounts, "/").unwrap(), disk("/")),
            (mount_device(mounts, "/boot").unwrap(), disk("/boot")),
        ]);
        assert_eq!(distinct.len(), 2);
        assert_eq!(distinct[0].mount, "/");
        assert_eq!(distinct[1].mount, "/boot");
    }

    #[test]
    fn test_average_gpu_pct_and_empty_fallback() {
        assert_eq!(average_gpu_pct(&[10, 20, 30], || panic!("no debe usar la lectura única")), 20);
        assert_eq!(average_gpu_pct(&[7, 9], || panic!("no debe usar la lectura única")), 8);
        assert_eq!(average_gpu_pct(&[], || 42), 42);
    }
}
