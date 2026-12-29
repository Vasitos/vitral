// The wallpapers this page can draw. `layers` and `hits` say the same as each wallpaper.toml, without what needs images.
// `accent` and `deep` color the page while that wallpaper is behind it.
const full = [0, 0, 1920, 1080];

// A picture and the mask that says what moves in it, smaller than in the program.
const living = (id, settings) => ({ file: `wallpapers/${id}/living.glsl`, pictures: [`living/${id}.webp`, `living/${id}-mask.webp`], settings });
const near = 'Move the mouse to look around';

export const WALLPAPERS = {
  'moonlit-pier': { name: 'Moonlit pier', accent: '#ffb3c8', deep: '#101a2e', hint: near, layers: [living('moonlit-pier', { rays: 0.12, sun_x: 0.515, sun_y: 0.11 })] },
  'giants-shore': { name: 'Giant’s shore', accent: '#9fdcff', deep: '#14122e', hint: near, layers: [living('giants-shore', { clouds: 0.4 })] },
  'crimson-field': { name: 'Crimson field', accent: '#ffb27a', deep: '#260d0c', hint: near, layers: [living('crimson-field', { rays: 0.55, sun_x: 0.415, sun_y: 0.49, wind: 1.3 })] },
  'lost-falls': { name: 'Lost falls', accent: '#d8ec8a', deep: '#0f2016', hint: near, layers: [living('lost-falls', { lights: 0.4, rays: 0.5, sun_x: 0.9, sun_y: 0.08 })] },
  'lantern-alley': {
    name: 'Lantern alley', accent: '#ffc07a', deep: '#1a1220', hint: near,
    layers: [living('lantern-alley', { rays: 0 }), { file: 'wallpapers/lantern-alley/rain.glsl', base: 0.55, settings: { amount: 0.55, slant: 0.1, speed: 1.3 }, size: [2560, 1440] }],
  },
  'rainy-attic': {
    name: 'Rainy attic', accent: '#ffcf96', deep: '#1c1418', hint: near,
    layers: [living('rainy-attic', { clouds: 0 }), { file: 'wallpapers/rainy-attic/glass.glsl', pictures: ['living/rainy-attic.webp', 'living/rainy-attic-mask.webp'], settings: { amount: 0.55 } }],
  },
  'night-drive': { name: 'Night drive', accent: '#ff8fc4', deep: '#160c24', hint: 'Click and the car speeds up', layers: [{ file: 'gallery/night-drive/drive.glsl', event: 'on' }] },
  astronaut: { name: 'Adrift', accent: '#a5d8ff', deep: '#0a1024', hint: 'Click and they wave back', layers: [{ file: 'gallery/astronaut/astronaut.glsl', event: 'on' }] },
  'code-rain': { name: 'Code rain', accent: '#8dffb0', deep: '#04160b', hint: 'Click to send a wave', layers: [{ file: 'gallery/code-rain/code.glsl', event: 'on' }] },
};

for (const w of Object.values(WALLPAPERS)) {
  w.hits ??= () => 'on';
  w.layers = w.layers.map((l) => ({ area: full, base: 1, gain: 0, add: false, ...l }));
}
