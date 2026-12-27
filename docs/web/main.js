import { Live, SILENCE } from './live.js';
import { Music } from './music.js';
import { WALLPAPERS } from './wallpapers.js';
import { FILES, detect, latest, link, megabytes } from './release.js';

const $ = (s, from = document) => from.querySelector(s);
const $$ = (s, from = document) => [...from.querySelectorAll(s)];
const root = document.documentElement;
const calm = matchMedia('(prefers-reduced-motion: reduce)');

// ---- Downloads: first, because they matter even if nothing else works.

const system = detect(navigator);
const isLinux = ['linux', 'arch', 'deb', 'rpm'].includes(system);
const LABELS = { exe: 'Download for Windows', zip: 'Portable version', arch: 'Arch', deb: 'Debian and Ubuntu', rpm: 'Fedora' };
const AFTER = {
  exe: 'Open the file when it ends. If Windows asks, choose “More info” and then “Run anyway”.',
  msi: 'Open the file when it ends. It asks for an administrator.',
  zip: 'Unzip it where you want to keep it, and open vitral-panel.exe.',
  arch: 'Then, in that folder: sudo pacman -U vitral-linux-x86_64.pkg.tar.zst',
  deb: 'Then, in that folder: sudo apt install ./vitral-linux-x86_64.deb',
  rpm: 'Then, in that folder: sudo dnf install ./vitral-linux-x86_64.rpm',
  tar: 'Unpack it and run ./Vitral/install.sh',
};

function offer(files, fine) {
  $('[data-actions]').replaceChildren(...files.map((file, i) => {
    const a = document.createElement('a');
    a.className = i && !isLinux ? 'button quiet' : 'button';
    a.href = link(file);
    a.dataset.file = file;
    a.textContent = LABELS[file];
    return a;
  }));
  $('[data-fine]').textContent = fine;
}

if (system === 'windows') {
  offer(['exe', 'zip'], 'Windows detected. For versions 10 and 11.');
} else if (isLinux) {
  const mine = system === 'linux' ? ['arch', 'deb', 'rpm'] : [system, ...['arch', 'deb', 'rpm'].filter((f) => f !== system)];
  offer(mine, system === 'linux' ? 'Linux detected. Browsers do not say which distribution, so pick yours. It needs Wayland.' : `${LABELS[system]} detected. It needs Wayland.`);
} else {
  $('[data-fine]').textContent = 'Vitral runs on Windows and Linux computers, not on this device. Open this page there to install it.';
}
if (system) {
  const mine = isLinux ? 'linux' : 'windows';
  $(`[data-system="${mine}"]`).classList.add('mine');
  $('[data-yours]').textContent = `This computer has ${isLinux ? 'Linux' : 'Windows'}, so that column is yours. It is free, and there is no account to create.`;
}

latest().then(({ version, sizes }) => {
  $('[data-version]').textContent = version;
  for (const el of $$('[data-size]')) if (sizes[el.dataset.size]) el.textContent = megabytes(sizes[el.dataset.size]);
  const main = $('[data-actions] [data-file]')?.dataset.file;
  if (system === 'windows' && sizes[main]) $('[data-fine]').textContent = `Windows detected. Version ${version}, ${megabytes(sizes[main])}, for Windows 10 and 11.`;
}).catch(() => {}); // The links do not need it.

document.addEventListener('click', (e) => {
  const a = e.target.closest('a[data-file]');
  if (!a) return;
  const near = a.closest('.hero') ? $('[data-fine]') : a.closest('article').querySelector('.fine');
  near.setAttribute('role', 'status');
  near.classList.add('after');
  near.textContent = `Downloading. ${AFTER[a.dataset.file]}`;
});

const command = (file) => `curl -LO ${link(file)}\n${{ arch: `sudo pacman -U ${FILES.arch}`, deb: `sudo apt install ./${FILES.deb}`, rpm: `sudo dnf install ./${FILES.rpm}` }[file]}`;
const tabs = $$('[data-command]');
function choose(tab, focus) {
  for (const t of tabs) {
    t.setAttribute('aria-selected', t === tab);
    t.tabIndex = t === tab ? 0 : -1;
  }
  $('[data-line]').textContent = command(tab.dataset.command);
  $('#command').setAttribute('aria-labelledby', tab.id);
  if (focus) tab.focus();
}
tabs.forEach((tab, i) => {
  tab.addEventListener('click', () => choose(tab));
  tab.addEventListener('keydown', (e) => {
    const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
    if (to != null) { e.preventDefault(); choose(tabs[(to + tabs.length) % tabs.length], true); }
  });
});
choose(tabs.find((t) => t.dataset.command === system) ?? tabs[0]);

