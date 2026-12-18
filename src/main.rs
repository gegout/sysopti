use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_LOG_SIZE_BYTES: u64 = 10 * 1024 * 1024; // 10 MB rotation limit
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Default)]
struct CpuTimes {
    idle: u64,
    iowait: u64,
    total: u64,
}

#[derive(Clone, Default)]
struct CheckItem {
    name: String,
    action: String,
    active: bool,
    weight: u32,
}

#[derive(Clone, Default)]
struct BatteryInfo {
    present: bool,
    pct: u64,
    status: String,
    power_w: f64,
    autonomy_hours: f64,
    start_threshold: Option<u64>,
    end_threshold: Option<u64>,
}

#[derive(Clone, Default)]
struct Sample {
    ts: u64,
    cpu_usage_pct: f64,
    iowait_pct: f64,
    load_1m: f64,
    load_5m: f64,
    cpu_temp_c: f64,
    nvme_temp_c: f64,
    wifi_temp_c: f64,
    cpu_fan_rpm: u64,
    gpu_fan_rpm: u64,
    fan_pwm: u64,
    fan_duty_pct: f64,
    max_freq_mhz: u64,
    avg_freq_mhz: u64,
    pl1_w: u64,
    pl2_w: u64,
    max_perf_pct: u64,
    epp: String,
    governor: String,
    ac_online: u64,
    bat_present: bool,
    bat_pct: u64,
    bat_status: String,
    bat_power_w: f64,
    bat_autonomy_hours: f64,
    mem_used_mib: u64,
    mem_avail_mib: u64,
    swap_used_mib: u64,
    psi_cpu_some10: f64,
    psi_mem_some10: f64,
    psi_io_some10: f64,
    root_free_gib: f64,
    home_free_gib: f64,
    separate_home: bool,
    initialized: bool,
    opt_score: u32,
    perf_score: u32,
    health_status: String,
    perf_status: String,
    power_mode: String,
    checks: Vec<CheckItem>,
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_trimmed_path(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_optional_u64(path: &Path) -> Option<u64> {
    read_trimmed_path(path).and_then(|s| s.parse::<u64>().ok())
}

fn read_u64(path: &str) -> u64 {
    read_trimmed(path)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

fn find_hwmon_by_name(target_name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/class/hwmon").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = read_trimmed_path(&path.join("name")) {
            if name == target_name {
                return Some(path);
            }
        }
    }
    None
}

fn find_hwmon_by_prefix(prefix: &str) -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/class/hwmon").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = read_trimmed_path(&path.join("name")) {
            if name.starts_with(prefix) {
                return Some(path);
            }
        }
    }
    None
}

fn read_cpu_temp_c() -> f64 {
    const CPU_HWMON_CANDIDATES: &[&str] = &[
        "coretemp",
        "k10temp",
        "zenpower",
        "system76_acpi",
        "thinkpad",
        "dell_smm",
        "asus-ec-sensors",
        "cpu_thermal",
        "acpitz",
    ];

    for name in CPU_HWMON_CANDIDATES {
        if let Some(dir) = find_hwmon_by_name(name) {
            if let Some(millideg) = read_optional_u64(&dir.join("temp1_input")) {
                if millideg > 0 {
                    return millideg as f64 / 1000.0;
                }
            }
        }
    }

    // Fallback to Linux thermal zones (prefer CPU package zones)
    if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
        let mut fallback_temp: Option<f64> = None;
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = entry.file_name();
            if !fname.to_string_lossy().starts_with("thermal_zone") {
                continue;
            }
            let Some(millideg) = read_optional_u64(&path.join("temp")) else {
                continue;
            };
            if millideg == 0 {
                continue;
            }
            let temp_c = millideg as f64 / 1000.0;
            let zone_type = read_trimmed_path(&path.join("type")).unwrap_or_default();
            if zone_type == "x86_pkg_temp" || zone_type.eq_ignore_ascii_case("tcpu") {
                return temp_c;
            }
            if fallback_temp.is_none() {
                fallback_temp = Some(temp_c);
            }
        }
        if let Some(t) = fallback_temp {
            return t;
        }
    }

    0.0
}

fn read_fan_metrics() -> (u64, u64, u64) {
    const PREFERRED_FAN_HWMONS: &[&str] = &[
        "system76_acpi",
        "thinkpad",
        "dell_smm",
        "asus-nb-wmi",
        "asus-ec-sensors",
        "hp",
        "nct6775",
        "it87",
    ];

    for name in PREFERRED_FAN_HWMONS {
        if let Some(dir) = find_hwmon_by_name(name) {
            if dir.join("fan1_input").exists() {
                return (
                    read_optional_u64(&dir.join("fan1_input")).unwrap_or(0),
                    read_optional_u64(&dir.join("fan2_input")).unwrap_or(0),
                    read_optional_u64(&dir.join("pwm1")).unwrap_or(0),
                );
            }
        }
    }

    // Generic fallback: first hwmon exposing fan1_input
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.join("fan1_input").exists() {
                return (
                    read_optional_u64(&dir.join("fan1_input")).unwrap_or(0),
                    read_optional_u64(&dir.join("fan2_input")).unwrap_or(0),
                    read_optional_u64(&dir.join("pwm1")).unwrap_or(0),
                );
            }
        }
    }

    (0, 0, 0)
}

fn find_power_supply_by_type(ps_type: &str) -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if read_trimmed_path(&path.join("type")).as_deref() == Some(ps_type) {
            return Some(path);
        }
    }
    None
}

fn read_ac_online(has_battery: bool) -> u64 {
    if let Some(mains_dir) = find_power_supply_by_type("Mains") {
        if let Some(val) = read_optional_u64(&mains_dir.join("online")) {
            return val;
        }
    }
    // Desktops, workstations, and VMs without a Mains/Battery sysfs entry are on AC power.
    if !has_battery {
        return 1;
    }
    read_u64("/sys/class/power_supply/AC/online")
}

fn read_cpu_times() -> CpuTimes {
    if let Ok(content) = fs::read_to_string("/proc/stat") {
        if let Some(line) = content.lines().next() {
            let parts: Vec<u64> = line
                .split_whitespace()
                .skip(1)
                .filter_map(|v| v.parse::<u64>().ok())
                .collect();
            if parts.len() >= 5 {
                let idle = parts[3];
                let iowait = parts[4];
                let total: u64 = parts.iter().sum();
                return CpuTimes {
                    idle,
                    iowait,
                    total,
                };
            }
        }
    }
    CpuTimes::default()
}

fn read_loadavg() -> (f64, f64) {
    if let Some(s) = read_trimmed("/proc/loadavg") {
        let mut parts = s.split_whitespace();
        let l1 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let l5 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        return (l1, l5);
    }
    (0.0, 0.0)
}

