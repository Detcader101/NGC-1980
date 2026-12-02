// Shared procedural locomotion timing. Distances are metres; phase is one full left/right cycle.
// The soldier owns phase (distance travelled), so changing gait never restarts a foot animation.
const TAU = Math.PI * 2;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
export function stepLength(speed, stance = 'stand') {
  return stance === 'prone' ? 0.45 : speed < 1.52 ? 0.5 + 0.17 * speed : speed < 2.74 ? 0.76 + (speed - 1.52) * 0.123 : 0.91 + (speed - 2.74) * 0.23;
}

// During support the boot travels backwards at the same speed as the body moves forward.
// During swing a sinusoidal correction preserves support velocity at lift-off and touchdown;
// sin² clearance has zero vertical velocity at both contacts. No frame-rate-dependent state.
export function gaitFoot(phase, speed, side = 0, stride = stepLength(speed), out = {}) {
  const run = clamp((speed - 1.5) / 3.5, 0, 1), support = 0.55 - 0.23 * run;
  const u = ((phase / TAU + side * 0.5) % 1 + 1) % 1;
  const blend = clamp(speed / 0.3, 0, 1), amplitude = blend * blend * (3 - 2 * blend);
  const span = stride * support * amplitude;
  out.support = u < support;
  out.lift = 0; out.pitch = 0;
  if (out.support) out.along = span * (1 - 2 * u / support);
  else {
    const t = (u - support) / (1 - support);
    out.along = -span + 2 * span * t - span / (Math.PI * support) * Math.sin(TAU * t);
    out.lift = (0.09 + 0.14 * run) * Math.sin(Math.PI * t) ** 2 * amplitude;
    out.pitch = -0.34 * Math.sin(TAU * t) * amplitude;
  }
  return out;
}
