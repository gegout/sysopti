# ⚡ `sysopti` — Electric System Optimizer, Telemetry Daemon & GNOME Top-Bar Monitor

[![License: MIT](https://img.shields.io/badge/License-MIT-00e5ff.svg)](LICENSE)
[![Language: Rust](https://img.shields.io/badge/Daemon-Rust%202021-orange.svg)](src/main.rs)
[![UI: GTK3 + Ayatana](https://img.shields.io/badge/GNOME%20Indicator-GTK3%20%2B%20Ayatana-0072ff.svg)](sysopti-indicator.py)
[![Platform: Linux / System76](https://img.shields.io/badge/Platform-Linux%20%2F%20System76%20Gazelle-success.svg)](#)

**`sysopti`** is a lightweight, zero-dependency Rust telemetry daemon, hardware power/thermal profile enforcer, and GNOME Top Bar Electric-Blue Indicator & Dashboard designed for high-performance Linux laptops—specifically tuned for the **System76 Gazelle** (`Intel Core 7 250H` hybrid 6P+8E architecture + `NVIDIA RTX 5050` dGPU + dual NVMe storage).

It bridges the gap between **low-level kernel/hardware tuning** (Intel RAPL power limits, P-State turbo caps, Energy Performance Preference, PCIe ASPM, USB runtime PM, EC battery charge thresholds, VM/network sysctls) and **continuous observability**, giving you real-time verification that every optimization remains active, silent operation on AC, maximum autonomy on battery, and one-click AI-driven time-series analysis.

---

## 🎯 Motivation

Modern hybrid-architecture Linux laptops pack desktop-class burst performance into thin thermal envelopes, which creates several day-to-day engineering pain points out of the box:

1. **Aggressive Turbo Boost & Fan Hunting on AC Power:**
   - By default, Intel H-series CPUs (`Core 7 250H`, up to `5.4 GHz` P-core / `4.0 GHz` E-core turbo, `PL2` up to `65W–115W`) aggressively boost voltage and clock frequency on trivial background tasks (browser tabs, Electron apps, IDE indexers).
   - Because power scales quadratically with voltage ($P \propto C V^2 f$), brief background bursts spike die temperatures past **`60°C–75°C`**, repeatedly tripping the System76 Embedded Controller (EC) fan threshold (`60°C`) and causing distracting fan spin-ups (`2,400–3,000+ RPM`) during otherwise light work.
2. **Suboptimal Battery Autonomy & Lifespan Degradation:**
   - Without strict RAPL `PL1`/`PL2` clamping, deep PCIe ASPM (`powersupersave`), USB autosuspend, HDA audio power-saving, dirty writeback coalescing, and NVIDIA dGPU `D3cold` runtime suspend, idle and light-load battery discharge easily exceeds `15W–25W` instead of staying near `8W–10W`.
   - Keeping a Li-ion battery pinned at `100%` state-of-charge (`17.47V` open-circuit voltage on a `15.4V` nominal pack) accelerates cathode degradation and capacity loss over time unless hardware EC charge thresholds (`85%–90%`) are locked in.
3. **Silent Configuration Drift:**
   - System updates, suspend/resume cycles, AC plug/unplug events, or `power-profiles-daemon` transitions frequently overwrite `/sys/class/powercap/intel-rapl:0`, `/sys/devices/system/cpu/intel_pstate`, or device runtime PM states without warning.
4. **Lack of Low-Overhead Historical Telemetry:**
   - Heavy monitoring stacks (Prometheus, Grafana, Node Exporter, Electron dashboards) themselves consume significant CPU, RAM, and disk I/O, defeating the purpose of a quiet, power-efficient machine.

**`sysopti` solves all four problems** with a **<500 KB static-linked, zero-crate-dependency Rust binary** running at `Nice=19` / `IOSchedulingClass=idle`, paired with a udev/systemd hardware enforcement script and an instant GNOME top-bar dashboard.

---

## ⚙️ How It Works

### System Architecture

```mermaid
flowchart TD
    subgraph Kernel["1. Kernel & Hardware Interfaces (/sys & /proc)"]
        RAPL["Intel RAPL & P-State\nPL1/PL2, MaxPerf%, EPP"]
        EC["System76 ACPI & EC\nCPU/GPU Fans, Temps, Bat 85-90%"]
        PM["Runtime Power Mgmt\nPCIe ASPM, USB, Audio, Wi-Fi, dGPU D3cold"]
        SYSCTL["Kernel VM & Net\nswappiness=1, BBR+fq, noatime"]
    end

    subgraph Enforcer["2. Event-Driven Profile Enforcer"]
        UDEV["udev + systemd\n(AC Plug/Unplug, Boot, Resume)"] --> SCRIPT["/usr/local/sbin/auto-power-profile.sh"]
        SCRIPT --> RAPL
        SCRIPT --> EC
        SCRIPT --> PM
    end

    subgraph Daemon["3. Rust Telemetry & Audit Engine (sysopti)"]
        RUST["~/.local/bin/sysopti\n(Polls every 10s @ Nice 19 / Idle I/O)"]
        RAPL & EC & PM & SYSCTL --> RUST
        RUST -->|"Atomic rename (every 10s)"| STATUS["~/.local/share/sysopti/latest_status.json"]
        RUST -->|"Append + 10MB rotation"| LOG["~/.local/share/sysopti/metrics.jsonl"]
        RUST -->|"--report CLI"| REPORT["Terminal Audit & Historical Summary"]
    end

    subgraph UI["4. GNOME Top Bar & AI Deep Analysis"]
        STATUS -->|"Polls every 5s"| IND["sysopti-indicator.py\n(AyatanaAppIndicator3 + GTK3 Panel)"]
        IND -->|"🔄 Re-Enforce Profile (pkexec)"| SCRIPT
        IND -->|"⚡ Launch Deep Analysis"| AGY["sysopti-deep-analysis.sh\n(ptyxis + sysopti --report + AGY CLI)"]
        LOG & STATUS --> AGY
    end
```

---

### 1. Event-Driven Hardware Profile Enforcement (`auto-power-profile.sh`)

Triggered automatically by `udev` (`/etc/udev/rules.d/99-auto-power-profile.rules`) and `systemd` (`/etc/systemd/system/auto-power-profile.service`) on boot, resume, and AC power transitions—or on demand from the GNOME dashboard via `pkexec`:

| Parameter | 🔌 AC Quiet-Balanced Mode | 🔋 Battery Autonomy Max Mode | Why It Matters |
| :--- | :--- | :--- | :--- |
| **RAPL `PL1` (Sustained)** | **`22 W`** (`22000000 uW`) | **`12 W`** (`12000000 uW`) | Caps continuous package thermal dissipation below fan runaway |
| **RAPL `PL2` (Short Burst)** | **`25 W`** (`25000000 uW`) | **`18 W`** (`18000000 uW`) | Prevents transient micro-spikes from hitting `65°C+` |
| **P-State `max_perf_pct`** | **`55%`** (~`2.9 GHz` P / `2.2 GHz` E) | **`50%`** (~`2.5 GHz` P / `1.8 GHz` E) | Avoids quadratic $V^2$ turbo voltage penalty while keeping 20 threads snappy |
| **HWP Dynamic Boost** | **`0` (Disabled)** | **`0` (Disabled)** | Prevents opportunistic single-core voltage spikes |
| **CPU `EPP` Preference** | **`power`** | **`power`** | Instructs hardware P-state controller to favor energy efficiency |
| **VM Dirty Writeback** | `500 cs` (`5s`), `laptop_mode=0` | `1500 cs` (`15s`), `laptop_mode=5` | Coalesces NVMe writes on battery so flash controller stays in low-power states |
| **Keyboard Backlight** | Unchanged | Auto-dimmed to `0` | Saves `0.5W–1.2W` on battery |
| **Always-On Tunings** | \multicolumn{2}{c|}{Battery locked to **`85%–90%`**, PCIe ASPM `powersupersave`, PCI (`20` devs) & non-HID USB (`11` devs) runtime PM `auto`, Intel HDA `1s` power-save, Wi-Fi power-save `on`, `nmi_watchdog=0`} | Minimizes platform/SoC idle draw and preserves Li-ion cell longevity |

---

### 2. Zero-Dependency Rust Telemetry & Audit Daemon (`src/main.rs`)

Written purely with the Rust standard library (`std::fs`, `std::process`, `libc::statvfs` via FFI—**zero external crates** in `Cargo.toml`), `sysopti` wakes up once every 10 seconds to:

1. **Sample Kernel & Hardware Sensors Directly from `/proc` and `/sys`:**
   - **CPU & Load:** Computes exact delta busy% and `iowait%` from `/proc/stat`, load averages from `/proc/loadavg`, and per-core `scaling_cur_freq` (`max_freq_mhz`, `avg_freq_mhz`) across all 20 logical CPUs.
   - **Thermals & Fans:** Dynamically resolves `hwmon` devices by name (`system76_acpi`, `coretemp`, `nvme`, `iwlwifi_1`) so hwmon index changes across reboots never break sensor reads. Reads CPU package temp, NVMe composite temp, Wi-Fi die temp, CPU/GPU fan tachometers (`fan1_input`, `fan2_input`), and PWM duty cycle (`pwm1 / 255`).
   - **Power & Battery Autonomy (`read_battery_discharge`):**
     Reads `/sys/class/power_supply/BAT0`. Importantly, when a `15.4V` nominal Li-ion battery rests at full charge on AC, its open-circuit `voltage_now` rises to `~17.48V` (`+13.5%`). Multiplying `charge_now` ($\mu\text{Ah}$) by open-circuit voltage would artificially inflate remaining energy ($\text{Wh}$) by `13.5%`. `sysopti` uses **`voltage_min_design` (`15.4V`)** to compute true stored energy (`Wh`) and uses live `voltage_now` only for instantaneous discharge power (`W`), estimating AC standby autonomy against a `9.5W` target discharge rate.
   - **Memory, Swap & Linux PSI (Pressure Stall Information):**
     Reads `MemTotal`, `MemAvailable`, `SwapTotal`, and `SwapFree` from `/proc/meminfo`, and parses 10-second pressure stall averages (`some avg10=`) from `/proc/pressure/cpu`, `/proc/pressure/memory`, and `/proc/pressure/io`.
   - **Filesystems:** Calls `statvfs("/", ...)` and `statvfs("/home", ...)` directly to report unprivileged available GiB on both NVMe partitions.

2. **Audit the 8 Optimization Domains (`opt_score`: 0–100%):**
   Each domain carries a weight corresponding to its impact on thermals, battery life, and responsiveness:

   | # | Optimization Domain | Weight | Verification Condition |
   | :-: | :--- | :-: | :--- |
   | **1** | **Intel RAPL & P-State Quiet Envelope** | `20` | AC: `PL1 ≤ 28W`, `PL2 ≤ 35W`, `MaxPerf ≤ 75%`<br>Battery: `PL1 ≤ 15W`, `PL2 ≤ 22W`, `MaxPerf ≤ 55%` (auto-heals profile if drifted) |
   | **2** | **Autonomy Runtime Power Management** | `16` | `nmi_watchdog == 0`, `snd_hda_intel power_save ≥ 1`, PCI runtime PM `auto` devices (`≥ 5` AC / `≥ 10` Bat, plus `dirty_writeback ≥ 1500 cs` on Bat) |
   | **3** | **Battery Lifespan Protection** | `12` | `/sys/class/power_supply/BAT0/charge_control_start_threshold == 85` and `end_threshold == 90` |
   | **4** | **Kernel VM & Inotify Tuning** | `12` | `1 ≤ vm.swappiness ≤ 10`, `vm.vfs_cache_pressure == 50`, `fs.inotify.max_user_watches ≥ 524288` |
   | **5** | **TCP BBR & Fair Queueing** | `10` | `net.ipv4.tcp_congestion_control == "bbr"` and `net.core.default_qdisc == "fq"` |
   | **6** | **NVMe Partition Layout & `noatime`** | `10` | Both `/` and `/home` mounted with `noatime` in `/proc/mounts` |
   | **7** | **Intel iHD VA-API & Chrome Zero-Copy** | `10` | `iHD_drv_video.so` installed + hardware-accelerated VA-API/Zero-Copy desktop launcher configured |
   | **8** | **Rust Build Acceleration** | `10` | `/usr/bin/mold` + `/usr/bin/sccache` installed + `~/.cargo/config.toml` configured |

3. **Compute Real-Time Performance & Health Score (`perf_score`: 0–100%):**
   Starts at `100` and applies real-time penalties if the system experiences thermal, acoustic, memory, or I/O stress:
   - **Thermal excess (`> 68°C`):** `-1.5 pts` per °C above `68°C`
   - **Acoustic excess (`> 2,600 RPM`):** `-1 pt` per `150 RPM` above `2,600 RPM`
   - **Kernel PSI stalls:** `-(0.5 × psi_cpu + 2.0 × psi_mem + 1.5 × psi_io)`
   - **Swap pressure (`> 1 GiB`):** `-5 pts`
   - **Low disk space (`< 20 GiB` on `/` or `/home`):** `-15 pts`
   - **Classifications:** `92–100%` → **`PEAK / SILENT`** | `80–91%` → **`OPTIMAL / ACTIVE`** | `65–79%` → **`HIGH LOAD`** | `< 65%` → **`THROTTLED`**.

4. **Persist Telemetry Safely:**
   - Writes `~/.local/share/sysopti/latest_status.json.tmp` and atomically renames it to `latest_status.json` so readers (`sysopti-indicator.py`) never observe partial JSON.
   - Appends a compact single-line record to `~/.local/share/sysopti/metrics.jsonl` and automatically rotates it to `metrics.jsonl.1` at **10 MB** (~170,000 samples / ~20 days of 10-second telemetry).

---

### 3. GNOME Top Bar Indicator & Electric-Blue Dashboard (`sysopti-indicator.py`)

A GTK3 + `AyatanaAppIndicator3` application that renders a live status badge in the GNOME top bar:
- **Live Top-Bar Readout:** Displays `⚡ 100% · 58°C · 0RPM`, updating every 5 seconds from `latest_status.json`.
- **Direct Single-Click Dashboard Toggle:** Intercepts the root `Dbusmenu` `"opened"` event and briefly cycles indicator status (`PASSIVE` → `ACTIVE`) so clicking the top-bar icon bypasses GNOME Shell's default white popup menu and directly opens/closes the **Electric System Optimizer & Health Panel**.
- **Interactive Actions:**
  - **⚡ Run AGY Deep Analysis in Terminal (`sysopti`)**: Launches `ptyxis` via `sysopti-deep-analysis.sh`, prints `sysopti --report`, and starts an interactive `agy` session pre-loaded with a prompt to analyze `metrics.jsonl` and `latest_status.json`.
  - **🔄 Re-Enforce Profile**: Invokes `pkexec /usr/local/sbin/auto-power-profile.sh` to immediately re-apply hardware power/thermal limits.

---

## 📊 Sample CLI Report (`sysopti --report`)

Running `sysopti --report` performs an instant live sensor sample, audits all 8 optimization domains, and aggregates your entire historical `metrics.jsonl` time series:

```text
==========================================================================
  ⚡ sysopti — System76 Gazelle Electric Optimization & Health Report
==========================================================================
  Health Status        : HEALTHY
  Optimization Score   : 100% (Ratio: 8/8)
  Performance Score    : 100% (PEAK / SILENT)
  Active Power Mode    : AC Quiet-Balanced (22W/25W, 55% Turbo)
  Power / Battery      : AC Plugged In | 100% (Full) | Est. Autonomy: 7.7h
  Thermal & Fans       : CPU 58.0°C | NVMe 45.9°C | CPU Fan 0 RPM (0% PWM)
  Disk Free Space      : / 155.1 GiB free | /home 418.6 GiB free
--------------------------------------------------------------------------
  Executed Optimizations Audit:
    [✔] Intel RAPL & P-State Quiet Envelope  -> PL1=22W / PL2=25W, MaxPerf=55%, EPP=power
    [✔] Battery Lifespan Protection          -> Hardware charge window locked to 85%–90%
    [✔] Autonomy Runtime Power Management    -> AC Active: PCIe PM (20 devs), USB PM (11 devs), NMI=0, Audio=1s, Wi-Fi PM
    [✔] Kernel VM & Inotify Tuning           -> swappiness=1, vfs_pressure=50, inotify_watches=524288
    [✔] TCP BBR & Fair Queueing              -> congestion_control=bbr, default_qdisc=fq
    [✔] NVMe Partition Layout & noatime      -> / on nvme0n1p3 + /home on nvme0n1p2 mounted with rw,noatime
    [✔] Intel iHD VA-API & Chrome Zero-Copy  -> Hardware AV1/HEVC/VP9 decode + GPU rasterization enabled
    [✔] Rust Build Acceleration              -> Shared sccache compiler wrapper + mold ultra-fast linker
--------------------------------------------------------------------------
  Historical Telemetry : 3945 samples (657.5 minutes)
  CPU Temperature      : Avg 58.7°C | Peak 69.0°C
  CPU Fan Speed        : Avg 835 RPM | Peak 2994 RPM
  Silent Fan Time (0RPM): 50.5% of the time
  CPU Utilization      : Avg 10.1% | Peak 58.1%
  Max I/O Pressure PSI : 1.32%
==========================================================================
```

---

## 🗂️ Repository Structure & File Map

| File / Path | Description |
| :--- | :--- |
| [`Cargo.toml`](Cargo.toml) | Rust package manifest (`sysopti`, LTO enabled, single codegen unit, stripped release binary). |
| [`src/main.rs`](src/main.rs) | Zero-dependency Rust telemetry daemon, 8-domain optimization auditor, and `--report` CLI engine. |
| [`sysopti-indicator.py`](sysopti-indicator.py) | GNOME Top Bar indicator (`AyatanaAppIndicator3`) and Electric-Blue GTK3 Dashboard Panel. |
| [`sysopti-deep-analysis.sh`](sysopti-deep-analysis.sh) | Terminal launcher that runs `sysopti --report` and starts an interactive `agy` deep analysis session. |
| [`auto-power-profile.sh`](auto-power-profile.sh) | Root hardware power/thermal profile script for AC (`22W/25W`, `55%`, `EPP=power`) and Battery (`12W/18W`, `50%`). |
| [`systemd/sysopti.service`](systemd/sysopti.service) | User `systemd` service unit for the `sysopti` background daemon. |
| [`systemd/sysopti-indicator.service`](systemd/sysopti-indicator.service) | User `systemd` service unit for the GNOME top-bar indicator & dashboard. |
| [`assets/electric-optimizer.svg`](assets/electric-optimizer.svg) | Electric-blue shield & high-voltage bolt SVG icon for the GNOME top bar. |
| [`LICENSE`](LICENSE) | MIT License. |

---

## 🚀 Installation & Usage

### Prerequisites
- **Rust toolchain** (`cargo`, `rustc`)
- **Python 3 + GTK3 / Ayatana AppIndicator bindings** (Ubuntu / Pop!_OS / Debian):
  ```bash
  sudo apt install python3-gi gir1.2-gtk-3.0 gir1.2-ayatanaappindicator3-0.1 gir1.2-dbusmenu-glib-0.4
  ```

### 1. Build and Install User Components
```bash
# Clone the repository
git clone https://github.com/gegout/sysopti.git
cd sysopti

# Build optimized release binary
cargo build --release

# Install binaries and scripts to ~/.local/bin
mkdir -p ~/.local/bin ~/.local/share/sysopti
cp -f target/release/sysopti ~/.local/bin/sysopti
cp -f sysopti-indicator.py ~/.local/bin/sysopti-indicator.py
cp -f sysopti-deep-analysis.sh ~/.local/bin/sysopti-deep-analysis.sh
chmod +x ~/.local/bin/sysopti ~/.local/bin/sysopti-indicator.py ~/.local/bin/sysopti-deep-analysis.sh

# Install icon
mkdir -p ~/.local/share/gnome-shell/extensions/electric-optimizer@cgegout.local/icons
cp -f assets/electric-optimizer.svg ~/.local/share/gnome-shell/extensions/electric-optimizer@cgegout.local/icons/

# Install and enable systemd user services
mkdir -p ~/.config/systemd/user
cp -f systemd/sysopti.service systemd/sysopti-indicator.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now sysopti.service sysopti-indicator.service
```

### 2. Install Root Hardware Profile Enforcer (Optional / Recommended)
```bash
sudo cp -f auto-power-profile.sh /usr/local/sbin/auto-power-profile.sh
sudo chmod 755 /usr/local/sbin/auto-power-profile.sh
sudo /usr/local/sbin/auto-power-profile.sh
```

### 3. CLI Usage
```bash
# Print full optimization audit and historical telemetry summary
~/.local/bin/sysopti --report

# Collect a single telemetry sample, print JSON to stdout, and exit
~/.local/bin/sysopti --once

# Run continuous telemetry loop with a custom polling interval (default: 10s)
~/.local/bin/sysopti --interval 10
```

---

## 📄 License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.