fn read_meminfo() -> (u64, u64, u64) {
    let mut mem_total_kb = 0u64;
    let mut mem_avail_kb = 0u64;
    let mut swap_total_kb = 0u64;
    let mut swap_free_kb = 0u64;

    if let Ok(content) = fs::read_to_string("/proc/meminfo") {
        for line in content.lines() {
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap_or("");
            let val: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            match key {
                "MemTotal:" => mem_total_kb = val,
                "MemAvailable:" => mem_avail_kb = val,
                "SwapTotal:" => swap_total_kb = val,
                "SwapFree:" => swap_free_kb = val,
                _ => {}
            }
        }
    }
    let mem_used_mib = mem_total_kb.saturating_sub(mem_avail_kb) / 1024;
    let mem_avail_mib = mem_avail_kb / 1024;
    let swap_used_mib = swap_total_kb.saturating_sub(swap_free_kb) / 1024;
    (mem_used_mib, mem_avail_mib, swap_used_mib)
}

fn read_psi_avg10(path: &str) -> f64 {
    if let Ok(content) = fs::read_to_string(path) {
        for line in content.lines() {
            if line.starts_with("some ") {
                for part in line.split_whitespace() {
                    if let Some(val) = part.strip_prefix("avg10=") {
                        return val.parse::<f64>().unwrap_or(0.0);
                    }
                }
            }
        }
    }
    0.0
}

fn read_cpu_freqs() -> (u64, u64) {
    let mut max_khz = 0u64;
    let mut sum_khz = 0u64;
    let mut count = 0u64;
    if let Ok(entries) = fs::read_dir("/sys/devices/system/cpu") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with("cpu")
                && name_str[3..].chars().all(|c| c.is_ascii_digit())
                && !name_str[3..].is_empty()
            {
                let freq_path = entry.path().join("cpufreq/scaling_cur_freq");
                if let Some(khz) = read_optional_u64(&freq_path) {
                    if khz > max_khz {
                        max_khz = khz;
                    }
                    sum_khz += khz;
                    count += 1;
                }
            }
        }
    }
    let avg_mhz = sum_khz.checked_div(count).unwrap_or(0) / 1000;
    (max_khz / 1000, avg_mhz)
}

fn statvfs_free_gib(path: &str) -> f64 {
    #[repr(C)]
    struct Statvfs {
        f_bsize: u64,
        f_frsize: u64,
        f_blocks: u64,
        f_bfree: u64,
        f_bavail: u64,
        f_files: u64,
        f_ffree: u64,
        f_favail: u64,
        f_fsid: u64,
        f_flag: u64,
        f_namemax: u64,
        __f_spare: [i32; 6],
    }
    extern "C" {
        fn statvfs(path: *const i8, buf: *mut Statvfs) -> i32;
    }
    let c_path = std::ffi::CString::new(path).ok();
    if let Some(cp) = c_path {
        let mut buf: Statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { statvfs(cp.as_ptr(), &mut buf) };
        if rc == 0 {
            let free_bytes = (buf.f_bavail as f64) * (buf.f_frsize as f64);
            return free_bytes / (1024.0 * 1024.0 * 1024.0);
        }
    }
    0.0
}

fn read_battery_info(
    bat_dir: Option<&Path>,
    cpu_usage_pct: f64,
    ac_online: u64,
    smoothed_watts: &mut f64,
) -> BatteryInfo {
    let Some(dir) = bat_dir else {
        return BatteryInfo {
            present: false,
            pct: 0,
            status: "No Battery".to_string(),
            power_w: 0.0,
            autonomy_hours: 0.0,
            start_threshold: None,
            end_threshold: None,
        };
    };

    let pct = read_optional_u64(&dir.join("capacity")).unwrap_or(0);
    let status = read_trimmed_path(&dir.join("status")).unwrap_or_else(|| "Unknown".to_string());
    let start_threshold = read_optional_u64(&dir.join("charge_control_start_threshold"));
    let end_threshold = read_optional_u64(&dir.join("charge_control_end_threshold"));

    let voltage_uv = read_optional_u64(&dir.join("voltage_now")).unwrap_or(0) as f64;
    let voltage_min_design_uv =
        read_optional_u64(&dir.join("voltage_min_design")).unwrap_or(0) as f64;
    let charge_now_uah = read_optional_u64(&dir.join("charge_now")).unwrap_or(0) as f64;
    let energy_now_uwh = read_optional_u64(&dir.join("energy_now")).unwrap_or(0) as f64;
    let energy_full_uwh = read_optional_u64(&dir.join("energy_full")).unwrap_or(0) as f64;
    let power_now_uw = read_optional_u64(&dir.join("power_now")).unwrap_or(0) as f64;
    let current_now_ua = read_optional_u64(&dir.join("current_now")).unwrap_or(0) as f64;

    let nominal_voltage_v = if voltage_min_design_uv > 0.0 {
        voltage_min_design_uv / 1e6
    } else if voltage_uv > 0.0 {
        voltage_uv / 1e6
    } else {
        11.4
    };

    let wh_remaining = if energy_now_uwh > 0.0 {
        energy_now_uwh / 1e6
    } else if charge_now_uah > 0.0 {
        (charge_now_uah / 1e6) * nominal_voltage_v
    } else if energy_full_uwh > 0.0 {
        (energy_full_uwh / 1e6) * (pct as f64 / 100.0)
    } else {
        0.0
    };

    // Prefer real measured discharge power from sysfs when discharging; otherwise use a
    // conservative load-proportional baseline so estimates remain smooth and hardware-agnostic.
    let measured_w = if power_now_uw > 0.0 {
        power_now_uw / 1e6
    } else if current_now_ua > 0.0 && voltage_uv > 0.0 {
        (current_now_ua / 1e6) * (voltage_uv / 1e6)
    } else {
        0.0
    };

    let target_w = if ac_online == 0 && measured_w >= 1.0 {
        measured_w
    } else {
        10.0 + (cpu_usage_pct * 0.12).clamp(0.0, 20.0)
    };

    if *smoothed_watts <= 0.5 {
        *smoothed_watts = target_w;
    } else {
        *smoothed_watts = 0.80 * (*smoothed_watts) + 0.20 * target_w;
    }

    let reported_watts = if ac_online == 0 { *smoothed_watts } else { 0.0 };
    let autonomy_hours = if wh_remaining > 0.0 {
        wh_remaining / smoothed_watts.max(1.0)
    } else {
        0.0
    };

    BatteryInfo {
        present: true,
        pct,
        status,
        power_w: reported_watts,
        autonomy_hours,
        start_threshold,
        end_threshold,
    }
}

