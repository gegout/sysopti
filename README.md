# ⚡ `sysopti` — Electric System Optimizer & Health Monitor

Self-contained Rust telemetry daemon, GNOME Top Bar Electric-Blue Indicator & Dashboard, and system power/thermal/autonomy optimizer for **System76 Gazelle** (`Intel Core 7 250H` + `NVIDIA RTX 5050` + Dual NVMe partitions).

---

## Architecture & File Map

| Component | Path | Purpose |
| :--- | :--- | :--- |
| **Rust Telemetry Daemon (Source)** | `src/main.rs` | Polls `/proc` and `/sys` every 10s, evaluates the 8 optimization domains, computes `opt_score` and `perf_score`, and writes telemetry. |
| **Installed Rust Binary** | `~/.local/bin/sysopti` | Compiled release binary (`--interval 10`, `--once`, or `--report`). |
| **GNOME Top Bar Indicator & Panel** | `~/.local/bin/sysopti-indicator.py` | Ayatana AppIndicator + GTK3 Electric-Blue Dashboard Panel on the GNOME top bar. |
| **Electric-Blue Icon (SVG)** | `assets/electric-optimizer.svg` | Electric-blue shield & high-voltage bolt icon shown in the GNOME top bar. |
| **AGY Deep Analysis Launcher** | `~/.local/bin/sysopti-deep-analysis.sh` | Opens `ptyxis`, prints `sysopti --report`, and starts `agy -i` with a deep analysis prompt. |
| **Live Telemetry Snapshot** | `~/.local/share/sysopti/latest_status.json` | Atomic JSON snapshot of current metrics, scores, and 8 optimization checks (read by the GNOME top bar indicator). |
| **Historical Time-Series Log** | `~/.local/share/sysopti/metrics.jsonl` | Rolling 10 MB JSONL log of 10-second telemetry samples. |
| **User Systemd Services** | `~/.config/systemd/user/sysopti.service`<br>`~/.config/systemd/user/sysopti-indicator.service` | Keeps both the Rust daemon and the GNOME top-bar indicator running automatically. |
| **System Power & Autonomy Script** | `/usr/local/sbin/auto-power-profile.sh` | Root script triggered by `udev` (`/etc/udev/rules.d/99-auto-power-profile.rules`) and `systemd` (`/etc/systemd/system/auto-power-profile.service`) on AC plug/unplug, boot, and resume (`22W/25W, 55% MaxPerf, EPP=power` on AC; `12W/18W, 50% MaxPerf` on Battery; `powersupersave` ASPM + USB runtime PM). |
| **Kernel VM / Network / Inotify Config** | `/etc/sysctl.d/99-swappiness.conf` | `vm.swappiness=1`, `vm.vfs_cache_pressure=50`, `vm.dirty_background_ratio=5`, `vm.dirty_ratio=10`, `fs.inotify.max_user_watches=524288`, `net.ipv4.tcp_congestion_control=bbr`, `net.core.default_qdisc=fq`. |
| **Journald Size Cap** | `/etc/systemd/journald.conf.d/size-limit.conf` | Caps `/var/log/journal` to `SystemMaxUse=200M`. |
| **Cargo Build Acceleration** | `~/.cargo/config.toml` | Configures `sccache` compiler wrapper and `mold` linker (`-fuse-ld=mold`). |

---

## Development & Deployment Workflow

```bash
# 1. Build and deploy updated Rust daemon
cargo build --release
systemctl --user stop sysopti.service
cp -f target/release/sysopti ~/.local/bin/sysopti
systemctl --user start sysopti.service

# 2. Restart the GNOME top bar indicator (if sysopti-indicator.py was edited)
cp -f sysopti-indicator.py ~/.local/bin/sysopti-indicator.py
systemctl --user restart sysopti-indicator.service

# 3. Run an instant CLI report
~/.local/bin/sysopti --report
```

---

## License

Released under the [MIT License](LICENSE).
