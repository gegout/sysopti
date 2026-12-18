#!/usr/bin/env python3
"""
Electric System Optimizer & Health Monitor — GNOME Top Bar Indicator + Dashboard
Displays an Electric-Blue icon on the GNOME top bar (via AyatanaAppIndicator3)
with a dropdown menu AND a full interactive Electric-Blue GTK4/GTK3 Dashboard Panel.
"""

import json
import os
import subprocess
import gi

gi.require_version('Gtk', '3.0')
gi.require_version('Gdk', '3.0')
gi.require_version('AyatanaAppIndicator3', '0.1')
gi.require_version('Dbusmenu', '0.4')
from gi.repository import Gtk, Gdk, GLib, Gio, Pango, AyatanaAppIndicator3, Dbusmenu

def _resolve_status_file():
    for candidate in (
        os.path.expanduser('~/.local/share/sysopti/latest_status.json'),
        '/var/snap/sysopti/common/latest_status.json',
    ):
        if os.path.exists(candidate):
            return candidate
    return os.path.expanduser('~/.local/share/sysopti/latest_status.json')


def _resolve_icon_dir():
    script_dir = os.path.dirname(os.path.abspath(__file__))
    for candidate in (
        os.path.expanduser('~/.local/share/icons/sysopti'),
        os.path.join(script_dir, 'assets'),
    ):
        if os.path.isdir(candidate):
            return candidate
    return os.path.expanduser('~/.local/share/icons/sysopti')


STATUS_FILE = _resolve_status_file()
ICON_DIR = _resolve_icon_dir()
ICON_NAME = 'electric-optimizer'
DEEP_ANALYSIS_SCRIPT = os.path.expanduser('~/.local/bin/sysopti-deep-analysis.sh')
REOPTIMIZE_CMD = ['pkexec', '/usr/local/sbin/auto-power-profile.sh']

ELECTRIC_CSS = b"""
window.electric-window {
    background-color: #09131c;
    color: #e2f7ff;
    border: 2px solid #00e5ff;
    border-radius: 12px;
}
window.electric-window headerbar,
window.electric-window .titlebar {
    color: #0d1f2d;
}
window.electric-window headerbar label,
window.electric-window .titlebar label,
window.electric-window headerbar .title,
window.electric-window .titlebar .title {
    color: #0d1f2d;
    font-weight: 700;
}
.electric-header {
    background-image: linear-gradient(135deg, rgba(0, 229, 255, 0.22), rgba(0, 110, 255, 0.14));
    border: 1px solid rgba(0, 229, 255, 0.45);
    border-radius: 10px;
    padding: 14px;
}
.electric-title {
    color: #00f0ff;
    font-weight: 800;
    font-size: 17px;
}
.electric-subtitle {
    color: #9be7ff;
    font-size: 12.5px;
}
.score-card {
    background-color: rgba(0, 229, 255, 0.10);
    border: 1px solid #00d5ff;
    border-radius: 10px;
    padding: 12px 16px;
}
.score-value {
    color: #00f7ff;
    font-weight: 900;
    font-size: 20px;
}
.score-label {
    color: #b5eeff;
    font-size: 11.5px;
}
.metrics-card {
    background-color: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(0, 229, 255, 0.25);
    border-radius: 10px;
    padding: 12px 14px;
}
.metric-row {
    font-family: monospace;
    font-size: 12px;
    color: #dcf8ff;
}
.section-title {
    color: #00e5ff;
    font-weight: bold;
    font-size: 13.5px;
}
.check-row-ok {
    color: #69f0ae;
    font-size: 12px;
}
.check-row-warn {
    color: #ffd740;
    font-size: 12px;
}
button.electric-btn-primary {
    background-image: linear-gradient(135deg, #00c6ff, #0072ff);
    color: #ffffff;
    font-weight: 800;
    font-size: 13.5px;
    border-radius: 8px;
    border: 1px solid #00f0ff;
    padding: 10px 16px;
}
button.electric-btn-primary:hover {
    background-image: linear-gradient(135deg, #00e5ff, #0088ff);
}
button.electric-btn-secondary {
    background-image: none;
    background-color: #0e2233;
    color: #00f0ff;
    font-weight: bold;
    border-radius: 8px;
    border: 1px solid rgba(0, 229, 255, 0.5);
    padding: 8px 14px;
}
button.electric-btn-secondary:hover {
    background-image: none;
    background-color: #16344d;
}
"""


