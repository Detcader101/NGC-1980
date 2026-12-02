import {transform} from './pose-state.mjs';
import {plain} from './common.mjs';
const motionKeys=['t','kick','lag','motion','flashT','boltT','swapY','lastYaw','lastPitch','idleTime'];
function actionPlain(a){if(!a)return null;const out=plain(a,['ctx']);if(a.ctx)out.ctx=plain(a.ctx,['inv']);return out;}
export function parts(M){const out={};const visit=(v,path)=>{if(v?.isObject3D){out[path]=transform(v);return;}if(v&&typeof v==='object'&&!v.isVector3&&!v.isQuaternion)for(const[k,x]of Object.entries(v))visit(x,path?path+'/'+k:k);};visit(M.parts,'');return out;}
export function loadTransform(b,s){b.position.fromArray(s.position);b.scale.fromArray(s.scale);b.visible=s.visible;[b.rotation._x,b.rotation._y,b.rotation._z,b.rotation._order]=s.rotation;[b.quaternion._x,b.quaternion._y,b.quaternion._z,b.quaternion._w]=s.quaternion;}
export function actionState(x){const vm=x.vm,p=vm.__nativeAction(),id=a=>a?[...x.registry].find(([,v])=>v===a)?.[0]??null:null;return{
 offset:[...p.actionOffset],last:id(p.lastAction),current:id(x.game.rifleman.cur?.act),transition:p.transition,transitions:vm.animation.transitions,action:vm.animation.action,progress:vm.animation.progress,state:plain(vm.state),
 magOffset:vm.magOffset??null,barrelOffset:vm.barrelOffset??null,
 held:{group:p.handMag.visible,magazine:vm.handMagazine?.visible??false,round:vm.handRound?.visible??false},
 arms:Object.fromEntries(Object.entries(vm.arms).map(([sd,a])=>[sd,{up:transform(a.up),fo:transform(a.fo),hand:transform(a.hand),fromPos:a.fromPos.toArray(),fromQ:a.fromQ.toArray(),pose:{fit:{gripR:a.hand.userData.gripR,trigger:a.hand.userData.trigger,thumb:a.hand.userData.thumb},open:a.hand.userData.open,index:a.hand.userData.index,rail:a.hand.userData.railAmount,wrist:a.hand.userData.wrist.toArray(),weights:[...a.hand.userData.shapes.grip.morphTargetInfluences]}}])),weapon:{group:transform(vm.model.group),parts:parts(vm.model)}
};}
