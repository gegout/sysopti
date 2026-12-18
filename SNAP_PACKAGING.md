# Packaging & Installing `sysopti` as a Snap

This document describes how to build, install, connect interfaces, and test the `sysopti` snap package (`core24`, `strict` confinement).

---

## 1. Prerequisites

Ensure `snapcraft` and `lxd` are installed and initialized:

```bash
sudo snap install lxd
sudo lxd init --auto
sudo snap install snapcraft --classic
```

---

## 2. Build the Snap

From the repository root:

```bash
export SNAPCRAFT_BUILD_INFO=1
snapcraft pack
```

This produces `sysopti_<version>_amd64.snap` in the project root.

---

## 3. Install & Test in Devmode (Initial Verification)

```bash
sudo snap install --devmode sysopti_<version>_amd64.snap
sysopti --report
snap services sysopti
```

---

## 4. Install with Strict Confinement & Connect Interfaces

```bash
sudo snap install --dangerous sysopti_<version>_amd64.snap
```

### Interfaces Requiring Manual Connection

While `upower-observe` auto-connects on installation, the following read-only observation interfaces must be connected manually so `sysopti` can read `/proc` and `/sys` hardware/kernel telemetry under strict confinement:

```bash
sudo snap connect sysopti:system-observe
sudo snap connect sysopti:hardware-observe
sudo snap connect sysopti:mount-observe
sudo snap connect sysopti:network-observe
```

After connecting interfaces, restart the background telemetry daemon and run a report:

```bash
sudo snap restart sysopti.daemon
sysopti --report
```

---

## 5. Telemetry Files & AI Agent Integration

The `sysopti.daemon` service writes rolling 10-second telemetry and live snapshots to `/var/snap/sysopti/common/`:
- `/var/snap/sysopti/common/latest_status.json` — Live optimization audit and sensor snapshot
- `/var/snap/sysopti/common/metrics.jsonl` — Historical 10-second time-series log (rotates at 10 MB)

### Launching an AI Agent Deep Analysis

```bash
PROMPT="Read /var/snap/sysopti/common/metrics.jsonl and /var/snap/sysopti/common/latest_status.json, and run 'sysopti --report'. Perform a deep analysis of the machine's thermal behavior, fan silence ratio, CPU/RAPL power efficiency, battery autonomy, memory/IO pressure, and disk usage, and propose any further tuning if needed."

# Google Antigravity
agy -i "$PROMPT"

# OpenAI Codex CLI
codex "$PROMPT"

# Claude Code
claude "$PROMPT"

# OpenCode
opencode run "$PROMPT"
```

---

## 6. Troubleshooting

If you encounter any AppArmor or SecComp denials while testing:

```bash
sudo snap install snappy-debug
sudo snappy-debug
# In another terminal:
sysopti --report
journalctl -xe | grep -iE "apparmor|seccomp"
```
