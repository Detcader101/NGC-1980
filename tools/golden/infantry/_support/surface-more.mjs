import{SdfKit,mat}from'../../../../game/js/units/infantry/sdfmesh.js';
export function surfaceMore(kind,cell,iters){const k=new SdfKit(),skin={bones:['pelvis','chest','head'],joints:[{p:[0,0,0],ax:[0,1,0],r:.04},{p:[0,.12,0],ax:[0,1,0],r:.03}]};
 const m=mat(0x778855,{skin:.6,paint:.2,fold:(x,y,z)=>.2+.1*Math.sin(x*3+y*2),rough:(x,y,z)=>.6+.1*Math.cos(z*3)}),o={k:.018,mat:m,skin};
 k.ellip([0,0,0],[.09,.14,.07],[.1,-.2,.05],{...o,disp:(x,y,z)=>.002*Math.sin(y*31+x*8)*Math.exp(-Math.pow(z/.08,2)),dispMax:.002});
 k.capsule([0,.06,0],[.12,.16,.01],.04,.024,{...o,mat:mat(0xbbaa88,{skin:1,fold:.1,rough:.5})});
 if(kind==='field')k.field((x,y,z)=>Math.hypot(x+.08,y+.04,z)-.055,[-.15,-.12,-.07,-.01,.03,.07],{...o,k:.012});
 if(kind==='fold')k.rbox([0,.03,-.03],[.04,.02,.04],.007,[0,.1,0],{...o,sub:true});
 const mesh={iters,...(kind==='band'?{band:1.6}:{}),...(kind==='clip'?{clip:[-.11,-.12,-.08,.16,.2,.08],clipFn:(x,y,z)=>z-.035}:{}),...(kind==='paint'?{paint:(x,y,z,nx,ny,nz)=>ny<-.2&&y<.02?0x242828:null}:{})};
 return k.mesh(cell,mesh);
}