fn inspect_mounts_noatime(mounts_content: &str) -> (bool, bool, String) {
    let mut root_dev = String::new();
    let mut root_noatime = false;
    let mut home_dev = String::new();
    let mut home_noatime = false;

    for line in mounts_content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            let dev = parts[0];
            let mountpoint = parts[1];
            let opts = parts[3];
            let has_noatime = opts.split(',').any(|o| o == "noatime");
            if mountpoint == "/" {
                root_dev = dev.to_string();
                root_noatime = has_noatime;
            } else if mountpoint == "/home" {
                home_dev = dev.to_string();
                home_noatime = has_noatime;
            }
        }
    }

    let separate_home = !home_dev.is_empty();
    let ok = if separate_home {
        root_noatime && home_noatime
    } else {
        root_noatime
    };

    let detail = if separate_home {
        format!(
            "/ ({}, {}) + /home ({}, {})",
            root_dev,
            if root_noatime { "noatime" } else { "atime" },
            home_dev,
            if home_noatime { "noatime" } else { "atime" }
        )
    } else if !root_dev.is_empty() {
        format!(
            "/ ({}) mounted {}",
            root_dev,
            if root_noatime {
                "with noatime"
            } else {
                "without noatime"
            }
        )
    } else {
        "Unable to read /proc/mounts (connect mount-observe)".to_string()
    };

    (ok, separate_home, detail)
}

fn check_pci_runtime_pm_auto_ratio() -> usize {
    let mut auto_count = 0usize;
    if let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") {
        for entry in entries.flatten() {
            let p = entry.path().join("power/control");
            if read_trimmed_path(&p).as_deref() == Some("auto") {
                auto_count += 1;
            }
        }
    }
    auto_count
}

fn check_usb_runtime_pm_auto_ratio() -> usize {
    let mut auto_count = 0usize;
    if let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") {
        for entry in entries.flatten() {
            let p = entry.path().join("power/control");
            if read_trimmed_path(&p).as_deref() == Some("auto") {
                auto_count += 1;
            }
        }
    }
    auto_count
}

fn has_vaapi_driver() -> bool {
    const DRI_DIRS: &[&str] = &[
        "/usr/lib/x86_64-linux-gnu/dri",
        "/usr/lib/aarch64-linux-gnu/dri",
        "/usr/lib/dri",
        "/usr/lib64/dri",
    ];
    for dir in DRI_DIRS {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with("_drv_video.so")
                {
                    return true;
                }
            }
        }
    }
    false
}

fn has_drm_device() -> bool {
    if Path::new("/dev/dri/renderD128").exists() {
        return true;
    }
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("card") {
                return true;
            }
        }
    }
    false
}

struct OptimizationContext<'a> {
    initialized: bool,
    ac_online: u64,
    pl1_w: u64,
    pl2_w: u64,
    max_perf_pct: u64,
    epp: &'a str,
    governor: &'a str,
    bat: &'a BatteryInfo,
    mounts_ok: bool,
    mounts_detail: &'a str,
}

