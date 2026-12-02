#!/usr/bin/env node
// Decode saved MP4s into sixteen-frame sheets, or combine matched PNGs. Run after scene browsers close.
import fs from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';
import puppeteer from 'puppeteer-core';
const args=process.argv.slice(2),pairs=args[0]==='--pairs';
if((pairs&&args.length!==4)||(!pairs&&args.length!==2))throw Error('usage: infantryclipreview.mjs RUN OUT | --pairs BEFORE AFTER OUT');
const out=path.resolve(args.at(-1));fs.mkdirSync(out,{recursive:true});
const browser=await puppeteer.launch({executablePath:process.env.CHROME_PATH,headless:true,args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const page=await browser.newPage(),rows=[];
try{
  if(pairs){
    const before=path.resolve(args[1]),after=path.resolve(args[2]),scene=JSON.parse(fs.readFileSync(path.join(before,'result.json'))).name;
    for(const f of fs.readdirSync(before).filter(f=>/^\d+-.*\.png$/.test(f)&&!(/-(contact|poster)\.png$/.test(f)&&fs.existsSync(path.join(before,f.replace(/-(contact|poster)\.png$/,'.mp4')))))){
      if(!fs.existsSync(path.join(after,f)))throw Error('Missing matched after PNG: '+f);
      const png=await page.evaluate(async(a,b,labels)=>{
        const load=src=>new Promise((resolve,reject)=>{const i=new Image();i.onload=()=>resolve(i);i.onerror=reject;i.src='data:image/png;base64,'+src;});
        const [x,y]=await Promise.all([load(a),load(b)]),w=768,h=w*x.height/x.width,c=document.createElement('canvas');c.width=w*2;c.height=h+76;const g=c.getContext('2d');g.fillStyle='#101b23';g.fillRect(0,0,c.width,c.height);g.fillStyle='white';g.font='16px sans-serif';
        for(const [i,img] of [x,y].entries()){g.drawImage(img,i*w,76,w,h);g.fillText((i?'AFTER: ':'BEFORE: ')+labels[i],i*w+12,25,w-24);g.fillText(labels[2],i*w+12,53,w-24);}return c.toDataURL('image/png').split(',')[1];
      },fs.readFileSync(path.join(before,f)).toString('base64'),fs.readFileSync(path.join(after,f)).toString('base64'),[path.basename(before),path.basename(after),scene+' / '+f]);
      const file=f.replace('.png','-pair.png');fs.writeFileSync(path.join(out,file),Buffer.from(png,'base64'));rows.push({file,before:path.join(before,f),after:path.join(after,f)});
    }
  }else{
    const run=path.resolve(args[0]),scene=JSON.parse(fs.readFileSync(path.join(run,'result.json'))).name;
    for(const f of fs.readdirSync(run).filter(f=>f.endsWith('.mp4'))){
      const bytes=fs.readFileSync(path.join(run,f)),label=scene+' / '+path.basename(run)+' / '+f;
      const r=await page.evaluate(async(b64,label)=>{
        const video=document.createElement('video');video.muted=true;video.preload='auto';document.body.append(video);
        await new Promise((resolve,reject)=>{video.onloadeddata=resolve;video.onerror=()=>reject(Error('MP4 decode failed'));video.src='data:video/mp4;base64,'+b64;});
        const w=384,h=Math.round(w*video.videoHeight/video.videoWidth),row=h+26,c=document.createElement('canvas');c.width=4*w;c.height=4*row+40;const g=c.getContext('2d');g.fillStyle='#101b23';g.fillRect(0,0,c.width,c.height);g.fillStyle='white';g.font='16px sans-serif';g.fillText(label,12,26,c.width-24);const times=[];
        for(let i=0;i<16;i++){const t=video.duration*(.01+.98*i/15);await new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(Error('Seek timed out')),20000);video.onseeked=()=>{clearTimeout(timer);resolve();};video.currentTime=t;});const x=i%4*w,y=40+Math.floor(i/4)*row;g.drawImage(video,x,y,w,h);g.fillText(t.toFixed(3)+' s',x+10,y+h+19);times.push(t);}
        const r={png:c.toDataURL('image/png').split(',')[1],duration:video.duration,width:video.videoWidth,height:video.videoHeight,times};video.remove();return r;
      },bytes.toString('base64'),label);
      const file=f.replace('.mp4','-16.png');fs.writeFileSync(path.join(out,file),Buffer.from(r.png,'base64'));delete r.png;rows.push({file,run,clip:f,sha256:createHash('sha256').update(bytes).digest('hex'),decodedFrames:16,...r});
    }
  }
  fs.writeFileSync(path.join(out,pairs?'pairs.json':'decoded-clips.json'),JSON.stringify(rows,null,2)+'\n');console.log(`${rows.length} ${pairs?'PNG pairs':'decoded sixteen-frame sheets'}: ${out}`);
}finally{await browser.close();}
