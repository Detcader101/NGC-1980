// panel.mjs - the C-130 flight deck panels traced from T.O. 1C-130B-1 (USAF flight manual, C-130B / HC-130B / C-130E,
// 13 Nov 1970, public domain; docs/ngc1980/reference/c130h/to1c130b1-*.jpg) into one table of panel-local metres:
//   node tools/blueprint/c130h/panel.mjs   -> tools/blueprint/c130h/panel-c130e.json + game/js/units/air/c130panel.js
//
// Sources and scales (pixel coordinates are read off the saved pages; the same pages are in the reference folder):
// - pilot's instrument panel: fig. 1-76 sheet 4 "E, AF62-1784 and up" (page 1-137, rendered at 200 dpi, 1700 x 2203 px).
//   Scale 0.5 mm/px from the 3 ATI airspeed indicator's 165 px case (3.25 in flange), checked on the 5 in ADI's 255 px
//   case (127.5 mm) and the 3 in dial faces (152 px = 76 mm).
// - copilot's instrument panel: fig. 1-77 sheet 4 (page 1-141, 200 dpi). Same scale (ASI case 160 px, ADI 255 px).
// - engine instrument panel and the panel outline: fig. 1-11 "main instrument panel typical", E panel (page 1-12 at
//   300 dpi, crop x 60.., y 1880..). Scale 0.71 mm/px: the pilot's and copilot's ADI centres are 1148 px apart there;
//   the sheets give 244 mm (pilot ADI to the pilot panel's inboard edge) + 303 mm (copilot) + the engine panel's 378 px.
//   The engine dials come out 54 mm across the bezel (2 in instruments, as the 32-gauge stack of fig. 1-20).
// - overhead control panel: fig. 1-10 (page 1-11, 200 dpi). Scale 0.8 mm/px from the fuel panel's 2 in dials.
// - flight control pedestal: fig. 1-16 sheet 1 (page 1-20, 150 dpi). Scale 0.912 mm/px from a 0.36 m pedestal width
//   (INFERRED: no dimension in the manual; it sets the throttle spacing to 29 mm, the C-130's paddle throttles).
// Panel frame: x right, y up, origin at the top of the main panel on the centre line; the pilot's and copilot's sheets
// are placed by their inboard edges against the engine panel (x -/+0.134) and their top edges at y 0.
// The E's panel is the 1980 C-130H / KC-130R panel's layout: the H changed engines (T56-A-15) and some avionics, not the
// panel's arrangement; differences kept here are listed in docs/ngc1980/findings/look-units.md.
import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
const D = path.dirname(fileURLToPath(import.meta.url));
const r4 = v => Math.round(v * 10000) / 10000;

const PIL = (px, py) => [(px - 1460) * 0.0005 - 0.134, -(py - 400) * 0.0005];
const COP = (px, py) => [(px - 300) * 0.0005 + 0.134, -(py - 398) * 0.0005];
const ENG = (px, py) => [(px - 993) * 0.00071, -(py - 60) * 0.00071];
const M5 = v => v * 0.0005;

