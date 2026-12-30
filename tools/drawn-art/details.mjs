// Fine work for figures: cloth that falls in folds, embroidered borders, hands, chains and engraving.
import {H,brush} from './face.mjs';import {luck,noise,ramp,hex,mix,ss,clamp} from './paint.mjs';
const {P,f}=H;let n=0;
const lum=c=>.3*c[0]+.59*c[1]+.11*c[2];
const css=c=>c.role?'@'+c.role+String(Math.min(999,Math.round(1000*(lum(c)<=c.base?lum(c)/c.base*.7:.7+.3*(lum(c)-c.base)/(1-c.base))))).padStart(3,'0'):'#'+c.map(v=>Math.round(clamp(v)*255).toString(16).padStart(2,'0')).join('');
export const tones=list=>list.map((c,i)=>[i/(list.length-1),hex(c)]);

// colours that belong to a role of the wardrobe, led by the tone that is the chosen colour itself
const given=(role,at,list)=>Object.assign(tones(list),{role,base:lum(hex(list[at]))});
export const WHITE=given('m',3,['#43344f','#80698a','#bca6ae','#ecdfd6','#fffaf2']),RED=given('l',3,['#160a18','#361222','#5c1e2c','#81303a','#b0605a']),NIGHT=given('s',3,['#0c0815','#1f172e','#38294c','#58456e','#9480aa']),FLAME=given('a',3,['#42121e','#84291b','#c25420','#ee9440','#ffd690']);
const of=(colors,t)=>Object.assign(ramp(colors,t),{role:colors.role,base:colors.base});
const fold=[[0,.0],[.07,.05],[.17,.3],[.34,.56],[.52,.86],[.7,1],[.83,.74],[.93,.5],[1,.4]];
const prof=s=>{for(let i=1;i<fold.length;i++)if(s<=fold[i][0]){const[a,p]=fold[i-1],[b,q]=fold[i];return mix(p,q,(s-a)/(b-a))}return .4};
const line=(p,t)=>{const k=clamp(t)*(p.length-1),i=Math.min(Math.floor(k),p.length-2),u=k-i;return[mix(p[i][0],p[i+1][0],u),mix(p[i][1],p[i+1][1],u)]};
// Cloth between two sides. It hangs in folds that overlap, each painted in several tones, with a torn hem that follows them
export function drape({L,R,folds=9,colors,sag=30,wave=18,tears=6,deep=90,seed=3,N=110,ink='#2a1c2a',width=2,border,shadow=.35,fray=70}){
 const r=luck(seed),id='dr'+n++,b=[0];for(let i=0;i<folds;i++)b.push(b.at(-1)+!tears?r(.8,1.3):r()<.35?r(.25,.5):r(.8,2.3));const all=b.at(-1);
 const B=b.map((x,i)=>({at:x/all,go:i&&i<folds?r(-.35,.35)/folds:0,gain:r(.7,1.1),from:!tears||r()<.5?0:r(.1,.5),bow:r(-1,1)*.12/folds,amp:r(.5,1.3)}));
 const edge=(k,v)=>B[k].at+B[k].go*v+B[k].bow*Math.sin(v*3.1);
 const where=(u,v)=>{let k=0;while(k<folds-1&&u>=edge(k+1,v))k++;return[k,clamp((u-edge(k,v))/(edge(k+1,v)-edge(k,v)))]};
 const low=u=>{const[k,s]=where(u,1);return sag*Math.sin(u*Math.PI)+wave*B[k].amp*(Math.sin((s-.12)*6.283)*.6+s*.5)};
 const at=(u,v,more=0)=>{const a=line(L,v),c=line(R,v);return[mix(a[0],c[0],u),mix(a[1],c[1],u)+low(u)*v**2.5+more]};
 const rips=[...Array(tears)].map(()=>({u:r(.1,.9),w:r(.007,.022),d:deep*r(.25,1),lean:r(-.5,.5)}));
 const torn=u=>{if(!tears)return(noise(u*20,1,seed)-.5)*3;let d=(noise(u*90,1,seed)-.5)*7+(noise(u*26,4,seed)-.5)*16;for(const t of rips){const q=1-Math.abs(u-t.u)/t.w;if(q>0)d-=t.d*q**.75}return d};
 const hem=[];for(let i=0;i<=420;i++)hem.push(at(i/420,1,torn(i/420)));
 const side=p=>[...Array(17)].map((_,i)=>p(i/16)),out='M'+[...side(v=>at(0,v)).slice(0,-1),...hem,...side(v=>at(1,1-v)).slice(1)].map(p=>f(p[0])+' '+f(p[1])).join('L')+'Z';
 let defs='',s='';
 for(let i=0;i<N;i++){const u=(i+.5)/N,y0=at(u,0)[1],y1=at(u,1)[1]+12;let stops='';
  for(let j=0;j<=11;j++){const v=j/11,[k,q]=where(u,v);let t=mix(.74,prof(q)*B[k].gain,.92*ss(B[k].from-.1,B[k].from+.25,v))+(noise(u*75,v*3,seed+3)-.5)*.2+(noise(u*22,v*1.6,seed+9)-.5)*.24-(1-ss(0,.2,v))*shadow;
   const z=clamp(t,0,.999)*4,g=Math.floor(z);t=mix((g+ss(.28,.72,z-g))/4,t,.3);stops+=`<stop offset="${f(v)}" stop-color="${css(of(colors,t))}"/>`}
  defs+=`<linearGradient id="${id}g${i}" gradientUnits="userSpaceOnUse" x1="0" y1="${f(y0)}" x2="0" y2="${f(y1)}">${stops}</linearGradient>`;
  const pts=[];for(let j=0;j<=10;j++)pts.push(at(i/N-.0006,j/10,j==10?14:0));for(let j=10;j>=0;j--)pts.push(at((i+1)/N+.0016,j/10,j==10?14:0));
  s+=`<path d="M${pts.map(p=>f(p[0])+' '+f(p[1])).join('L')}Z" fill="url(#${id}g${i})"/>`}
 const run=(u,a,c,w,col,o='')=>brush([...Array(9)].map((_,i)=>{const v=mix(a,c,i/8);return[...at(typeof u=='function'?u(v):u,v),w*Math.sin(Math.min(1,i/8*1.25+.02)*Math.PI*.8)]}),col,o);
 // a border keeps to the hem and runs over the folds
 const near=(u,up)=>{const p=at(u,1),q=at(u,.86),l=Math.hypot(q[0]-p[0],q[1]-p[1]);return[p[0]+(q[0]-p[0])/l*up,p[1]+(q[1]-p[1])/l*up]};
 if(border)s+=border(near,r);
 for(let k=0;k<folds;k++){const mid=q=>v=>mix(edge(k,v),edge(k+1,v),q);
  if(border){const a=[],c=[];for(let j=0;j<=8;j++){const v=.55+j*.056;a.push(at(edge(k,v),v,2));c.unshift(at(mix(edge(k,v),edge(k+1,v),.2),v,2))}s+=P('M'+[...a,...c].map(p=>p.map(f).join(' ')).join('L')+'Z',css(of(colors,.02)),'opacity=".5"')}
  for(let i=0;i<3;i++){const a=r(0,.5);s+=run(mid(r(.22,.95)),a,a+r(.2,.5),r(.6,1.3),css(of(colors,r()<.6?.12:1)),`opacity="${f(r(.35,.75))}"`)}
  s+=run(mid(.68),r(.05,.3),r(.7,1),2.2,css(of(colors,1)),'opacity=".7"');
  if(k)s+=run(v=>edge(k,v),Math.max(B[k].from,r(.0,.16)),r()<.75?1.03:r(.6,.85),width*1.25,ink)}
 let loose='';for(let i=0;i<fray;i++){const u=r(.01,.99),p=at(u,1,torn(u)-2),l=r(4,20),x=r(-6,6);loose+=`<path d="M${f(p[0])} ${f(p[1])}q${f(x)} ${f(l*.5)} ${f(x*.4)} ${f(l)}" stroke="${css(of(colors,r(.15,.8)))}" stroke-width="${f(r(.7,1.5))}" fill="none"/>`}
 return`<defs>${defs}<clipPath id="${id}"><path d="${out}"/></clipPath></defs>${loose}<g clip-path="url(#${id})">${s}</g><path d="${out}" fill="none" stroke="${ink}" stroke-width="${width}" stroke-linejoin="round"/>`}
