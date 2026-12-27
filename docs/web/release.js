// Which file each person needs. The links in the page already work without this: the files keep their names in every version.
export const FILES = {
  exe: 'vitral-windows-x86_64.exe', zip: 'vitral-windows-x86_64.zip', msi: 'vitral-windows-x86_64.msi',
  arch: 'vitral-linux-x86_64.pkg.tar.zst', deb: 'vitral-linux-x86_64.deb', rpm: 'vitral-linux-x86_64.rpm', tar: 'vitral-linux-x86_64.tar.gz',
};
const LATEST = 'https://github.com/Vasitos/vitral/releases/latest/download/';
export const link = (file) => LATEST + FILES[file];

/** 'windows', 'linux', 'arch', 'deb', 'rpm', or null where Vitral does not run. */
export function detect({ userAgent = '', userAgentData, maxTouchPoints = 0 } = {}) {
  const os = userAgentData?.platform || userAgent;
  if (userAgentData?.mobile || /Android|iPhone|iPad|iPod|CrOS|Chrome OS/i.test(os + userAgent)) return null;
  if (/Win/i.test(os)) return 'windows';
  // An iPad says it is a Mac.
  if (/Mac/i.test(os) || !/Linux|X11/i.test(os)) return null;
  if (maxTouchPoints > 1 && /aarch64|armv/i.test(userAgent)) return null;
  if (/Fedora|SUSE/i.test(userAgent)) return 'rpm';
  if (/Ubuntu|Debian|Mint/i.test(userAgent)) return 'deb';
  // Most browsers say only “Linux”.
  return /Arch|Manjaro|CachyOS/i.test(userAgent) ? 'arch' : 'linux';
}

/** From the API of GitHub to what the page needs. */
export function read(release) {
  if (!/^v\d+\.\d+\.\d+$/.test(release?.tag_name)) throw new Error('This is not a release');
  const size = (name) => release.assets?.find((a) => a.name === name)?.size;
  return { version: release.tag_name.slice(1), sizes: Object.fromEntries(Object.entries(FILES).map(([k, name]) => [k, size(name) ?? null])) };
}

export const megabytes = (bytes) => `${Math.round(bytes / 1e6)} MB`;

const json = async (url) => {
  const r = await fetch(url, { cache: 'no-cache', signal: AbortSignal.timeout(6000) });
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return r.json();
};

/** `release.json` is written when the page is published; if it is missing, GitHub knows. */
export const latest = () => json('release.json').catch(() => json('https://api.github.com/repos/Vasitos/vitral/releases/latest').then(read));
