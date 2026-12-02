// refs.mjs: the reference recordings the native sound is measured against (native/tools/audio/SOURCES.md says the
// same with the measurements). Every one is a file on Wikimedia Commons whose licence page says public domain (a work
// of the US government, or released) or CC0; `use` says what it is measured for. `seg`: the stretch of the file
// (seconds) that holds the sound named, picked by looking at its spectrogram (tools/audio/analyze.mjs) and listed in
// SOURCES.md. None of them ships in the game: references to measure against only.
export const REFS = {
  'uh1-helibucket': {
    title: 'File:2024-01-29 Huey Helibucket.webm',
    licence: 'Public domain', use: 'UH-1 (Bell 205 family, two blades): hover and passes with a bucket, outside',
  },
  'uh1-iroquois': {
    title: 'File:UH–1 Iroquois.ogv',
    licence: 'Public domain', use: 'UH-1 (US Army film): outside, near',
  },
  'ch46-spie': {
    title: 'File:U.S. Marine Corps CH-46 Sea Knight SPIE rig over St. Louis, Missouri.ogv',
    licence: 'Public domain', use: 'CH-46 (tandem, three blades each): hover overhead, outside',
  },
  'heli-lake': {
    title: 'File:Helicopter over a lake.ogg',
    licence: 'Public domain', use: 'a helicopter (type not stated) passing over water: a pass, distance',
  },
  'm240-range': {
    title: 'File:M240 Machine Gun range (955234).webm',
    licence: 'Public domain', use: 'M240 (7.62 mm NATO, the M60\'s cartridge) on a range: bursts, the place answering',
  },
  'abrams-practice': {
    title: 'File:Australian M1 Abrams tank conducting target practice in May 2017.webm',
    licence: 'Public domain', use: 'M1 Abrams 120 mm main gun at a range: a big gun\'s report and the ground answering (no 105 mm found)',
  },
  'f14-flyby': {
    title: 'File:F-14A Tomcat supersonic flyby, 1986.ogv',
    licence: 'Public domain', use: 'F-14A (TF30s) fast pass: the roar and its crackle',
  },
  'detroit62': {
    title: 'File:Detroit62.ogg',
    licence: 'CC0', use: 'a GM / Detroit Diesel 6.2 L V8 (four-stroke, the CUCV\x27s and HMMWV\x27s): firing pulses, a military diesel reference',
  },
  'x47b-launch': {
    title: 'File:X-47B Completes First Carrier-based Launch (Short) 1.ogv',
    licence: 'Public domain', use: 'a catapult launch from a carrier (the X-47B: one F100-family turbofan): the cat stroke and the turbofan on deck',
  },
  'explosion10': {
    title: 'File:Explosion 10.ogg',
    licence: 'Public domain', use: 'an explosion (source not stated): the boom\'s envelope and bands (weak reference)',
  },
};
