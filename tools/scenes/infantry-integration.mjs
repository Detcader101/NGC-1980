// Cross-branch integration evidence; all APIs/modules used here exist at shader-library 511c05f.
// RK=0 INFANTRY_PART=parity gives fixed, seeded PNGs for an exact decoded-pixel comparison.
// Cabin = production Huey/seat/crew geometry preview. Deck = actual paused carrier crew in the game.
// No timing or transport gameplay claim. Run the same file, browser and viewport on both source trees.
const RK = process.env.RK ?? 'all', PART = process.env.INFANTRY_PART ?? 'all';
if (!['all', 'parity', 'cabin', 'deck'].includes(PART)) throw new Error('INFANTRY_PART must be all, parity, cabin or deck');
const enabled = part => PART === 'all' || PART === part;
const settle = h => h.page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));

export default { name: `infantry-integration-${PART}-rk${RK}`, seed: 1980,
  query: `dev/infantry.html?debug&fixed&nosway&res=1&ui=0&seed=1980&rk=${encodeURIComponent(RK)}`,
  async run(h) {
    if (enabled('parity')) {
      await h.waitFor('window.__I?.vm', 30000);
      await h.eval(`(() => {
        __I.scope=false; __I.aimTarget(100); __I.advance(.8);
        window.__finiteRoot = root => {
          root.updateMatrixWorld(true); let ok=true;
          root.traverse(o=>{if(!o.matrixWorld.elements.every(Number.isFinite))ok=false;}); return ok;
        }; return true;
      })()`);
      await h.expect('__I.vm.model.group.visible && __finiteRoot(__I.vm.root)', 'Fixed first-person rifle and hands are visible and finite');
      await h.shot('fp-ready');
      await h.eval('__I.advance(.6,{ads:true})');
      await h.expect('__I.S.ads>.99', 'Production first-person ADS reaches the sight line');
      await h.shot('fp-ads');
      await h.eval('(__I.advance(.6,{ads:false}),__I.vm.inspect={pos:[-.48,-.28,-.23],look:[.02,-.22,-.27]},__I.render())');
      await h.shot('fp-support-fit');

      await h.goto(`dev/people.html?debug&res=1&ui=0&seed=1980&rk=${encodeURIComponent(RK)}`);
      await h.waitFor('window.__H?.set', 30000);
      await h.eval(`(() => {window.__figureFinite=()=>{
        const root=__H.active().root;root.updateMatrixWorld(true);let ok=true;
        root.traverse(o=>{if(!o.matrixWorld.elements.every(Number.isFinite))ok=false;});return ok;
      };return true;})()`);
      for (const view of ['stand', 'kneel', 'prone']) {
        await h.eval(`__H.set(${JSON.stringify(view)},{time:.15,play:false,detail:0,weapon:'M16A1'})`);
        await settle(h);
        await h.expect('__figureFinite() && __H.active().root.visible && !__H.state.play', `${view}: fixed production third-person pose is visible and finite`);
        await h.shot('tp-' + view);
      }
      // Weapon-local inspection cameras keep the same framing convention through fitted socket changes.
      for (const [name, weapon, cls, pos, look] of [
        ['m203-rifle', 'M16A1/M203', 'rifle', [-.5,-.07,-.23], [0,-.07,-.3]],
        ['m203-launch', 'M16A1/M203', 'gl', [.42,-.08,.02], [.01,-.18,-.08]],
        ['m60', 'M60', 'mg', [-.5,-.02,-.1], [0,-.10,-.13]],
        ['law', 'M72A2', 'law', [-.5,-.02,-.22], [0,-.06,-.26]],
      ]) {
        await h.eval(`__H.set('aim',{time:.15,play:false,detail:0,weapon:${JSON.stringify(weapon)},cls:${JSON.stringify(cls)},inspect:${JSON.stringify({pos,look})}})`);
        await settle(h);
        await h.expect('__figureFinite() && __H.active().weaponModel.group.visible', `${name}: fitted hand/weapon preview remains finite and visible`);
        await h.shot('tp-fit-' + name);
      }
      for (const [name, distance, fov] of [['near',10,18],['mid',32,5.67]]) {
        await h.eval(`(__H.camera.fov=${fov},__H.camera.updateProjectionMatrix(),__H.set('aim',{time:.15,play:false,detail:0,distance:${distance},weapon:'M16A1'}))`);
        await settle(h);
        await h.expect(`__figureFinite() && (__H.active().person ? (__H.counts().skinned===1 && __H.counts().lod===${JSON.stringify(name)}) : __H.counts().skinned===0)`, `${name}: production body selects one intended skin LOD or the classic parts path`);
        await h.eval('__H.counts()', name + ' body geometry');
        await h.shot('tp-lod-' + name);
      }
    }

    if (enabled('cabin')) {
      const stopped = encodeURIComponent(JSON.stringify({nr:0,run:false,n1:0,cargoDoor:1}));
      await h.goto(`dev/huey.html?ui=0&troops=1&fov=60&rk=${encodeURIComponent(RK)}&s=${stopped}&cam=-1.320796,.05,2.4,0,-.45,-.2`);
      await h.waitFor('window.__H?.huey', 60000);
      await h.eval(`(async()=>{
        const {TROOP_SEATS,DOOR_PLACES}=await import('../js/hueycabin.js');
        const seats=[...TROOP_SEATS,...DOOR_PLACES],troops=__H.huey.group.children.filter(o=>o.name==='troop');
        window.__cabinInfo=()=>{
          __H.render(0);let finite=true,visible=0,inFrame=0;const p=new __H.THREE.Vector3();
          for(const m of troops){
            finite&&=m.matrixWorld.elements.every(Number.isFinite)&&Array.from(m.geometry.attributes.position.array).every(Number.isFinite);
            if(m.visible){visible++;p.set(0,.45,0);m.localToWorld(p);p.project(__H.camera);if(Math.abs(p.x)<1&&Math.abs(p.y)<1&&p.z>-1&&p.z<1)inFrame++;}
          }
          return {expected:seats.length,count:troops.length,visible,inFrame,finite,
            anchors:troops.every((m,i)=>m.position.x===seats[i].x&&m.position.z===seats[i].z&&m.rotation.y===seats[i].yaw+Math.PI),
            geometryShared:troops.every(m=>m.geometry===troops[0].geometry),
            hullLOD:__H.huey.parts.lod?Object.fromEntries(Object.entries(__H.huey.parts.lod).map(([k,v])=>[k,v.visible])):null};
        };return __cabinInfo();
      })()`);
      await h.expect('(()=>{const s=__cabinInfo();return s.count===s.expected && s.count>0 && s.visible===s.count && s.finite && s.anchors && s.geometryShared;})()', 'Huey preview populates every actual cabin/door anchor with shared production seated Marine geometry');
      await h.expect('__cabinInfo().inFrame>0', 'At least one seated Marine projects inside the cabin inspection view');
      await h.shot('cabin-production-troops-door');
      await h.eval('(__H.cam.yaw=1.920796,__H.cam.pitch=.12,__H.cam.dist=6.5,__H.cam.t.set(0,-.7,-.4),__H.camera.fov=35,__H.camera.updateProjectionMatrix(),__H.render(0))');
      await settle(h);
      await h.expect('__cabinInfo().finite && __cabinInfo().inFrame>0', 'Opposite cabin view retains finite seated Marines within the frame');
      await h.shot('cabin-production-troops-side');
      await h.eval('__cabinInfo()', 'Cabin preview scope: production geometry and seat placement; no embark/disembark simulation');
    }

    if (enabled('deck')) {
      await h.goto(`?debug&auto&kb&peace&nofog&voices=silent&res=.7&seed=1980&rk=${encodeURIComponent(RK)}`);
      await h.waitFor('window.__G?.war?.carrier?.parts?.crew?.members?.length>0 && __G.G.state==="play"', 60000);
      await h.eval(`(async()=>{
        const G=__G,T=G.THREE,carrier=G.war.carrier,crew=carrier.parts.crew,members=crew.members;
        const {RK}=await import('./js/renderkit/adopt.js');
        G.G.bench=true;G.G.state='paused';G.cockpitCam=false;G.say('');G.G.msgT=0;
        const style=document.createElement('style');style.textContent='body > :not(#gl):not(script):not(style){visibility:hidden!important}';document.head.appendChild(style);
        const camera=new T.PerspectiveCamera(40,innerWidth/innerHeight,.05,2500),render=G.renderer.render.bind(G.renderer);
        const selected=members.find(p=>p.jersey==='yellow')||members[0],at=new T.Vector3(),look=new T.Vector3();
        const state=window.__deck={crew,members,camera,figures:RK.on('figures'),mode:'near'};
        state.view=mode=>{
          state.mode=mode;const w=G.GR.toWorld(carrier,selected.x,selected.z),d=mode==='near'?2.8:180;
          const p=G.GR.toWorld(carrier,selected.x+d*.7,selected.z-d*.7),y=carrier.p.y+(selected.y??8);
          camera.position.set(p.x,y+(mode==='near'?1.4:70),p.z);camera.lookAt(w.x,y+1,w.z);
          camera.fov=mode==='near'?40:18;camera.updateProjectionMatrix();camera.updateMatrixWorld(true);
        };
        G.renderer.render=(scene,c)=>{
          if(c!==G.zCam)return render(scene,c);
          // Production visibility is distance-culled before rendering. An inspection camera must supply
          // that same distance to the production tick, otherwise the unrelated player camera hides the crew.
          const distance=Math.hypot(camera.position.x-carrier.p.x,camera.position.y-carrier.p.y,camera.position.z-carrier.p.z);
          carrier.parts.tick(0,G.war.time,distance);
          const r=render(scene,camera);
          // onBeforeRender has now observed this camera; advance the existing LOD partition, at frozen time.
          crew.update(0,G.war.time);return r;
        };
        state.info=()=>{
          crew.group.updateWorldMatrix(true,true);let finite=true,draws=0,inFrame=0;
          crew.group.traverseVisible(o=>{if(!o.matrixWorld.elements.every(Number.isFinite))finite=false;if(o.isInstancedMesh){draws+=o.count>0?1:0;for(let i=0;i<o.count*16;i++)if(!Number.isFinite(o.instanceMatrix.array[i]))finite=false;}});
          for(const m of members){at.set(m.x,(m.y??8)+1,m.z);crew.group.localToWorld(at);at.project(camera);if(Math.abs(at.x)<1&&Math.abs(at.y)<1&&at.z>-1&&at.z<1)inFrame++;}
          return {mode:state.mode,members:members.length,identity:crew.members===members,finite,draws,inFrame,visible:crew.group.visible,
            near:crew.people?.count??crew.J.count,far:crew.peopleFar?.count??0,hasLOD:!!crew.peopleFar,
            compiled:G.renderer.info.programs.every(p=>!p.diagnostics||p.diagnostics.runnable!==false)};
        };state.view('near');return {members:members.length,figures:state.figures};
      })()`);
      for (const mode of ['near','far']) {
        await h.eval(`__deck.view(${JSON.stringify(mode)})`);
        await settle(h);await settle(h);
        await h.expect('(()=>{const s=__deck.info();return s.identity&&s.members>0&&s.finite&&s.visible&&s.draws>0&&s.inFrame>0&&s.compiled;})()', `${mode}: actual carrier deck crew are finite, visible, instanced and compile`);
        await h.expect(`(()=>{const s=__deck.info();return !__deck.figures || (s.hasLOD&&s.near+s.far===s.members&&s.${mode}>0);})()`, `${mode}: active RenderKit deck LOD retains every persistent crew member`);
        await h.eval('__deck.info()', 'Actual paused carrier crew, inspection camera');
        await h.shot('deck-live-' + mode);
      }
    }
    await h.notblank();
  }
};
