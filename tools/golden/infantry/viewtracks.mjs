import fs from 'node:fs';
import {exportGolden,pure} from './_support/common.mjs';
import {compileTrack,sampleChannel} from '../../../game/js/units/infantry/animation.js';
// Evaluate only the unchanged authored constants, not a rewrite or sampled replacement of the tracks.
const source=fs.readFileSync(new URL('../../../game/js/units/infantry/viewmodel.js',import.meta.url),'utf8');
const start=source.indexOf('const POUCH ='),end=source.indexOf('function evalTrack(');
if(start<0||end<start)throw Error('authored track block changed');
const tracks=Function(source.slice(start,end)+'\nreturn T;')();
await exportGolden('infantry/viewtracks',()=>{
 const cases=[pure('authored tracks','data',[],tracks)];
 for(const[key,actions]of Object.entries(tracks))for(const[name,frames]of Object.entries(actions)){
  const channels=compileTrack(frames),keys=new Set(['w','L','R','unlisted',...frames.flatMap(([,o])=>Object.keys(o))]);
  for(const channel of keys)for(const p of [-.1,0,.125,.3,.5,.77,1,1.2]){
   const initial=channel==='w'?[0,0,0,0,0,0]:channel.endsWith('r')||['magOff','barrelOff'].includes(channel)?[0,0,0]:channel==='L'?'fore':channel==='R'?'grip':channel==='mag'?'gun':channel==='barrelVis'?true:null;
   cases.push(pure(`${key}/${name}/${channel}/${p}`,'sample',[key,name,channel,p,initial],sampleChannel(channels,channel,p,initial)));
  }
 }
 for(const[key,name]of [['missing','speed'],['M16A1','missing']])cases.push(pure(`${key}/${name}`,'sample',[key,name,'w',.5,[0,0,0,0,0,0]],sampleChannel(null,'w',.5,[0,0,0,0,0,0])));
 return cases;
});