const copy = $('[data-copy]');
copy.addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText($('[data-line]').textContent);
    copy.textContent = 'Copied';
  } catch {
    getSelection().selectAllChildren($('[data-line]'));
    copy.textContent = 'Press Ctrl+C';
  }
  setTimeout(() => { copy.textContent = 'Copy'; }, 2000);
});

// ---- The title comes in letter by letter. Words stay whole, and screen readers get the sentence.

for (const h of $$('[data-split]')) {
  const text = h.textContent;
  h.setAttribute('aria-label', text);
  let n = 0;
  h.replaceChildren(...text.split(' ').flatMap((word, i) => {
    const w = document.createElement('span');
    w.className = 'word';
    w.ariaHidden = 'true';
    w.append(...[...word].map((c) => {
      const s = document.createElement('span');
      s.textContent = c;
      s.style.setProperty('--n', n++);
      return s;
    }));
    return i ? [' ', w] : [w];
  }));
}

// ---- Music

const music = new Music();
// In silence the aurora is almost dark, and it is the first thing people see.
const SOFT = { ...SILENCE, bands: SILENCE.bands.map(() => 0.45), bass: 0.45, mids: 0.45, volume: 0.45 };
const listen = () => (music.playing ? music.listen() : current === 'lake' ? SOFT : SILENCE);
const panes = $$('.panes i');
function sound(on = !music.playing) {
  on ? music.play().catch(() => sound(false)) : music.stop();
  $$('[data-sound]').forEach((b) => b.setAttribute('aria-pressed', on));
  $$('[data-sound-label]').forEach((l) => { l.textContent = on ? 'Stop music' : 'Play music'; });
  if (on) bars();
}
function bars() {
  const { bands } = music.heard;
  panes.forEach((p, i) => { p.style.transform = music.playing ? `scaleY(${0.35 + 0.75 * bands[1 + i * 3]})` : ''; });
  // The wallpaper listens on its own; without one, the bars do.
  if (!backdrop?.running) music.playing && music.listen();
  if (music.playing) requestAnimationFrame(bars);
}
$$('[data-sound]').forEach((b) => b.addEventListener('click', () => sound()));

// ---- The wallpaper behind the page

let backdrop;
try {
  backdrop = new Live($('#live'), { most: innerWidth < 700 ? 900 : 1440 });
  backdrop.audio = listen;
  // Without a card that can draw it, the still pictures of the page stay.
  backdrop.onlost = () => root.classList.remove('live');
} catch {
  root.classList.add('still');
}

