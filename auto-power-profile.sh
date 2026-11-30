#!/usr/bin/env bash
# 1. Enforce battery charge thresholds (85% start, 90% end)
if [[ -w /sys/class/power_supply/BAT0/charge_control_end_threshold ]]; then
    echo 90 > /sys/class/power_supply/BAT0/charge_control_end_threshold 2>/dev/null || true
fi
if [[ -w /sys/class/power_supply/BAT0/charge_control_start_threshold ]]; then
    echo 85 > /sys/class/power_supply/BAT0/charge_control_start_threshold 2>/dev/null || true
fi

# 2. Always keep Intel HDA audio 1s power-save, PCI runtime PM, PCIe ASPM, USB runtime PM, and NMI watchdog off
echo 1 > /sys/module/snd_hda_intel/parameters/power_save 2>/dev/null || true
echo Y > /sys/module/snd_hda_intel/parameters/power_save_controller 2>/dev/null || true
echo 0 > /proc/sys/kernel/nmi_watchdog 2>/dev/null || true
if [[ -w /sys/module/pcie_aspm/parameters/policy ]]; then
    echo "powersupersave" > /sys/module/pcie_aspm/parameters/policy 2>/dev/null \
        || echo "powersave" > /sys/module/pcie_aspm/parameters/policy 2>/dev/null || true
fi
for p in /sys/bus/pci/devices/*/power/control; do
    [[ -w "$p" ]] && echo "auto" > "$p" 2>/dev/null || true
done

# Enable USB autosuspend for non-HID devices on both AC and Battery to reduce PCH/SoC heat
for u in /sys/bus/usb/devices/*/power/control; do
    devdir="$(dirname "$(dirname "$u")")"
    if ! grep -qiE "mouse|keyboard|receiver|logitech" "$devdir/product" 2>/dev/null; then
        [[ -w "$u" ]] && echo "auto" > "$u" 2>/dev/null || true
    fi
done

AC_ONLINE="$(cat /sys/class/power_supply/AC/online 2>/dev/null || echo 1)"
WIFI_IF="$(/usr/sbin/iw dev 2>/dev/null | awk '$1=="Interface"{print $2; exit}')"
RAPL="/sys/class/powercap/intel-rapl:0"
PSTATE="/sys/devices/system/cpu/intel_pstate"

if [[ "${AC_ONLINE}" == "1" ]]; then
    # AC Quiet-Balanced Mode: capped at 55% max_perf_pct (~3.0 GHz) & 22W/25W, EPP=power to prevent 60C fan trips
    /usr/bin/powerprofilesctl set balanced 2>/dev/null || true
    [[ -n "${WIFI_IF}" ]] && /usr/sbin/iw dev "${WIFI_IF}" set power_save on 2>/dev/null || true

    for epp in /sys/devices/system/cpu/cpu*/cpufreq/energy_performance_preference; do
        if [[ -w "${epp}" ]]; then
            echo "power" > "${epp}" 2>/dev/null || echo "balance_power" > "${epp}" 2>/dev/null || true
        fi
    done

    [[ -w "${PSTATE}/no_turbo" ]] && echo 0 > "${PSTATE}/no_turbo" 2>/dev/null || true
    [[ -w "${PSTATE}/max_perf_pct" ]] && echo 55 > "${PSTATE}/max_perf_pct" 2>/dev/null || true
    [[ -w "${PSTATE}/hwp_dynamic_boost" ]] && echo 0 > "${PSTATE}/hwp_dynamic_boost" 2>/dev/null || true

    [[ -w "${RAPL}/constraint_0_power_limit_uw" ]] && echo 22000000 > "${RAPL}/constraint_0_power_limit_uw" 2>/dev/null || true
    [[ -w "${RAPL}/constraint_1_power_limit_uw" ]] && echo 25000000 > "${RAPL}/constraint_1_power_limit_uw" 2>/dev/null || true

    echo 0 > /proc/sys/vm/laptop_mode 2>/dev/null || true
    echo 500 > /proc/sys/vm/dirty_writeback_centisecs 2>/dev/null || true
else
    # Battery Autonomy Max Mode: 9W sustained / 12W short burst, Turbo OFF, 38% max freq (~2.0 GHz), deep runtime PM
    /usr/bin/powerprofilesctl set power-saver 2>/dev/null || true
    [[ -n "${WIFI_IF}" ]] && /usr/sbin/iw dev "${WIFI_IF}" set power_save on 2>/dev/null || true

    for epp in /sys/devices/system/cpu/cpu*/cpufreq/energy_performance_preference; do
        [[ -w "${epp}" ]] && echo "power" > "${epp}" 2>/dev/null || true
    done

    [[ -w "${PSTATE}/no_turbo" ]] && echo 1 > "${PSTATE}/no_turbo" 2>/dev/null || true
    [[ -w "${PSTATE}/max_perf_pct" ]] && echo 38 > "${PSTATE}/max_perf_pct" 2>/dev/null || true
    [[ -w "${PSTATE}/hwp_dynamic_boost" ]] && echo 0 > "${PSTATE}/hwp_dynamic_boost" 2>/dev/null || true

    [[ -w "${RAPL}/constraint_0_power_limit_uw" ]] && echo 9000000 > "${RAPL}/constraint_0_power_limit_uw" 2>/dev/null || true
    [[ -w "${RAPL}/constraint_1_power_limit_uw" ]] && echo 12000000 > "${RAPL}/constraint_1_power_limit_uw" 2>/dev/null || true

    # Coalesce disk writebacks to 15s (1500 cs)
    echo 5 > /proc/sys/vm/laptop_mode 2>/dev/null || true
    echo 1500 > /proc/sys/vm/dirty_writeback_centisecs 2>/dev/null || true

    # Dim keyboard backlight on battery if bright
    if [[ -w /sys/class/leds/system76_acpi::kbd_backlight/brightness ]]; then
        echo 0 > /sys/class/leds/system76_acpi::kbd_backlight/brightness 2>/dev/null || true
    fi
fi
