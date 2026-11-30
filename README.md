# ⚡ `sysopti` — Agentic System Optimization Blueprint, Telemetry Engine & Desktop Front-End

[![License: MIT](https://img.shields.io/badge/License-MIT-00e5ff.svg)](LICENSE)
[![Daemon: Rust](https://img.shields.io/badge/Telemetry%20Engine-Rust%202021-orange.svg)](src/main.rs)
[![UI: Desktop Indicator](https://img.shields.io/badge/Desktop%20Front--End-Top--Bar%20%2B%20Dashboard-0072ff.svg)](sysopti-indicator.py)
[![Agents: Antigravity | Codex | Claude Code | OpenCode](https://img.shields.io/badge/AI%20Agents-Antigravity%20%7C%20Codex%20%7C%20Claude%20Code%20%7C%20OpenCode-8a2be2.svg)](#)

**`sysopti`** is a lightweight **desktop front-end, continuous telemetry engine, and closed-loop assistant** built to work hand-in-hand with **Google Antigravity (`agy`)**—or any agentic code/system orchestrator such as **Codex**, **Claude Code**, or **OpenCode**—to analyze, tune, and maintain peak efficiency on **any machine**.

Unlike static, one-size-fits-all tuning utilities, `sysopti` enables an **AI agent to bespoke-optimize a system by synthesizing three primary sources of information**:
1. **Hardware Specifications (HW):** CPU microarchitecture & core topology, power-limit interfaces (RAPL/PPT), GPU capabilities, storage devices, battery/EC controllers, and cooling/fan hysteresis curves.
2. **Installed Software Stack (SW):** Kernel version & sysctl subsystems, desktop environment, background daemons, browsers, media acceleration drivers, and developer toolchains (compilers, linkers, caches).
3. **Observed Usage Profile (Workload Telemetry):** The real-world behavioral profile induced by how the machine is actually used over time—captured continuously as low-overhead time-series telemetry (thermal equilibrium, fan spin-up frequency, CPU/memory/I/O pressure stalls, and AC vs. battery patterns).

> [!IMPORTANT]
> **First-Run Platform Qualification Gate (Safety First):** When `sysopti` starts for the very first time on a machine (`platform_profile.json` not yet present), it operates strictly in **Observation-Only Mode** (`AWAITING INIT`)—performing **zero** hardware or kernel writes—and automatically launches your AI agent orchestrator (**Antigravity**, **Codex**, **Claude Code**, or **OpenCode**) to inspect the hardware, validate or adapt the optimization rules for your exact platform, and unlock active enforcement via `sysopti --mark-initialized`.

> [!NOTE]
> **Universal Blueprint vs. Reference Implementation:** The `sysopti` architecture is completely hardware- and workload-agnostic. The configuration checked into this repository for a **System76 Gazelle** (`Intel Core 7 250H` + `NVIDIA RTX 5050`) is one concrete **reference case study** generated through this workflow. Pointing your AI agent at this repository on any other laptop, desktop, or workstation lets it automatically synthesize *your* hardware specs, *your* installed software, and *your* usage telemetry into a custom optimization suite.

🎬 **[Watch the `sysopti` Video Teaser (`assets/sysopti_teaser.mp4`)](assets/sysopti_teaser.mp4)**

---

## 🎯 Motivation

### Why Static System Tuners Fall Short
Every machine is a unique intersection of silicon, software, and human habits. Traditional tuning utilities (`tlp`, `power-profiles-daemon`, static sysctl recipes) fail to reach optimal efficiency because they ignore the **triad of system context**:

1. **Blind to Hardware Specifics (HW):** Generic profiles apply coarse rules without accounting for a specific CPU's voltage-frequency efficiency curve, P-core vs. E-core thermal asymmetry, or the exact temperature degree (`e.g., 60°C`) where a laptop's Embedded Controller (EC) trips the fans.
2. **Blind to the Installed Software Stack (SW):** A machine running heavy Rust compilations, local LLMs, Wayland compositors, or Electron communication apps requires completely different kernel VM, linker/cache (`mold`/`sccache`), GPU zero-copy, and scheduler tunings than a basic office laptop.
3. **Blind to the Induced Usage Profile (Telemetry):** Even on identical hardware and software, two users induce vastly different thermal, power, and I/O profiles. Without continuous historical telemetry, neither a static tool nor an ad-hoc AI chat session can tell whether fans spun up 700 times overnight due to a `1°C` thermal oscillation or whether a background daemon is preventing deep package C-states.

### The `sysopti` Solution: Tri-Source Agentic Optimization
`sysopti` bridges the gap between **autonomous AI coding agents** and **continuous systems engineering**:
- **Zero-Overhead Telemetry Collector:** A `< 500 KB` zero-dependency Rust daemon records the machine's induced usage profile every 10 seconds without perturbing the system it measures.
- **Live Desktop Front-End:** A top-bar indicator and control panel display real-time health, optimization ratio (`opt_score`), and performance/acoustic status (`perf_score`), verifying continuously that all custom optimizations remain active.
- **One-Click Agentic Feedback Loop:** With a single click from the desktop panel, `sysopti` launches your AI agent (`Antigravity`, `Codex`, `Claude Code`, or `OpenCode`) with full access to your **HW specs**, **installed SW**, and **historical usage telemetry**, enabling the agent to refine policies, update audit checks, and recompile the daemon in place.

---

## ⚙️ How It Works: Generic Blueprint Architecture

The diagram below illustrates the generic `sysopti` architectural blueprint applicable to any machine:

![sysopti architecture](assets/sysopti-architecture.jpg)

---

### How the Three Information Sources Drive Optimization

| Source | How `sysopti` + AI Agent Inspects It | What Optimizations It Unlocks |
| :--- | :--- | :--- |
| **1. Hardware Specifications (HW)** | Queries CPU topology (`P/E` cores, base vs. boost clocks), power-cap interfaces (`RAPL`/`PPT`), PCI/USB bus trees, GPU power states (`D3cold`), NVMe partition layout, and EC battery/fan registers. | Sets exact sustained/burst watt caps (`PL1`/`PL2`), caps turbo frequencies just below quadratic voltage runaway, enables deep bus runtime PM (`ASPM`), and locks battery charge windows (`85%–90%`). |
| **2. Installed Software Stack (SW)** | Audits kernel sysctls (`vm`, `net`, `fs`), mounted filesystems, GPU/video acceleration libraries (`VA-API`/`Vulkan`), active systemd units, and development toolchains (`cargo`, compilers, linkers). | Tunes `swappiness`, `vfs_cache_pressure`, `inotify` watches, `TCP BBR + fq`, `noatime` mounts, browser GPU zero-copy decode, and build accelerators (`sccache` + `mold`). |
| **3. Induced Usage Profile (Telemetry)** | Analyzes thousands of 10-second samples in `metrics.jsonl`: temperature distributions, fan silence ratios (`0 RPM %`), hysteresis cycles, CPU/I/O/memory PSI stalls, and cumulative per-process CPU/RAM usage. | Identifies why thermal equilibrium approaches fan trip thresholds, detects runaway background processes, balances acoustic silence vs. throughput, and calibrates realistic battery autonomy. |

---

### 🛡️ First-Run Platform Qualification Gate (How `sysopti` Starts on Any New Machine)

Because hardware power limits (`RAPL`/`PPT`), CPU frequency drivers (`intel_pstate` / `amd-pstate-epp`), EC fan thresholds, and battery charge controllers vary across machines, **`sysopti` never applies hardware or kernel optimizations blindly on first startup**:

1. **Safe Observation-Only Startup (`AWAITING INIT`):**
   - When `sysopti` starts for the very first time (`platform_profile.json` is not yet present in `~/.local/share/sysopti/` or `/var/snap/sysopti/common/`), both the Rust daemon ([`src/main.rs`](src/main.rs)) and [`auto-power-profile.sh`](auto-power-profile.sh) lock themselves in **Observation-Only Mode**.
   - In this state, `sysopti` collects baseline sensor telemetry (`latest_status.json` and `metrics.jsonl`), sets `Health Status` to `AWAITING INIT`, disables the `🔄 Re-Enforce Profile` button in the desktop panel, and performs **zero** writes to `/sys` or `/proc`.
2. **Automatic First-Run AI Agent Analysis (`sysopti --init`):**
   - On its first daemon run (or when you click **`⚡ Run First-Time Platform Qualification (AI Agent)`** in the desktop panel / run `sysopti --init`), [`sysopti-deep-analysis.sh`](sysopti-deep-analysis.sh) automatically detects your installed AI agent CLI (**Google Antigravity (`agy`)**, **OpenAI Codex (`codex`)**, **Claude Code (`claude`)**, or **OpenCode (`opencode`)**).
   - The agent inspects your machine's **Hardware Specifications** (`DMI`, `cpuinfo`, `hwmon`, `powercap`, `lspci`, `lsblk`), **Installed Software Stack**, and **Initial Telemetry**, verifies whether the existing optimization rules are valid for your platform, and adapts any platform-specific parameters in `auto-power-profile.sh` and `src/main.rs`.
3. **Platform Qualification Unlock (`sysopti --mark-initialized`):**
   - Once the AI agent confirms the optimizations are valid and safe for the host platform, it executes `sysopti --mark-initialized`, which records the hardware fingerprint in `platform_profile.json` (`"initialized": true`) and unlocks active optimization enforcement.

---

### Core Components in This Repository

1. **Telemetry & Audit Engine ([`src/main.rs`](src/main.rs)):**
   - Written in pure Rust (`std` only, zero external crates) for minimal binary size (`~460 KB`) and near-zero runtime overhead (`Nice=19`, `IOSchedulingClass=idle`).
   - Polls hardware and kernel sensors every 10 seconds, evaluates weighted optimization checks (`opt_score`: `0–100%`), computes a real-time performance/acoustic score (`perf_score`: `0–100%`), writes an atomic snapshot (`latest_status.json`), and appends to a rolling 10 MB time-series log (`metrics.jsonl`).
2. **Desktop Top-Bar Front-End ([`sysopti-indicator.py`](sysopti-indicator.py)):**
   - Displays a live top-bar readout (`⚡ 100% · 58°C · 0RPM`) and a single-click **Electric System Optimizer & Health Panel** with score cards, live subsystem telemetry, and a check-by-check audit log.
   - Provides one-click buttons to **🔄 Re-Enforce Profile** and **⚡ Run Deep Analysis in Terminal**.
3. **Agent Handoff Launcher ([`sysopti-deep-analysis.sh`](sysopti-deep-analysis.sh)):**
   - Opens a terminal in the project workspace, prints `sysopti --report`, and starts an interactive AI agent session (`Antigravity` by default, or `Codex`, `Claude Code`, `OpenCode`) pre-loaded with a prompt to analyze `metrics.jsonl` and `latest_status.json`.
4. **Hardware & Kernel Policy Enforcer ([`auto-power-profile.sh`](auto-power-profile.sh)):**
   - Event-driven script triggered on boot, resume, and AC/battery transitions to enforce CPU power limits, turbo caps, runtime PM, and VM writeback policies.

---

## 💻 Case Study: System76 Gazelle (`Intel Core 7 250H` + `RTX 5050`)

As a concrete example of the tri-source methodology, here is how `sysopti` + **Antigravity (`agy`)** optimized the reference **System76 Gazelle**:

1. **From HW Specifications:** Detected a hybrid `Intel Core 7 250H` (`6 P-cores @ 2.5 GHz base / 5.4 GHz turbo` + `8 E-cores @ 1.8 GHz base / 4.0 GHz turbo`), an `NVIDIA RTX 5050` dGPU, dual NVMe partitions (`/` and `/home`), a `15.4V` nominal (`70.1 Wh`) Li-ion battery, and a System76 EC fan that trips at **`60.0°C`**.
2. **From Installed SW Stack:** Identified Ubuntu/GNOME Wayland, Google Chrome, Intel `iHD` VA-API driver, and an active Rust development toolchain (`cargo`) building multiple large workspaces. Configured `mold` + `sccache`, Chrome VA-API zero-copy, `TCP BBR + fq`, `noatime`, and `swappiness=1`.
3. **From Induced Usage Profile (`metrics.jsonl`):** Over 650+ minutes of telemetry, observed that default AC turbo (`75%` / `28W–35W`) caused frequent `65°C–69°C` spikes and `2,994 RPM` fan noise. Tightening the AC envelope to **`22W/25W, MaxPerf=55%, EPP=power`** capped peak temperatures to **`60°C–61°C`** for 7.5+ hours straight while keeping all 20 threads responsive and the RTX 5050 suspended in `D3cold` (`99.97%` of uptime).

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

## ⚡ Quick Setup & AI Agent Orchestration (`Antigravity`, `Codex`, `Claude Code`, `OpenCode`)

`sysopti` is designed to pair immediately with any agentic coding CLI. Choose either the **Snap package** or a **local source build**, then connect your preferred AI agent orchestrator in one command.

### Option A: Quick Install via Snap (`snapcraft.io`)
```bash
# 1. Install sysopti from the Snap Store
sudo snap install sysopti

# 2. Connect read-only hardware & kernel observation interfaces
sudo snap connect sysopti:system-observe
sudo snap connect sysopti:hardware-observe
sudo snap connect sysopti:mount-observe
sudo snap connect sysopti:network-observe
sudo snap restart sysopti.daemon

# 3. Verify live status & telemetry report
sysopti --report
```

### Option B: Connect Your AI Agent Orchestrator
Once `sysopti` is collecting telemetry (`/var/snap/sysopti/common/` for the Snap, or `~/.local/share/sysopti/` for a local install), launch your AI agent with the deep-analysis prompt:

```bash
# Set telemetry directory (/var/snap/sysopti/common for Snap, or ~/.local/share/sysopti for local build)
DATA_DIR="/var/snap/sysopti/common"
[ -d "$HOME/.local/share/sysopti" ] && DATA_DIR="$HOME/.local/share/sysopti"

PROMPT="Read ${DATA_DIR}/metrics.jsonl and ${DATA_DIR}/latest_status.json, and run 'sysopti --report'. Synthesize (1) this machine's hardware specifications, (2) the installed software stack, and (3) the induced usage profile from the telemetry time series. Perform a deep analysis of thermal behavior, fan silence ratio, CPU/RAPL power efficiency, battery autonomy, memory/IO pressure, and disk usage, and propose or apply further tuning."

# 1. Google Antigravity (agy)
agy -i "$PROMPT"

# 2. OpenAI Codex CLI
codex "$PROMPT"

# 3. Anthropic Claude Code
claude "$PROMPT"

# 4. OpenCode
opencode run "$PROMPT"
```

### Option C: Porting / Customizing `sysopti` for a New Machine
To have your AI agent tailor `sysopti`'s custom checks (`src/main.rs`) and hardware enforcer (`auto-power-profile.sh`) to a brand-new laptop, desktop, or server:

```bash
git clone https://github.com/gegout/sysopti.git
cd sysopti

# Ask your agent (agy, codex, claude, or opencode) to adapt sysopti to your hardware:
agy -i "Inspect this machine's (1) hardware specifications (/sys/class/hwmon, /sys/class/power_supply, /sys/devices/system/cpu, lspci, lsblk), (2) installed software stack and active services, and (3) current workload profile. Adapt auto-power-profile.sh and src/main.rs for this system, then build and install sysopti."
```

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

# Launch First-Run Platform Qualification with your AI agent (Antigravity, Codex, Claude Code, OpenCode)
~/.local/bin/sysopti --init

# Mark the current hardware platform as qualified after the AI agent validates optimization rules
~/.local/bin/sysopti --mark-initialized

# Collect a single telemetry sample, print JSON to stdout, and exit
~/.local/bin/sysopti --once

# Run continuous telemetry loop with a custom polling interval (default: 10s)
~/.local/bin/sysopti --interval 10
```

---

## 📄 License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.
