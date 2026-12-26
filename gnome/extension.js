// GNOME does not let a program be the wallpaper: this keeps the windows of the engine behind everything, one per monitor,
// and leaves in a file which windows are in front, so it does not draw what nobody sees.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const APP = 'vitral-wallpaper';
const WAIT = 200;

export default class Vitral extends Extension {
    enable() {
        this._file = Gio.File.new_for_path(`${GLib.get_user_runtime_dir()}/vitral-windows`);
        const changed = () => this._later();
        const {display, window_manager: wm, workspace_manager: spaces} = global;
        display.connectObject('window-created', (_, w) => this._meet(w), 'restacked', changed, 'in-fullscreen-changed', changed, this);
        wm.connectObject('size-changed', changed, 'minimize', changed, 'unminimize', changed, 'destroy', changed, this);
        spaces.connectObject('active-workspace-changed', changed, this);
        Main.sessionMode.connectObject('updated', changed, this);
        Main.layoutManager.connectObject('monitors-changed', () => this._ours().forEach(w => this._place(w)), this);
        display.list_all_windows().forEach(w => this._meet(w));
        this._write();
    }

    disable() {
        for (const o of [global.display, global.window_manager, global.workspace_manager, Main.sessionMode, Main.layoutManager])
            o.disconnectObject(this);
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = null;
        // Without the extension they would cover the desktop.
        this._ours().forEach(w => w.delete(global.get_current_time()));
        try {
            this._file.delete(null);
        } catch {
            // It was already gone.
        }
        this._file = null;
    }

    _ours() {
        return global.display.list_all_windows().filter(w => w.get_wm_class() === APP);
    }

    // A new window does not say yet which program it belongs to.
    _meet(w) {
        if (w.get_wm_class() === APP) {
            this._place(w);
        } else if (!w.get_wm_class()) {
            w.connectObject('notify::wm-class', () => {
                w.disconnectObject(this);
                if (w.get_wm_class() === APP)
                    this._place(w);
            }, this);
        }
    }

    _place(w) {
        w.set_type(Meta.WindowType.DESKTOP);
        w.hide_from_window_list();
        w.stick();
        const put = () => {
            const i = global.backend.get_monitor_manager().get_monitor_for_connector(w.get_title() ?? '');
            const m = Main.layoutManager.monitors[i];
            if (m)
                w.move_resize_frame(false, m.x, m.y, m.width, m.height);
        };
        put();
        // GNOME chooses a place of its own when it shows the window.
        w.disconnectObject(this);
        w.connectObject('notify::title', put, 'shown', put, this);
    }

    _later() {
        this._timer ??= GLib.timeout_add(GLib.PRIORITY_LOW, WAIT, () => {
            this._timer = null;
            this._write();
            return GLib.SOURCE_REMOVE;
        });
    }

    _write() {
        const seen = w => w.showing_on_its_workspace() && !w.skip_taskbar && w.located_on_workspace(global.workspace_manager.get_active_workspace());
        const line = w => {
            const {x, y, width, height} = w.get_frame_rect();
            return `${x} ${y} ${width} ${height} ${w.is_fullscreen() ? 1 : 0}\n`;
        };
        // Behind the lock screen nothing is seen either.
        const windows = Main.sessionMode.isLocked
            ? Main.layoutManager.monitors.map(m => `${m.x} ${m.y} ${m.width} ${m.height} 1\n`).join('')
            : global.display.list_all_windows().filter(seen).map(line).join('');
        // Never empty: GNOME does not create a file without content.
        const text = `x y width height fullscreen\n${windows}`;
        if (text === this._text && this._file.query_exists(null))
            return;
        this._text = text;
        this._file.replace_contents(new TextEncoder().encode(text), null, false, Gio.FileCreateFlags.NONE, null);
    }
}
