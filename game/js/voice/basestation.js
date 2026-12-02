// Airfield radio requests use the existing command-board deployment transaction. No spawning or spending here.
export function createBaseStation({baseOps, fleet, roster, store, gate, deploy}) {
  const name=baseOps.L.name, call='Westgate', ids=['c130','sr71'], labels={c130:'C-130',sr71:'SR-71'};
  const row=id=>roster.find(r=>r.id===id);
  const cost=id=>fleet.has(id)?0:fleet.type(id)?.cost;
  function check(id) {
    const r=row(id),def=baseOps.defs[id],type=fleet.type(id);
    if(!r||!def||!type)return 'Aircraft unavailable at '+name+'.';
    if(r.out())return labels[id]+' already assigned. Use the Fleet board to take control.';
    const why=gate(id)||r.can({kind:'airbase',name});
    if(why)return why;
    return (store.mat||0)<cost(id)?'Insufficient materiel for a replacement aircraft.':'';
  }
  return () => ({id:'control:westgate',call,aliases:[name],channel:'air',role:'tower',who:'westgate-ops',net:'uhf',
    label:'Airbase operations · player sorties',identity:baseOps,
    status:()=>ids.map(id=>labels[id]+': '+baseOps.status(id)).join('. ')+'.',
    orders:ids.map(id=>({action:'sortie:'+id,label:'Request '+labels[id]+' sortie',
      body:'Request '+labels[id]+' sortie from '+call,destination:name,cost:cost(id),requiresReadback:true,
      validate:()=>check(id),execute:()=>{
        const why=check(id);if(why)return {ok:false,reason:why};
        // commander.deploy owns buying/taking a reserve, leaving the current craft and baseOps.deploy.
        const ok=deploy(id);
        if(!ok)return {ok:false,reason:'Aircraft could not be assigned. Check the Fleet board.'};
        return {ok:true,detail:labels[id]+' sortie assigned at '+name+'. You have control. '+baseOps.status(id)+'.'};
      }}))});
}
