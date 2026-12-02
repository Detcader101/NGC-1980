
    uniform float uNatK, uNatR;
    float rnBand(float pf, float freq){ return 1.-smoothstep(.22,.65,pf*freq); }
    void rnDetail(inout vec3 c, inout vec3 n, vec3 P, float wG, float wR, float wS, float wSoil, float wSn, float sl, float dist, float t){
      vec2 xz=P.xz; float pf=max(length(dFdx(xz)),length(dFdy(xz)));
      // --- every distance (cheap): dry summer grass and bare soil in patches, so a hillside is not one green
      float dry=smoothstep(.5,.82,rkN2(xz*.06+11.)*.8+rkN2(xz*.31+2.)*.2);
      float soil=smoothstep(.72,.84,rkN2(xz*.19+3.)*.72+rkN2(xz*.83+9.)*.28+sl*.35);
      vec3 straw=vec3(.56,.52,.3)*(.9+.2*rkN2(xz*.7));
      c=mix(c,mix(c,straw,.6),dry*wG);
      c=mix(c,vec3(.43,.36,.25)*(.85+.3*rkN2(xz*1.3)),soil*wG*.6);
      // --- the shore: the dark intertidal band on rock (weed and wet stone), wet sand that comes and goes with the swash
      float tide=1.15+.25*rkN2(xz*.15)+.08*sin(t*.4+xz.x*.03);
      float inter=(1.-smoothstep(tide-.35,tide,P.y))*wR;
      c=mix(c,mix(vec3(.11,.12,.09),vec3(.16,.2,.11),rkN2(xz*1.7))*(.8+.4*rkN2(xz*5.)),inter*.85);
      float swash=.35+.18*sin(t*.55+rkN2(xz*.05)*6.)+.2*rkN2(xz*.4);
      float wet=(1.-smoothstep(swash*.4,swash+.1,P.y))*wS;
      c*=1.-.22*wet;
      if(dist>uNatR||uNatK<=0.) return;
      float near=(1.-smoothstep(uNatR*.6,uNatR,dist))*uNatK;
      // --- grass grain: two crossed streak noises (blades), and a bump field that tilts the normal
      float fG=rnBand(pf,3.5)*near*wG*(1.-soil*.6);
      if(fG>.01){
        vec2 q=vec2(xz.x*.8+xz.y*.6,-xz.x*.6+xz.y*.8);
        float bl=rkN2(vec2(q.x*6.,q.y*1.4))*.55+rkN2(vec2(q.y*7.,q.x*1.7)+4.)*.45;
        c*=mix(1.,.8+.4*bl,fG);
        float e=.12, b0=rkN2(xz*2.1)+.5*rkN2(xz*5.3), bx=rkN2((xz+vec2(e,0.))*2.1)+.5*rkN2((xz+vec2(e,0.))*5.3), bz=rkN2((xz+vec2(0.,e))*2.1)+.5*rkN2((xz+vec2(0.,e))*5.3);
        n=normalize(n+vec3(b0-bx,0.,b0-bz)/e*.045*fG);
      }
      // --- pebbles on soil, sand and rock: a jittered dot per 0.4 m cell, a little dome that catches the light
      float fP=rnBand(pf,10.)*near*clamp(wSoil+soil*wG+wS*.12+wR*.8,0.,1.);
      if(fP>.01){
        vec2 g=xz*2.5, gi=floor(g), gf=fract(g)-.5; float hs=rkH2(gi);
        vec2 o=(vec2(rkH2(gi+7.1),rkH2(gi+13.3))-.5)*.5; float rr=.1+.16*rkH2(gi+3.7);
        vec2 dv=(gf-o)/rr; float pb=(1.-smoothstep(.65,1.,length(dv)))*step(.45,hs)*fP;
        c=mix(c,mix(vec3(.55,.53,.5),vec3(.72,.7,.66),rkH2(gi+1.9))*(wR>.5?.8:1.),pb*.75);
        c*=1.-.1*fP*step(.45,hs)*smoothstep(.8,1.,length(dv))*(1.-smoothstep(1.,1.25,length(dv)));
        n=normalize(n+vec3(dv.x,0.,dv.y)*pb*.5);
      }
      // --- rock: strata (bands of differing tone), dark undercuts below each ledge, vertical joints, ledge tops tilted up
      float fR=near*wR;
      if(fR>.01){
        float sy0=P.y*.6+rkN2(xz*.05)*3.+rkN2(xz*.45)*.4, layer=floor(sy0), sy=layer+pow(fract(sy0),.6+.9*rkH2(vec2(layer,2.1))), st=fract(sy);
        float steep=smoothstep(.25,.6,sl);
        float tone=.86+.28*rkH2(vec2(layer,7.3));
        float under=(1.-smoothstep(0.,.18,st))*steep, ledge=smoothstep(.75,.95,st)*steep;
        vec2 hd=length(n.xz)>1e-3?normalize(n.xz):vec2(1.,0.);
        float joint=smoothstep(.82,.95,rkN2(vec2(dot(xz,vec2(-hd.y,hd.x))*1.6,P.y*.25+layer*3.)))*steep*rnBand(pf,1.6);
        c*=mix(1.,tone*(1.-.5*under)*(1.-.45*joint)*(1.+.12*ledge),fR);
        n=normalize(n+vec3(0.,(ledge*.9-under*.6)*fR*rnBand(pf,.9),0.)+vec3(hd.x,0.,hd.y)*under*.3*fR);
        float gr=rnBand(pf,4.)*fR; if(gr>.01){ float e=.15, r0=rkN2(xz*3.)+rkN2(vec2(xz.x,P.y)*2.3)*.5, rx=rkN2((xz+vec2(e,0.))*3.)+rkN2(vec2(xz.x+e,P.y)*2.3)*.5, rz=rkN2((xz+vec2(0.,e))*3.)+rkN2(vec2(xz.x,P.y)*2.3)*.5;
          c*=1.+(r0-.75)*.18*gr; n=normalize(n+vec3(r0-rx,0.,r0-rz)/e*.08*gr); }
      }
      // --- sand: ripples on the dry sand, a faint sheen on the wet
      float fS=rnBand(pf,3.)*near*wS*(1.-wet);
      if(fS>.01){ float rp=sin(dot(xz,vec2(.8,.6))*3.+rkN2(xz*.6)*4.); n=normalize(n+vec3(.8,0.,.6)*cos(dot(xz,vec2(.8,.6))*3.+rkN2(xz*.6)*4.)*.06*fS); c*=1.+rp*.04*fS; }
      // --- snow: wind crust (a faint bump only)
      if(wSn>.01){ float fN=rnBand(pf,1.5)*near*wSn; n=normalize(n+vec3(rkN2(xz*1.5)-.5,0.,rkN2(xz*1.5+9.)-.5)*.12*fN); }
    }
    // the swash lace: a thin broken foam line that runs up the sand and slides back (sea side, near the eye)
    float rnLace(vec2 p, float d, float t, float dist){
      if(dist>uNatR*1.4||d>.9) return 0.;
      float run=.18+.22*(.5+.5*sin(t*.55+rkN2(p*.05)*6.));
      float edge=1.-smoothstep(0.,.08,abs(d-run*.9));
      float lace=smoothstep(.45,.7,rkN2(p*1.3+vec2(t*.2,-t*.13))*.6+rkN2(p*4.1-t*.3)*.4);
      return clamp(edge*.9+(1.-smoothstep(0.,run,d))*lace*.55,0.,1.)*(1.-smoothstep(uNatR,uNatR*1.4,dist));
    }
