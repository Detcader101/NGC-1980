// Controlled rendered-frame samples. Preview cost only; not a live-squad or GPU qualification.
export default {name:'figure-quality-cost',seed:1980,query:'dev/people.html?debug&rk=all&res=1',run:async h=>{
 await h.waitFor('window.__H?.set && window.__BENCH',60000);
 for(const view of ['stand','seated']){
  await h.eval(`__H.set('${view}',{detail:1,time:0,play:false})`);
  await h.benchmark('near-'+view,{frames:30,warmup:10,timeoutMs:120000});
 }
 await h.goto('dev/huey.html?ui=0&troops=1&rk=all&cam=-1.320796,.05,2.4,0,-.45,-.2&s=%7B%22nr%22%3A0%2C%22run%22%3Afalse%2C%22n1%22%3A0%2C%22cargoDoor%22%3A1%7D');
 await h.waitFor('window.__H?.huey && window.__H.renderer',60000);
 await h.eval(`(window.__BENCH={renderer:__H.renderer,host:'huey-cabin-preview',mode:'preview',state:'paused'},true)`);
 await h.benchmark('baked-cabin',{frames:30,warmup:10,timeoutMs:120000});
}};