class ElectricDashboardWindow(Gtk.Window):
    def __init__(self):
        super().__init__(title="⚡ Electric System Optimizer & Health Panel")
        self.set_default_size(640, 560)
        self.set_position(Gtk.WindowPosition.CENTER)
        self.set_keep_above(True)
        self.get_style_context().add_class('electric-window')
        self.connect('delete-event', self._on_delete)

        outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        outer.set_margin_top(16)
        outer.set_margin_bottom(16)
        outer.set_margin_start(16)
        outer.set_margin_end(16)
        self.add(outer)

        # Header
        header_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        header_box.get_style_context().add_class('electric-header')
        title_lbl = Gtk.Label(label="⚡ ELECTRIC SYSTEM OPTIMIZER & HEALTH MONITOR")
        title_lbl.set_xalign(0.0)
        title_lbl.get_style_context().add_class('electric-title')
        self.mode_lbl = Gtk.Label(label="Active Profile: Loading...")
        self.mode_lbl.set_xalign(0.0)
        self.mode_lbl.get_style_context().add_class('electric-subtitle')
        header_box.pack_start(title_lbl, False, False, 0)
        header_box.pack_start(self.mode_lbl, False, False, 0)
        outer.pack_start(header_box, False, False, 0)

        # 3 Score Cards Row
        scores_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12, homogeneous=True)
        self.health_val = self._make_score_card(scores_box, "System Health Status", "HEALTHY")
        self.opt_val = self._make_score_card(scores_box, "Optimization Ratio Score", "100% (8/8)")
        self.perf_val = self._make_score_card(scores_box, "Performance Status", "100% PEAK")
        outer.pack_start(scores_box, False, False, 0)

        # Live Telemetry Box
        metrics_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
        metrics_card.get_style_context().add_class('metrics-card')
        self.m1 = Gtk.Label(label="Thermals & Fans: ...")
        self.m2 = Gtk.Label(label="CPU & RAPL Caps: ...")
        self.m3 = Gtk.Label(label="Power & Autonomy: ...")
        self.m4 = Gtk.Label(label="Memory & Storage: ...")
        for m in (self.m1, self.m2, self.m3, self.m4):
            m.set_xalign(0.0)
            m.get_style_context().add_class('metric-row')
            metrics_card.pack_start(m, False, False, 0)
        outer.pack_start(metrics_card, False, False, 0)

        # Executed Optimizations Section
        sec_lbl = Gtk.Label(label="Executed Optimization Actions & Live Audit:")
        sec_lbl.set_xalign(0.0)
        sec_lbl.get_style_context().add_class('section-title')
        outer.pack_start(sec_lbl, False, False, 0)

        self.checks_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
        self.checks_box.get_style_context().add_class('metrics-card')
        outer.pack_start(self.checks_box, True, True, 0)

        # Action Buttons Row
        btn_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        self.agy_btn = Gtk.Button(label="⚡ Run AI Agent Deep Analysis in Terminal (sysopti)")
        self.agy_btn.get_style_context().add_class('electric-btn-primary')
        self.agy_btn.connect('clicked', self._on_launch_agy)

        self.reopt_btn = Gtk.Button(label="🔄 Re-Enforce Profile")
        self.reopt_btn.get_style_context().add_class('electric-btn-secondary')
        self.reopt_btn.connect('clicked', self._on_reoptimize)

        close_btn = Gtk.Button(label="Close")
        close_btn.get_style_context().add_class('electric-btn-secondary')
        close_btn.connect('clicked', lambda *_: self.hide())

        btn_box.pack_start(self.agy_btn, True, True, 0)
        btn_box.pack_start(self.reopt_btn, False, False, 0)
        btn_box.pack_start(close_btn, False, False, 0)
        outer.pack_start(btn_box, False, False, 0)

    def _make_score_card(self, parent, title, initial):
        card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        card.get_style_context().add_class('score-card')
        val_lbl = Gtk.Label(label=initial)
        val_lbl.get_style_context().add_class('score-value')
        sub_lbl = Gtk.Label(label=title)
        sub_lbl.get_style_context().add_class('score-label')
        card.pack_start(val_lbl, False, False, 0)
        card.pack_start(sub_lbl, False, False, 0)
        parent.pack_start(card, True, True, 0)
        return val_lbl

    def update_data(self, data):
        initialized = data.get('initialized', True)
        opt_score = data.get('opt_score', 100)
        perf_score = data.get('perf_score', 100)
        health_status = data.get('health_status', 'HEALTHY')
        perf_status = data.get('perf_status', 'PEAK')
        checks = data.get('checks', [])
        active_cnt = sum(1 for c in checks if c.get('active'))

        self.mode_lbl.set_text(f"Active Profile: {data.get('power_mode', 'Unknown')}")
        self.health_val.set_text(health_status)
        self.opt_val.set_text(f"{opt_score}% ({active_cnt}/{len(checks)})")
        self.perf_val.set_text(f"{perf_score}% {perf_status}")

        if not initialized:
            self.agy_btn.set_label("⚡ Run First-Time Platform Qualification (AI Agent)")
            self.reopt_btn.set_sensitive(False)
        else:
            self.agy_btn.set_label("⚡ Run AI Agent Deep Analysis in Terminal (sysopti)")
            self.reopt_btn.set_sensitive(True)

        ac_str = "AC Plugged In" if data.get('ac_online') == 1 else f"On Battery ({data.get('bat_power_w', 0):.1f}W draw)"
        self.m1.set_text(
            f"Thermals & Fans : CPU {data.get('cpu_temp_c', 0):.1f}°C | NVMe {data.get('nvme_temp_c', 0):.1f}°C | Fan {data.get('cpu_fan_rpm', 0)} RPM ({data.get('fan_duty_pct', 0):.0f}% PWM)"
        )
        self.m2.set_text(
            f"CPU & RAPL Caps : Usage {data.get('cpu_pct', 0):.1f}% | Max {data.get('max_freq_mhz', 0)} MHz | PL1={data.get('pl1_w', 0)}W PL2={data.get('pl2_w', 0)}W | EPP={data.get('epp', '')}"
        )
        self.m3.set_text(
            f"Power & Autonomy: {ac_str} | Bat {data.get('bat_pct', 0)}% ({data.get('bat_status', '')}) | Est. Autonomy ~{data.get('bat_autonomy_h', 0):.1f}h"
        )
        self.m4.set_text(
            f"Memory & Storage: RAM {data.get('mem_avail_mib', 0)/1024:.1f} GiB avail | / {data.get('root_free_gib', 0):.1f} GiB free | /home {data.get('home_free_gib', 0):.1f} GiB free"
        )

        for child in self.checks_box.get_children():
            self.checks_box.remove(child)

        for chk in checks:
            active = chk.get('active', False)
            icon = "✔" if active else "⚠"
            lbl = Gtk.Label(label=f"{icon}  {chk.get('name')}: {chk.get('action')}")
            lbl.set_xalign(0.0)
            lbl.set_line_wrap(True)
            lbl.get_style_context().add_class('check-row-ok' if active else 'check-row-warn')
            self.checks_box.pack_start(lbl, False, False, 0)

        self.checks_box.show_all()

    def _on_launch_agy(self, *_):
        self.hide()
        subprocess.Popen([DEEP_ANALYSIS_SCRIPT])

    def _on_reoptimize(self, *_):
        subprocess.Popen(REOPTIMIZE_CMD)

    def _on_delete(self, *_):
        self.hide()
        return True


