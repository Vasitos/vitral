// Only for gnome.sh: checks from inside GNOME that the wallpaper is where it has to be. Leaves the result in $PROBE/result.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const OUT = GLib.getenv('PROBE');
const LIST = `${GLib.get_user_runtime_dir()}/vitral-windows`;
const sleep = ms => new Promise(done => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => done() ?? GLib.SOURCE_REMOVE));
const windows = () => global.display.sort_windows_by_stacking(global.display.list_all_windows());
const list = () => new TextDecoder().decode(GLib.file_get_contents(LIST)[1]);

async function until(what, test) {
    for (let i = 0; i < 100; i++) {
        if (test())
            return;
        await sleep(100);
    }
    const all = windows().map(w => `${w.get_wm_class()} “${w.get_title()}” ${w.window_type} ${JSON.stringify(w.get_frame_rect())}`);
    throw new Error(`${what}\n${all.join('\n')}\n${list()}`);
}

async function screenshot(name) {
    const file = Gio.File.new_for_path(`${OUT}/${name}.png`).replace(null, false, Gio.FileCreateFlags.NONE, null);
    const camera = new Shell.Screenshot();
    await new Promise(done => camera.screenshot(false, file, (_, result) => done(camera.screenshot_finish(result))));
    file.close(null);
}

async function check() {
    const monitors = Main.layoutManager.monitors;
    const behind = () => windows().slice(0, monitors.length).every(w => {
        const r = w.get_frame_rect();
        const fills = monitors.some(m => m.x === r.x && m.y === r.y && m.width === r.width && m.height === r.height);
        return w.get_wm_class() === 'vitral-wallpaper' && w.window_type === Meta.WindowType.DESKTOP && w.skip_taskbar && fills;
    });
    await until('one wallpaper filling each monitor', () => windows().length === monitors.length && behind());
    Main.overview.hide();
    await sleep(3000);
    await screenshot('gnome');

    GLib.spawn_command_line_async(`python3 ${import.meta.url.slice('file://'.length).replace('extension.js', 'window.py')}`);
    await until('a window on top', () => windows().length === monitors.length + 1 && behind() && list().split('\n').length === 3);
    const top = windows().at(-1);
    top.make_fullscreen();
    await until('knows about something fullscreen', () => / 1\n$/.test(list()));
    top.minimize();
    await until('a minimized window does not count', () => list().split('\n').length === 2);
    top.delete(global.get_current_time());

    Main.extensionManager.disableExtension('vitral@vasitos.github.io');
    await until('leaves nothing behind when turned off', () => windows().length === 0 && !GLib.file_test(LIST, GLib.FileTest.EXISTS));
}

export default class Probe extends Extension {
    enable() {
        check().then(() => 'ok', e => `${e}\n${e.stack}`).then(text => GLib.file_set_contents(`${OUT}/result`, text));
    }

    disable() {}
}