// [n, id, name, shape ('r' round dial in a square case, 'q' square case, 'b' box: light / placard / sub-panel), px, py, case w, case h, dial d]
const pilot = [
  [1, 'compass', 'Magnetic compass', 'q', 440, 660, 120, 120, 100],
  [2, 'acc', 'Accelerometer', 'r', 576, 678, 125, 125, 98],
  [3, 'doorLt', 'Door open warning light', 'b', 645, 520, 70, 40],
  [6, 'adi', 'Attitude director indicator', 'q', 972, 672, 255, 255, 168],
  [7, 'apOffLt', 'Autopilot off light', 'b', 935, 1125, 70, 40],
  [8, 'bcOffLt', 'Beam coupler off light', 'b', 1030, 1125, 70, 40],
  [9, 'hsi', 'Horizontal situation indicator', 'q', 980, 975, 230, 260, 190],
  [10, 'alt', 'Altimeter', 'r', 1192, 660, 155, 155, 148],
  [11, 'testPnl', 'Press to test switch panel', 'b', 1000, 505, 130, 60],
  [12, 'fireLt', 'Master fire warning light', 'b', 1360, 580, 80, 50],
  [13, 'risPnl', 'Radio instruments selector panel', 'b', 1362, 800, 125, 370],
  [14, 'vsi', 'Vertical velocity indicator', 'r', 1202, 862, 165, 165, 162],
  [16, 'mkrPnl', 'Marker beacon control panel', 'b', 1357, 1065, 105, 130],
  [17, 'oilLt', 'Engine low oil quantity warning light', 'b', 1440, 1225, 60, 70],
  [18, 'tabE', 'Elevator tab position indicator', 'q', 1335, 1245, 95, 90, 80],
  [19, 'tabA', 'Aileron tab position indicator', 'q', 1230, 1245, 95, 90, 80],
  [20, 'tabR', 'Rudder tab position indicator', 'q', 1130, 1245, 90, 90, 80],
  [21, 'efcPnl', 'Electronic fuel correction panel', 'b', 1225, 1385, 280, 90],
  [22, 'airDiv', 'Air diverter handle', 'b', 590, 1440, 120, 100],
  [23, 'cardHld', 'Magnetic compass correction card holder', 'b', 585, 1055, 100, 150],
  [24, 'asPlac', 'Airspeed limitations placard', 'b', 685, 1272, 220, 175],
  [25, 'ralt', 'Radar altimeter', 'r', 750, 1052, 160, 160, 148],
  [28, 'clk', 'Clock', 'r', 582, 840, 115, 115, 112],
  [29, 'asi', 'Airspeed indicator', 'r', 746, 682, 165, 165, 152],
  [30, 'lowAltLt', 'Low altitude warning light', 'b', 1220, 535, 80, 30],
  [31, 'bdhi', 'Bearing distance heading indicator (VOR, TAC 1)', 'r', 1205, 1052, 170, 170, 164],
  [32, 'apPlac', 'Approach speed placard', 'b', 950, 1340, 220, 150],
  [33, 'rmi', 'Radio magnetic indicator (ADF 1, ADF 2)', 'r', 749, 862, 160, 160, 140],
  [0, 'callPl', 'Radio call plate', 'b', 740, 505, 150, 40],
];
const copilot = [
  [1, 'cabAlt', 'Cabin altimeter', 'r', 405, 535, 130, 130, 128],
  [2, 'fat', 'Free air temperature indicator', 'r', 514, 672, 110, 110, 108],
  [3, 'ovhtPnl', 'Nacelle overheat warning panel', 'b', 530, 522, 70, 155],
  [4, 'asi2', 'Airspeed indicator', 'r', 675, 660, 160, 160, 144],
  [6, 'adi2', 'Attitude director indicator', 'q', 906, 645, 255, 255, 164],
  [7, 'navOffLt', 'Selected nav system off light', 'b', 870, 1080, 80, 40],
  [8, 'adiRepLt', "Copilot's ADI repeat light", 'b', 965, 1080, 80, 40],
  [9, 'alt2', 'Altimeter', 'r', 1120, 616, 155, 155, 146],
  [10, 'risPnl2', 'Radio instruments selector panel', 'b', 1295, 710, 130, 420],
  [12, 'vsi2', 'Vertical velocity indicator', 'r', 1132, 815, 165, 165, 162],
  [13, 'hsi2', 'Horizontal situation indicator', 'q', 905, 950, 250, 280, 190],
  [15, 'clk2', 'Clock', 'r', 1300, 1045, 120, 120, 104],
  [16, 'loxLt', 'Liquid oxygen low quantity warning light', 'b', 1290, 1155, 80, 40],
  [17, 'lox', 'Liquid oxygen quantity indicator', 'r', 1222, 1190, 125, 125, 120],
  [18, 'airDiv2', 'Air diverter handle', 'b', 1265, 1405, 120, 110],
  [19, 'hydPnl', 'Hydraulic control panel', 'b', 765, 1325, 810, 350],
  [20, 'propOilLt', 'Prop low oil quantity master warning light', 'b', 330, 1235, 70, 90],
  [21, 'lightPnl', 'Landing and taxi lights control panel', 'b', 650, 1040, 230, 160],
  [22, 'gearPnl', 'Landing gear control panel', 'b', 432, 937, 185, 295],
  [23, 'rmi2', 'Radio magnetic indicator (VOR 1 / TAC, VOR 2)', 'r', 672, 840, 165, 165, 146],
  [24, 'flap', 'Wing flap position indicator', 'r', 394, 670, 110, 110, 92],
  [25, 'bdhi2', 'Bearing distance heading indicator', 'r', 1135, 1008, 170, 170, 160],
  // fig. 1-77 item 19's gauges (hydraulic pressure, psi x 1000), left to right, top to bottom
  [19.1, 'hyd0', 'Brake pressure (normal)', 'r', 484, 1236, 110, 110, 106],
  [19.2, 'hyd1', 'Auxiliary hydraulic pressure', 'r', 626, 1236, 110, 110, 106],
  [19.3, 'hyd2', 'Utility hydraulic pressure', 'r', 786, 1224, 100, 100, 96],
  [19.4, 'hyd3', 'Booster hydraulic pressure', 'r', 916, 1228, 112, 112, 108],
  [19.5, 'hyd4', 'Rudder boost pressure (utility)', 'r', 1060, 1250, 108, 108, 104],
  [19.6, 'hyd5', 'Brake pressure (emergency)', 'r', 486, 1372, 106, 106, 104],
  [19.7, 'hyd6', 'Rudder boost pressure (booster)', 'r', 1064, 1386, 108, 108, 104],
  [22.1, 'gearL', 'Landing gear position indicator, left', 'b', 375, 845, 40, 40],
  [22.2, 'gearN', 'Landing gear position indicator, nose', 'b', 435, 835, 40, 40],
  [22.3, 'gearR', 'Landing gear position indicator, right', 'b', 490, 840, 40, 40],
  [22.4, 'gear', 'Landing gear lever', 'b', 437, 960, 60, 200],
  [3.1, 'ovht0', 'Nacelle overheat light 1', 'b', 600, 538, 38, 38],
  [3.2, 'ovht1', 'Nacelle overheat light 2', 'b', 645, 538, 38, 38],
  [3.3, 'ovht2', 'Nacelle overheat light 3', 'b', 690, 538, 38, 38],
  [3.4, 'ovht3', 'Nacelle overheat light 4', 'b', 735, 538, 38, 38],
  [0, 'callPl2', 'Radio call plate', 'b', 690, 462, 150, 40],
];
// fig. 1-20 engine instrument panel (rows top to bottom), engines 1-4 left to right; centres read on fig. 1-11
const ROWS = [['tq', 'Torquemeter'], ['rpm', 'Tachometer'], ['tit', 'Turbine inlet temperature indicator'], ['ff', 'Fuel flow gage'],
  ['oilT', 'Oil temperature gage'], ['oilP', 'Oil pressure gage'], ['oilQ', 'Oil quantity gage'], ['ocf', 'Oil cooler flap position indicator']];