// Embroidery: lines, scrolls in pairs and small stones, all following the cloth
export const scrolls=({count=8,high=52,from=14,c='#c8923f',hi='#ffe0a0',lo='#5a3024'}={})=>at=>{let s='';const thread=(q,w)=>brush(q.map(([u,h],i)=>[...at(u,h-1.4),w*1.5*(i&&i<q.length-1?1:.3)]),lo,'opacity=".8"')+brush(q.map(([u,h],i)=>[...at(u,h),w*(i&&i<q.length-1?1:.3)]),c)+brush(q.map(([u,h],i)=>[...at(u,h+w*.25),w*.3*(i&&i<q.length-1?1:0)]),hi);
 for(const[h,w]of[[from-5,1.4],[from,3.4],[from+high,2.6],[from+high+6,1.1]])s+=thread([...Array(61)].map((_,i)=>[i/60,h]),w);
 const du=1/count;for(let i=0;i<count;i++){const m=(i+.5)*du,mid=from+high*.5;for(const g of[-1,1]){const q=[];for(let j=0;j<=16;j++){const a=j/16*7.2,d=1-j/16*.82;q.push([m+g*du*(.25-.19*d*Math.cos(a)),mid+high*.3*d*Math.sin(a)])}s+=thread(q,2);
   s+=thread([[m+g*du*.05,from+4],[m+g*du*.16,from+high*.12],[m+g*du*.34,from+3]],1.5)+thread([[m+g*du*.05,from+high-4],[m+g*du*.2,from+high*.9],[m+g*du*.36,from+high-3]],1.5)}
  const d=[[m,mid+high*.4],[m+du*.055,mid],[m,mid-high*.4],[m-du*.055,mid]].map(([u,h])=>at(u,h).map(f).join(' '));s+=`<path d="M${d.join('L')}Z" fill="${c}" stroke="${lo}" stroke-width="1"/><path d="M${d[0]}L${d[1]}L${d[2]}Z" fill="${hi}" opacity=".55"/>`;
  const p=at(i*du,mid);s+=`<circle cx="${f(p[0])}" cy="${f(p[1])}" r="2.6" fill="${hi}" stroke="${lo}"/>`}return s};
