import {register} from 'node:module';
register('data:text/javascript,'+encodeURIComponent(`export async function load(url,c,next){const r=await next(url,c);if(!url.endsWith('/voice/radio.js'))return r;return {...r,source:String(r.source)+';export {satCurve as __goldenSatCurve};'};}`));
const R=await import('../../../game/js/voice/radio.js');
import {exportGolden,pure} from '../infantry/_support/common.mjs';
await exportGolden('radio/radio',()=>{
 const cases=[];
 for(const net of ['ic','uhf','fm','pa','','unknown'])cases.push(pure('net/'+net,'net',[net],R.NET_KIND[net]||R.NET_KIND.uhf));
 for(const text of ['',' ','Radio check.',' Hotel\tone\nActual ','\uFEFFtwo\u00a0words\uFEFF','call\u0085sign','日本語 🔊'])for(const rate of [.8,1,1.25])cases.push(pure('duration/'+JSON.stringify([text,rate]),'line',[text,rate],R.lineSeconds(text,rate)));
 for(const k of [1.5,1.8,2.1,2.2]){const v=R.__goldenSatCurve(k);cases.push(pure('saturation/'+k,'curve',[k],{values:Array.from(v),bits:Array.from(new Uint32Array(v.buffer)),same:R.__goldenSatCurve(k)===v}));}
 for(const now of [0,.123,100000])for(const steps of [[],[[1000,50]],[[700,10],[1800,80],[500,30]]]){
  const param={setValueAtTime(){},linearRampToValueAtTime(){}};
  const node=()=>({frequency:param,gain:param,Q:{},connect(){},start(){},stop(){},disconnect(){}});
  const ctx={currentTime:now,createOscillator:node,createGain:node,createBiquadFilter:node};
  cases.push(pure(`signal/${now}/${steps.length}`,'signal',[now,steps],R.signal(ctx,steps,.05,{}).duration));
 }
 for(const duck of [1,.72]){
  const calls=[],param={value:.8,cancelScheduledValues(at){calls.push({f:'cancel',a:[at]});},setTargetAtTime(...a){calls.push({f:'target',a});}};
  const sfx={ctx:{currentTime:0},master:{gain:param}},bed=new R.RadioBed(sfx);bed.duck=duck;
  for(const [i,command]of ['on','on','off','off','off','absent-on','on','cut','absent-off','on','off'].entries()){
   sfx.ctx.currentTime=i*.31;param.value=i>4?.2:.8;sfx.master=command.startsWith('absent')?null:{gain:param};calls.length=0;
   const state={duck:bed.duck,base:bed._base,ducks:bed._ducks};
   if(command.endsWith('on'))bed.duckOn();else bed.duckOff(command==='cut');
   cases.push(pure(`duck/${duck}/${i}/${command}`,'duck',[{state,command,master:sfx.master?param.value:null,now:sfx.ctx.currentTime}],{duck:bed.duck,base:bed._base,ducks:bed._ducks,calls:[...calls]}));
  }
 }
 return cases;
});