const EX = [864, 950, 1036, 1121], EY = [189, 265, 341, 417, 492, 570, 648, 724];

const items = [];
for (const [n, id, name, shape, px, py, w, h, d] of pilot) { const [x, y] = PIL(px, py); items.push({ n, id, name, side: 'pilot', shape, x: r4(x), y: r4(y), w: r4(M5(w)), h: r4(M5(h)), ...(d ? { d: r4(M5(d)) } : {}) }); }
for (const [n, id, name, shape, px, py, w, h, d] of copilot) { const [x, y] = COP(px, py); items.push({ n, id, name, side: 'copilot', shape, x: r4(x), y: r4(y), w: r4(M5(w)), h: r4(M5(h)), ...(d ? { d: r4(M5(d)) } : {}) }); }
ROWS.forEach(([k, name], r) => EX.forEach((px, e) => { const [x, y] = ENG(px, EY[r]); items.push({ n: `1-20.${r + 1}`, id: k + e, name: `${name}, engine ${e + 1}`, side: 'engine', shape: 'r', x: r4(x), y: r4(y), w: r4(76 * 0.00071), h: r4(76 * 0.00071), d: r4(72 * 0.00071) }); }));
items.push({ n: '1-20.10', id: 'engOilLt', name: 'Engine low oil quantity warning light', side: 'engine', shape: 'b', x: -0.152, y: -0.388, w: 0.022, h: 0.026 });
items.push({ n: '1-20.7', id: 'propOilLt2', name: 'Prop low oil quantity master warning light', side: 'engine', shape: 'b', x: 0.152, y: -0.36, w: 0.022, h: 0.026 });

// the outline: x, top, bottom (panel metres), sampled left to right; the step at x -0.6415 is the pilot panel's narrower
// lower half (fig. 1-11, fig. 1-76); the copilot's panel runs full height to its right edge at px 1400 (fig. 1-77: the
// clock and the radio instruments selector sit out there; fig. 1-11 puts that edge 0.69 m out)
const [pl] = PIL(330, 470), [pi] = PIL(445, 850), [, pb] = PIL(445, 1555), [, ec] = PIL(330, 790), [cr] = COP(1400, 520), [, cb] = COP(1400, 1520);
const outline = {
  pts: [[pl, -0.035], [-0.664, -0.0225], [-0.4, -0.016], [-0.134, 0], [0.134, 0], [0.4, -0.012], [0.64, -0.03], [0.675, -0.05],
    [cr, -0.09], [cr, cb], [0.134, cb], [0.134, -0.508], [-0.134, -0.508], [-0.134, pb], [pi, pb], [pi, -0.225], [pl, ec]].map(p => p.map(r4)),
  note: 'panel face outline, clockwise from the pilot side top-left; the engine panel stops at y -0.508 over the pedestal',
};