fn evaluate_optimizations(ctx: &OptimizationContext<'_>) -> (u32, String, Vec<CheckItem>) {
    let mut checks = Vec::new();
    let in_snap = env::var("SNAP").is_ok();

    // 1. CPU Power & Scaling Policy (RAPL / P-State / EPP / Governor)
    let power_mode = if !ctx.initialized {
        "Observation Only (Awaiting First-Run Qualification)".to_string()
    } else if ctx.ac_online == 1 {
        if ctx.pl1_w > 0 {
            format!(
                "AC Balanced ({}W/{}W, EPP={})",
                ctx.pl1_w, ctx.pl2_w, ctx.epp
            )
        } else {
            format!("AC Balanced (gov={}, EPP={})", ctx.governor, ctx.epp)
        }
    } else if ctx.pl1_w > 0 {
        format!(
            "Battery Saver ({}W/{}W, EPP={})",
            ctx.pl1_w, ctx.pl2_w, ctx.epp
        )
    } else {
        format!("Battery Saver (gov={}, EPP={})", ctx.governor, ctx.epp)
    };

    let epp_power_aware = matches!(ctx.epp, "power" | "balance_power");
    let gov_power_aware = matches!(
        ctx.governor,
        "powersave" | "schedutil" | "ondemand" | "conservative"
    );
    let cpu_power_ok = if ctx.ac_online == 0 {
        epp_power_aware || gov_power_aware
    } else {
        epp_power_aware || gov_power_aware || ctx.pl1_w > 0
    };

    // Only apply active power profile transitions outside snap after platform qualification
    if ctx.initialized && !in_snap {
        if ctx.ac_online == 0 && ctx.epp != "power" {
            let _ = Command::new("/usr/bin/powerprofilesctl")
                .arg("set")
                .arg("power-saver")
                .status();
        } else if ctx.ac_online == 1 && ctx.pl1_w <= 15 && ctx.pl1_w > 0 {
            let _ = Command::new("/usr/bin/powerprofilesctl")
                .arg("set")
                .arg("balanced")
                .status();
        }
    }

    let cpu_power_action = if ctx.pl1_w > 0 && ctx.max_perf_pct > 0 {
        format!(
            "PL1={}W / PL2={}W, MaxPerf={}%, EPP={}, gov={}",
            ctx.pl1_w, ctx.pl2_w, ctx.max_perf_pct, ctx.epp, ctx.governor
        )
    } else if ctx.pl1_w > 0 {
        format!(
            "PL1={}W / PL2={}W, EPP={}, gov={}",
            ctx.pl1_w, ctx.pl2_w, ctx.epp, ctx.governor
        )
    } else {
        format!("Governor={}, EPP={}", ctx.governor, ctx.epp)
    };

    checks.push(CheckItem {
        name: "CPU Power & Scaling Policy".to_string(),
        action: cpu_power_action,
        active: cpu_power_ok,
        weight: 20,
    });

    // 2. Battery Charge Protection Thresholds (only when a battery is present)
    if ctx.bat.present {
        let (bat_ok, bat_action) = match (ctx.bat.start_threshold, ctx.bat.end_threshold) {
            (Some(start), Some(end)) => (
                (50..=95).contains(&end),
                format!("Hardware charge window: {}%–{}%", start, end),
            ),
            (None, Some(end)) => (
                (50..=95).contains(&end),
                format!("Charge stop threshold: {}%", end),
            ),
            _ => (
                false,
                "Charge thresholds not exposed by EC/firmware".to_string(),
            ),
        };
        checks.push(CheckItem {
            name: "Battery Lifespan Protection".to_string(),
            action: bat_action,
            active: bat_ok,
            weight: 12,
        });
    }

    // 3. Runtime Power Management (PCIe / USB / Audio / VM Writeback / NMI)
    let nmi_watchdog = read_u64("/proc/sys/kernel/nmi_watchdog");
    let dirty_wb = read_u64("/proc/sys/vm/dirty_writeback_centisecs");
    let pci_auto = check_pci_runtime_pm_auto_ratio();
    let usb_auto = check_usb_runtime_pm_auto_ratio();
    let audio_ps_path = Path::new("/sys/module/snd_hda_intel/parameters/power_save");
    let has_hda_audio = audio_ps_path.exists();
    let audio_ps = read_optional_u64(audio_ps_path).unwrap_or(0);
    let audio_ok = !has_hda_audio || audio_ps >= 1;

    let runtime_pm_ok = if ctx.ac_online == 0 {
        nmi_watchdog == 0 && dirty_wb >= 1500 && pci_auto >= 5 && audio_ok
    } else {
        nmi_watchdog == 0 && pci_auto >= 3 && audio_ok
    };
    checks.push(CheckItem {
        name: "Runtime Power Management".to_string(),
        action: if has_hda_audio {
            format!(
                "PCIe PM ({} devs), USB PM ({} devs), NMI={}, WB={}cs, Audio={}s",
                pci_auto, usb_auto, nmi_watchdog, dirty_wb, audio_ps
            )
        } else {
            format!(
                "PCIe PM ({} devs), USB PM ({} devs), NMI={}, WB={}cs",
                pci_auto, usb_auto, nmi_watchdog, dirty_wb
            )
        },
        active: runtime_pm_ok,
        weight: 16,
    });

    // 4. Kernel VM & Inotify Tuning
    let swappiness = read_u64("/proc/sys/vm/swappiness");
    let vfs_cache = read_u64("/proc/sys/vm/vfs_cache_pressure");
    let inotify_watches = read_u64("/proc/sys/fs/inotify/max_user_watches");
    let vm_ok = (1..=10).contains(&swappiness)
        && (1..=60).contains(&vfs_cache)
        && inotify_watches >= 524_288;
    checks.push(CheckItem {
        name: "Kernel VM & Inotify Tuning".to_string(),
        action: format!(
            "swappiness={}, vfs_pressure={}, inotify_watches={}",
            swappiness, vfs_cache, inotify_watches
        ),
        active: vm_ok,
        weight: 12,
    });

    // 5. Network TCP BBR + fq
    let tcp_cc = read_trimmed("/proc/sys/net/ipv4/tcp_congestion_control").unwrap_or_default();
    let qdisc = read_trimmed("/proc/sys/net/core/default_qdisc").unwrap_or_default();
    let net_ok = tcp_cc == "bbr" && qdisc == "fq";
    checks.push(CheckItem {
        name: "TCP BBR & Fair Queueing".to_string(),
        action: format!("congestion_control={}, default_qdisc={}", tcp_cc, qdisc),
        active: net_ok,
        weight: 10,
    });

    // 6. Filesystem Mounts (noatime)
    checks.push(CheckItem {
        name: "Filesystem Mounts (noatime)".to_string(),
        action: ctx.mounts_detail.to_string(),
        active: ctx.mounts_ok,
        weight: 10,
    });

    // 7. GPU Hardware Acceleration (DRM / VA-API)
    let gpu_ok = if in_snap {
        has_drm_device()
    } else {
        has_drm_device() && has_vaapi_driver()
    };
    checks.push(CheckItem {
        name: "GPU Hardware Acceleration".to_string(),
        action: if gpu_ok {
            "DRM render node / VA-API driver detected".to_string()
        } else {
            "No DRM render node or VA-API driver detected".to_string()
        },
        active: gpu_ok,
        weight: 10,
    });

    // 8. Rust Build Acceleration (only evaluated on native hosts with a Cargo setup)
    if !in_snap {
        if let Some(home) = home_dir() {
            let cargo_dir = home.join(".cargo");
            if cargo_dir.exists() {
                let rust_ok = Path::new("/usr/bin/mold").exists()
                    && Path::new("/usr/bin/sccache").exists()
                    && cargo_dir.join("config.toml").exists();
                checks.push(CheckItem {
                    name: "Rust Build Acceleration".to_string(),
                    action: if rust_ok {
                        "sccache compiler wrapper + mold linker configured".to_string()
                    } else {
                        "Optional: install mold + sccache and configure ~/.cargo/config.toml"
                            .to_string()
                    },
                    active: rust_ok,
                    weight: 10,
                });
            }
        }
    }

    let total_weight: u32 = checks.iter().map(|c| c.weight).sum();
    let earned_weight: u32 = checks.iter().filter(|c| c.active).map(|c| c.weight).sum();
    let score = (earned_weight * 100)
        .checked_div(total_weight)
        .unwrap_or(100);

    (score, power_mode, checks)
}

struct PerfHealthInput {
    cpu_temp_c: f64,
    cpu_fan_rpm: u64,
    psi_cpu: f64,
    psi_mem: f64,
    psi_io: f64,
    root_free_gib: f64,
    home_free_gib: f64,
    separate_home: bool,
    swap_used_mib: u64,
}

fn compute_perf_and_health(input: &PerfHealthInput) -> (u32, String, String) {
    let mut perf_score: i32 = 100;

    // Deduct for thermal excess above 72C
    if input.cpu_temp_c > 72.0 {
        perf_score -= ((input.cpu_temp_c - 72.0) * 1.5) as i32;
    }
    // Deduct for high fan noise above 2800 RPM
    if input.cpu_fan_rpm > 2800 {
        perf_score -= ((input.cpu_fan_rpm - 2800) / 150) as i32;
    }
    // Deduct for PSI stalls
    perf_score -= (input.psi_cpu * 0.5 + input.psi_mem * 2.0 + input.psi_io * 1.5) as i32;
    // Deduct for heavy swap usage
    if input.swap_used_mib > 1024 {
        perf_score -= 5;
    }
    // Deduct for low disk space
    let low_disk =
        input.root_free_gib < 10.0 || (input.separate_home && input.home_free_gib < 10.0);
    if low_disk {
        perf_score -= 15;
    }

    let clamped = perf_score.clamp(0, 100) as u32;
    let perf_status = if clamped >= 92 {
        "PEAK / SILENT".to_string()
    } else if clamped >= 80 {
        "OPTIMAL / ACTIVE".to_string()
    } else if clamped >= 65 {
        "HIGH LOAD".to_string()
    } else {
        "THROTTLED".to_string()
    };

    let disk_healthy =
        input.root_free_gib > 15.0 && (!input.separate_home || input.home_free_gib > 15.0);
    let health_status = if input.cpu_temp_c < 85.0 && disk_healthy && input.psi_mem < 5.0 {
        "HEALTHY".to_string()
    } else {
        "ATTENTION".to_string()
    };

    (clamped, perf_status, health_status)
}

