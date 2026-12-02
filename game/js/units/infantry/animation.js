// Infantry presentation maths. These helpers never change weapon or soldier simulation state.
// Exact spring integration follows the analytical damped oscillator (see INFANTRY_ANIMATION.md).
export const easePose = t => { t = Math.max(0, Math.min(1, t)); return t * t * t * (t * (t * 6 - 15) + 10); };

// omega is angular frequency in rad/s; damping=1 is critical, 0<damping<1 has a controlled follow-through.
// Keeping position and velocity in ordinary units makes an impulse independent of the host frame rate.
export function stepSpring(state, position, velocity, target, omega, damping, dt) {
  if (!(dt > 0) || !Number.isFinite(dt)) return;
  const y = state[position] - target, v = state[velocity], z = Math.max(0, Math.min(1, damping));
  const decay = Math.exp(-z * omega * dt);
  if (z >= 0.9999) {
    const j = v + omega * y;
    state[position] = target + (y + j * dt) * decay;
    state[velocity] = (v - omega * j * dt) * decay;
  } else {
    const w = omega * Math.sqrt(1 - z * z), c = Math.cos(w * dt), s = Math.sin(w * dt) / w;
    state[position] = target + (y * c + (v + z * omega * y) * s) * decay;
    state[velocity] = (v * c - (z * omega * v + omega * omega * y) * s) * decay;
  }
}

// Compile sparse authored keyframes into independent channels. A magazine visibility key must not shorten
// a wrist's travel interval. Deliberate pauses are represented by repeating a channel's value at a hold key.
export function compileTrack(track) {
  const channels = Object.create(null);
  for (const [at, values] of track) for (const [key, value] of Object.entries(values)) (channels[key] ||= []).push([at, value]);
  return channels;
}

export function sampleChannel(channels, key, progress, initial, out = {}) {
  const p = Math.max(0, Math.min(1, progress)), keys = channels?.[key];
  let a = initial, b = initial, at = 0, bt = 0;
  if (keys) for (const [t, value] of keys) {
    if (t <= p) { a = b = value; at = bt = t; }
    else { b = value; bt = t; break; }
  }
  out.a = a; out.b = b; out.t = bt > at ? easePose((p - at) / (bt - at)) : 0;
  return out;
}

// Compact muscular adjustments, with genuinely still intervals between them. This does not move the camera
// or the aim ray. The asymmetric pulse is intentional: regrip, hold for a moment, then gently settle.
export function activeIdle(time) {
  const cycle = ((time % 7.3) + 7.3) % 7.3;
  if (cycle < 2.1 || cycle > 3.25) return 0;
  if (cycle < 2.34) return easePose((cycle - 2.1) / 0.24);
  if (cycle < 2.58) return 1 - 0.16 * easePose((cycle - 2.34) / 0.24);
  return 0.84 * (1 - easePose((cycle - 2.58) / 0.67));
}