export const chain=(a,b,sag,o={})=>{const l=Math.hypot(b[0]-a[0],b[1]-a[1])+sag*1.4,m=Math.round(l/(o.step??6.2));let s='';for(let i=0;i<=m;i++){const u=i/m,x=mix(a[0],b[0],u),y=mix(a[1],b[1],u)+sag*4*u*(1-u),t=Math.atan2(b[1]-a[1]+sag*4*(1-2*u),b[0]-a[0])*57.3;s+=`<ellipse cx="${f(x)}" cy="${f(y)}" rx="4.4" ry="${i%2?2.9:1.3}" transform="rotate(${f(t)} ${f(x)} ${f(y)})" fill="none" stroke="#1c1018" stroke-width="3.2"/><ellipse cx="${f(x)}" cy="${f(y)}" rx="4.4" ry="${i%2?2.9:1.3}" transform="rotate(${f(t)} ${f(x)} ${f(y)})" fill="none" stroke="${o.c??'#d39a48'}" stroke-width="1.7"/><path d="M${f(x-2)} ${f(y-1.6)}l3 0" stroke="#fff2c8" stroke-width="1"/>`}return s};
export const drop=(x,y,s=1,c='#e8842c')=>`<g transform="translate(${x} ${y}) scale(${s})" stroke="#1c1018" stroke-width="1.6" stroke-linejoin="round"><path d="M0 -4L7 3L4 7L-4 7L-7 3Z" fill="#d39a48"/><path d="M0 6L7 17L0 36L-7 17Z" fill="${c}"/><path d="M0 8L0 33L-5 17Z" fill="#fff0c0" opacity=".65" stroke="none"/></g>`;
// A hand that hangs at ease: each finger bends in two places. kind: skin or steel
export function hand(kind,dx=0){const T=q=>q.map(p=>[p[0]+dx,...p.slice(1)]),steel=kind=='steel',ink=steel?'#120c16':'#5a2c34',base=steel?'#2c2632':'#f5d2c0',dim=steel?'#17111d':'#cf9088',hi=steel?'#756a7e':'#fff0e4';let s='';
 const finger=q=>{const a=T(q);let o=brush(a.map(p=>[p[0],p[1],p[2]+2.6]),ink)+`<circle cx="${a.at(-1)[0]}" cy="${a.at(-1)[1]}" r="${a.at(-1)[2]/2+1.2}" fill="${ink}"/>`+brush(a,base)+`<circle cx="${a.at(-1)[0]}" cy="${a.at(-1)[1]}" r="${a.at(-1)[2]/2}" fill="${base}"/>`+brush(a.map(p=>[p[0]-p[2]*.27,p[1]+1,p[2]*.4]),dim,'opacity=".75"')+brush(a.map(p=>[p[0]+p[2]*.22,p[1],p[2]*.17]),hi,'opacity=".85"');
  for(let i=1;i<a.length-1;i++){const[x,y,w]=a[i],[u,v]=a[i+1];if(steel){const h=v-y;o+=`<path d="M${f(x-w*.66)} ${f(y-3)}Q${f(x)} ${f(y-9)} ${f(x+w*.66)} ${f(y-3)}L${f(mix(x,u,.75)+w*.55)} ${f(y+h*.62)}L${f(mix(x,u,.75))} ${f(y+h*.86)}L${f(mix(x,u,.75)-w*.55)} ${f(y+h*.62)}Z" fill="url(#fp)" stroke="${ink}" stroke-width="1.5"/>`+brush([[x-w*.5,y-2.5,.8],[x,y-6,1.8],[x+w*.5,y-2.5,.8]],'#dba44e')+brush([[x+w*.12,y,0],[mix(x,u,.4)+w*.12,y+h*.3,1.7],[mix(x,u,.75),y+h*.7,0]],'#fff8ee')}else o+=brush([[x-w*.32,y,0],[x,y+1.6,1.3],[x+w*.34,y-.6,0]],'#a8605c')}
  if(!steel){const[x,y,w]=a.at(-1);o+=`<path d="M${f(x-w*.2)} ${f(y-3)}q${f(w*.32)} -3 ${f(w*.5)} 0l${f(-w*.1)} 6q-2 2 -3 0Z" fill="#ffd9d0" stroke="#b8706c" stroke-width=".8"/>`}return o};
 s+=finger([[492,930,10],[491,952,9.5],[489,971,8.5],[492,985,7]])+finger([[502,934,11],[502,962,10.5],[499,986,9.4],[501,1003,7.4]])+finger([[513,935,11.5],[515,966,11],[513,992,9.8],[513,1011,7.8]])+finger([[524,930,11.5],[529,958,11],[529,982,9.6],[526,1000,7.6]]);
 const palm=`M${487+dx} 876C${483+dx} 896 ${483+dx} 920 ${487+dx} 940C${496+dx} 948 ${520+dx} 948 ${530+dx} 938C${533+dx} 916 ${531+dx} 896 ${528+dx} 876Z`;
 s+=`<path d="${palm}" fill="${base}" stroke="${ink}" stroke-width="1.8"/>`+brush(T([[491,884,0],[490,912,9],[496,940,0]]),dim,'opacity=".7"')+brush(T([[522,884,0],[525,910,3],[522,934,0]]),hi,'opacity=".7"');
 if(steel)s+=`<path d="M${486+dx} 892C${500+dx} 884 ${518+dx} 884 ${530+dx} 890L${531+dx} 926C${520+dx} 938 ${498+dx} 940 ${487+dx} 930Z" fill="url(#fp)" stroke="${ink}" stroke-width="1.7"/>`+brush(T([[488,928,1.4],[508,935,2.8],[530,924,1.4]]),'#dba44e')+brush(T([[488,908,0],[508,914,1.6],[530,906,0]]),ink)+brush(T([[516,890,0],[519,908,2.4],[516,930,0]]),'#fff8ee');
 else s+=[[492,936],[503,940],[514,941],[524,936]].map(([x,y])=>brush(T([[x-3,y,0],[x,y+2,1.2],[x+4,y-1,0]]),'#a8605c')).join('');
 return s+finger([[527,896,12],[538,920,11.5],[543,943,9.6],[541,959,7.4]])}
