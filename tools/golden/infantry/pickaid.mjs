import './_support/oracle.mjs';
import {exportGolden,plain,mulberry32} from './_support/common.mjs';
const I=await import('../../../game/js/units/infantry/inventory.js');
const {createMedical,REGIONS,REGION}=await import('../../../game/js/units/infantry/medical.js');
const {pickAid}=await import('../../../game/js/units/groundwar/fieldcare.js');
await exportGolden('infantry/pickaid',()=>{const cases=[];
for(const kit of ['period','modern','none'])for(const region of REGIONS)for(const kind of ['healthy','light','heavy','arterial','fracture','tq_failed','chest','shock','busy','dead'])for(const by of [{self:true,skill:'rifleman'},{self:false,skill:'rifleman'},{self:false,skill:'corpsman'}]){
 I.__goldenAllocation.set(1);const invs=kit==='none'?[I.newSoldier(),null]:kit==='period'?[I.loadout('rifleman'),I.loadout('corpsman')]:[I.loadoutRW(mulberry32(53)),I.loadout('corpsman')];const M=createMedical();
 if(['light','heavy','arterial','tq_failed'].includes(kind)){const type=kind==='tq_failed'?'arterial':kind;M.bleeds.push({id:1,region,zone:Object.keys(REGION[region].zones)[0],type,rate:type==='light'?15:300,ctl:region==='thorax'?'internal':region==='head'?'junctional':'tq',name:'FIXTURE',clot:0,ctrl:1,t:0,dressed:false,packed:false,stopped:false});M.nextId=2;}
 if(kind==='tq_failed'&&region.startsWith('arm')||kind==='tq_failed'&&region.startsWith('leg'))M.regions[region].tq.push({item:'cravat',occl:.3,ok:false,slip:.1,slipPerMin:.01,pain:20,t:5});
 if(kind==='fracture')M.regions[region].fracture='BONE';
 if(kind==='chest')M.ptx={open:true,sev:.45,sealed:false,vented:false,tension:.6,decompressed:0};
 if(kind==='shock'){M.vol=M.V0*.65;M.rbc=M.vol*.44;}
 if(kind==='busy')M.startTreatment({item:'morphine',region:'armL'});
 if(kind==='dead'){M.dead=true;M.cause='fixture';}
 const aid=pickAid(M,invs,by),out=aid?{...aid,item:typeof aid.item==='string'?{special:aid.item}:{uid:aid.item.uid}}:null;
 cases.push({name:`${kit}/${region}/${kind}/${by.self?'self':by.skill}`,input:{medical:plain(M),inventories:invs.map(v=>v?plain(v):null),by},output:plain(out)});
}
return cases;});
