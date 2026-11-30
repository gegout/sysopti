#!/usr/bin/env bash
# ==============================================================================
# sysopti — AI Agent Orchestrator Launcher
# Supports: Google Antigravity (agy), OpenAI Codex (codex), Claude Code (claude),
#           and OpenCode (opencode).
# Automatically runs First-Run Platform Qualification if platform_profile.json
# does not exist yet, or Ongoing Deep Telemetry Analysis once qualified.
# ==============================================================================

PROJECT_DIR="/home/cgegout/projects/sys-health-monitor"
if [[ -d "/home/cgegout/projects/sysopti" ]]; then
    PROJECT_DIR="/home/cgegout/projects/sysopti"
elif [[ ! -d "${PROJECT_DIR}" ]]; then
    PROJECT_DIR="${HOME}"
fi

DATA_DIR="${HOME}/.local/share/sysopti"
if [[ ! -d "${DATA_DIR}" && -d "/var/snap/sysopti/common" ]]; then
    DATA_DIR="/var/snap/sysopti/common"
fi
PROFILE_FILE="${DATA_DIR}/platform_profile.json"

SYSOPTI_BIN="${HOME}/.local/bin/sysopti"
if ! command -v "${SYSOPTI_BIN}" >/dev/null 2>&1; then
    SYSOPTI_BIN="$(command -v sysopti 2>/dev/null || echo "${HOME}/.local/bin/sysopti")"
fi

if [[ "${1:-}" == "--first-run" ]] || [[ ! -f "${PROFILE_FILE}" ]]; then
    MODE_TITLE="⚡ Launching First-Run Platform Qualification Analysis (sysopti)..."
    PROMPT="FIRST-RUN PLATFORM QUALIFICATION FOR SYSOPTI: This is the first time sysopti is running on this machine, so active optimizations are currently gated in safe observation-only mode. Inspect (1) Hardware Specifications (/sys/devices/virtual/dmi/id/*, /proc/cpuinfo, /sys/class/hwmon, /sys/class/power_supply, /sys/class/powercap, lspci, lsblk), (2) Installed Software Stack (kernel sysctls, GPU/VA-API drivers, active services, toolchains), and (3) Initial Telemetry in ${DATA_DIR}/latest_status.json and ${DATA_DIR}/metrics.jsonl. Verify whether the optimizations in auto-power-profile.sh and src/main.rs are valid and safe for this platform, adapt any platform-specific rules if needed, and once validated run '${SYSOPTI_BIN} --mark-initialized' to unlock active optimizations."
else
    MODE_TITLE="⚡ Launching Deep System Telemetry & Optimization Analysis (sysopti)..."
    PROMPT="Read ${DATA_DIR}/metrics.jsonl, ${DATA_DIR}/latest_status.json, and ${PROFILE_FILE}, and run '${SYSOPTI_BIN} --report'. Perform a deep analysis of the machine's thermal behavior, fan silence ratio, CPU/RAPL power efficiency, battery autonomy, memory/IO pressure, and disk usage, and propose any further tuning if needed."
fi

# Detect available AI Agent CLI (can be overridden with SYSOPTI_AGENT=agy|claude|codex|opencode)
detect_agent_cmd() {
    local preferred="${SYSOPTI_AGENT:-}"
    if [[ -n "${preferred}" ]]; then
        echo "${preferred}"
        return
    fi
    if [[ -x "${HOME}/.local/bin/agy" ]]; then
        echo "${HOME}/.local/bin/agy -i"
    elif command -v agy >/dev/null 2>&1; then
        echo "agy -i"
    elif command -v claude >/dev/null 2>&1; then
        echo "claude"
    elif command -v codex >/dev/null 2>&1; then
        echo "codex"
    elif command -v opencode >/dev/null 2>&1; then
        echo "opencode run"
    else
        echo "${HOME}/.local/bin/agy -i"
    fi
}

AGENT_CMD="$(detect_agent_cmd)"

if command -v ptyxis >/dev/null 2>&1; then
    exec /usr/bin/ptyxis --new-window -d "${PROJECT_DIR}" -- bash -ic "echo '${MODE_TITLE}'; ${SYSOPTI_BIN} --report; echo ''; ${AGENT_CMD} \"${PROMPT}\"; exec bash"
elif command -v gnome-terminal >/dev/null 2>&1; then
    exec gnome-terminal --working-directory="${PROJECT_DIR}" -- bash -ic "echo '${MODE_TITLE}'; ${SYSOPTI_BIN} --report; echo ''; ${AGENT_CMD} \"${PROMPT}\"; exec bash"
else
    exec x-terminal-emulator -e bash -ic "cd \"${PROJECT_DIR}\" && echo '${MODE_TITLE}' && ${SYSOPTI_BIN} --report && echo '' && ${AGENT_CMD} \"${PROMPT}\"; exec bash"
fi