// overhead control panel (fig. 1-10): u right, v aft from the front edge (the engine start row), metres
const OH = (px, py) => [r4((px - 790) * 0.0008), r4((1490 - py) * 0.0008)];
const overhead = {
  outline: [OH(245, 1490), OH(1265, 1490), OH(1265, 1000), OH(1530, 990), OH(1530, 380), OH(225, 380), OH(225, 1000), OH(245, 1000)],
  panels: [
    [11, 'Engine starting control panel', 245, 1380, 500, 1490], [10, 'Ice detection panel', 500, 1380, 740, 1490], [9, 'Control boost switch panel', 740, 1380, 1000, 1490],
    [8, 'Oil cooler flap control panel', 1000, 1380, 1265, 1490], [7, 'Fire emergency control panel', 245, 1270, 1265, 1380], [6, 'Fuel control panel', 225, 990, 1265, 1270],
    [5, 'Overhead electrical control panel', 225, 690, 1300, 990], [2, 'Air conditioning and pressurization control panel', 225, 380, 470, 690],
    [3, 'GTC control panel', 470, 380, 700, 560], [4, 'Anti-icing systems control panel', 700, 380, 1530, 690], [5.1, 'AC instruments (frequency, volts)', 1300, 690, 1530, 990],
  ].map(([n, name, x0, y0, x1, y1]) => { const [u0, v1] = OH(x0, y0), [u1, v0] = OH(x1, y1); return { n, name, u0, u1, v0, v1 }; }),
  items: [
    ...[290, 345, 400, 452].map((px, k) => ({ n: 11, id: 'start' + k, name: `Engine ${k + 1} start button`, uv: OH(px, 1425), d: 0.04 })),
    ...[450, 605, 850, 1005].map((px, k) => ({ n: 7, id: 'fire' + k, name: `Engine ${k + 1} fire handle`, uv: OH(px, 1325), d: 0.09 })),
    { n: 7, id: 'fireGTC', name: 'GTC fire handle', uv: OH(1190, 1330), d: 0.07 },
    { n: 10, id: 'af', name: 'Autofeather arm switch (INFERRED place)', uv: OH(560, 1430), d: 0.03 },
    { n: 3, id: 'gtc', name: 'GTC start switch', uv: OH(560, 480), d: 0.03 }, { n: 3, id: 'bleed', name: 'GTC bleed air valve switch', uv: OH(640, 520), d: 0.03 },
    { n: 3, id: 'gtcRpm', name: 'GTC rpm (INFERRED: EGT / rpm dial of the GTC panel)', uv: OH(580, 430), d: 0.05 },
    { n: 5, id: 'bat', name: 'Battery switch', uv: OH(1160, 930), d: 0.03 },
    ...[285, 410, 530, 635, 845, 935, 1055, 1190].map((px, k) => ({ n: 6, id: 'fq' + k, name: ['Left external', 'Left auxiliary', 'No. 1 main', 'No. 2 main', 'No. 3 main', 'No. 4 main', 'Right auxiliary', 'Right external'][k] + ' tank fuel quantity', uv: OH(px, 1065), d: 0.052 })),
    { n: 6, id: 'fuel', name: 'Fuel quantity totalizer', uv: OH(730, 1060), d: 0.06 },
    ...[1150, 1250].map((px, k) => ({ n: 5.1, id: ['acFreq', 'acVolt'][k], name: ['AC frequency meter', 'AC voltmeter'][k], uv: OH(px, 760), d: 0.07 })),
    ...[290, 395].map((px, k) => ({ n: 2, id: ['cabRate', 'cabAltO'][k], name: ['Cabin rate of climb', 'Cabin altitude'][k], uv: OH(px, 440), d: 0.07 })),
  ],
};

