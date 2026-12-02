#!/usr/bin/env node
// Golden for the canvas recorder itself: one script that makes every call and sets every property the game's 2D
// drawings use, on the recording canvas of _support/tape.mjs. The Rust test (native/crates/ngc-canvas/tests/tape.rs)
// makes the same calls on ngc_canvas::Ctx2d and must get the same tape: the two recorders agree on every form.
//   node tools/golden/canvas/tape.mjs
import { writeGolden, report } from '../lib.mjs';
import { newCanvas, tapeOf } from './_support/tape.mjs';

const cases = [];
{
  const bg = newCanvas(32, 16); { const b = bg.getContext('2d'); b.fillStyle = '#123'; b.fillRect(0, 0, 32, 16); }
  const cv = newCanvas(64, 48), c = cv.getContext('2d');
  c.save(); c.translate(3, 4.5); c.rotate(0.25); c.scale(2, -1); c.setTransform(1, 0, 0, 1, 0.5, 0.5);
  c.fillStyle = 'rgba(255,0,0,0.5)'; c.strokeStyle = '#0f0'; c.lineWidth = 2.5; c.lineCap = 'round'; c.lineJoin = 'bevel'; c.miterLimit = 4;
  c.setLineDash([4, 2]); c.lineDashOffset = 1; c.font = 'bold 12px Arial'; c.textAlign = 'center'; c.textBaseline = 'middle';
  c.globalAlpha = 0.75; c.globalCompositeOperation = 'destination-out'; c.shadowBlur = 4; c.shadowColor = '#000';
  c.imageSmoothingEnabled = false; c.filter = 'blur(2px)';
  c.beginPath(); c.moveTo(1, 2); c.lineTo(3, 4); c.arc(10, 10, 5, 0, Math.PI); c.arc(10, 10, 5, 0, 1, true);
  c.ellipse(20, 20, 6, 3, 0.5, 0, 6); c.ellipse(20, 20, 6, 3, 0.5, 6, 0, true);
  c.rect(1, 1, 5, 5); c.roundRect(2, 2, 8, 8, 2); c.quadraticCurveTo(1, 2, 3, 4); c.bezierCurveTo(1, 2, 3, 4, 5, 6);
  c.closePath(); c.fill(); c.stroke(); c.clip();
  c.fillRect(0, 0, 10, 10); c.strokeRect(1, 1, 8, 8); c.clearRect(2, 2, 4, 4);
  c.fillText('ALT', 5, 6); c.fillText('x', 1, 2, 30); c.strokeText('N', 1, 2);
  const g = c.createLinearGradient(0, 0, 64, 0); g.addColorStop(0, '#000'); g.addColorStop(1, '#fff'); c.fillStyle = g;
  const r = c.createRadialGradient(32, 24, 2, 32, 24, 20); r.addColorStop(0.5, 'red'); c.strokeStyle = r;
  c.drawImage(bg, 0, 0); c.drawImage(bg, 1, 2, 16, 8); c.drawImage(bg, 0, 0, 8, 8, 4, 4, 16, 16);
  const d = c.createImageData(2, 2); d.data.set([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 8, 7, 6]); c.putImageData(d, 3, 3);
  // state read back: what was last set, restored by restore(); measureText is 10 px a UTF-16 unit
  const w0 = c.lineWidth; c.save(); c.lineWidth = 9; c.font = '8px monospace'; const wide = c.measureText('héllo 🚀').width; c.restore();
  c.lineWidth = c.lineWidth + w0 + wide;      // 2.5 + 2.5 + 80
  c.font = c.font + ', sans-serif';           // the font before the save
  c.setLineDash(c.getLineDash().concat(c.lineDashOffset));
  c.lineTo(NaN, Infinity); c.lineTo(-Infinity, 0);
  c.restore(); c.restore();                   // one more than was saved: recorded, the state untouched
  c.globalAlpha = c.globalAlpha / 2;
  cases.push({ name: 'script', input: {}, output: tapeOf(cv) });
}
{ // a canvas resized after drawing starts again, as a browser's does
  const cv = newCanvas(), c = cv.getContext('2d'); c.fillRect(0, 0, 5, 5); cv.width = 128; cv.height = 96; c.fillStyle = '#fff'; c.fillRect(0, 0, 128, 96);
  cases.push({ name: 'resized', input: {}, output: tapeOf(cv) });
}
report(writeGolden('canvas/tape.json', { module: 'canvas/tape', cases }));
