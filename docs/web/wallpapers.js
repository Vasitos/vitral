// The wallpapers this page can draw. `layers` and `hits` say the same as each wallpaper.toml, without what needs images.
// `accent` and `deep` color the page while that wallpaper is behind it.
const full = [0, 0, 1920, 1080];

export const WALLPAPERS = {
  lake: {
    name: 'Aurora lake', accent: '#7ff0c8', deep: '#071a26', hint: 'Click the sky or the water',
    layers: [
      { file: 'wallpapers/lake/lake.glsl' },
      { file: 'wallpapers/lake/shooting.glsl', event: 'wish', add: true },
      { file: 'wallpapers/lake/ripple.glsl', event: 'water', add: true, area: [560, 760, 800, 240] },
    ],
    hits: (x, y) => (y < 0.6 ? 'wish' : 'water'),
  },
  city: {
    name: 'City in the rain', accent: '#ff9ad5', deep: '#1c0a26', hint: 'Click for lightning',
    layers: [
      { file: 'wallpapers/city/city.glsl', event: 'lightning' },
      { file: 'wallpapers/city/rain.glsl', base: 0.42, gain: 0.25 },
    ],
    hits: () => 'lightning',
  },
  jellyfish: { name: 'Jellyfish', accent: '#8fe0ff', deep: '#04192e', hint: 'Click and they light up', layers: [{ file: 'wallpapers/jellyfish/jellyfish.glsl', event: 'on' }] },
  'night-drive': { name: 'Night drive', accent: '#ff8fc4', deep: '#160c24', hint: 'Click and the car speeds up', layers: [{ file: 'gallery/night-drive/drive.glsl', event: 'on' }] },
  valley: { name: 'Valley of the hours', accent: '#ffd29a', deep: '#10222a', hint: 'Click for birds or fireflies', layers: [{ file: 'wallpapers/valley/valley.glsl', event: 'on' }] },
  window: { name: 'Rainy window', accent: '#ffc48a', deep: '#1d1218', hint: 'Click to wake the cat', layers: [{ file: 'wallpapers/window/window.glsl', event: 'on' }] },
  koi: { name: 'Koi pond', accent: '#9ff2dc', deep: '#06211f', hint: 'Click to feed the koi', layers: [{ file: 'wallpapers/koi/koi.glsl', event: 'on' }] },
  tide: { name: 'Evening tide', accent: '#ffbf94', deep: '#1a1230', hint: 'Click and a dolphin jumps', layers: [{ file: 'wallpapers/tide/tide.glsl', event: 'on' }] },
  'black-hole': { name: 'Black hole', accent: '#ffca8c', deep: '#130a24', hint: 'Click to feed it', layers: [{ file: 'wallpapers/black-hole/hole.glsl', event: 'on' }] },
  shrine: { name: 'Shrine of petals', accent: '#ffb3a7', deep: '#1c0f2a', hint: 'Click and the lanterns glow', layers: [{ file: 'wallpapers/shrine/shrine.glsl', event: 'on' }] },
  astronaut: { name: 'Adrift', accent: '#a5d8ff', deep: '#0a1024', hint: 'Click and they wave back', layers: [{ file: 'gallery/astronaut/astronaut.glsl', event: 'on' }] },
  'code-rain': { name: 'Code rain', accent: '#8dffb0', deep: '#04160b', hint: 'Click to send a wave', layers: [{ file: 'gallery/code-rain/code.glsl', event: 'on' }] },
};

for (const w of Object.values(WALLPAPERS)) {
  w.hits ??= () => 'on';
  w.layers = w.layers.map((l) => ({ area: full, base: 1, gain: 0, add: false, ...l }));
}