fn collect_sample(prev_cpu: &mut CpuTimes, smoothed_watts: &mut f64) -> Sample {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let cur_cpu = read_cpu_times();
    let delta_total = cur_cpu.total.saturating_sub(prev_cpu.total);
    let delta_idle = cur_cpu.idle.saturating_sub(prev_cpu.idle);
    let delta_iowait = cur_cpu.iowait.saturating_sub(prev_cpu.iowait);
    *prev_cpu = cur_cpu;

    let (cpu_usage_pct, iowait_pct) = if delta_total > 0 {
        let busy = delta_total.saturating_sub(delta_idle + delta_iowait);
        (
            (busy as f64 * 100.0) / (delta_total as f64),
            (delta_iowait as f64 * 100.0) / (delta_total as f64),
        )
    } else {
        (0.0, 0.0)
    };

    let (load_1m, load_5m) = read_loadavg();
    let cpu_temp_c = read_cpu_temp_c();
    let (cpu_fan_rpm, gpu_fan_rpm, fan_pwm) = read_fan_metrics();
    let fan_duty_pct = (fan_pwm as f64 * 100.0) / 255.0;

    let nvme_temp_c = find_hwmon_by_name("nvme")
        .and_then(|p| read_optional_u64(&p.join("temp1_input")))
        .map(|v| v as f64 / 1000.0)
        .unwrap_or(0.0);
    let wifi_temp_c = find_hwmon_by_prefix("iwlwifi")
        .and_then(|p| read_optional_u64(&p.join("temp1_input")))
        .map(|v| v as f64 / 1000.0)
        .unwrap_or(0.0);

    let (max_freq_mhz, avg_freq_mhz) = read_cpu_freqs();
    let pl1_w =
        read_u64("/sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw") / 1_000_000;
    let pl2_w =
        read_u64("/sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw") / 1_000_000;
    let max_perf_pct = read_u64("/sys/devices/system/cpu/intel_pstate/max_perf_pct");
    let epp = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference")
        .unwrap_or_else(|| "unknown".to_string());
    let governor = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .unwrap_or_else(|| "unknown".to_string());

    let bat_dir = find_power_supply_by_type("Battery");
    let ac_online = read_ac_online(bat_dir.is_some());
    let initialized = is_platform_initialized();
    let bat = read_battery_info(bat_dir.as_deref(), cpu_usage_pct, ac_online, smoothed_watts);

    let (mem_used_mib, mem_avail_mib, swap_used_mib) = read_meminfo();
    let psi_cpu_some10 = read_psi_avg10("/proc/pressure/cpu");
    let psi_mem_some10 = read_psi_avg10("/proc/pressure/memory");
    let psi_io_some10 = read_psi_avg10("/proc/pressure/io");

    let mounts_content = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let (mounts_ok, separate_home, mounts_detail) = inspect_mounts_noatime(&mounts_content);

    let root_free_gib = statvfs_free_gib("/");
    let home_free_gib = if env::var("SNAP").is_ok() {
        let common = env::var("SNAP_COMMON").unwrap_or_else(|_| "/".to_string());
        statvfs_free_gib(&common)
    } else if separate_home {
        statvfs_free_gib("/home")
    } else {
        root_free_gib
    };

    let (opt_score, power_mode, checks) = evaluate_optimizations(&OptimizationContext {
        initialized,
        ac_online,
        pl1_w,
        pl2_w,
        max_perf_pct,
        epp: &epp,
        governor: &governor,
        bat: &bat,
        mounts_ok,
        mounts_detail: &mounts_detail,
    });

    let (perf_score, perf_status, mut health_status) = compute_perf_and_health(&PerfHealthInput {
        cpu_temp_c,
        cpu_fan_rpm,
        psi_cpu: psi_cpu_some10,
        psi_mem: psi_mem_some10,
        psi_io: psi_io_some10,
        root_free_gib,
        home_free_gib,
        separate_home,
        swap_used_mib,
    });
    if !initialized {
        health_status = "AWAITING INIT".to_string();
    }

    Sample {
        ts,
        cpu_usage_pct,
        iowait_pct,
        load_1m,
        load_5m,
        cpu_temp_c,
        nvme_temp_c,
        wifi_temp_c,
        cpu_fan_rpm,
        gpu_fan_rpm,
        fan_pwm,
        fan_duty_pct,
        max_freq_mhz,
        avg_freq_mhz,
        pl1_w,
        pl2_w,
        max_perf_pct,
        epp,
        governor,
        ac_online,
        bat_present: bat.present,
        bat_pct: bat.pct,
        bat_status: bat.status,
        bat_power_w: bat.power_w,
        bat_autonomy_hours: bat.autonomy_hours,
        mem_used_mib,
        mem_avail_mib,
        swap_used_mib,
        psi_cpu_some10,
        psi_mem_some10,
        psi_io_some10,
        root_free_gib,
        home_free_gib,
        separate_home,
        initialized,
        opt_score,
        perf_score,
        health_status,
        perf_status,
        power_mode,
        checks,
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn sample_to_json(s: &Sample, include_checks: bool) -> String {
    let checks_json = if include_checks {
        let items: Vec<String> = s
            .checks
            .iter()
            .map(|c| {
                format!(
                    "{{\"name\":\"{}\",\"action\":\"{}\",\"active\":{},\"weight\":{}}}",
                    escape_json(&c.name),
                    escape_json(&c.action),
                    c.active,
                    c.weight
                )
            })
            .collect();
        format!(",\"checks\":[{}]", items.join(","))
    } else {
        String::new()
    };

    format!(
        "{{\"ts\":{},\"initialized\":{},\"opt_score\":{},\"perf_score\":{},\"health_status\":\"{}\",\"perf_status\":\"{}\",\"power_mode\":\"{}\",\"cpu_pct\":{:.1},\"iowait_pct\":{:.1},\"load_1m\":{:.2},\"load_5m\":{:.2},\"cpu_temp_c\":{:.1},\"nvme_temp_c\":{:.1},\"wifi_temp_c\":{:.1},\"cpu_fan_rpm\":{},\"gpu_fan_rpm\":{},\"fan_pwm\":{},\"fan_duty_pct\":{:.1},\"max_freq_mhz\":{},\"avg_freq_mhz\":{},\"pl1_w\":{},\"pl2_w\":{},\"max_perf_pct\":{},\"epp\":\"{}\",\"governor\":\"{}\",\"ac_online\":{},\"bat_present\":{},\"bat_pct\":{},\"bat_status\":\"{}\",\"bat_power_w\":{:.1},\"bat_autonomy_h\":{:.1},\"mem_used_mib\":{},\"mem_avail_mib\":{},\"swap_used_mib\":{},\"psi_cpu\":{:.2},\"psi_mem\":{:.2},\"psi_io\":{:.2},\"root_free_gib\":{:.1},\"home_free_gib\":{:.1}{}}}",
        s.ts,
        s.initialized,
        s.opt_score,
        s.perf_score,
        escape_json(&s.health_status),
        escape_json(&s.perf_status),
        escape_json(&s.power_mode),
        s.cpu_usage_pct,
        s.iowait_pct,
        s.load_1m,
        s.load_5m,
        s.cpu_temp_c,
        s.nvme_temp_c,
        s.wifi_temp_c,
        s.cpu_fan_rpm,
        s.gpu_fan_rpm,
        s.fan_pwm,
        s.fan_duty_pct,
        s.max_freq_mhz,
        s.avg_freq_mhz,
        s.pl1_w,
        s.pl2_w,
        s.max_perf_pct,
        escape_json(&s.epp),
        escape_json(&s.governor),
        s.ac_online,
        s.bat_present,
        s.bat_pct,
        escape_json(&s.bat_status),
        s.bat_power_w,
        s.bat_autonomy_hours,
        s.mem_used_mib,
        s.mem_avail_mib,
        s.swap_used_mib,
        s.psi_cpu_some10,
        s.psi_mem_some10,
        s.psi_io_some10,
        s.root_free_gib,
        s.home_free_gib,
        checks_json
    )
}

fn data_dir() -> PathBuf {
    if env::var("SNAP").is_ok() {
        if let Ok(common) = env::var("SNAP_COMMON") {
            let p = Path::new(&common);
            let test_file = p.join(".write_test");
            if OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&test_file)
                .is_ok()
            {
                let _ = fs::remove_file(&test_file);
                return p.to_path_buf();
            }
            if p.join("metrics.jsonl").exists() || p.join("latest_status.json").exists() {
                return p.to_path_buf();
            }
            if env::var("SNAP_USER_COMMON").is_err() {
                return p.to_path_buf();
            }
        }
        if let Ok(user_common) = env::var("SNAP_USER_COMMON") {
            return Path::new(&user_common).to_path_buf();
        }
    }
    if let Some(home) = home_dir() {
        return home.join(".local/share/sysopti");
    }
    PathBuf::from("/tmp/sysopti")
}

fn telemetry_display_dir() -> PathBuf {
    if env::var("SNAP").is_ok() {
        if let Ok(common) = env::var("SNAP_COMMON") {
            return PathBuf::from(common);
        }
    }
    data_dir()
}

fn platform_profile_path() -> PathBuf {
    data_dir().join("platform_profile.json")
}

fn is_platform_initialized() -> bool {
    let p = platform_profile_path();
    if let Ok(content) = fs::read_to_string(p) {
        return content.contains("\"initialized\":true")
            || content.contains("\"initialized\": true");
    }
    false
}

fn detect_platform_summary() -> (String, String) {
    let vendor = read_trimmed("/sys/devices/virtual/dmi/id/sys_vendor").unwrap_or_default();
    let product = read_trimmed("/sys/devices/virtual/dmi/id/product_name").unwrap_or_default();
    let hw_model = match (vendor.is_empty(), product.is_empty()) {
        (false, false) => format!("{} {}", vendor, product),
        (false, true) => vendor,
        (true, false) => product,
        (true, true) => "Linux Host".to_string(),
    };

    let mut cpu_model = "Unknown CPU".to_string();
    if let Ok(cpuinfo) = fs::read_to_string("/proc/cpuinfo") {
        if let Some(line) = cpuinfo
            .lines()
            .find(|l| l.starts_with("model name") || l.starts_with("Model"))
        {
            if let Some(idx) = line.find(':') {
                cpu_model = line[idx + 1..].trim().to_string();
            }
        }
    }
    (hw_model, cpu_model)
}

fn mark_platform_initialized() {
    let dir = data_dir();
    if let Err(err) = fs::create_dir_all(&dir) {
        eprintln!("Failed to create data directory {}: {}", dir.display(), err);
        return;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (hw_model, cpu_model) = detect_platform_summary();
    let profile_path = platform_profile_path();
    let json = format!(
        "{{\"initialized\":true,\"qualified_at\":{},\"hardware_model\":\"{}\",\"cpu_model\":\"{}\",\"qualified_by\":\"agent-orchestrator\"}}\n",
        ts,
        escape_json(&hw_model),
        escape_json(&cpu_model)
    );
    match File::create(&profile_path).and_then(|mut f| f.write_all(json.as_bytes())) {
        Ok(()) => println!(
            "Platform qualified and marked initialized at {}",
            profile_path.display()
        ),
        Err(err) => {
            eprintln!("Failed to write {}: {}", profile_path.display(), err);
            if env::var("SNAP").is_ok() {
                eprintln!(
                    "Hint: For the Snap package, run with sudo: sudo sysopti --mark-initialized"
                );
            }
        }
    }
}

fn trigger_first_run_analysis_once() {
    if is_platform_initialized() || env::var("SNAP").is_ok() {
        return;
    }
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let lock_path = dir.join(".first_run_analysis_triggered");
    if lock_path.exists() {
        return;
    }
    let _ = File::create(&lock_path);
    if let Some(home) = home_dir() {
        let script = home.join(".local/bin/sysopti-deep-analysis.sh");
        if script.exists() {
            let _ = Command::new(&script).arg("--first-run").spawn();
        }
    }
}

fn rotate_if_needed(log_path: &Path) {
    if let Ok(meta) = fs::metadata(log_path) {
        if meta.len() >= MAX_LOG_SIZE_BYTES {
            let bak = log_path.with_extension("jsonl.1");
            let _ = fs::rename(log_path, bak);
        }
    }
}

fn parse_json_num(line: &str, key: &str) -> Option<f64> {
    let pattern = format!("\"{}\":", key);
    let start = line.find(&pattern)? + pattern.len();
    let rest = &line[start..];
    let end = rest.find([',', '}'])?;
    rest[..end].trim().parse::<f64>().ok()
}

fn print_help() {
    let dir = telemetry_display_dir();
    let in_snap = env::var("SNAP").is_ok();
    let mark_cmd = if in_snap {
        "sudo sysopti --mark-initialized"
    } else {
        "sysopti --mark-initialized"
    };

    println!(
        "sysopti v{VERSION} — Agentic System Optimization & Telemetry Engine for Linux

WHAT IT DOES
  sysopti collects low-overhead hardware & kernel telemetry (thermals, fans,
  CPU scaling/power, battery, memory/IO pressure, mounts, network) and audits
  system optimizations on any Linux machine. Pair it with an AI coding agent
  (Antigravity, Claude Code, Codex, or OpenCode) to analyze telemetry and tune
  your specific hardware.

QUICK START (AFTER SNAP INSTALLATION)
  1. Connect the read-only observation interfaces and restart the daemon:
       sudo snap connect sysopti:system-observe
       sudo snap connect sysopti:hardware-observe
       sudo snap connect sysopti:mount-observe
       sudo snap connect sysopti:network-observe
       sudo snap restart sysopti.daemon

  2. Verify the background telemetry service is running:
       snap services sysopti

  3. View your live system audit and historical telemetry summary:
       sysopti --report          (or simply: sysopti)

  4. Run First-Run Platform Qualification with your AI agent:
       sysopti --init            (prints the ready-to-use AI agent prompt)
     Once your agent validates rules for your machine, unlock active mode:
       {mark_cmd}

USAGE
  sysopti [OPTION]

OPTIONS
  --report, --status     Print live optimization audit and historical summary (default)
  --once                 Collect one telemetry sample, print JSON to stdout, and exit
  --init, --first-run    Launch or print First-Run AI Agent platform qualification steps
  --mark-initialized     Record this machine's hardware profile as qualified
  --interval <seconds>   Run continuous telemetry collection loop (default: 10s)
  -V, --version          Print version information
  -h, --help             Show this help message

TELEMETRY FILES
  Active data directory : {dir}
  Live snapshot         : {dir}/latest_status.json
  Time-series log       : {dir}/metrics.jsonl
  Platform profile      : {dir}/platform_profile.json

  (Snap default: /var/snap/sysopti/common  |  Local install: ~/.local/share/sysopti)

AI AGENT EXAMPLES
  Pass the telemetry files to your preferred AI agent CLI:
    agy -i \"Read {dir}/latest_status.json and {dir}/metrics.jsonl, run 'sysopti --report', and propose safe tuning for this machine.\"
    claude \"Read {dir}/latest_status.json and {dir}/metrics.jsonl, run 'sysopti --report', and propose safe tuning for this machine.\"
    codex \"Read {dir}/latest_status.json and {dir}/metrics.jsonl, run 'sysopti --report', and propose safe tuning for this machine.\"
    opencode run \"Read {dir}/latest_status.json and {dir}/metrics.jsonl, run 'sysopti --report', and propose safe tuning for this machine.\"

MORE INFORMATION
  https://github.com/gegout/sysopti",
        dir = dir.display(),
    );
}

fn print_init_instructions() {
    let dir = telemetry_display_dir();
    let in_snap = env::var("SNAP").is_ok();
    let mark_cmd = if in_snap {
        "sudo sysopti --mark-initialized"
    } else {
        "sysopti --mark-initialized"
    };
    let prompt = format!(
        "FIRST-RUN PLATFORM QUALIFICATION FOR SYSOPTI: Inspect this machine's hardware specs (/sys/devices/virtual/dmi/id/*, /proc/cpuinfo, /sys/class/hwmon, /sys/class/power_supply, /sys/class/powercap, lspci, lsblk), installed software stack (kernel sysctls, GPU/VA-API drivers, active services), and telemetry in {dir}/latest_status.json and {dir}/metrics.jsonl. Run 'sysopti --report', propose safe tuning for this specific machine, and once validated run '{mark_cmd}' to mark this platform as qualified.",
        dir = dir.display(),
        mark_cmd = mark_cmd
    );

    println!("==========================================================================");
    println!("  sysopti — First-Run Platform Qualification");
    println!("==========================================================================");
    if in_snap {
        println!("  Make sure the read-only snap interfaces are connected first:");
        println!("    sudo snap connect sysopti:system-observe");
        println!("    sudo snap connect sysopti:hardware-observe");
        println!("    sudo snap connect sysopti:mount-observe");
        println!("    sudo snap connect sysopti:network-observe");
        println!("    sudo snap restart sysopti.daemon");
        println!();
    }
    println!("  Run your preferred AI agent CLI with this prompt:");
    println!();
    println!("    # Google Antigravity");
    println!("    agy -i \"{}\"", prompt);
    println!();
    println!("    # Claude Code");
    println!("    claude \"{}\"", prompt);
    println!();
    println!("    # OpenAI Codex CLI");
    println!("    codex \"{}\"", prompt);
    println!();
    println!("    # OpenCode");
    println!("    opencode run \"{}\"", prompt);
    println!();
    println!("  Once platform qualification is complete, run:");
    println!("    {}", mark_cmd);
    println!("==========================================================================");
}

fn print_report() {
    let mut prev_cpu = read_cpu_times();
    let mut smoothed_watts = 0.0f64;
    thread::sleep(Duration::from_millis(150));
    let current = collect_sample(&mut prev_cpu, &mut smoothed_watts);
    let (hw_model, cpu_model) = detect_platform_summary();

    let dir = data_dir();
    let log_path = dir.join("metrics.jsonl");

    println!("==========================================================================");
    println!("  ⚡ sysopti — System Optimization & Health Report");
    println!("==========================================================================");
    println!("  Hardware Platform    : {} ({})", hw_model, cpu_model);
    println!("  Health Status        : {}", current.health_status);
    println!(
        "  Optimization Score   : {}% (Ratio: {}/{})",
        current.opt_score,
        current.checks.iter().filter(|c| c.active).count(),
        current.checks.len()
    );
    println!(
        "  Performance Score    : {}% ({})",
        current.perf_score, current.perf_status
    );
    println!("  Active Power Mode    : {}", current.power_mode);
    if current.bat_present {
        println!(
            "  Power / Battery      : {} | {}% ({}) | Est. Autonomy: {:.1}h",
            if current.ac_online == 1 {
                "AC Plugged In"
            } else {
                "On Battery"
            },
            current.bat_pct,
            current.bat_status,
            current.bat_autonomy_hours
        );
    } else {
        println!("  Power Supply         : AC Plugged In (No Battery Detected)");
    }
    println!(
        "  Thermal & Fans       : CPU {:.1}°C | NVMe {:.1}°C | CPU Fan {} RPM ({:.0}% PWM)",
        current.cpu_temp_c, current.nvme_temp_c, current.cpu_fan_rpm, current.fan_duty_pct
    );
    if current.separate_home && env::var("SNAP").is_err() {
        println!(
            "  Disk Free Space      : / {:.1} GiB free | /home {:.1} GiB free",
            current.root_free_gib, current.home_free_gib
        );
    } else {
        println!(
            "  Disk Free Space      : / {:.1} GiB free",
            current.root_free_gib
        );
    }
    println!("--------------------------------------------------------------------------");
    println!("  System Optimization Audit:");
    for c in &current.checks {
        let icon = if c.active { "[✔]" } else { "[!]" };
        println!("    {} {:<36} -> {}", icon, c.name, c.action);
    }

    if let Ok(file) = File::open(&log_path) {
        let reader = BufReader::new(file);
        let mut count = 0u64;
        let mut sum_cpu_temp = 0.0;
        let mut max_cpu_temp = 0.0f64;
        let mut sum_fan_rpm = 0.0;
        let mut max_fan_rpm = 0.0f64;
        let mut zero_fan_samples = 0u64;
        let mut sum_cpu_pct = 0.0;
        let mut max_cpu_pct = 0.0f64;
        let mut max_psi_io = 0.0f64;

        for line in reader.lines().map_while(Result::ok) {
            if line.trim().is_empty() {
                continue;
            }
            count += 1;
            if let Some(t) = parse_json_num(&line, "cpu_temp_c") {
                sum_cpu_temp += t;
                if t > max_cpu_temp {
                    max_cpu_temp = t;
                }
            }
            if let Some(rpm) = parse_json_num(&line, "cpu_fan_rpm") {
                sum_fan_rpm += rpm;
                if rpm > max_fan_rpm {
                    max_fan_rpm = rpm;
                }
                if rpm == 0.0 {
                    zero_fan_samples += 1;
                }
            }
            if let Some(c) = parse_json_num(&line, "cpu_pct") {
                sum_cpu_pct += c;
                if c > max_cpu_pct {
                    max_cpu_pct = c;
                }
            }
            if let Some(io) = parse_json_num(&line, "psi_io") {
                if io > max_psi_io {
                    max_psi_io = io;
                }
            }
        }

        if count > 0 {
            println!("--------------------------------------------------------------------------");
            println!(
                "  Historical Telemetry : {} samples ({:.1} minutes)",
                count,
                (count as f64 * 10.0) / 60.0
            );
            println!(
                "  CPU Temperature      : Avg {:.1}°C | Peak {:.1}°C",
                sum_cpu_temp / count as f64,
                max_cpu_temp
            );
            println!(
                "  CPU Fan Speed        : Avg {:.0} RPM | Peak {:.0} RPM",
                sum_fan_rpm / count as f64,
                max_fan_rpm
            );
            println!(
                "  Silent Fan Time (0RPM): {:.1}% of the time",
                (zero_fan_samples as f64 * 100.0) / count as f64
            );
            println!(
                "  CPU Utilization      : Avg {:.1}% | Peak {:.1}%",
                sum_cpu_pct / count as f64,
                max_cpu_pct
            );
            println!("  Max I/O Pressure PSI : {:.2}%", max_psi_io);
        }
    }

    if !current.initialized {
        println!("--------------------------------------------------------------------------");
        println!(
            "  Next step: Run 'sysopti --init' for AI agent qualification, or 'sysopti --help'."
        );
    }
    println!("==========================================================================");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("sysopti {}", VERSION);
        return;
    }

    if args.iter().any(|a| a == "--mark-initialized") {
        mark_platform_initialized();
        return;
    }

    if args.iter().any(|a| a == "--init" || a == "--first-run") {
        if env::var("SNAP").is_err() {
            if let Some(home) = home_dir() {
                let script = home.join(".local/bin/sysopti-deep-analysis.sh");
                if script.exists() {
                    let _ = Command::new(&script).arg("--first-run").status();
                    return;
                }
            }
        }
        print_init_instructions();
        return;
    }

    let run_daemon = args
        .iter()
        .any(|a| a == "--interval" || a == "--daemon" || a == "--once");

    if !run_daemon
        || args
            .iter()
            .any(|a| a == "--report" || a == "report" || a == "--status")
    {
        print_report();
        return;
    }

    let interval_secs: u64 = args
        .iter()
        .position(|a| a == "--interval")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);

    let once = args.iter().any(|a| a == "--once");

    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let log_path = dir.join("metrics.jsonl");
    let status_path = dir.join("latest_status.json");

    let mut prev_cpu = read_cpu_times();
    let mut smoothed_watts = 0.0f64;
    let mut last_ts = 0u64;
    thread::sleep(Duration::from_millis(250));

    // On first start of the continuous daemon, if the platform hasn't been qualified yet,
    // collect an initial baseline snapshot and trigger first-run analysis when available.
    let initial_sample = collect_sample(&mut prev_cpu, &mut smoothed_watts);
    let initial_status_json = sample_to_json(&initial_sample, true);
    let _ = fs::write(&status_path, format!("{}\n", initial_status_json));
    if !once {
        trigger_first_run_analysis_once();
    }

    loop {
        let sample = collect_sample(&mut prev_cpu, &mut smoothed_watts);
        let json_line = sample_to_json(&sample, false);
        let status_json = sample_to_json(&sample, true);

        if sample.ts > last_ts {
            rotate_if_needed(&log_path);
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
                let _ = writeln!(f, "{}", json_line);
            }
            last_ts = sample.ts;
        }

        let tmp_status = dir.join("latest_status.json.tmp");
        if let Ok(mut f) = File::create(&tmp_status) {
            let _ = f.seek(SeekFrom::Start(0));
            let _ = writeln!(f, "{}", status_json);
            let _ = fs::rename(&tmp_status, &status_path);
        }

        if once {
            println!("{}", status_json);
            break;
        }

        thread::sleep(Duration::from_secs(interval_secs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_mounts_single_root_noatime() {
        let mounts = "/dev/sda2 / ext4 rw,noatime,errors=remount-ro 0 0\n";
        let (ok, separate_home, detail) = inspect_mounts_noatime(mounts);
        assert!(ok);
        assert!(!separate_home);
        assert!(detail.contains("/dev/sda2"));
        assert!(detail.contains("with noatime"));
    }

    #[test]
    fn inspect_mounts_separate_home_mixed() {
        let mounts =
            "/dev/nvme0n1p2 / ext4 rw,noatime 0 0\n/dev/nvme0n1p3 /home ext4 rw,relatime 0 0\n";
        let (ok, separate_home, detail) = inspect_mounts_noatime(mounts);
        assert!(!ok);
        assert!(separate_home);
        assert!(detail.contains("/dev/nvme0n1p2"));
        assert!(detail.contains("/dev/nvme0n1p3"));
    }

    #[test]
    fn parse_json_num_extracts_values() {
        let line = r#"{"ts":1234,"cpu_temp_c":54.5,"cpu_fan_rpm":0,"psi_io":0.12}"#;
        assert_eq!(parse_json_num(line, "cpu_temp_c"), Some(54.5));
        assert_eq!(parse_json_num(line, "cpu_fan_rpm"), Some(0.0));
        assert_eq!(parse_json_num(line, "psi_io"), Some(0.12));
        assert_eq!(parse_json_num(line, "missing"), None);
    }

    #[test]
    fn compute_perf_and_health_desktop_single_partition() {
        let (score, perf_status, health) = compute_perf_and_health(&PerfHealthInput {
            cpu_temp_c: 55.0,
            cpu_fan_rpm: 1200,
            psi_cpu: 0.0,
            psi_mem: 0.0,
            psi_io: 0.0,
            root_free_gib: 80.0,
            home_free_gib: 0.0,
            separate_home: false,
            swap_used_mib: 0,
        });
        assert_eq!(score, 100);
        assert_eq!(perf_status, "PEAK / SILENT");
        assert_eq!(health, "HEALTHY");
    }

    #[test]
    fn read_battery_info_handles_no_battery() {
        let mut smoothed = 0.0;
        let info = read_battery_info(None, 10.0, 1, &mut smoothed);
        assert!(!info.present);
        assert_eq!(info.status, "No Battery");
        assert_eq!(info.autonomy_hours, 0.0);
    }
}
