/** All sound is synthesised here: wind, the salt's chord, the ground's rumble, wings, bells and the keelback's call. */

import { getAudioContext, resumeAudioContext } from '@/lib/shared/platform';

export interface Mix {
  wind: number;
  song: number;
  rumble: number;
  wing: number;
  beat: number;
  cut: number;
}

export class Sound {
  private ctx: AudioContext | null = null;
  private master!: GainNode;
  private noise!: AudioBuffer;
  private readonly beds: Partial<Record<keyof Mix, GainNode>> = {};
  private readonly running: AudioScheduledSourceNode[] = [];
  private wingClock = 0;
  private muted = false;

  /** Call from a click: browsers only start audio on a gesture. */
  start(): void {
    const ctx = getAudioContext();
    resumeAudioContext();
    if (!ctx || this.ctx) return;
    this.ctx = ctx;
    this.master = ctx.createGain();
    this.master.gain.value = this.muted ? 0 : 0.55;
    const squash = ctx.createDynamicsCompressor();
    this.master.connect(squash).connect(ctx.destination);
    this.noise = ctx.createBuffer(1, ctx.sampleRate * 3, ctx.sampleRate);
    const d = this.noise.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;

    const bed = (name: keyof Mix): GainNode => {
      const g = ctx.createGain();
      g.gain.value = 0;
      g.connect(this.master);
      return (this.beds[name] = g);
    };
    const wind = this.hiss('bandpass', 420, 0.6);
    const gust = ctx.createOscillator();
    const gustDepth = ctx.createGain();
    gust.frequency.value = 0.11;
    gustDepth.gain.value = 190;
    gust.connect(gustDepth).connect(wind.filter.frequency);
    this.run(gust);
    wind.out.connect(bed('wind'));

    // The salt sings an open chord with slow beating between close pairs.
    const song = bed('song');
    for (const [f, v] of [[196, 0.3], [197.1, 0.3], [293.7, 0.2], [440, 0.12], [441.6, 0.12], [659.3, 0.06]] as const) {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.frequency.value = f;
      g.gain.value = v;
      o.connect(g).connect(song);
      this.run(o);
    }
    const rumble = bed('rumble');
    this.hiss('lowpass', 75, 1.2).out.connect(rumble);
    const sub = ctx.createOscillator();
    sub.type = 'triangle';
    sub.frequency.value = 34;
    const subGain = ctx.createGain();
    subGain.gain.value = 0.7;
    sub.connect(subGain).connect(rumble);
    this.run(sub);
    // Dunes boom between about 60 and 105 Hz (REFERENCES.md), which small speakers can also play.
    for (const f of [84, 85.3]) {
      const boom = ctx.createOscillator();
      const g = ctx.createGain();
      boom.frequency.value = f;
      g.gain.value = 0.16;
      boom.connect(g).connect(rumble);
      this.run(boom);
    }
    const cut = bed('cut');
    this.hiss('bandpass', 2600, 5).out.connect(cut);
    const whine = ctx.createOscillator();
    whine.type = 'triangle';
    whine.frequency.value = 587;
    const wg = ctx.createGain();
    wg.gain.value = 0.2;
    whine.connect(wg).connect(cut);
    this.run(whine);
  }

  /** Start a source that plays until `close`. */
  private run(node: AudioScheduledSourceNode): void {
    node.start();
    this.running.push(node);
  }

  private hiss(type: BiquadFilterType, freq: number, q: number): { out: AudioNode; filter: BiquadFilterNode } {
    const src = this.ctx!.createBufferSource();
    src.buffer = this.noise;
    src.loop = true;
    const filter = this.ctx!.createBiquadFilter();
    filter.type = type;
    filter.frequency.value = freq;
    filter.Q.value = q;
    src.connect(filter);
    this.run(src);
    return { out: filter, filter };
  }

  mute(on: boolean): void {
    this.muted = on;
    if (this.ctx) this.master.gain.setTargetAtTime(on ? 0 : 0.55, this.ctx.currentTime, 0.05);
  }

  mix(m: Mix, dt: number): void {
    if (!this.ctx) return;
    const now = this.ctx.currentTime;
    for (const k of ['wind', 'song', 'rumble', 'cut'] as const) this.beds[k]?.gain.setTargetAtTime(m[k], now, 0.12);
    if (m.wing <= 0) return;
    this.wingClock += dt * m.beat;
    if (this.wingClock < 1) return;
    this.wingClock %= 1;
    this.burst(260, 0.16, m.wing, 'lowpass');
  }

  private burst(freq: number, len: number, vol: number, type: BiquadFilterType): void {
    const ctx = this.ctx!;
    const { out, filter } = this.hiss(type, freq, 0.8);
    const g = ctx.createGain();
    g.gain.setValueAtTime(0, ctx.currentTime);
    g.gain.linearRampToValueAtTime(vol, ctx.currentTime + len * 0.25);
    g.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + len);
    filter.frequency.setTargetAtTime(freq * 0.4, ctx.currentTime, len * 0.4);
    out.connect(g).connect(this.master);
    setTimeout(() => out.disconnect(), len * 1000 + 100);
  }

  private tone(freq: number, len: number, vol: number, type: OscillatorType = 'sine', to = freq, delay = 0): void {
    if (!this.ctx) return;
    const t = this.ctx.currentTime + delay;
    const o = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    o.type = type;
    o.frequency.setValueAtTime(freq, t);
    o.frequency.exponentialRampToValueAtTime(to, t + len);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(vol, t + Math.min(0.12, len * 0.2));
    g.gain.exponentialRampToValueAtTime(0.0001, t + len);
    o.connect(g).connect(this.master);
    o.start(t);
    o.stop(t + len);
  }

  bell(vol: number): void {
    for (const [f, v] of [[523, 1], [1246, 0.45], [1987, 0.2]] as const) this.tone(f, 1.5, vol * v);
  }
  chime(): void {
    [392, 587, 784].forEach((f, i) => this.tone(f, 0.7, 0.16, 'triangle', f, i * 0.09));
  }
  lantern(): void {
    [196, 294, 392, 587, 784, 988].forEach((f, i) => this.tone(f, 3.2, 0.16, 'triangle', f, i * 0.2));
  }
  warn(vol: number): void {
    this.tone(48, 2.3, 0.8 * vol, 'sawtooth', 92);
  }
  breach(vol: number): void {
    if (!this.ctx) return;
    this.burst(900, 2.6, 0.9 * vol, 'lowpass');
    this.tone(150, 2.4, 0.34 * vol, 'sawtooth', 46);
    this.tone(224, 2.0, 0.22 * vol, 'sawtooth', 61, 0.1);
  }
  close(): void {
    // The context belongs to the whole page, so only this game's own nodes stop.
    for (const node of this.running.splice(0)) node.stop();
    if (this.ctx) this.master.disconnect();
    this.ctx = null;
  }
}
