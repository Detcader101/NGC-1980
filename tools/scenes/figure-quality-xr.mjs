// Unchanged gameplay tour plus actual, same-frame XR framebuffer readbacks.
// IWER emulation only; no physical-headset or frame-cost qualification.
import gameplay from './xrgameplay.mjs';
import {fileURLToPath} from 'node:url';
import {setupXR,frames} from '../xr-harness.mjs';
export default {...gameplay,name:'figure-quality-xr',fixtureFiles:[fileURLToPath(new URL('./xrgameplay.mjs',import.meta.url)),fileURLToPath(new URL('../xr-harness.mjs',import.meta.url))],run:async h=>{
  const shot=h.shot.bind(h);
  const tour=process.env.FIGURE_XR_EYES_ONLY ? async h=>{
    await setupXR(h);await h.key('tap','KeyY');await frames(h,4);
    await h.expect('__G.G.craft==="foot" && __G.marine.firstPerson()','Both-eye inspection uses production infantry eye view');
    await h.shot('marine-tracked-weapon');
    await h.eval(`(async()=>{
      const G=__G,T=G.THREE,{buildMarine,poseSkeleton,makePose}=await import('./js/units/infantry/soldiermodel.js');
      const eye=G.renderer.xr.getCamera().cameras[0],p=new T.Vector3().setFromMatrixPosition(eye.matrixWorld),dir=new T.Vector3(0,0,-1).transformDirection(eye.matrixWorld);dir.y=0;dir.normalize();
      const sk=buildMarine({seed:2,detail:'low',variation:false,pack:false});if(sk.person)sk.person.idle=false;
      sk.root.position.copy(p).addScaledVector(dir,2.5);sk.root.position.y=G.foot.W.y;
      sk.root.rotation.y=Math.atan2(sk.root.position.x-p.x,sk.root.position.z-p.z);
      G.war.ground.root.parent.add(sk.root);poseSkeleton(sk,makePose({}),0);
      window.__figureXRResume=G.G.state;G.G.state='paused';
      return{distance:2.5,staged:true,mode:'production world lighting; paused inspection',triangles:sk.person?.tris};
    })()`,'Near Marine staged in actual stereo scene, not a studio');
    await frames(h,2);await h.shot('near-figure-inspection');
    await h.eval('(__G.G.state=window.__figureXRResume,delete window.__figureXRResume,true)');
    await h.eval('(__G.XR.end(),true)');await h.waitFor('!__G.XR.active',15000);
  } : gameplay.run;
  await tour({...h,shot:async name=>{
    await shot(name);
    if(!['marine-tracked-weapon','near-figure-inspection','huey-sight-vr','tomcat-rio'].includes(name))return;
    const info=await h.page.evaluate(()=>new Promise(resolve=>{
      const {XR,renderer}=__G,original=XR.render,gl=renderer.getContext();
      const timer=setTimeout(()=>{XR.render=original;resolve({error:'No production XR render within60s'});},60000);
      XR.render=function(...args){
        let result;
        try{result=original.apply(this,args);}catch(e){XR.render=original;clearTimeout(timer);resolve({error:e.message});throw e;}
        XR.render=original;clearTimeout(timer);
        const layer=renderer.xr.getSession()?.renderState.baseLayer;
        const previous=gl.getParameter(gl.FRAMEBUFFER_BINDING);
        try{
          if(!layer)throw Error('No XR base layer');
          window.__figureEyes=renderer.xr.getCamera().cameras.map((camera,index)=>{
            const [x,y,w,h]=camera.viewport.toArray(),pixels=new Uint8Array(w*h*4);
            gl.bindFramebuffer(gl.FRAMEBUFFER,layer.framebuffer);
            gl.readPixels(x,y,w,h,gl.RGBA,gl.UNSIGNED_BYTE,pixels);
            const canvas=document.createElement('canvas');canvas.width=w;canvas.height=h;
            const c=canvas.getContext('2d'),im=c.createImageData(w,h);let lit=0;
            for(let row=0;row<h;row++)im.data.set(pixels.subarray((h-row-1)*w*4,(h-row)*w*4),row*w*4);
            for(let i=0;i<im.data.length;i+=4){if(im.data[i]+im.data[i+1]+im.data[i+2]>30)lit++;im.data[i+3]=255;}
            c.putImageData(im,0,0);return{eye:index===0?'left':'right',viewport:[x,y,w,h],litFraction:lit/(w*h),png:canvas.toDataURL()};
          });
          resolve({eyes:__figureEyes.map(({png,...meta})=>meta),glError:gl.getError()});
        }catch(e){resolve({error:e.message});}finally{gl.bindFramebuffer(gl.FRAMEBUFFER,previous);}
        return result;
      };
    }));
    h.log('stereo-framebuffer',JSON.stringify(info));
    await h.expect(String(!info.error&&info.glError===0&&info.eyes?.length===2&&info.eyes.every(e=>e.litFraction>.01)),name+': both actual XR framebuffer eyes read back nonblack');
    if(info.error||!info.eyes)return;
    try{for(let i=0;i<2;i++){
      await h.page.evaluate(i=>{
        document.getElementById('figure-eye-review')?.remove();
        const img=document.createElement('img');img.id='figure-eye-review';img.dataset.xrIgnore='';img.src=__figureEyes[i].png;
        img.style.cssText='position:fixed;inset:0;width:100vw;height:100vh;object-fit:contain;background:black;z-index:2147483647;pointer-events:none';
        // XR hides ordinary DOM children with opacity:0!important. Override that
        // only for this test readback, or the saved PNG would still be the mirror.
        for(const [key,value]of [['opacity','1'],['display','block'],['visibility','visible']])img.style.setProperty(key,value,'important');
        document.body.append(img);return img.decode();
      },i);
      await h.expect(`(()=>{const i=document.getElementById('figure-eye-review'),s=i&&getComputedStyle(i);return s&&s.opacity==='1'&&s.display!=='none'&&s.visibility==='visible';})()`,'Raw eye image is visible over the desktop mirror for capture');
      await shot(name+'-'+info.eyes[i].eye+'-framebuffer');
    }}finally{await h.page.evaluate(()=>{document.getElementById('figure-eye-review')?.remove();delete window.__figureEyes;});}
  }});
}};