// Hard, bright and dark bands: what makes metal look polished
export const mirror=(x0,x1,y0,y1)=>{const X=u=>f(mix(x0,x1,u)),h=y1-y0;let s='';const band=(a,b,c,d,col,o)=>`<path d="M${X(a)} ${f(y0-20)}L${X(b)} ${f(y0-20)}L${X(d+.03)} ${f(y0+h*.45)}L${X(d)} ${f(y1+20)}L${X(c)} ${f(y1+20)}L${X(c-.05)} ${f(y0+h*.5)}Z" fill="${col}" opacity="${o}"/>`;return s+band(.12,.2,.1,.17,'#9a7cb4',.5)+band(.27,.3,.25,.29,'#fff',.22)+band(.36,.45,.34,.42,'#fffaf2',.42)+band(.53,.6,.5,.6,'#1a1420',.42)+band(.63,.66,.62,.64,'#e8c8b8',.28)+band(.74,.8,.72,.8,'#0e0a14',.3)+band(.9,.95,.89,.95,'#ffb890',.45)};
// Engraving on metal: a pair of long scrolls beside a spine, cut dark with a bright lower lip
export const engrave=(x,y0,y1,w,c='#d6a454')=>{let s='';const cut=(q,k)=>brush(q.map(p=>[p[0]+.9,p[1]+1.1,k*1.5]),'#0f0b14','opacity=".85"')+brush(q.map(p=>[p[0],p[1],k]),c)+brush(q.map(p=>[p[0]-.3,p[1]-.3,k*.3]),'#fff0c0');
 const h=(y1-y0),m=Math.max(1,Math.round(h/34));for(let i=0;i<m;i++){const y=y0+h*(i+.5)/m,d=h/m;for(const g of[-1,1]){const q=[];for(let j=0;j<=14;j++){const a=j/14*6.6,z=1-j/14*.8;q.push([x+g*w*(.3-.26*z*Math.cos(a)),y+d*.3*z*Math.sin(a),0])}s+=cut(q,1.5)+cut([[x+g*w*.1,y+d*.42],[x+g*w*.34,y+d*.36],[x+g*w*.5,y+d*.5]],1.1)}s+=`<path d="M${f(x)} ${f(y-d*.26)}l${f(w*.07)} ${f(d*.24)}l${f(-w*.07)} ${f(d*.24)}l${f(-w*.07)} ${f(-d*.24)}Z" fill="${c}" stroke="#0f0b14" stroke-width=".9"/>`}return s};