// flight control pedestal (fig. 1-16 sheet 1, 150 dpi): u right, w aft from the front edge under the main panel
const PD = (px, py) => [r4((px - 322) * 0.000912), r4((py - 330) * 0.000912)];
const pedestal = {
  width: 0.36, length: r4((1230 - 330) * 0.000912),
  panels: [
    [1, 'No. 1 liaison radio control panel', 125, 330, 270, 420], [2, 'VHF navigation panel', 270, 330, 375, 420], [5, 'No. 2 liaison radio control panel', 375, 330, 520, 420],
    [30, "Pilot's interphone switch panel", 125, 420, 210, 470], [6, "Copilot's interphone switch panel", 430, 420, 520, 470], [3, 'Instrument select / TACAN', 270, 420, 375, 470],
    [24, 'Temperature datum / synchrophaser strip', 165, 785, 520, 830], [22, 'Trim tab control panel', 165, 830, 260, 940], [13, 'Auto-pilot controller', 270, 830, 420, 960],
    [12, 'Low speed ground idle / assisted take-off', 420, 830, 520, 960], [21, 'Auto-pilot control panel', 165, 940, 260, 1040], [16, 'Flap lever', 280, 990, 400, 1180],
    [15, 'VHF command control panel', 420, 960, 520, 1060], [17, 'No. 2 radio compass', 420, 1060, 520, 1180], [19, 'Airdrop system (ADS) control panel', 165, 1120, 280, 1225], [20, 'UHF command', 165, 1040, 280, 1120],
  ].map(([n, name, x0, y0, x1, y1]) => { const [u0, w0] = PD(x0, y0), [u1, w1] = PD(x1, y1); return { n, name, u0, u1, w0, w1 }; }),
  items: [
    ...[190, 222, 254, 286].map((px, k) => ({ n: 26, id: 'thr' + k, name: `Throttle ${k + 1}`, uv: PD(px, 690) })),
    ...[380, 415, 450, 485].map((px, k) => ({ n: 8, id: 'cond' + k, name: `Engine ${k + 1} condition lever`, uv: PD(px, 600) })),
    { n: 27, id: 'friction', name: 'Throttle friction knob', uv: PD(150, 650) },
    { n: 16, id: 'flap', name: 'Flap lever', uv: PD(335, 1080) }, { n: 22, id: 'trim', name: 'Trim tab switch / knob', uv: PD(205, 880) },
    { n: 13, id: 'apCtl', name: 'Auto-pilot controller', uv: PD(345, 900) }, { n: 21, id: 'ap', name: 'Autopilot engage', uv: PD(190, 990) }, { n: 21, id: 'apAlt', name: 'Altitude hold', uv: PD(235, 990) },
    { n: 19, id: 'ramp', name: 'ADS ramp & door switch (OPEN / OFF / CLOSE)', uv: PD(205, 1180) }, { n: 23, id: 'tabInd', name: 'Elevator tab power switch / tab indicator', uv: PD(200, 960) },
  ],
};

const out = { source: 'T.O. 1C-130B-1 (13 Nov 1970), figs. 1-10, 1-11, 1-16, 1-20, 1-76 sheet 4, 1-77 sheet 4 (public domain)', frame: 'main panel: x right, y up, metres, origin at the panel top on the centre line', scales: { pilot: '0.5 mm/px (fig. 1-76 sh. 4, 200 dpi)', copilot: '0.5 mm/px (fig. 1-77 sh. 4, 200 dpi)', engine: '0.71 mm/px (fig. 1-11, 300 dpi crop)', overhead: '0.8 mm/px (fig. 1-10, 200 dpi)', pedestal: '0.912 mm/px (fig. 1-16, 150 dpi; width 0.36 m INFERRED)' }, outline, items, overhead, pedestal };
fs.writeFileSync(path.join(D, 'panel-c130e.json'), JSON.stringify(out, null, 1));
fs.writeFileSync(path.resolve(D, '../../../game/js/units/air/c130panel.js'), '// generated by tools/blueprint/c130h/panel.mjs from T.O. 1C-130B-1 (1970) figs. 1-10, 1-11, 1-16, 1-20, 1-76, 1-77 - do not edit\nexport const C130_PANEL = ' + JSON.stringify(out) + ';\n');
console.log(items.length, 'panel items;', overhead.items.length, 'overhead;', pedestal.items.length, 'pedestal');
const xs = items.filter(i => i.side !== 'engine').map(i => i.x); console.log('x range', Math.min(...xs), Math.max(...xs), 'pilot ADI', items.find(i => i.id === 'adi').x, 'copilot ADI', items.find(i => i.id === 'adi2').x);
