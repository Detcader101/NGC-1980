import {T} from './three.mjs';
import {plain,clone} from './common.mjs';
// A deterministic external-controller fixture. It exercises foot.js delegation; MarineSim has its own full oracle.
export function makeMarine(x,encode){const m={W:x.f.W,MS:{dead:false,cause:null},ui:false,view:'first',detection:.34,spawnedCount:0,exits:0,deaths:0,renders:0,overlays:0};
 const read=()=>plain(m,['W','pl']);
 const call=(name,args,result=null,mutate=null)=>{mutate?.();const c={name:'marine.'+name,args:encode(x,args),result:clone(result)};if(mutate)c.after={marine:read(),walker:encode(x,m.W)};x.calls.push(c);return result;};
 m.spawned=fresh=>call('spawned',[fresh],null,()=>{m.spawnedCount++;if(fresh){m.MS.dead=false;m.MS.cause=null;}});
 m.exit=()=>call('exit',[],null,()=>m.exits++);
 m.key=(code,e)=>call('key',[code,e],code==='KeyZ');
 m.look=(dx,dy)=>call('look',[dx,dy],null,()=>{m.W.yaw-=dx*.002;m.W.pitch-=dy*.002;});
 m.update=(dt,input)=>call('update',[dt,input],null,()=>{m.W.x+=dt*(input.mx||0);if(input.kill){m.MS.dead=true;m.MS.cause='WOUNDS';}});
 m.afterWar=()=>{const c={dx:.3,dy:0,dz:-.1,dyaw:.02};return call('afterWar',[],c,()=>{m.W.x+=c.dx;m.W.z+=c.dz;});};
 m.isDead=()=>call('isDead',[],m.MS.dead);m.cause=()=>call('cause',[],m.MS.cause||'UNKNOWN');
 m.onDeath=()=>call('onDeath',[],null,()=>m.deaths++);
 m.hurt=(amount,why,at,dir,kind)=>call('hurt',[amount,why,at??null,dir??null,kind??null],null,()=>{if(amount>1){m.MS.dead=true;m.MS.cause=why;}});
 m.pl={detect:()=>call('detect',[],m.detection)};
 m.firstPerson=()=>call('firstPerson',[],m.view==='first');m.fov=base=>call('fov',[base],base-7);
 m.camera=(cam,dt)=>{const args=[{position:plain(cam.position),quaternion:cam.quaternion.toArray()},dt];cam.position.set(m.W.x,m.W.y+2,m.W.z);cam.quaternion.setFromEuler(new T.Euler(m.W.pitch,m.W.yaw,0,'YXZ'));x.calls.push({name:'marine.camera',args,result:null,after:{position:plain(cam.position),quaternion:cam.quaternion.toArray()}});};
 m.render=(...args)=>call('render',args,null,()=>m.renders++);m.overlay=()=>call('overlay',[],null,()=>m.overlays++);
 m.hud=()=>call('hud',[],{line:'MARINE',hint:'KIT',tip:true,weap:'M16A1',fuel:91,fuelLabel:'STAMINA'});
 x.marine=m;x.f.setMarine(m);
}