export const buckle=(x,y,w=17,h=22,a=0)=>`<g transform="translate(${x} ${y}) rotate(${a})"><rect x="${-w/2}" y="${-h/2}" width="${w}" height="${h}" rx="3.5" fill="none" stroke="#150e18" stroke-width="6"/><rect x="${-w/2}" y="${-h/2}" width="${w}" height="${h}" rx="3.5" fill="none" stroke="#c58c42" stroke-width="3.4"/><path d="M${-w/2} ${-h/2+2}V${h/2-3}M${-w/2+2} ${-h/2}H${w/2-3}" stroke="#ffe6ac" stroke-width="1.1" fill="none"/><path d="M${-w/2} 0H${w/2+3}" stroke="#150e18" stroke-width="4"/><path d="M${-w/2} 0H${w/2+3}" stroke="#e0b064" stroke-width="2"/></g>`;
// A strap of leather between two points, stitched on both sides, with holes
export const strap=(a,b,w,at=.5)=>{const l=Math.hypot(b[0]-a[0],b[1]-a[1]),t=Math.atan2(b[1]-a[1],b[0]-a[0])*57.3,x=l*at;let s=`<g transform="translate(${a[0]} ${a[1]}) rotate(${f(t)})"><path d="M0 ${-w/2}Q${l/2} ${-w/2+3} ${l} ${-w/2}V${w/2}Q${l/2} ${w/2+3} 0 ${w/2}Z" fill="#2b1f2a" stroke="#120c14" stroke-width="1.8"/><path d="M0 ${-w/2+1.6}Q${l/2} ${-w/2+4.6} ${l} ${-w/2+1.6}" stroke="#a58a8c" stroke-width="1.1" fill="none"/><path d="M2 ${-w/2+4}Q${l/2} ${-w/2+7} ${l-2} ${-w/2+4}M2 ${w/2-3.4}Q${l/2} ${w/2-.4} ${l-2} ${w/2-3.4}" stroke="#c9a27a" stroke-width=".9" stroke-dasharray="3.4 2.6" fill="none"/>`;for(let i=1;i<4;i++)s+=`<circle cx="${f(x+12+i*8)}" cy="1.4" r="1.3" fill="#0a060c"/>`;return s+buckle(f(x),1.4,w*.7,w*1.2)+'</g>'};
