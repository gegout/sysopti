# ⚡ `sysopti` — Agentic System Optimization Front-End & Telemetry Engine

[![License: MIT](https://img.shields.io/badge/License-MIT-00e5ff.svg)](LICENSE)
[![Daemon: Rust](https://img.shields.io/badge/Daemon-Rust%202021-orange.svg)](src/main.rs)
[![UI: GTK3 + Ayatana](https://img.shields.io/badge/Desktop%20Front--End-GTK3%20%2B%20Ayatana-0072ff.svg)](sysopti-indicator.py)
[![Agents: Antigravity | Codex | Claude Code | OpenCode](https://img.shields.io/badge/AI%20Agents-Antigravity%20%7C%20Codex%20%7C%20Claude%20Code%20%7C%20OpenCode-8a2be2.svg)](#)

**`sysopti`** is a lightweight **desktop front-end, continuous telemetry engine, and closed-loop assistant** built to work hand-in-hand with **Google Antigravity (`agy`)**—or any agentic code/system orchestrator such as **Codex**, **Claude Code**, or **OpenCode**—to analyze, tune, and maintain peak efficiency on **any Linux machine**.

Rather than relying on static, one-size-fits-all tuning profiles, `sysopti` turns system optimization into an **iterative, data-driven loop between your hardware and an AI coding agent**:
1. **`sysopti` (Rust Daemon)** continuously records low-overhead time-series hardware telemetry (`metrics.jsonl`) and audits active system optimizations (`latest_status.json`).
2. **`sysopti-indicator` (Desktop Top-Bar Panel)** gives you an instant visual readout of health, thermals, acoustics, and optimization scores—plus a **one-click launcher** that summons your AI agent directly into the project workspace.
3. **The AI Agent (`Antigravity`, `Codex`, `Claude Code`, `OpenCode`)** reads the historical `metrics.jsonl` time series, inspects live kernel/hardware sensors, identifies thermal/power/memory/I/O bottlenecks, and directly adapts `auto-power-profile.sh` and `src/main.rs` to your specific machine and workload.

> [!NOTE]
> **Hardware Portability:** While the default profile checked into this repository was co-designed with Antigravity for a **System76 Gazelle** (`Intel Core 7 250H` + `NVIDIA RTX 5050`), that configuration is simply **one reference case study**. Because the agent has full access to your source code and `/sys` & `/proc` interfaces, asking your agent to *"adapt `sysopti` to this machine"* lets it automatically tailor the sensors, power envelopes, and audit checks to **any Intel, AMD, or ARM laptop, desktop, or workstation**.

---

## 🎯 Motivation

### Why Traditional System Tuners Fall Short
Linux laptops and workstations expose hundreds of tunable knobs across `/sys` and `/proc`—CPU frequency governors, RAPL/PPT package power limits, Energy Performance Preference (`EPP`), PCIe ASPM, USB/PCI runtime power management, dGPU `D3cold` suspend, EC battery charge thresholds, virtual memory dirty writeback timers, and network queueing disciplines.

However:
1. **Static tools (`tlp`, `power-profiles-daemon`, generic scripts) are blind to workload reality:** They apply fixed presets without measuring whether your CPU is sitting `0.5°C` above the Embedded Controller's fan trip threshold, whether a background process is keeping efficiency cores boosted, or whether configuration drift occurred after suspend/resume.
2. **Heavy observability stacks defeat the purpose:** Running Prometheus + Grafana + Node Exporter on a laptop consumes the very CPU cycles, RAM, and disk writebacks you are trying to save.
3. **AI coding agents lack continuous historical context by default:** When you ask an AI agent to *"make my laptop quieter and extend battery life"* in an ad-hoc terminal session, the agent only sees a single point-in-time snapshot (`ps`, `sensors`). It cannot see what happened over the last 8 hours unless a lightweight daemon has been logging structured time-series telemetry.

### The `sysopti` Solution: Agent-in-the-Loop Optimization
`sysopti` gives your AI agent **long-term eyes and hands** on your machine:
- **Zero-Overhead Eyes (`< 500 KB` Rust binary at `Nice=19` / `Idle I/O`):** Logs a 10-second rolling time series (`metrics.jsonl`) of CPU utilization, per-core frequencies, temperatures, fan RPMs/PWM, power limits, battery discharge/autonomy, memory/swap, Linux PSI (`cpu`, `memory`, `io` pressure stalls), and disk usage.
- **Desktop Front-End & Control Panel:** Lives unobtrusively in your GNOME top bar (`100% · 58°C · 0RPM`), showing every optimization the agent has implemented and verifying in real time that all checks pass (`8/8`).
- **One-Click Agent Handoff:** Clicking **"⚡ Run Deep Analysis in Terminal"** launches a terminal, runs `sysopti --report`, and spawns your AI agent (`agy`, `codex`, `claude`, or `opencode`) with a structured prompt to analyze `metrics.jsonl`, explain thermal/power behavior, and propose or apply new kernel/hardware tunings.

---

## ⚙️ How It Works: The Closed-Loop Architecture

```mermaid
flowchart TD
    subgraph Machine["1. Any Linux Machine (/sys & /proc)"]
        CPU["CPU & Power Caps\n(Intel RAPL / AMD PPT / P-State / EPP)"]
        THERM["Thermals, Fans & Battery\n(hwmon, ACPI/EC, Charge Thresholds)"]
        PM["Runtime Power Mgmt\n(PCIe ASPM, USB, Audio, Wi-Fi, dGPU)"]
        KERN["Kernel Subsystems\n(VM, PSI Stalls, TCP BBR+fq, Filesystems)"]
    end

    subgraph Enforcer["2. Hardware & Kernel Profile Enforcer"]
        UDEV["udev + systemd\n(AC/Battery, Boot, Resume)"] --> PROF["auto-power-profile.sh\n+ /etc/sysctl.d/"]
        PROF --> CPU & THERM & PM & KERN
    end

    subgraph Engine["3. Rust Telemetry & Audit Daemon (sysopti)"]
        DAEMON["~/.local/bin/sysopti\n(Zero-dependency Rust, 10s interval)"]
        CPU & THERM & PM & KERN --> DAEMON
        DAEMON -->|"Atomic snapshot (every 10s)"| STATUS["~/.local/share/sysopti/latest_status.json"]
        DAEMON -->|"Rolling 10MB time-series"| METRICS["~/.local/share/sysopti/metrics.jsonl"]
        DAEMON -->|"CLI summary"| REPORT["sysopti --report"]
    end

    subgraph Frontend["4. Desktop Front-End & AI Agent Orchestrator"]
        STATUS -->|"Polls every 5s"| UI["sysopti-indicator.py\n(Top-Bar Indicator & GTK3 Dashboard)"]
        UI -->|"🔄 Re-Enforce Profile"| PROF
        UI -->|"⚡ One-Click Launch"| AGENT["AI Agent Session\n(Antigravity / Codex / Claude Code / OpenCode)"]
        METRICS & STATUS & REPORT -->|"Deep Time-Series Analysis"| AGENT
        AGENT -->|"Iteratively tunes & recompiles"| PROF & DAEMON
    end
```

---

### Layer 1: Zero-Dependency Rust Telemetry & Audit Engine (`src/main.rs`)

Built purely on the Rust standard library (`std::fs`, `std::process`, and `libc::statvfs` via FFI—**zero external crates** in `Cargo.toml`), `sysopti` wakes up every 10 seconds to:

1. **Sample Hardware & Kernel Telemetry:**
   - **CPU Utilization & Frequencies:** Reads `/proc/stat` for exact delta busy% and `iowait%`, `/proc/loadavg` for `1m`/`5m` load, and `/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq` for peak and average clock speeds.
   - **Dynamic `hwmon` Sensor Discovery:** Resolves sensor directories by driver name (`coretemp` / `k10temp`, `nvme`, `iwlwifi_1`, vendor EC) rather than hardcoded `hwmonX` indices that shift across reboots.
   - **Battery Discharge & Autonomy Math:** Computes live power draw (`W`) and remaining energy (`Wh`) from `/sys/class/power_supply/BAT*`, using nominal design voltage (`voltage_min_design`) rather than resting open-circuit voltage (`voltage_now`) so full-charge voltage rise never inflates autonomy estimates.
   - **Memory, Swap & Linux Pressure Stall Information (PSI):** Parses `/proc/meminfo` and 10-second stall averages (`some avg10=`) from `/proc/pressure/{cpu,memory,io}` to detect micro-stutters before they become visible.
   - **Storage Headroom:** Queries filesystem free space via `statvfs()`.

2. **Audit Active Optimizations (`opt_score`: 0–100%):**
   Evaluates weighted checks verifying that your machine's intended optimizations are actually active in `/sys` and `/proc`, and writes the itemized audit array into `latest_status.json` for the desktop dashboard.

3. **Compute Real-Time Performance & Acoustic Score (`perf_score`: 0–100%):**
   Combines CPU thermal headroom, fan acoustic noise (RPM), kernel PSI stalls (`cpu`, `mem`, `io`), swap pressure, and disk headroom into a single `0–100%` score (`PEAK / SILENT`, `OPTIMAL / ACTIVE`, `HIGH LOAD`, or `THROTTLED`).

4. **Persist Agent-Ready Data:**
   - **Atomic Live State (`~/.local/share/sysopti/latest_status.json`):** Written via temporary file + atomic rename so UI consumers never read partial JSON.
   - **Historical Time Series (`~/.local/share/sysopti/metrics.jsonl`):** Compact newline-delimited JSON rotated automatically at `10 MB` (~170,000 samples / ~20 days of continuous 10s telemetry), specifically formatted for fast statistical analysis by AI coding agents.

---

### Layer 2: Desktop Top-Bar Indicator & Control Panel (`sysopti-indicator.py`)

A GTK3 + `AyatanaAppIndicator3` desktop front-end:
- **Live Top-Bar Badge:** Shows `⚡ 100% · 58°C · 0RPM` directly in the GNOME top bar.
- **Single-Click Dashboard Toggle:** Intercepts DBusMenu open events so clicking the top-bar icon immediately toggles the **Electric System Optimizer & Health Panel** without an intermediate dropdown menu.
- **Three Score Cards + Live Telemetry + Check-by-Check Audit:** Displays every active optimization rule and its live kernel parameters.
- **One-Click Agent Launcher (`sysopti-deep-analysis.sh`):** Opens a terminal in the `sysopti` project directory, prints `sysopti --report`, and launches your chosen AI agent (`Antigravity` by default, easily swapped for `codex`, `claude`, or `opencode`) with a deep-analysis prompt.

---

### Layer 3: AI Agent Orchestration (`Antigravity`, `Codex`, `Claude Code`, `OpenCode`)

When launched from the panel (or invoked directly in the repository), the AI agent acts as an **autonomous systems engineer**:
1. Reads `~/.local/share/sysopti/metrics.jsonl` and `~/.local/share/sysopti/latest_status.json`.
2. Runs `~/.local/bin/sysopti --report` and correlates historical temperature curves, fan hysteresis episodes, CPU frequency distributions, PSI stalls, and process CPU/memory consumers.
3. Proposes or directly applies surgical updates to `auto-power-profile.sh`, `/etc/sysctl.d/`, and `src/main.rs`, then recompiles and restarts `sysopti`.

To use a different agent orchestrator, simply edit the launcher command in [`sysopti-deep-analysis.sh`](sysopti-deep-analysis.sh):
```bash
# Default: Google Antigravity (agy)
~/.local/bin/agy -i "${PROMPT}"

# Or use Claude Code / Codex / OpenCode:
# claude "${PROMPT}"
# codex "${PROMPT}"
# opencode "${PROMPT}"
```

---

## 💻 Reference Case Study: System76 Gazelle (`Intel Core 7 250H` + `RTX 5050`)

Out of the box, this repository ships with the 8-domain profile developed and refined by Antigravity for a **System76 Gazelle**:

| # | Optimization Domain | Weight | Reference Configuration |
| :-: | :--- | :-: | :--- |
| **1** | **CPU Power & Thermal Envelope** | `20` | AC Quiet-Balanced: `PL1=22W / PL2=25W`, `MaxPerf=55%`, `EPP=power`<br>Battery Autonomy Max: `PL1=12W / PL2=18W`, `MaxPerf=50%`, `EPP=power` |
| **2** | **Autonomy Runtime Power Mgmt** | `16` | PCIe ASPM `powersupersave`, PCI (`20` devs) & non-HID USB (`11` devs) runtime PM `auto`, NVIDIA dGPU `D3cold` suspend, HDA audio `1s` power-save, Wi-Fi PM, `nmi_watchdog=0` |
| **3** | **Battery Lifespan Protection** | `12` | Hardware EC charge thresholds locked to `85%` start / `90%` end |
| **4** | **Kernel VM & Inotify Tuning** | `12` | `vm.swappiness=1`, `vm.vfs_cache_pressure=50`, `fs.inotify.max_user_watches=524288` |
| **5** | **TCP BBR & Fair Queueing** | `10` | `net.ipv4.tcp_congestion_control=bbr`, `net.core.default_qdisc=fq` |
| **6** | **NVMe Partition Layout & `noatime`** | `10` | `/` and `/home` mounted with `rw,noatime` |
| **7** | **Hardware Video Decode & GPU Zero-Copy** | `10` | Intel iHD VA-API (`AV1`/`HEVC`/`VP9`) + Chrome GPU rasterization & zero-copy |
| **8** | **Rust Build Acceleration** | `10` | Shared `sccache` compiler wrapper + `mold` linker (`-fuse-ld=mold`) |

### Sample CLI Output (`sysopti --report`)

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
  Historical Telemetry : 4015 samples (669.2 minutes)
  CPU Temperature      : Avg 58.7°C | Peak 69.0°C
  CPU Fan Speed        : Avg 842 RPM | Peak 2994 RPM
  Silent Fan Time (0RPM): 50.2% of the time
  CPU Utilization      : Avg 10.2% | Peak 58.1%
  Max I/O Pressure PSI : 1.32%
==========================================================================
```

---

## 🔄 Adapting `sysopti` to Any Machine with Your AI Agent

To port `sysopti` to a different laptop, desktop, or server (e.g., Lenovo ThinkPad, Dell XPS, Framework, AMD Ryzen `amd-pstate-epp`, or an ARM workstation):

1. Clone this repository and open your AI agent (`agy`, `claude`, `codex`, or `opencode`) in the project directory:
   ```bash
   git clone https://github.com/gegout/sysopti.git
   cd sysopti
   agy
   ```
2. Give the agent a single prompt:
   > *"Inspect my hardware (`/sys/class/hwmon`, `/sys/class/power_supply`, `/sys/devices/system/cpu`, `lspci`, `lsblk`), adapt `auto-power-profile.sh` and `src/main.rs` to optimize and monitor this machine, and build and install `sysopti`."*
3. The agent will discover your machine's exact `hwmon` sensor names, CPU frequency driver (`intel_pstate`, `amd-pstate-epp`, or `cpufreq`), battery charge threshold paths, and storage layout, update `src/main.rs` and `auto-power-profile.sh`, and compile your custom binary.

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
cargo build --release

mkdir -p ~/.local/bin ~/.local/share/sysopti
cp -f target/release/sysopti ~/.local/bin/sysopti
cp -f sysopti-indicator.py ~/.local/bin/sysopti-indicator.py
cp -f sysopti-deep-analysis.sh ~/.local/bin/sysopti-deep-analysis.sh
chmod +x ~/.local/bin/sysopti ~/.local/bin/sysopti-indicator.py ~/.local/bin/sysopti-deep-analysis.sh

# Install top-bar SVG icon
mkdir -p ~/.local/share/gnome-shell/extensions/electric-optimizer@cgegout.local/icons
cp -f assets/electric-optimizer.svg ~/.local/share/gnome-shell/extensions/electric-optimizer@cgegout.local/icons/

# Install and enable systemd user services
mkdir -p ~/.config/systemd/user
cp -f systemd/sysopti.service systemd/sysopti-indicator.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now sysopti.service sysopti-indicator.service
```

### 2. Install Hardware Profile Enforcer (Optional / Recommended)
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
