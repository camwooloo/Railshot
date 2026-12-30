import {parts,extraDefs} from './body.mjs';import fs from 'fs';import {face,getDefs,H,brush,rnd} from './face.mjs';const {P,R,f}=H;
// a lock: guide points, width, highlight place, tone (0 far .. 1 near)
export const locks=[],clumps=[];
const cr=(P,t)=>{const n=P.length-1,s=Math.min(Math.floor(t*n),n-1),u=t*n-s;const g=i=>P[Math.max(0,Math.min(n,i))];const p=[g(s-1),g(s),g(s+1),g(s+2)];return[0,1].map(j=>{const[a,b,c,d]=p.map(q=>q[j]);return .5*(2*b+(c-a)*u+(2*a-5*b+4*c-d)*u*u+(3*b-a-3*c+d)*u*u*u)})};
export function lock(layer,pts,w,o={}){locks.push({layer,pts,w,hl:o.hl??.35,tone:o.tone??1,soft:o.soft??0,root:o.root??.35,tip:o.tip??1.0,seed:rnd()})}

// a big pointed lock with finer ones inside it that part near the tip
export function clump(layer,pts,w,n,o={}){ clumps.push({layer,points:pts,width:w,fine:n,loose:o.fly??1,wave:o.wave??0,tone:+(o.tone??1).toFixed(2),shine:+(o.hl??.35).toFixed(2),root:o.root??.35});const amp=o.wave??0,ph=R(0,6.28),m=9;const curve=(u,k,split)=>{const q=[];for(let j=0;j<m;j++){const t=j/(m-1),tt=t*k;const c=cr(pts,Math.min(tt,1)),d=cr(pts,Math.min(tt+.01,1)),e=cr(pts,Math.max(Math.min(tt,1)-.01,0));let dx=d[0]-e[0],dy=d[1]-e[1];const l=Math.hypot(dx,dy)||1;const s=w*.5*u*(1-.55*t+split*t*t*t)+Math.sin(t*6.5+ph)*amp*t;q.push([c[0]-dy/l*s,c[1]+dx/l*s])}return q};
 const tone=(o.tone??1)+R(-.09,.07);
 lock(layer,curve(0,1,0),w,{...o,tone});
 for(let i=0;i<n;i++){const u=(n>1?i/(n-1)*2-1:0)*.8+R(-.12,.12);lock(layer,curve(u,R(.78,1.04),R(.5,1.7)),w*R(.2,.42),{...o,hl:(o.hl??.35)+R(-.02,.02),tone:tone+R(-.1,.1),soft:1})}
 for(let i=0;i<(o.fly??1);i++)lock(layer,curve(R(-1.3,1.3),R(.8,1.1),R(1,2.6)),R(1.4,3),{...o,tone:tone+.05,soft:1})}
