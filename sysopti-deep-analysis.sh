#!/usr/bin/env bash
# ==============================================================================
# Launches a terminal in the sysopti project directory and starts
# an interactive AGY CLI session that reads ~/.local/share/sysopti/metrics.jsonl
# and runs `sysopti --report` for deep system analysis.
# ==============================================================================

PROJECT_DIR="/home/cgegout/projects/sys-health-monitor"
if [[ -d "/home/cgegout/projects/sysopti" ]]; then
    PROJECT_DIR="/home/cgegout/projects/sysopti"
fi
PROMPT="Read ~/.local/share/sysopti/metrics.jsonl and ~/.local/share/sysopti/latest_status.json, and run '~/.local/bin/sysopti --report'. Perform a deep analysis of the machine's thermal behavior, fan silence ratio, CPU/RAPL power efficiency, battery autonomy, memory/IO pressure, and disk usage, and propose any further tuning if needed."

exec /usr/bin/ptyxis --new-window -d "${PROJECT_DIR}" -- bash -ic "echo '⚡ Launching AGY Deep System Health Analysis (sysopti)...'; ~/.local/bin/sysopti --report; echo ''; ~/.local/bin/agy -i \"${PROMPT}\"; exec bash"
