// The stock has thickness behind its butt anchor. Keep it outside the vest at the shoulder,
// and outside the right shoulder when prone. The body carries the muzzle through the transition.
export function clearRifle(sk,prone,ads){
  const g=sk.weaponModel.group;
  g.position.x+=.25*prone;
  g.position.y+=.04*prone+.12*ads;
  g.position.z-=.08*(1-prone);
  g.updateMatrixWorld(true);
}