class ElectricTrayApp:
    def __init__(self):
        provider = Gtk.CssProvider()
        provider.load_from_data(ELECTRIC_CSS)
        Gtk.StyleContext.add_provider_for_screen(
            Gdk.Screen.get_default(),
            provider,
            Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION,
        )

        self.dashboard = ElectricDashboardWindow()

        self.indicator = AyatanaAppIndicator3.Indicator.new(
            "electric-system-optimizer",
            ICON_NAME,
            AyatanaAppIndicator3.IndicatorCategory.SYSTEM_SERVICES,
        )
        self.indicator.set_icon_theme_path(ICON_DIR)
        self.indicator.set_icon_full(ICON_NAME, "Electric System Optimizer")
        self.indicator.set_status(AyatanaAppIndicator3.IndicatorStatus.ACTIVE)
        self.indicator.set_title("Electric System Optimizer")

        self.menu = Gtk.Menu()

        # Single item required by AyatanaAppIndicator3 to register the top-bar icon;
        # we intercept DBusMenu Event(0, 'opened') / AboutToShow(0) so clicking the
        # top-bar icon immediately clears the menu items (suppressing the white GNOME
        # popup menu) and directly toggles the Electric Optimization & Health Panel.
        self.open_item = Gtk.MenuItem(label="⚡ Electric System Optimizer & Health Panel")
        self.open_item.connect("activate", self.show_dashboard)
        self.menu.append(self.open_item)
        self.indicator.set_secondary_activate_target(self.open_item)

        self.menu.show_all()
        self.indicator.set_menu(self.menu)

        self._connect_dbusmenu_root()
        self.refresh()
        GLib.timeout_add_seconds(5, self.refresh)

    def _connect_dbusmenu_root(self):
        try:
            self._dbus_menu_srv = self.indicator.props.dbus_menu_server
            if self._dbus_menu_srv is not None:
                self._dbus_menu_root = self._dbus_menu_srv.props.root_node
                if self._dbus_menu_root is not None:
                    self._dbus_menu_root.connect("event", self._on_root_event)
        except Exception as e:
            print("Failed to connect Dbusmenu root:", e, flush=True)

    def _on_root_event(self, _item, name, *_args):
        if name == "opened":
            GLib.idle_add(self._on_tray_icon_clicked)
        return False

    def _on_tray_icon_clicked(self):
        now = GLib.get_monotonic_time()
        if getattr(self, "_last_click_us", 0) and (now - self._last_click_us) < 400_000:
            return False
        self._last_click_us = now

        # Briefly set status to PASSIVE then ACTIVE so GNOME Shell's IndicatorStatusIcon
        # unmaps sourceActor and immediately closes the PopupMenu & releases pushModal
        self.indicator.set_status(AyatanaAppIndicator3.IndicatorStatus.PASSIVE)
        GLib.timeout_add(90, self._restore_indicator_active)
        GLib.timeout_add(75, self._toggle_dashboard)
        return False

    def _restore_indicator_active(self):
        self.indicator.set_status(AyatanaAppIndicator3.IndicatorStatus.ACTIVE)
        return False

    def _toggle_dashboard(self):
        if self.dashboard.get_visible():
            self.dashboard.hide()
        else:
            self.show_dashboard()
        return False

    def show_dashboard(self, *_):
        self.refresh()
        self.dashboard.deiconify()
        self.dashboard.show_all()
        self.dashboard.present_with_time(Gdk.CURRENT_TIME)
        self.dashboard.set_keep_above(True)

    def refresh(self):
        try:
            if os.path.exists(STATUS_FILE):
                with open(STATUS_FILE, 'r', encoding='utf-8') as f:
                    data = json.load(f)

                opt_score = data.get('opt_score', 100)
                temp = int(round(data.get('cpu_temp_c', 0)))
                rpm = data.get('cpu_fan_rpm', 0)

                fan_str = "0RPM" if rpm == 0 else f"{rpm}RPM"
                self.indicator.set_label(f" {opt_score}% · {temp}°C · {fan_str}", "")

                self.dashboard.update_data(data)
        except Exception:
            pass
        return True


if __name__ == '__main__':
    app = ElectricTrayApp()
    Gtk.main()
