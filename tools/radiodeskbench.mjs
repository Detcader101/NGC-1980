#!/usr/bin/env node
// Real DOM and parser/transaction integration on a lightweight fixture. No game renderer or microphone.
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import puppeteer from 'puppeteer-core';
import {sourceInfo,stamp} from './evidence.mjs';
const root=path.resolve(import.meta.dirname,'..'),out=path.join(root,'tools/runs',stamp()+'-radiodesk');fs.mkdirSync(out,{recursive:true});
const checks=[],errors=[];const check=(ok,label,data)=>{checks.push({ok:!!ok,label,data});console.log((ok?'PASS ':'FAIL ')+label);if(!ok)throw Error(label);};
const html=`<!doctype html><html><head><title>Command radio interaction fixture</title><style>body{margin:0;background:#263b43;color:#c6d0cd;font:14px system-ui}main{padding:32px;max-width:420px}h1{font-size:22px}</style></head><body><main><h1>Command radio interaction fixture</h1><p>Production radio panel, parser and resource transactions with scripted carrier, logistics and air delivery controllers. No live world, microphone or speech synthesis.</p></main><script type="module">
import {createCommandPanel} from '/js/voice/commandpanel.js';
import {createCommandNet} from '/js/voice/commandnet.js';
import {createRadioOperations} from '/js/voice/operations.js';
import {createBaseStation} from '/js/voice/basestation.js';
import {createFleet} from '/js/units/commander/fleet.js';
const island={name:'SANDBAR',owner:1,pad:{x:100,z:200}},second={name:'CLEARWATER',owner:1,pad:{x:300,z:400}},hostile={name:'CINDER',owner:2,pad:{x:500,z:600}};
const islands=[island,second,hostile],carrier={p:{x:0,z:0}},loop={};loop.self=loop;carrier.mesh=loop;
const fleet=createFleet(),store={mat:500,fuel:100},out={c130:false,sr71:false};
window.fixture={executed:0,board:0,mic:0,allowed:true,keys:0,repairs:0,repairWhy:'',repairPhase:'active',sorties:0};
addEventListener('keydown',()=>fixture.keys++);
const voices={vol:6,stop(){},speak(){},speechInfo:()=>({backend:'Fixture',voices:['One','Two','Three']})};
const war={carrier,islands,units:[],allow:()=>true,orderCarrier(x,z){fixture.executed++;carrier.goal=[x,z];return true;}};
const airdrop={runs:[],can:()=>'',order(type,I){this.runs.push({type,I,call:'RAIDER 22',phase:'inbound'});return '';}};
const roster=['m151','m35','m113'].map(id=>({id,out:()=>false,airdropWhy:()=>''}));
const baseOps={L:{name:'WESTGATE'},defs:{c130:{},sr71:{}},status:id=>out[id]?'ON THE RAMP':'IN THE HANGAR'};
const baseRoster=['c130','sr71'].map(id=>({id,out:()=>out[id],can:()=>''}));
const baseStation=createBaseStation({baseOps,fleet,roster:baseRoster,store,gate:()=>'',deploy:id=>{
  if(!fleet.has(id)&&fleet.buy(id,store))return false;if(!fleet.take(id))return false;fixture.sorties++;out[id]=true;return true;
}});
const logistics={check:()=>fixture.repairWhy,request(){fixture.repairs++;return {ok:true};},status:()=> 'Repair team dispatched.',watch:()=>({state:fixture.repairPhase,detail:'Field support.'})};
const operations=createRadioOperations({war,roster,fleet,store,airdrop,airCost:10,logistics,baseStation});
const net=createCommandNet({war,roster:[],islands,allowed:()=>fixture.allowed,voices,operations});
window.desk=createCommandPanel({net,allowed:()=>fixture.allowed,voices,places:islands,openBoard:()=>fixture.board++});
Object.assign(fixture,{war,fleet,store,airdrop,island,second,hostile,out,
  resources:()=>JSON.stringify({mat:store.mat,n:fleet.n,bought:fleet.bought,log:fleet.log}),
  resetOperations(){net.reset();fleet.reset();store.mat=500;war.islands=islands;island.owner=second.owner=1;hostile.owner=2;airdrop.runs.length=0;
    this.repairs=this.sorties=0;this.repairWhy='';this.repairPhase='active';out.c130=out.sr71=false;desk.open('orders');desk.update(1);}
});
Object.defineProperty(navigator.mediaDevices,'getUserMedia',{configurable:true,value:async()=>{fixture.mic++;throw Error('Physical microphone must not open.');}});
desk.update(.1);desk.open();window.ready=true;
</script></body></html>`;
const server=http.createServer((req,res)=>{const url=new URL(req.url,'http://localhost').pathname;if(url==='/'){res.setHeader('Content-Type','text/html');return res.end(html);}if(url==='/version.json'){res.setHeader('Content-Type','application/json');return res.end('{"speech":null}');}if(url==='/favicon.ico'){res.statusCode=204;return res.end();}const file=path.join(root,'game',url);if(!file.startsWith(path.join(root,'game')+path.sep)){res.statusCode=403;return res.end();}fs.readFile(file,(err,b)=>{if(err){res.statusCode=404;res.end();}else{res.setHeader('Content-Type','text/javascript');res.end(b);}});});
await new Promise(r=>server.listen(0,'127.0.0.1',r));let browser;
try{
  browser=await puppeteer.launch({executablePath:process.env.CHROME_PATH,headless:true,defaultViewport:{width:1280,height:800},args:['--no-first-run','--mute-audio']});
  const page=await browser.newPage();page.on('pageerror',e=>errors.push(e.message));page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
  await page.goto('http://127.0.0.1:'+server.address().port,{waitUntil:'networkidle0'});await page.waitForFunction('window.ready');
  check(await page.evaluate(()=>fixture.mic===0&&!desk.rec.active),'Opening the desk never opens a microphone');
  check(await page.evaluate(()=>desk.compose('carrier','proceed','SANDBAR')&&document.querySelector('[data-preview]').textContent==='Albatross, this is Command. Proceed to SANDBAR. Over.'),'Assisted destination selection prepares the exact addressed call');
  check(await page.evaluate(()=>fixture.executed===0),'Selecting a task does not execute it');
  await page.click('[data-send]');
  check(await page.evaluate(()=>fixture.executed===0&&desk.net.pending().length===1),'Written request reaches production parser and waits for readback');
  await page.screenshot({path:path.join(out,'readback-desktop.png')});
  await page.click('[data-again]');
  check(await page.evaluate(()=>fixture.executed===0&&desk.net.pending().length===1),'Say again repeats a readback without sending the order');
  await page.click('[data-correct]');
  check(await page.evaluate(()=>fixture.executed===1&&desk.net.pending().length===0&&desk.net.tasks[0].state==='active'),'Correct executes the requested carrier order once');
  await page.click('[data-tab="tasks"]');
  check(await page.evaluate(()=>document.querySelector('[data-tasks]').textContent.includes('Under way toward SANDBAR')),'Mission ledger displays the actual task outcome without serializing live world objects');
  await page.screenshot({path:path.join(out,'mission-desktop.png')});
  await page.click('[data-tab="traffic"]');
  check(await page.evaluate(()=>document.querySelector('[data-traffic]').textContent.includes('I read back.')&&document.querySelector('[data-traffic]').textContent.includes('Correct. Over.')),'Traffic shows the request, readback and confirmation');
  await page.click('[data-tab="settings"]');await page.click('[data-bind-key]');await page.keyboard.press('v');
  check(await page.evaluate(()=>desk.ptt.key==='KeyV'&&fixture.mic===0),'PTT rebinding remains available without capturing audio');
  await page.evaluate(()=>desk.open('orders'));await page.focus('input[name=call]');await page.keyboard.type('v');
  check(await page.evaluate(()=>fixture.mic===0&&fixture.keys===0),'Typed radio input owns its keys and never activates bound PTT');
  await page.$eval('input[name=call]',e=>e.value='Albatross, hold position.');await page.$eval('form',e=>e.requestSubmit());
  check(await page.evaluate(()=>!desk.net.last.ok&&fixture.executed===1),'Invalid manual procedure is rejected by the same parser');
  await page.evaluate(()=>{desk.compose('carrier','proceed','SANDBAR');desk.net.tasks.length=0;});await page.click('[data-send]');await page.click('[data-disregard]');
  check(await page.evaluate(()=>fixture.executed===1&&desk.net.pending().length===0&&desk.net.tasks[0].state==='cancelled'),'Disregard withdraws an unconfirmed request without executing it');

  await page.evaluate(()=>{fixture.resetOperations();fixture.before=fixture.resources();});
  check(await page.evaluate(()=>!document.querySelector('[data-drop-requests]').hidden&&!document.querySelector('[data-base-sorties]').hidden&&![...document.querySelector('[data-drop-choice]').options].some(o=>o.textContent.includes('CINDER'))),'Repair, heavy delivery and WESTGATE shortcuts appear; hostile destinations are excluded');
  await page.click('[data-repair-drop]');
  check(await page.evaluate(()=>fixture.repairs===0&&fixture.resources()===fixture.before&&desk.net.pending()[0]?.station==='control:supply'&&desk.net.pending()[0]?.body==='Request fuel and field repair'),'Repair shortcut sends an addressed pending request without spending or dispatching');
  await page.click('[data-disregard="control:supply"]');
  check(await page.evaluate(()=>fixture.repairs===0&&fixture.resources()===fixture.before&&!desk.net.pending().length&&desk.net.tasks.at(-1).state==='cancelled'),'Disregard cancels a repair shortcut safely');
  await page.click('[data-repair-drop]');await page.click('[data-correct="control:supply"]');
  check(await page.evaluate(()=>fixture.repairs===1&&fixture.resources()===fixture.before&&desk.net.tasks.at(-1).state==='active'),'Correct dispatches the existing repair controller once');
  check(await page.evaluate(()=>{desk.submit([{transcript:'Supply, this is Command. Correct. Over.',confidence:1}]);return !desk.net.last.ok&&fixture.repairs===1;}),'Duplicate repair confirmation cannot dispatch a second team');
  await page.evaluate(()=>fixture.resetOperations());await page.click('[data-repair-drop]');
  await page.evaluate(()=>{fixture.repairWhy='Land the Huey first.';});await page.click('[data-correct="control:supply"]');
  check(await page.evaluate(()=>!desk.net.last.ok&&fixture.repairs===0&&desk.net.tasks.at(-1).state==='failed'),'Repair eligibility is checked again at confirmation');

  const truckKey=JSON.stringify(['airdrop:m35','CLEARWATER']),jeepKey=JSON.stringify(['airdrop:m151','SANDBAR']);
  await page.evaluate(()=>fixture.resetOperations());await page.select('[data-drop-choice]',truckKey);
  await page.evaluate(()=>{fixture.war.islands=[fixture.second,fixture.island,fixture.hostile];fixture.fleet.n.m35=0;desk.update(1);desk.update(1);fixture.before=fixture.resources();});
  check(await page.evaluate(key=>{const s=document.querySelector('[data-drop-choice]');return s.value===key&&s.selectedOptions[0].textContent.includes('30 materiel')&&fixture.airdrop.runs.length===0;},truckKey),'Heavy cargo action and destination survive roster reorder, changed price and repeated refresh without dispatch');
  await page.click('[data-drop-send]');
  check(await page.evaluate(()=>fixture.resources()===fixture.before&&fixture.airdrop.runs.length===0&&desk.net.pending()[0]?.body==='Request air drop truck at CLEARWATER'&&desk.net.last.reason.includes('30 materiel')&&document.querySelector('[data-preview]').textContent==='Transport, this is Command. Request air drop truck at CLEARWATER. Over.'),'Cargo shortcut reads back the selected destination and replacement-plus-flight cost before mutation');
  await page.screenshot({path:path.join(out,'delivery-readback-desktop.png')});
  await page.click('[data-correct="control:transport"]');
  check(await page.evaluate(()=>fixture.airdrop.runs.length===1&&fixture.airdrop.runs[0].type==='m35'&&fixture.airdrop.runs[0].I===fixture.second&&fixture.store.mat===470&&fixture.fleet.n.m35===0&&fixture.fleet.bought.m35===1&&desk.net.tasks.at(-1).state==='active'),'Confirmed truck drop buys one replacement and spends the flight cost exactly once at the chosen island');
  check(await page.evaluate(()=>{fixture.before=fixture.resources();desk.submit([{transcript:'Transport, this is Command. Correct. Over.',confidence:1}]);return !desk.net.last.ok&&fixture.resources()===fixture.before&&fixture.airdrop.runs.length===1;}),'Repeated cargo confirmation cannot consume another vehicle or flight');
  await page.click('[data-drop-send]');
  check(await page.evaluate(()=>!desk.net.last.ok&&fixture.airdrop.runs.length===1&&fixture.resources()===fixture.before),'Repeating an active cargo request cannot create a duplicate mission');

  await page.evaluate(()=>{fixture.resetOperations();fixture.before=fixture.resources();});await page.select('[data-drop-choice]',jeepKey);await page.click('[data-drop-send]');await page.click('[data-disregard="control:transport"]');
  check(await page.evaluate(()=>fixture.airdrop.runs.length===0&&fixture.resources()===fixture.before&&desk.net.tasks.at(-1).state==='cancelled'),'Disregarded cargo request preserves reserves and materiel');
  await page.click('[data-drop-send]');await page.click('[data-correct="control:transport"]');
  check(await page.evaluate(()=>fixture.airdrop.runs.length===1&&fixture.airdrop.runs[0].I===fixture.island&&fixture.fleet.n.m151===1&&fixture.fleet.bought.m151===0&&fixture.store.mat===490),'A stocked jeep uses one reserve and only the ten-materiel flight charge');

  for(const change of ['hostile','removed']){
    await page.evaluate(()=>{fixture.resetOperations();fixture.before=fixture.resources();});await page.select('[data-drop-choice]',truckKey);
    await page.evaluate(change=>{if(change==='hostile')fixture.second.owner=2;else fixture.war.islands=fixture.war.islands.filter(I=>I!==fixture.second);},change);
    await page.click('[data-drop-send]');
    check(await page.evaluate(()=>!desk.net.pending().length&&fixture.airdrop.runs.length===0&&fixture.resources()===fixture.before&&document.querySelector('output').textContent.includes('Request unavailable')),'Stale quick selection cannot transmit to a '+change+' destination');
    await page.evaluate(()=>{fixture.resetOperations();fixture.before=fixture.resources();});await page.select('[data-drop-choice]',truckKey);await page.click('[data-drop-send]');
    await page.evaluate(change=>{if(change==='hostile')fixture.second.owner=2;else fixture.war.islands=fixture.war.islands.filter(I=>I!==fixture.second);},change);
    await page.click('[data-correct="control:transport"]');
    check(await page.evaluate(()=>!desk.net.last.ok&&!desk.net.pending().length&&fixture.airdrop.runs.length===0&&fixture.resources()===fixture.before&&['failed','cancelled'].includes(desk.net.tasks.at(-1).state)),'Destination becoming '+change+' after readback cannot dispatch or spend');
  }
  await page.evaluate(()=>fixture.resetOperations());await page.select('[data-drop-choice]',truckKey);await page.click('[data-drop-send]');
  await page.evaluate(()=>{fixture.fleet.take('m35');fixture.before=fixture.resources();});await page.click('[data-correct="control:transport"]');
  check(await page.evaluate(()=>!desk.net.last.ok&&desk.net.tasks.at(-1).state==='cancelled'&&fixture.resources()===fixture.before&&fixture.airdrop.runs.length===0),'A reserve consumed after readback changes the quote and requires a new request');

  for(const id of ['c130','sr71']){
    await page.evaluate(()=>{fixture.resetOperations();fixture.before=fixture.resources();});await page.click('[data-sortie="'+id+'"]');
    check(await page.evaluate(()=>fixture.sorties===0&&fixture.resources()===fixture.before&&desk.net.pending()[0]?.station==='control:westgate'),'WESTGATE '+id+' shortcut waits for readback before dispatch');
    await page.click('[data-correct="control:westgate"]');
    check(await page.evaluate(id=>fixture.sorties===1&&fixture.out[id]&&fixture.fleet.n[id]===0&&fixture.store.mat===500,id),'WESTGATE '+id+' confirmation consumes its reserve once');
  }

  await page.setViewport({width:390,height:844});await page.evaluate(()=>fixture.resetOperations());
  const layout=await page.evaluate(()=>{const p=document.querySelector('.radio-desk').getBoundingClientRect(),f=document.querySelector('.radio-foot').getBoundingClientRect(),pages=document.querySelector('.radio-pages');return{overflow:document.documentElement.scrollWidth>innerWidth||pages.scrollWidth>pages.clientWidth,panel:p.toJSON(),footer:f.toJSON(),scrolling:pages.scrollHeight>pages.clientHeight,sections:['[data-base-sorties]','[data-drop-requests]','[data-heavy-drop]'].map(s=>({selector:s,visible:!document.querySelector(s).hidden})),controls:[...document.querySelectorAll('[data-sortie],[data-repair-drop],[data-drop-choice],[data-drop-send]')].map(e=>({selector:e.getAttribute('aria-label')||e.textContent,rect:e.getBoundingClientRect().toJSON()}))};});
  check(!layout.overflow&&layout.panel.x>=0&&layout.panel.right<=390&&layout.footer.bottom<=844&&layout.scrolling&&layout.sections.every(s=>s.visible)&&layout.controls.every(c=>c.rect.x>=layout.panel.x&&c.rect.right<=layout.panel.right),'390px layout includes visible sortie/delivery sections, scrollable orders and an unclipped footer',layout);
  await page.screenshot({path:path.join(out,'orders-mobile.png')});
  await page.$eval('[data-drop-send]',e=>e.scrollIntoView({block:'center'}));
  check(await page.evaluate(()=>{const b=document.querySelector('[data-drop-send]').getBoundingClientRect(),p=document.querySelector('.radio-pages').getBoundingClientRect(),f=document.querySelector('.radio-foot').getBoundingClientRect();return b.top>=p.top&&b.bottom<=p.bottom&&f.bottom<=innerHeight;}),'Mobile cargo request remains reachable by scrolling without displacing the footer');
  await page.screenshot({path:path.join(out,'delivery-mobile.png')});
  await page.click('[data-tab="settings"]');await page.screenshot({path:path.join(out,'settings-mobile.png')});
  await page.keyboard.press('Escape');check(await page.evaluate(()=>!desk.isOpen&&!desk.rec.active),'Escape closes the panel and cancels unfinished input');
  await page.evaluate(()=>desk.open('orders'));await page.click('[data-board]');check(await page.evaluate(()=>fixture.board===1&&!desk.isOpen),'Legacy fleet board opens through a single explicit handoff');
  check(errors.length===0,'No browser errors',errors);
}catch(e){errors.push(e.message);console.error(e.stack);}finally{if(browser)await browser.close();await new Promise(r=>server.close(r));}
fs.writeFileSync(path.join(out,'result.json'),JSON.stringify({ok:!errors.length,source:sourceInfo(root),checks,errors},null,2));console.log(`${checks.filter(x=>x.ok).length}/${checks.length}; ${out}`);process.exitCode=errors.length?1:0;