const hint = $('[data-hint]');
const chosen = { top: 'lake' };
let current;
async function put(id) {
  if (id === current) return;
  current = id;
  const w = WALLPAPERS[id];
  root.style.setProperty('--accent', w.accent);
  root.style.setProperty('--deep', w.deep);
  root.style.setProperty('--still', `url(img/${id}.webp)`);
  $$('[data-pick]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.pick === id));
  hint.textContent = backdrop ? w.hint : '';
  if (!backdrop) return;
  root.classList.add('changing');
  try {
    if (await backdrop.show(w)) root.classList.add('live');
  } catch (e) {
    console.warn(e);
    root.classList.remove('live');
  }
  if (id === current) root.classList.remove('changing');
}

// It is drawn only while some part of the page lets it be seen, as Vitral does on the desktop.
const seen = new Set();
function awake() {
  if (!backdrop) return;
  seen.size && !document.hidden && !calm.matches && !backdrop.tired ? backdrop.start() : backdrop.stop();
}
const watch = new IntersectionObserver((all) => {
  for (const { target, isIntersecting } of all) seen[isIntersecting ? 'add' : 'delete'](target);
  awake();
});
const middle = new IntersectionObserver((all) => {
  for (const { target, isIntersecting } of all) if (isIntersecting) put(chosen[target.id] ?? target.dataset.scene);
}, { rootMargin: '-50% 0px -50% 0px' });
for (const s of $$('[data-scene]')) { watch.observe(s); middle.observe(s); }
document.addEventListener('visibilitychange', () => { awake(); if (document.hidden && music.playing) sound(false); });
calm.addEventListener('change', awake);

if (backdrop) {
  addEventListener('pointermove', (e) => { backdrop.mouse = backdrop.place(e.clientX, e.clientY); }, { passive: true });
  addEventListener('resize', () => backdrop.running || backdrop.draw(), { passive: true });
  for (const s of $$('[data-scene]')) s.addEventListener('click', (e) => {
    if (e.target.closest('a, button')) return;
    touch(e.clientX, e.clientY);
  });
}
function touch(x, y) {
  if (!backdrop) return;
  backdrop.click(x, y);
  // With reduced motion only what was asked for moves, and then it rests.
  if (calm.matches) { backdrop.start(); clearTimeout(touch.rest); touch.rest = setTimeout(awake, 5000); }
}
$('[data-poke]').addEventListener('click', () => touch(innerWidth * 0.45, innerHeight * 0.7));

const dock = $('[data-dock]');
dock.hidden = false;
dock.append(...['lake', 'jellyfish', 'shrine', 'koi', 'window', 'tide', 'black-hole', 'astronaut'].map((id) => {
  const b = document.createElement('button');
  b.type = 'button';
  b.dataset.pick = id;
  b.setAttribute('aria-pressed', id === 'lake');
  b.innerHTML = `<img src="img/${id}.webp" alt="" width="640" height="360"><span></span>`;
  b.lastChild.textContent = WALLPAPERS[id].name;
  b.addEventListener('click', () => { chosen.top = id; put(id); });
  return b;
}));
$$('[data-try]').forEach((b) => b.addEventListener('click', () => {
  chosen.top = b.dataset.try;
  $('#top').scrollIntoView({ behavior: calm.matches ? 'auto' : 'smooth' });
  put(chosen.top);
}));

// ---- The day goes by with the scroll

const day = $('[data-day]');
const clock = $('[data-clock]');
function hour() {
  const { top, height } = day.getBoundingClientRect();
  if (top > innerHeight || top + height < 0) return;
  const at = Math.min(1, Math.max(0, -top / (height - innerHeight)));
  const h = (5.4 + at * 17.6) % 24;
  if (backdrop) {
    backdrop.hour = h;
    if (!backdrop.running && current === 'valley') backdrop.draw();
  }
  clock.textContent = `${String(Math.floor(h)).padStart(2, '0')}:${String(Math.floor((h % 1) * 60)).padStart(2, '0')}`;
}
addEventListener('scroll', hour, { passive: true });
hour();

// ---- A desktop that stops when it is covered, and an effect to edit. Each starts when it comes into view.

function small(canvas, ready, failed) {
  let live;
  new IntersectionObserver(([{ isIntersecting }]) => {
    if (isIntersecting && live === undefined) {
      try {
        live = new Live(canvas, { most: 900 });
        live.audio = listen;
        ready(live);
      } catch {
        live = null;
        canvas.hidden = true;
        failed?.();
      }
    }
    if (live) { live.visible = isIntersecting; live.wake?.(); }
  }, { rootMargin: '200px' }).observe(canvas);
}

const desk = $('[data-desk]');
const cover = $('[data-cover]');
const meter = $('[data-meter]');
let covered = false;
let deskLive;
small($('canvas', desk), (live) => {
  deskLive = live;
  live.show(WALLPAPERS.koi).then(() => desk.classList.add('live')).catch(console.warn);
  live.wake = () => { live.visible && !covered && !calm.matches && !live.tired ? live.start() : live.stop(); };
});
cover.addEventListener('click', () => {
  covered = !covered;
  desk.classList.toggle('covered', covered);
  cover.setAttribute('aria-pressed', covered);
  cover.textContent = covered ? 'Bring the desktop back' : 'Maximize the window';
  meter.textContent = covered ? 'Paused: 0 frames per second' : 'Drawing';
  deskLive?.wake();
});
let before = 0;
setInterval(() => {
  if (!deskLive?.running || covered) { before = deskLive?.frames ?? 0; return; }
  meter.textContent = `Drawing ${deskLive.frames - before} frames per second`;
  before = deskLive.frames;
}, 1000);
// Said on a change, not every second.
meter.setAttribute('aria-live', 'off');

const source = $('#source');
const compiler = $('[data-compiler]');
small($('[data-result]'), (live) => {
  live.wake = () => { live.visible && !calm.matches && !live.tired ? live.start() : live.stop(); };
  const full = { base: 1, gain: 0, add: false, area: [0, 0, 1920, 1080] };
  const build = async () => {
    const code = source.value;
    try {
      const shown = await live.show({ hits: () => 'on', layers: [{ ...full, source: code }] });
      if (!shown) return;
      // Every version typed is a program in the card: only the one on screen stays.
      for (const [s, p] of live.programs) if (s !== code) { live.gl.deleteProgram(p.id); live.programs.delete(s); }
      compiler.textContent = 'It works';
      compiler.classList.remove('wrong');
    } catch (e) {
      if (code !== source.value) return;
      compiler.textContent = e.message.split('\n')[0].replace(/^ERROR: \d+:(\d+):/, 'Line $1:');
      compiler.classList.add('wrong');
    }
  };
  let later;
  source.addEventListener('input', () => { clearTimeout(later); later = setTimeout(build, 250); });
  build();
}, () => { compiler.textContent = 'This browser cannot draw it here, but Vitral can'; });
