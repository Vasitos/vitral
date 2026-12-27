// A short tune made on the spot, and what a wallpaper hears of it: the same 16 bands Vitral gets from the computer.
const TEMPO = 104;
const STEP = 60 / TEMPO / 4;
const CHORDS = [[57, 60, 64, 67], [53, 57, 60, 64], [48, 55, 60, 64], [55, 59, 62, 67]];
const hertz = (note) => 440 * 2 ** ((note - 69) / 12);

export class Music {
  heard = { bands: new Float32Array(16), bass: 0, mids: 0, treble: 0, volume: 0, beat: 0 };

  get playing() {
    return this.timer != null;
  }

  async play() {
    if (this.playing) return;
    if (!this.ctx) {
      this.ctx = new AudioContext();
      this.out = new GainNode(this.ctx, { gain: 0 });
      this.ear = new AnalyserNode(this.ctx, { fftSize: 2048, smoothingTimeConstant: 0.72, minDecibels: -85, maxDecibels: -22 });
      const echo = new DelayNode(this.ctx, { delayTime: STEP * 3 });
      const back = new GainNode(this.ctx, { gain: 0.34 });
      this.wet = new GainNode(this.ctx, { gain: 0.5 });
      this.wet.connect(echo).connect(back).connect(echo);
      echo.connect(this.out);
      this.out.connect(this.ear).connect(this.ctx.destination);
      this.bins = new Uint8Array(this.ear.frequencyBinCount);
      const noise = new AudioBuffer({ length: this.ctx.sampleRate * 0.1, sampleRate: this.ctx.sampleRate });
      noise.getChannelData(0).forEach((_, i, all) => { all[i] = Math.random() * 2 - 1; });
      this.noise = noise;
    }
    this.timer = setInterval(() => this.ahead(), 40);
    await this.ctx.resume();
    [this.step, this.next] = [0, this.ctx.currentTime + 0.06];
    this.out.gain.cancelScheduledValues(0);
    this.out.gain.setTargetAtTime(0.42, this.ctx.currentTime, 0.15);
  }

  stop() {
    clearInterval(this.timer);
    this.timer = null;
    this.out?.gain.setTargetAtTime(0, this.ctx.currentTime, 0.12);
    setTimeout(() => this.playing || this.ctx?.suspend(), 900);
  }

  note(type, note, at, long, loud, bright, wet) {
    const osc = new OscillatorNode(this.ctx, { type, frequency: hertz(note) });
    const tone = new BiquadFilterNode(this.ctx, { type: 'lowpass', frequency: bright, Q: 3 });
    const env = new GainNode(this.ctx, { gain: 0 });
    env.gain.setValueAtTime(0, at);
    env.gain.linearRampToValueAtTime(loud, at + 0.008);
    env.gain.exponentialRampToValueAtTime(0.001, at + long);
    osc.connect(tone).connect(env).connect(this.out);
    if (wet) env.connect(this.wet);
    osc.start(at);
    osc.stop(at + long + 0.02);
    return osc;
  }

  /** Writes the notes a little before they sound. */
  ahead() {
    // After a pause of the browser, it goes on from now.
    if (this.next < this.ctx.currentTime) this.next = this.ctx.currentTime + 0.05;
    for (; this.next < this.ctx.currentTime + 0.2; this.next += STEP, this.step++) {
      const [i, at] = [this.step % 16, this.next];
      const chord = CHORDS[Math.floor(this.step / 16) % 4];
      if (i % 4 === 0) {
        const kick = this.note('sine', 50, at, 0.28, 0.95, 900);
        kick.frequency.setValueAtTime(150, at);
        kick.frequency.exponentialRampToValueAtTime(44, at + 0.11);
      }
      if ([2, 3, 6, 10, 11, 14].includes(i)) this.note('sawtooth', chord[0] - 24, at, 0.2, 0.34, 420);
      this.note('triangle', chord[(i * 3) % 4] + 12 * (1 + (i % 3 === 0)), at, 0.32, 0.16, 3600, true);
      if (i % 2) {
        const hat = new AudioBufferSourceNode(this.ctx, { buffer: this.noise });
        const thin = new BiquadFilterNode(this.ctx, { type: 'highpass', frequency: 7000 });
        const env = new GainNode(this.ctx, { gain: 0.13 });
        env.gain.setTargetAtTime(0, at, 0.022);
        hat.connect(thin).connect(env).connect(this.out);
        hat.start(at);
      }
    }
  }

  listen() {
    const h = this.heard;
    if (!this.ear) return h;
    this.ear.getByteFrequencyData(this.bins);
    const width = this.ctx.sampleRate / this.ear.fftSize;
    for (let i = 0; i < 16; i++) {
      // From 40 Hz to 12 kHz, each band as wide to the ear.
      const [from, to] = [i, i + 1].map((n) => Math.round((40 * 300 ** (n / 16)) / width));
      let most = 0;
      for (let b = from; b <= Math.max(from, to - 1); b++) most = Math.max(most, this.bins[b]);
      h.bands[i] = most / 255;
    }
    const mean = (a, b) => h.bands.slice(a, b).reduce((s, v) => s + v, 0) / (b - a);
    const bass = mean(0, 4);
    h.beat = Math.max(h.beat * 0.86, bass - h.bass > 0.09 ? 1 : 0);
    Object.assign(h, { bass, mids: mean(4, 10), treble: mean(10, 16), volume: mean(0, 16) });
    return h;
  }
}