const C=[600,86];
// back curtain: far side, then near
for(let i=0;i<11;i++){const u=i/10;clump('back',[[590+u*50,110],[530+u*175,190],[486+u*222,400],[470+u*226+R(-8,8),620],[452+u*222+R(-22,22),800],[486+u*170+R(-30,30),930],[430+u*190+R(-34,34),R(990,1130)-u*190]],64,4,{wave:12,tone:.5+.1*u,hl:.2})}
for(let i=0;i<9;i++){const u=i/8;clump('back',[[585+u*10,100],[518+u*16,150],[480+u*50,280],[462+u*66,430],[428+u*86,610],[450+u*70+R(-16,16),790],[396+u*96+R(-26,26),900],[420+u*70+R(-40,40),R(990,1100)]],52,4,{wave:13,tone:.78,hl:.13+.02*u})}
// skull cap
for(let i=0;i<11;i++){const u=i/10;clump('cap',[[C[0]+u*4,C[1]+4],[560-u*4,84+u*24],[508+u*18,128+u*24],[488+u*34,214+u*10],[488+u*36,316],[476+u*46+R(-6,6),420+R(-30,30)],[484+u*36+R(-10,10),500+R(-40,70)]],40,4,{tone:.84+.12*u,hl:.38,root:.6,wave:3})}
for(let i=0;i<4;i++)clump('side',[[626+i*4,86],[694-i*2,102+i*5],[737-i*4,168],[744-i*5,268],[731-i*4,380],[744-i*10,480+i*16],[716-i*2,570+i*36]],30,3,{tone:.8+.04*i,hl:.27,wave:5});
for(let i=0;i<3;i++)clump('front',[[606,88],[556+i*6,122],[527+i*9,206],[524+i*10,310],[536+i*6,410],[515+i*11,510+i*18],[545+i*4,610+i*30]],36,4,{tone:.95,hl:.27,wave:6,fly:2});
// bangs: far ones first, the big middle one last
const B=[[560,300,-34,36],[734,306,30,28],[582,262,-30,36],[718,268,30,30],[606,244,-22,36],[700,246,24,32],[628,258,-10,34],[682,250,16,32],[655,292,4,38]];
B.forEach(([x,y,b,w])=>{const u=(x-560)/174;clump('front',[[606+u*16,86],[592+u*72,98+Math.abs(u-.4)*14],[(x+592+u*72)/2+b*.75,142],[x+b*.42,198],[x+b*.1,y-24],[x-b*.35-3,y+8]],w,4,{tone:1,hl:.52,fly:1,root:.62})});
clump('front',[[610,92],[600,58],[630,34],[668,44]],8,0,{hl:.5,fly:0});clump('front',[[606,92],[588,66],[560,54],[534,62]],5,0,{hl:.5,fly:0});
const mix=(a,b,t)=>'#'+[1,3,5].map(i=>Math.round(parseInt(a.slice(i,i+2),16)*(1-t)+parseInt(b.slice(i,i+2),16)*t).toString(16).padStart(2,'0')).join('');
const dark='#4a5596',mid='#a3b7ea',light='#eef4ff';
let gi=0;
function draw(L){const n=22,S=[],w=t=>L.w*(L.root+(1-L.root)*Math.min(1,t*3.2))*Math.pow(1-Math.pow(t,2.6),.85);
 for(let i=0;i<=n;i++){const t=i/n;S.push([...cr(L.pts,t),w(t)])}
 const a=S[0],z=S[n];const T=c=>mix('#343a78',c,Math.max(0,Math.min(1,L.tone)));const h=L.hl;
 const g=H.lin('h'+gi++,a[0],a[1],z[0],z[1],[[0,T(mix(dark,mid,.35))],[Math.max(h-.2,.03),T(mix(dark,mid,.85))],[h,T(mix(mid,light,.35))],[Math.min(h+.16,.7),T(mid)],[.78,T(mix(dark,mid,.72))],[1,T(mix('#6fc7e8',mid,.25))]]);
 let s=brush(S.map(p=>[p[0],p[1],p[2]+(L.soft?.9:2.2)]),T(L.soft?'#5e6db2':'#2b2f66'))+brush(S,g);
 const off=(v,t0,t1,wd,c,op)=>{const q=[];for(let i=0;i<=8;i++){const t=t0+(t1-t0)*i/8,p=cr(L.pts,t),d=cr(L.pts,Math.min(t+.01,1)),e=cr(L.pts,Math.max(t-.01,0));let dx=d[0]-e[0],dy=d[1]-e[1];const l=Math.hypot(dx,dy)||1;const k=v*w(t)/2;q.push([p[0]-dy/l*k,p[1]+dx/l*k,wd*Math.sin(Math.PI*i/8)])}return brush(q,c,`opacity="${f(op)}"`)};
 if(L.w>8){s+=off(.72,.02,.97,L.w*.25,T(dark),L.soft?.28:.5);const m=Math.round(L.w*.5);
  for(let i=0;i<m;i++){const v=R(-.88,.88),t0=R(0,.55);s+=off(v,t0,t0+R(.25,.45),R(.5,1.3),i%3?T(dark):T(light),R(.35,.75))}
  for(let i=0;i<m*.8;i++){const v=R(-.8,.55),c=h+R(-.025,.025)+Math.abs(v)*.03;s+=off(v,Math.max(0,c-R(.03,.075)),c+R(.03,.08),R(1,2.6),T('#ffffff'),R(.6,.95))}}
 return s}
const layer=n=>locks.filter(l=>l.layer==n).map(draw).join('');
const g=n=>`<g id="${n}">${parts[n]}</g>`;
const body='<g id="hair back">'+layer('back')+'</g>'+['far arm','far forearm','coat back','far thigh','far shin','near thigh','near shin','coat far'].map(g).join('')+'<g id="neck">'+face(0)+'</g>'+['torso','coat near','scarf'].map(g).join('')+'<g id="face">'+face(1)+'</g><g id="hair side">'+layer('side')+'</g><g id="hair cap">'+layer('cap')+'</g><g id="hair front">'+layer('front')+'</g>'+['near arm','near forearm'].map(g).join('');
fs.writeFileSync(new URL('girl.svg',import.meta.url),`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 1850" width="1200" height="1850"><defs>${getDefs()}${extraDefs}</defs><rect width="1200" height="1850" fill="#a9bccb"/>${body}</svg>`);
