// node --test docs/web/
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { FILES, detect, link, read } from './release.js';
import { WALLPAPERS } from './wallpapers.js';

const X = 'Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0';

test('knows the system of each person', () => {
  const of = (userAgent, more) => detect({ userAgent, ...more });
  assert.equal(of('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/143.0'), 'windows');
  assert.equal(of('', { userAgentData: { platform: 'Windows' } }), 'windows');
  assert.equal(of(X), 'linux');
  assert.equal(of(X.replace('Linux', 'Fedora; Linux')), 'rpm');
  assert.equal(of(X.replace('Linux', 'Ubuntu; Linux')), 'deb');
  assert.equal(of('Mozilla/5.0 (Linux; Android 16; Pixel 9) Chrome/143.0 Mobile'), null);
  assert.equal(of('Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X)'), null);
  assert.equal(of('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15'), null);
  assert.equal(of('Mozilla/5.0 (X11; CrOS x86_64 16000.0.0) Chrome/143.0'), null);
  assert.equal(detect({}), null);
});

test('reads a release, and rejects what is not one', () => {
  const release = { tag_name: 'v1.2.3', assets: [{ name: FILES.exe, size: 10e6 }] };
  assert.deepEqual([read(release).version, read(release).sizes.exe, read(release).sizes.zip], ['1.2.3', 10e6, null]);
  for (const wrong of [{}, null, { tag_name: 'nightly' }]) assert.throws(() => read(wrong));
});

test('the page links to every file, and its wallpapers exist', () => {
  const page = readFileSync(new URL('index.html', import.meta.url), 'utf8');
  const workflow = readFileSync(new URL('../../.github/workflows/vitral.yml', import.meta.url), 'utf8');
  for (const [key, name] of Object.entries(FILES)) {
    assert.ok(page.includes(`href="${link(key)}"`), name);
    assert.ok(workflow.includes(name.slice(0, name.indexOf('.'))), name);
  }
  for (const [id, w] of Object.entries(WALLPAPERS)) {
    readFileSync(new URL(`img/${id}.webp`, import.meta.url));
    for (const l of w.layers) {
      readFileSync(new URL(`../../${l.file}`, import.meta.url));
      for (const p of l.pictures ?? []) readFileSync(new URL(p, import.meta.url));
    }
  }
  for (const [, id] of page.matchAll(/data-(?:try|scene)="([^"]+)"/g)) assert.ok(WALLPAPERS[id], id);
});
