import {S,soldierAdapter} from './_support/state.mjs';
import {exportGolden,pure,trace} from './_support/common.mjs';
await exportGolden('infantry/soldier',()=>{
  const cases=[pure('body','BODY',[],S.BODY),pure('speeds','SPEED',[],S.SPEED),pure('transitions','STANCE_T',[],S.STANCE_T)];
  for(const load of [0,25,40]) for(const env of [{},{slopeZ:-.35},{step:.18},{water:2,surface:'water'},{headroom:1.1}]) {
    const commands=Array.from({length:90},(_,n)=>({dt:1/30,env,input:{move:n<65?[n%2?.2:0,1]:[0,0],walk:n<15,sprint:n>=15&&n<30,ads:n>=30&&n<45,stance:n===32?'crouch':n===49?'prone':n===68?'stand':null,look:[.002,-.001],lean:n>70?.6:0,holdBreath:n>75,jump:n===10}}));
    cases.push(trace(`body/${load}/${JSON.stringify(env)}`,{load,seed:1980},commands,soldierAdapter));
  }return cases;
});
