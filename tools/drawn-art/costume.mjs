// The built-in wardrobe: clothes and armour for the characters that the engine draws from settings, inked and shaded in few clear tones.
// Colours are written as a role and a tone, such as @m700, and the engine puts the chosen colours in. m main, s second, a accent, l lining,
// t trim, e metal, k skin, c scarf, p cape. 700 is the chosen colour itself, 0 is black and 999 white.
// node costume.mjs ../../crates/engine/src/character      writes wardrobe.svgz and figure.json
// node costume.mjs --look out.svg [full] [none]            the figure standing, to look at
import fs from 'fs';import zlib from 'zlib';import path from 'path';
import {brush} from './face.mjs';import {luck} from './paint.mjs';import {bones,animations} from './moves.mjs';
const r=luck(29),f=n=>(+n).toFixed(1);let ids=0,defs='';
const INK='#2b1e28',P=(d,c,x='')=>`<path d="${d}" fill="${c}" ${x}/>`,B=(p,c=INK,x='')=>brush(p,c,x);
const lin=(x1,y1,x2,y2,...s)=>{const id='w'+ids++;defs+=`<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${s.map(([o,c,a=1])=>`<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join('')}</linearGradient>`;return`url(#${id})`};
const curve=(p,n=12)=>{const o=[];for(let i=0;i<=n;i++){const u=i/n*(p.length-1),k=Math.min(Math.floor(u),p.length-2),v=u-k,g=j=>p[Math.max(0,Math.min(p.length-1,j))];o.push([0,1].map(j=>{const[a,b,c,d]=[g(k-1)[j],g(k)[j],g(k+1)[j],g(k+2)[j]];return .5*(2*b+(c-a)*v+(2*a-5*b+4*c-d)*v*v+(3*b-a-3*c+d)*v*v*v)}))}return o};
const poly=q=>'M'+q.map(p=>f(p[0])+' '+f(p[1])).join('L')+'Z';
// one inked shape: flat colour, shade with hard edges, light, details, and the line around it
const cel=(d,base,o={})=>{const id='c'+ids++;defs+=`<clipPath id="${id}"><path d="${d}"/></clipPath>`;
 return P(d,base)+`<g clip-path="url(#${id})">${(o.sh??[]).map(q=>P(q,o.shade)).join('')}${(o.dp??[]).map(q=>P(q,o.deep)).join('')}${(o.hi??[]).map(q=>P(q,o.light)).join('')}${o.in??''}${/^@[malpc_]/.test(base)?P(d,'url(#twill)'):/^@s/.test(base)?P(d,'url(#grain)'):''}${/^@[a-jl-z]/.test(base)?P(d,'url(#fall)'):''}</g><path d="${d}" fill="none" stroke="${o.ink??INK}" stroke-width="${o.w??1.9}" stroke-linejoin="round"/>${o.on??''}`};
const tones=(k,b=700)=>({shade:`@${k}${b-190}`,deep:`@${k}${b-330}`,light:`@${k}${Math.min(b+140,960)}`});
const G=()=>r(0,1);defs+=`<pattern id="twill" width="2.4" height="2.4" patternUnits="userSpaceOnUse" patternTransform="rotate(24)"><path d="M0 .5H2.4" stroke="#000" stroke-width=".7" opacity=".12"/><path d="M0 1.6H2.4" stroke="#fff" stroke-width=".5" opacity=".11"/><path d="M.6 0V2.4" stroke="#000" stroke-width=".5" opacity=".1"/></pattern><pattern id="grain" width="46" height="46" patternUnits="userSpaceOnUse">${[...Array(90)].map((_,i)=>{const x=G()*44,y=G()*44,a=G()*3,l=1.2+G()*3;return`<path d="M${f(x)} ${f(y)}l${f(Math.cos(a)*l)} ${f(Math.sin(a)*l)}" stroke="${i%3?'#000':'#fff'}" stroke-width="${f(.5+G()*.5)}" opacity="${i%3?.26:.2}"/>`}).join('')}</pattern><linearGradient id="fall" x1=".75" y1="0" x2=".2" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".13"/><stop offset=".4" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#1c1430" stop-opacity=".3"/></linearGradient>`;
const move=(dx,s)=>`<g transform="translate(${dx} 0)">${s}</g>`,slim=(x,k,s)=>`<g transform="translate(${f(x*(1-k))} 0) scale(${k} 1)">${s}</g>`;
const dim=s=>`<g filter="url(#dim)">${s}</g>`;
defs+='<filter id="dim" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values=".74 0 0 0 .015 0 .72 0 0 .015 0 0 .82 0 .035 0 0 0 1 0"/></filter>';
const stitch=(p,c)=>{const q=curve(p,40);let s='';for(let i=0;i<40;i+=2)s+=B([[...q[i],1.1],[...q[i+1],1.1]],c);return s};
const trim=(p,w=5)=>B(p.map(([x,y])=>[x,y,w*.8+2.2]))+B(p.map(([x,y])=>[x,y,w*.8]),'@t500')+B(p.map(([x,y])=>[x,y-w*.2,w*.22]),'@t800');
const gem=(x,y,w,h)=>P(`M${x} ${y-h}L${x+w} ${y}L${x} ${y+h}L${x-w} ${y}Z`,'@a560',`stroke="${INK}" stroke-width="2.2"`)+P(`M${x} ${y-h+2}L${x+w*.5} ${y-h*.1}L${x} ${y+h*.2}L${x-w+2} ${y}Z`,'@a820')+P(`M${x-w*.2} ${y-h*.6}L${x+w*.1} ${y-h*.3}L${x-w*.4} ${y}Z`,'#fffaf0');
const rivet=(x,y,s=3)=>`<circle cx="${f(x)}" cy="${f(y)}" r="${s}" fill="@t640" stroke="${INK}" stroke-width="1.4"/><circle cx="${f(x-.8)}" cy="${f(y-1)}" r="${s*.35}" fill="@t950"/>`;
const buckle=(x,y,w,h,a=0)=>`<g transform="rotate(${a} ${x} ${y})"><rect x="${x-w/2}" y="${y-h/2}" width="${w}" height="${h}" rx="2.5" fill="none" stroke="${INK}" stroke-width="6.4"/><rect x="${x-w/2}" y="${y-h/2}" width="${w}" height="${h}" rx="2.5" fill="none" stroke="@t640" stroke-width="3.6"/><path d="M${x-w/2} ${y-h/2}H${x+w/2}" stroke="@t920" stroke-width="1.3"/><path d="M${x-w/2} ${y}H${x+w*.4}" stroke="@t700" stroke-width="2.8"/></g>`;
const strap=(a,b,h,c='s')=>{const m=[(a[0]+b[0])/2,(a[1]+b[1])/2+h*.35];return cel(`M${a}Q${m} ${b}L${b[0]} ${b[1]+h}Q${m[0]} ${m[1]+h} ${a[0]} ${a[1]+h}Z`,`@${c}520`,{w:2,hi:[`M${a}Q${m} ${b}L${b[0]} ${b[1]+h*.24}Q${m[0]} ${m[1]+h*.24} ${a[0]} ${a[1]+h*.24}Z`],light:`@${c}720`})};
// old, matt metal: a soft light on its curve, one shade with a hard edge, and many small scratches and dents
const plate=(d,x0,x1,y0,y1,o={})=>{const X=u=>x0+(x1-x0)*u,j=()=>r(-.018,.018);
 const band=(u,v)=>{const n=5,a=[],b=[];for(let i=0;i<=n;i++){const y=y0+(y1-y0)*i/n,s=Math.sin(i/n*3.14)*(o.bend??.05);a.push([X(u+s+j()),y]);b.unshift([X(v+s+j()),y])}return poly(a.concat(b))};
 const big=`M${x0-40} ${y0-40}H${x1+40}V${y1+40}H${x0-40}Z`;let s=P(big,lin(x0,0,x1,0,[0,'@e560'],[.24,'@e780'],[.46,'@e640'],[.8,'@e520'],[1,'@e600']))+P(band(.6,1.2),'@e330','opacity=".72"')+P(big,lin(0,y0,0,y1,[0,'@e900',.28],[.4,'@e900',0],[.7,'@e200',0],[1,'@e200',.4]));
 for(let i=0;i<9;i++){const x=r(x0,x1),y=r(y0,y1),w=r(5,16),h=r(4,12);s+=P(poly([...Array(7)].map((_,k)=>{const a=k/7*6.28,q=r(.55,1.1);return[x+Math.cos(a)*w*q,y+Math.sin(a)*h*q]})),r()<.5?'@e420':'@e780','opacity=".22"')}
 s+=P(`M${x0-20} ${y0-20}H${x1+20}V${y0+(y1-y0)*(o.top??.1)}Q${X(.5)} ${y0+(y1-y0)*((o.top??.1)+.14)} ${x0-20} ${y0+(y1-y0)*(o.top??.1)}Z`,'@e250',o.under?'opacity=".75"':'opacity="0"');
 for(let i=0;i<(o.worn??15);i++){const x=r(x0,x1),y=r(y0,y1),l=r(4,13);s+=B([[x,y,0],[x+l/2,y+r(-2,2),r(.6,1.3)],[x+l,y+r(-4,4),0]],r()<.6?'@e950':'@e150','opacity=".8"')}
 return cel(d,'@e640',{w:2.1,in:s+(o.in??''),on:(o.edge?trim(o.edge,o.edgew??4.4):'')+(o.on??'')})};
// cut into the metal: two curls and a leaf, dark with a bright lower edge
const engrave=(x,y,k=1,a=0)=>{const one=(c,w,d)=>`<g transform="translate(${x+d} ${y+d}) rotate(${a}) scale(${k})" fill="none" stroke="${c}" stroke-width="${w/k}" stroke-linecap="round">${[1,-1].map(m=>`<path transform="scale(${m} 1)" d="M0 16C10 14 20 6 19 -4C18 -12 8 -13 6 -6C5 -1 10 2 13 -1M4 14C14 20 26 18 32 8C34 2 28 -2 25 3M0 -8C6 -16 5 -24 0 -30"/>`).join('')}</g>`;return one('@e950',1.5,1.3)+one('@e200',1.9,0)};
// the mark of the sunken sun: a ring, a low disc and rays of two lengths. Cut into metal, or as a brooch
const sun=(x,y,k,c='@e300',l='@e860',w=1.3)=>{const one=(c,d)=>`<g fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round"><circle cx="${f(x+d)}" cy="${f(y+d)}" r="${f(k)}"/><path d="M${f(x+d-k*.62)} ${f(y+d+k*.18)}A${f(k*.62)} ${f(k*.62)} 0 0 1 ${f(x+d+k*.62)} ${f(y+d+k*.18)}Z${[...Array(12)].map((_,i)=>{const a=i/12*6.283,q=i%3?1.45:2.1;return`M${f(x+d+Math.cos(a)*k*1.18)} ${f(y+d+Math.sin(a)*k*1.18)}L${f(x+d+Math.cos(a)*k*q)} ${f(y+d+Math.sin(a)*k*q)}`}).join('')}"/></g>`;return one(l,.9)+one(c,0)};
// a seam: a dark line with a thin light beside it
const seam=(p,k='s',w=1.5)=>B(p.map(([x,y])=>[x,y,w]),`@${k}240`)+B(p.map(([x,y],i)=>[x+1.6,y+.4,i&&i<p.length-1?.8:0]),`@${k}760`);
// a short leather strap with a metal clasp
const clasp=(x,y,a)=>`<g transform="translate(${x} ${y}) rotate(${a})">`+cel('M-19 -5L15 -5L20 0L15 5L-19 5Z','@s330',{w:1.5,hi:['M-19 -5L15 -5L16 -3L-19 -3Z'],light:'@s620'})+cel('M-6 -7L4 -7L7 0L4 7L-6 7L-9 0Z','@e640',{w:1.4,sh:['M-1 -8L9 -8L9 8L-1 8Z'],shade:'@e430',hi:['M-8 -6L-3 -6L-6 5L-9 0Z'],light:'@e860'})+'</g>';
const ridge=p=>B(p.map(([x,y,w=2.4])=>[x,y,w]),'@e150')+B(p.map(([x,y])=>[x+2.6,y+1.4,1.3]),'@e950');

// Cloth that hangs between two sides. hem: [across, further down] from tip to notch to tip. folds: [across, where it begins, width, tone].
const hang=({L,R,hem,folds,role,base=700,lines=[],ink=INK,back,border,whole})=>{L=curve(L,24);R=curve(R,24);
 const side=(q,t)=>{if(t<=1){const k=Math.min(Math.floor(t*24),23),v=t*24-k;return[0,1].map(j=>q[k][j]+(q[k+1][j]-q[k][j])*v)}const[a,b]=[q[21],q[24]],l=Math.hypot(b[0]-a[0],b[1]-a[1])/3*24;return[0,1].map(j=>b[j]+(b[j]-a[j])/3*24*(t-1)*(420/l/24*8))};
 const at=(u,t)=>{const a=side(L,t),b=side(R,t),s=Math.sin(u*Math.PI);return[a[0]+(b[0]-a[0])*u,a[1]+(b[1]-a[1])*u+s*34*Math.min(t,1)*Math.min(t,1)]};
 const down=(u,d)=>{const p=at(u,1),q=at(u,1.05),l=Math.hypot(q[0]-p[0],q[1]-p[1])||1;return[p[0]+(q[0]-p[0])/l*d,p[1]+(q[1]-p[1])/l*d]};
 const h=hem.map(([u,d])=>down(u,d));let d='M'+L.map(p=>p.map(f).join(' ')).join('L');
 if(whole)d+='L'+[...Array(25)].map((_,i)=>at(i/24,1+.012*Math.sin(i*1.4)).map(f).join(' ')).join('L');else h.forEach((p,i)=>{if(!i){d+=`L${p.map(f).join(' ')}`;return}const a=h[i-1],falling=p[1]>a[1],m=[(a[0]+p[0])/2+(falling?-5:4),(a[1]+p[1])/2+(falling?9:-4)],n=[a[0]+(p[0]-a[0])*.62,a[1]+(p[1]-a[1])*.62];
  d+=`Q${m.map(f).join(' ')} ${n.map(f).join(' ')}l${f(r(-3,3))} ${f(r(2,6))}L${p.map(f).join(' ')}`});
 d+='L'+R.slice().reverse().map(p=>p.map(f).join(' ')).join('L')+'Z';
 const way=(u,t0,t1,n=8)=>[...Array(n+1)].map((_,i)=>{const t=t0+(t1-t0)*i/n;return at(u(i/n),t)});
 const wedge=([u,t0,w,k])=>{const bow=.012*Math.sin(u*40),a=way(v=>u+bow*Math.sin(v*3.1),t0,1.7),b=way(v=>u+w*Math.pow(v,.75)+bow*Math.sin(v*3.1)+.008*Math.sin(v*9+u*20),t0,1.7);return P(poly(a.concat(b.reverse())),`@${role}${base+k}`)};
 const line=([u,t0,t1,w])=>{const q=way(v=>u+.012*Math.sin(u*40)*Math.sin(v*3.1),t0,t1,6);return B(q.map((p,i)=>[p[0],p[1],w*[0,.7,1,1,.8,.5,0][i]]),ink)};
 // Pleats: each one is lit along its ridge and falls into shade towards the crease, in narrow steps that read as soft.
 let s=folds.filter(q=>q[3]<0).map(q=>wedge([q[0],q[1]+.1,q[2]*.55,q[3]*.6])).join('');
 {const n=Math.max(3,Math.round(Math.hypot(R[24][0]-L[24][0],R[24][1]-L[24][1])/46)),cuts=[...Array(n+1)].map((_,i)=>i%n?(i+r(-.26,.26))/n:i/n),ph=cuts.map(()=>r(0,6)),from=cuts.map(()=>r(0,.16));
  const edge=(i,t)=>cuts[i]+(i%n?.02*Math.sin(t*4.4+ph[i])*Math.min(t*1.6,1):0),tones=[-.4,-.2,-.04,.1,.2,.24,.16,.05,-.05,-.13,-.22,-.32,-.42];
  for(let i=0;i<n;i++)tones.forEach((a,j)=>{const k=tones.length,one=v=>[...Array(11)].map((_,m)=>{const t0=(from[i]+from[i+1])/2,t=t0+(1.75-t0)*m/10,e=Math.pow(m/10,.7),A=edge(i,t),B=edge(i+1,t),mid=(A+B)/2;return at(mid+((A+(B-A)*v)-mid)*(.25+.75*e),t)});
   s+=P(poly(one(j/k).concat(one((j+1.15)/k).reverse())),a<0?'#170f24':'#fff6ec',`opacity="${Math.abs(a*(a<0?.95:role=='m'?.95:.5)).toFixed(2)}"`)});
  // small folds that die out half way
  for(let i=0;i<n;i++){const u=(cuts[i]+cuts[i+1])/2+r(-.03,.03),t=r(.0,.12),q=way(v=>u+.012*Math.sin(v*5+i),t,t+r(.3,.6),7);s+=B(q.map((p,m)=>[p[0],p[1],7*Math.sin(m/7*3.14)]),'#170f24','opacity=".2"')+B(q.map((p,m)=>[p[0]-5,p[1],5*Math.sin(m/7*3.14)]),'#fff6ec','opacity=".2"')}}
 // dust and wear near the hem, and a shadow of what lies over the top
 s+=P(poly(way(v=>v,.0,.0).map((p,i,a)=>p).concat(way(v=>1-v,.16,.13).map((p,i)=>[p[0],p[1]+(i%2?7:0)]))),`@${role}${base-330}`,'opacity=".7"');
 const low=[...Array(13)].map((_,i)=>at(i/12,.86+(i%2?.07:0)+r(-.03,.03)));s+=P(poly(low.concat([at(1.2,2),at(-.2,2)])),`@${role}${base-260}`,'opacity=".28"');
 for(let i=0;i<16;i++){const u=r(.03,.97),t=r(.35,1.1),p=at(u,t),q=at(u+r(-.01,.01),t+r(.03,.09));s+=B([[...p,0],[(p[0]+q[0])/2,(p[1]+q[1])/2,r(.8,1.6)],[...q,0]],i%3?`@${role}${base-300}`:`@${role}${Math.min(base+200,980)}`,'opacity=".7"')}
 s+=folds.filter(q=>q[3]<0&&q[2]>.05).map(q=>line([q[0],q[1],q[1]+(1.12-q[1])*r(.55,.9),1.7])).join('')+lines.map(line).join('');
 if(border){const row=(t,w,c)=>B([...Array(17)].map((_,i)=>[...at(i/16,t),w]),c);for(const t of border)s+=row(t,5.6,INK)+row(t,3.2,'@t600')+row(t-.004,1,'@t900');
  const[t0,t1]=[border[0],border.at(-1)],n=border.n??13;if(t1>t0)for(let i=0;i<n;i++){const u=(i+.5)/n,m=at(u,(t0+t1)/2),a=at(u,t0+.012),b=at(u,t1-.012),l=at(u-.3/n,(t0+t1)/2),q=at(u+.3/n,(t0+t1)/2);s+=P(poly([a,q,b,l]),'@t600',`stroke="${INK}" stroke-width="1.3"`)+B([[...l,0],[...m,1.6],[...q,0]],'@t930')}}
 const threads=whole?'':h.filter((_,i)=>i%2==0).map(p=>B([[p[0],p[1]-3,1.5],[p[0]+r(-7,3),p[1]+r(8,16),1.1],[p[0]+r(-12,6),p[1]+r(20,34),0]],`@${role}${base-190}`)).join('');
 return threads+cel(d,`@${role}${base}`,{in:s,ink})+(back??'')};

const parts={};
// ---- legs
{const leg=()=>{
 const thigh=cel('M540 880C532 980 538 1100 554 1210C561 1262 561 1310 558 1376L632 1376C635 1320 641 1270 650 1190C662 1080 670 980 664 880Z','@s600',{...tones('s',600),
  sh:['M604 860C632 960 628 1100 612 1210C606 1270 610 1330 612 1390L680 1390L680 860Z','M530 880L700 880L700 1040C650 1090 580 1080 530 1020Z'],dp:['M640 860C656 1000 644 1120 632 1220C626 1280 630 1330 634 1390L690 1390V860Z'],hi:['M560 1060C560 1130 568 1190 576 1240L584 1240C578 1180 574 1120 574 1060Z'],
  in:B([[556,1296,0],[584,1308,3],[622,1296,0]])+B([[566,1330,0],[596,1338,2.4],[628,1326,0]])+stitch([[626,900],[622,1060],[606,1230],[606,1370]],'@s880'),
  on:strap([540,1142],[659,1132],20)+buckle(588,1156,22,26,-3)});
 const boot=cel('M556 1326C544 1390 538 1452 549 1524C558 1594 572 1644 574 1694C573 1724 563 1744 561 1788L585 1788L593 1760C612 1766 628 1788 652 1788L706 1788C714 1780 706 1764 690 1755C668 1744 648 1728 642 1696C639 1620 646 1520 643 1440C641 1400 640 1360 640 1326C616 1340 580 1340 556 1326Z','@s440',{...tones('s',440),
  sh:['M604 1320C626 1420 612 1540 610 1640C610 1700 632 1744 716 1770L730 1700L700 1320Z','M540 1330L660 1330L660 1362C620 1384 580 1384 540 1362Z','M556 1690C590 1712 620 1712 650 1692L652 1720C620 1734 590 1732 560 1716Z'],dp:['M632 1320C640 1440 634 1560 628 1660L660 1680L680 1320Z','M590 1756C612 1762 628 1784 652 1784L600 1800Z'],hi:['M558 1410C552 1460 558 1520 568 1580L577 1580C568 1520 563 1460 568 1408Z','M664 1756C680 1762 694 1768 700 1776L682 1774C674 1768 668 1762 664 1756Z'],
  in:B([[566,1650,0],[592,1662,3.2],[634,1648,0]])+B([[570,1676,0],[600,1686,2.8],[640,1672,0]])+B([[561,1784,5],[585,1784,5]])+B([[596,1764,0],[628,1786,5],[706,1786,6]])+stitch([[628,1340],[630,1480],[622,1660]],'@s760'),
  on:trim([[555,1334],[598,1346],[640,1334]],5)+[1448,1560].map(y=>strap([y>1500?552:541,y],[646,y-6],17)+buckle(596,y+13,19,24)).join('')});
 // shin plate, bands at the ankle, plates on the foot, and a knee with a wing
 const band=(q,e)=>plate(poly(q),Math.min(...q.map(p=>p[0])),Math.max(...q.map(p=>p[0])),Math.min(...q.map(p=>p[1])),Math.max(...q.map(p=>p[1])),{under:1,top:.05,worn:4,edge:e});
 const guard=band([[640,1762],[694,1750],[716,1776],[712,1788],[652,1788]],[[642,1764],[668,1762],[694,1752]])+band([[618,1740],[668,1726],[700,1752],[694,1764],[640,1774]],[[640,1772],[668,1770],[696,1758]])+band([[602,1712],[654,1702],[674,1728],[668,1742],[616,1752]],[[616,1750],[644,1748],[671,1736]])
  +band([[580,1660],[650,1656],[656,1706],[628,1726],[588,1716]],[[588,1714],[626,1724],[656,1704]])+band([[574,1618],[652,1612],[655,1664],[620,1684],[582,1672]],[[582,1670],[620,1682],[654,1662]])
  +plate('M560 1396C590 1376 640 1380 658 1398C664 1470 660 1550 654 1612C642 1632 628 1642 614 1648C596 1640 582 1628 574 1614C564 1550 556 1470 560 1396Z',560,660,1390,1650,{edge:[[575,1612],[594,1636],[614,1646],[634,1634],[653,1612]],worn:16,
   in:ridge([[622,1384],[626,1500],[614,1646]])+[[1436,.9],[1560,.8]].map(([y,k])=>B([[562,y,1.6],[596,y+16*k,2],[626,y+20*k,1.4],[658,y+4,1.4]],'@e220')+B([[564,y+2.4,.6],[596,y+18.6*k,1],[624,y+22.6*k,.7]],'@e900')).join(''),on:[1420,1500,1590].map(y=>rivet(568+(y-1420)*.05,y,2.4)).join('')})
  +plate('M566 1300C548 1284 528 1280 508 1286C520 1306 520 1326 510 1350C532 1352 552 1364 566 1384Z',508,566,1280,1384,{edge:[[510,1287],[522,1318],[512,1349]],worn:4,in:ridge([[514,1318],[566,1336]])})
  +plate('M556 1372C584 1392 636 1392 660 1368L658 1408C640 1430 624 1440 612 1446C594 1438 574 1424 562 1406Z',556,660,1370,1446,{under:1,top:.2,edge:[[562,1405],[588,1430],[612,1443],[636,1430],[658,1407]],worn:5})
  +plate('M550 1330C556 1290 584 1262 612 1250C640 1262 662 1290 666 1326C662 1360 646 1388 614 1408C580 1390 556 1362 550 1330Z',550,666,1250,1410,{edge:[[552,1334],[578,1376],[614,1405],[646,1376],[665,1330]],worn:10,in:ridge([[614,1252],[622,1330],[614,1406]]),on:sun(600,1326,9,'@e300','@e820',1.1)+rivet(562,1330,2.2)+rivet(654,1326,2.2)});
 return[thigh,boot,guard]};
 for(const[name,dx,x,k,far]of[['near',-14,588,.88],['far',46,648,.85,1]]){const[a,b,c]=leg(),go=(s,q)=>{s=slim(x,q,move(dx,s));return far?dim(s):s};parts[name+' thigh']=go(a,k);parts[name+' shin']=go(b,k-.02);parts[name+' greave']=go(c,k-.02)}}

// ---- arms, drawn for the near one. The far one is moved across
const HAND='M488 874C481 896 478 918 482 938C484 960 486 982 492 1000C496 1008 502 1006 503 997C506 1007 514 1008 517 997C520 1003 527 1000 528 989C531 975 530 956 528 940C533 950 539 960 543 955C548 946 541 926 535 910C532 898 532 888 531 874Z';
const hand=(k,b)=>cel(HAND,`@${k}${b}`,{...tones(k,b),ink:k=='k'?'#4a2632':INK,w:2.2,sh:['M500 870C498 910 505 950 504 1000L486 1010L470 870Z'],in:B([[501,948,0],[502,975,1.8],[503,998,1.4]],k=='k'?'#6a3440':INK)+B([[514,946,0],[516,972,1.8],[517,997,1.4]],k=='k'?'#6a3440':INK)+B([[527,912,0],[526,930,1.8],[528,942,1.4]],k=='k'?'#6a3440':INK)});
const UP='M518 498C497 502 484 528 482 566C479 622 482 676 484 728C500 740 522 740 538 726C545 680 551 602 547 552C543 518 535 502 518 498Z',LOW='M483 706C474 750 474 826 482 886C498 896 520 896 536 884C543 826 546 768 540 706C522 696 500 696 483 706Z';
{const bare=cel(UP,'@k700',{...tones('k'),ink:'#4a2632',sh:['M516 490C530 560 524 650 514 740L560 740L560 490Z'],dp:['M470 490L560 490L560 540C530 556 500 552 470 540Z'],on:strap([479,640],[547,632],20)+buckle(508,656,18,24)});
 let wraps='';for(let i=0;i<8;i++){const y=704+i*22,k=i%2;wraps+=cel(`M${472+k*2} ${y+10}Q508 ${y+(k?30:18)} 548 ${y-6}L${547-k*2} ${y+20}Q508 ${y+46-k*6} ${474+k} ${y+34}Z`,'@m690',{...tones('m',690),w:1.8,sh:[`M516 ${y-20}L560 ${y-20}L560 ${y+60}L506 ${y+60}Z`],in:B([[478,y+24,0],[504,y+30,1.2],[536,y+18,0]],'@m420')})}
 const tail=cel('M484 872C470 884 462 910 452 940L466 934L468 962C478 930 488 906 498 890Z','@m640',{w:2,sh:['M484 872L498 890L468 962L470 920Z'],shade:'@m480'});
 const sleeve=cel(UP,'@s560',{...tones('s',560),sh:['M514 490C530 560 520 650 512 740L560 740L560 490Z'],dp:['M534 490C546 560 538 660 530 740L560 740L560 490Z'],in:B([[486,690,0],[508,704,3],[536,690,0]])+B([[484,712,0],[510,722,2.6],[538,708,0]])+stitch([[500,520],[494,620],[498,720]],'@s840')});
 const cuff=cel(LOW,'@s560',{...tones('s',560),sh:['M512 690C522 750 514 830 508 900L560 900L560 690Z'],in:B([[480,734,0],[506,744,3],[538,728,0]])+stitch([[496,712],[490,800],[496,880]],'@s840'),on:strap([476,786],[543,780],15)+trim([[481,874],[508,884],[537,874]],5)});
 const lame=(y,h,a,b,o={})=>plate(`M${a} ${y-h}C${a+22} ${y-h-14} ${b-22} ${y-h-16} ${b} ${y-h-2}L${b-5} ${y+4}C${b-26} ${y+24} ${a+26} ${y+26} ${a+3} ${y+8}Z`,a,b,y-h-10,y+24,{under:1,top:.16,edge:[[a+3,y+7],[(a+b)/2,y+22],[b-5,y+4]],worn:5,...o});
 const vam=lame(880,40,480,540)+lame(842,46,476,545)+lame(800,50,474,549)
  +plate('M456 640C476 652 498 660 522 662C542 672 552 690 550 716C544 744 524 760 504 758C480 752 466 726 462 700C460 680 458 662 456 640Z',456,552,640,760,{edge:[[460,650],[470,712],[506,754]],on:rivet(516,708,5),worn:6});
 const bit=(x,y,w,h,a=0)=>`<g transform="translate(${x} ${y}) rotate(${a})">`+cel(`M${-w} ${-h}Q0 ${-h-5} ${w} ${-h}L${w*.86} ${h}Q0 ${h+5} ${-w*.86} ${h}Z`,'@e600',{w:1.4,sh:[`M${w*.15} ${-h-8}H${w*2}V${h+8}H${w*.15}Z`],shade:'@e420',hi:[`M${-w} ${-h-6}H${-w*.45}V${h}H${-w}Z`],light:'@e840'})+'</g>';
 const glove=hand('s',300)+[[494,996,5,7],[508,994,5,7],[520,984,4.6,6],[494,977,5.4,8],[508,975,5.4,8],[520.5,966,5,7],[494.5,956,6,9],[508.5,954,6,9],[521.5,948,5.4,8]].map(q=>bit(...q)).join('')+plate('M484 884C500 878 522 878 534 886C538 908 534 928 528 940C514 948 498 950 488 946C482 926 480 904 484 884Z',482,536,880,950,{worn:5,edge:[[488,944],[508,946],[528,938]],edgew:3,in:B([[498,884,0],[499,912,1.6],[498,944,0]],'@e240')+B([[514,882,0],[516,910,1.6],[514,944,0]],'@e240')});
 const dome=plate('M446 588C436 530 462 478 516 466C562 464 592 494 594 540C590 566 580 580 586 602C540 632 478 628 446 588Z',444,596,466,626,{edge:[[448,590],[504,618],[584,602]],edgew:5.4,worn:12,in:ridge([[470,500],[520,512],[588,506]])+ridge([[454,540],[512,558],[592,546]]),on:rivet(470,574)+rivet(566,590)+sun(521,540,13)});
 const arm=sleeve+lame(690,44,474,556)+lame(650,48,466,566);
 parts['near arm']=slim(518,.84,sleeve);parts['near forearm']=slim(510,.82,hand('k',700)+cuff);parts['near vambrace']=slim(510,.84,glove+vam);parts['near pauldron']=slim(518,.88,arm+dome);
 const far=(x,k,s)=>dim(slim(x,k,move(164,s)));
 parts['far arm']=far(682,.8,bare);parts['far forearm']=far(678,.78,hand('k',700)+tail+wraps);parts['far vambrace']=far(678,.8,glove+vam);
 // full armour: a tall guard beside the neck and a spiked shoulder
 const guard=plate('M470 500C486 440 530 404 590 388C580 420 584 456 604 492C560 474 510 478 470 500Z',470,604,388,500,{edge:[[588,392],[524,424],[474,494]],worn:6});
 const horn=plate('M462 566C430 548 408 512 402 462C432 488 464 500 500 502C490 520 476 544 462 566Z',402,500,462,566,{worn:4,edge:[[404,468],[424,524],[460,560]],edgew:3.4});
 parts['near great pauldron']=slim(518,.94,arm+horn+guard+dome);parts['far great pauldron']=far(682,.84,arm+dome)}

// ---- body
{const BOD='M536 500C522 536 528 590 546 642C556 676 556 706 542 742L530 782L704 782L690 740C674 704 672 672 682 634C700 588 706 532 690 500C650 484 574 484 536 500Z';
 parts.torso=cel(BOD,'@s470',{...tones('s',470),in:
  P('M500 470L556 470C548 560 566 640 570 800L500 800Z','@s400')+P('M684 470L730 470L730 800L676 800C672 700 690 600 684 470Z','@s300')
  +seam([[544,600],[556,660],[560,716],[556,790]])+seam([[566,610],[578,670],[582,724],[580,790]])+seam([[684,600],[678,660],[680,730],[684,790]])
  +[[536,668,24],[540,688,34],[544,706,28]].map(([x,y,l])=>B([[x,y,0],[x+l*.5,y+6,1.9],[x+l,y+5,0]],'@s240')).join('')
  // the cloth of the front lies over to one side and is held there by clasps
  +cel('M560 520C600 560 650 560 684 520C690 580 682 640 672 690C668 730 670 770 674 800L606 800C608 740 602 660 584 600C578 576 570 550 560 520Z','@m720',{...tones('m',720),w:1.6,
   sh:['M652 520L700 520L700 800L650 800C646 740 652 690 660 640C666 600 660 560 652 520Z','M560 520L690 520L690 602C660 622 640 614 612 626C594 616 580 600 570 570Z','M622 700C632 720 634 760 632 800L618 800C622 760 622 730 622 700Z'],
   in:[[[622,612],[618,660],[626,716],[624,790]],[[640,620],[634,668],[642,730],[640,792]],[[606,628],[612,680],[612,730]],[[662,640],[654,700],[660,770]],[[630,640],[646,672],[656,690]],[[616,690],[634,716],[646,730]]].map((p,i)=>B(p.map(([x,y],j)=>[x,y,j&&j<p.length-1?[1.9,1.5,1.2,1.6,1.3,1.1][i]:0]),i%2?'@m470':'@m360')).join('')})
  +trim([[572,560],[590,618],[602,680],[607,740],[607,800]],2.6)+[[597,640,-4],[605,676,2],[609,712,5]].map(q=>clasp(...q)).join(''),
  on:
  // a short mantle of leather over the shoulders, in two layers with cut points
  cel('M534 494C574 548 654 552 700 492L716 548L712 606L690 588L676 626L650 600L626 640L604 604L574 628L560 590L532 604L520 552Z','@s330',{w:1.7,sh:['M640 540L730 480L730 640L640 640Z'],shade:'@s220'})
  +cel('M538 486C576 536 652 540 696 484L710 540L704 582L684 566L668 600L646 578L624 614L602 582L576 602L562 568L534 580L526 544Z','@s560',{w:1.7,sh:['M642 520L720 480L720 620L650 620C654 580 650 550 642 520Z','M530 486L700 486L700 520C650 556 580 552 532 512Z'],shade:'@s390',hi:['M540 520L556 536L552 566L540 572L532 546Z'],light:'@s700',
   in:[[570,546,560,560],[598,556,600,574],[626,560,624,600],[654,554,664,588],[682,538,694,570]].map(([a,b,c,d])=>B([[a,b,0],[(a+c)/2+1,(b+d)/2,1.3],[c,d,0]],'@s300')).join('')
   +B([[534,572,1.1],[562,560,1.1],[577,594,1.1],[602,574,1.1],[624,605,1.1],[646,570,1.1],[667,591,1.1],[683,558,1.1],[703,573,1.1]],'@t520')})});
 parts.collar=cel('M556 458C546 482 546 504 556 524C592 544 642 540 676 514C682 492 678 468 664 450C648 470 592 478 556 458Z','@s430',{...tones('s',430),w:1.7,sh:['M632 440L700 440L690 540L640 550C648 510 646 480 632 440Z'],
  // plates of metal on both sides, a stand of cloth between them
  in:cel('M548 456C540 484 542 508 552 530L586 540C592 512 588 484 582 466Z','@e600',{w:1.6,sh:['M572 456L600 456L600 550L568 550C578 516 578 486 572 456Z'],shade:'@e420',hi:['M550 466L557 468C552 490 554 510 560 526L554 526C546 506 546 486 550 466Z'],light:'@e820'})
   +cel('M654 460C664 484 664 506 656 530L684 520C690 494 684 466 668 446Z','@e440',{w:1.6,sh:['M670 440L700 440L700 540L668 540C676 506 676 474 670 440Z'],shade:'@e300'})
   +cel('M596 472C604 500 608 520 606 546L640 546C646 520 644 496 636 470Z','@a600',{...tones('a',600),w:1.4,sh:['M620 466L650 466L650 550L618 550C626 520 626 494 620 466Z']})
   +B([[588,480,0],[594,506,1.2],[592,534,0]],'@s220')+B([[648,476,0],[650,504,1.2],[646,532,0]],'@s220')+[[563,480],[562,510],[672,476],[673,506]].map(([x,y])=>rivet(x,y,2)).join(''),
  on:trim([[555,524],[612,541],[676,514]],2.6)+trim([[557,460],[610,473],[663,452]],2.4)})
  // the brooch
  +cel('M622 506L636 524L648 528L638 540L636 566L622 590L608 566L606 540L596 528L608 524Z','@t560',{w:1.7,sh:['M622 500L660 500L660 600L622 600Z'],shade:'@t380',hi:['M621 510L610 526L601 529L609 537L612 536L613 528Z'],light:'@t860'})+cel('M622 526L632 541L622 560L612 541Z','@a560',{w:1.4,sh:['M622 520L640 540L622 566Z'],shade:'@a380',hi:['M621 530L615 541L620 543Z'],light:'@a930'});
 parts.belt=cel('M526 716C580 738 650 738 700 714L712 752C690 784 560 800 512 762Z','@a640',{...tones('a',640),sh:['M610 730C640 760 650 780 640 810L730 800L720 700Z'],in:B([[520,744,0],[580,766,3.4],[700,738,0]])+B([[524,762,0],[600,780,2.8],[690,762,0]])+B([[548,726,0],[600,744,2],[660,738,0]])})
  +strap([510,768],[714,752],24)+buckle(622,790,34,34)+gem(622,790,9,12)+rivet(560,786)+rivet(584,790)+rivet(664,784)+rivet(686,778)
  +cel('M530 778C548 784 568 788 586 788L582 842C566 852 546 850 530 840Z','@s520',{...tones('s',520),w:2.2,sh:['M562 770L600 770L590 860L556 860Z'],in:P('M524 772L592 780L590 808C566 818 546 816 524 804Z','@s640')+B([[526,806,1.6],[556,818,2.4],[588,808,1.6]]),on:rivet(557,812,3.4)});
 parts.breastplate=plate('M546 530C530 576 536 640 552 684C580 712 612 728 632 730C654 720 674 700 680 676C692 632 696 572 684 530C660 550 640 556 622 554C594 558 566 548 546 530Z',536,694,530,732,{worn:14,edge:[[553,682],[604,718],[634,726],[678,674]],edgew:5,in:ridge([[628,554],[636,640],[633,728]])+ridge([[540,630],[590,668],[634,676],[690,626]]),on:trim([[546,532],[584,552],[622,556],[660,548],[684,531]],4)+sun(630,640,17)+clasp(596,560,14)+clasp(664,556,-16)});
 const hip=(x0,x1,s)=>[[930,58],[880,56],[830,56]].map(([y,h],i)=>{const a=x0-s*(2-i)*10,b=x1-s*(2-i)*4;return plate(`M${a} ${y-h}C${a+22} ${y-h+12} ${b-22} ${y-h+12} ${b} ${y-h}L${b+2} ${y+2}L${(a+b)/2+8} ${y+24}L${a-2} ${y+4}Z`,a,b,y-h,y+24,{under:1,top:.2,worn:5,edge:[[a,y+3],[(a+b)/2+8,y+22],[b,y+1]]})}).join('');
 parts['near faulds']=hip(482,592,1);parts['far faulds']=dim(hip(652,732,-1));
 parts.tasset=plate('M486 770C516 784 556 790 588 786L586 862C574 908 552 940 528 956C498 930 478 890 474 850C474 820 478 792 486 770Z',474,590,770,958,{under:1,top:.05,worn:10,edge:[[476,852],[498,914],[528,952],[584,864]],in:ridge([[536,788],[534,870],[528,954]]),on:rivet(488,846,2.4)+rivet(576,858,2.4)})}

// ---- skirts and cape: large shapes that end in long points
const HANG={};const SASH=({role:'a',base:640,L:[[596,770],[588,880],[592,990],[572,1120]],R:[[644,768],[652,880],[650,990],[660,1090]],hem:[[0,70],[.24,-20],[.44,30],[.6,-50],[.84,60],[1,0]],folds:[[.42,.05,.34,-190],[.62,.3,.16,-310],[.1,.2,.12,130]],ink:INK});
HANG.cape=({role:'p',base:560,L:[[524,494],[448,660],[392,900],[318,1180]],R:[[700,500],[770,660],[806,880],[838,1080]],border:[.86,.93],hem:[[0,140],[.1,-30],[.2,80],[.26,-170],[.4,130],[.5,10],[.57,-190],[.74,110],[.8,-50],[.92,70],[1,-40]],
 folds:[[.1,.1,.1,-190],[.27,.06,.13,-190],[.33,.2,.05,-310],[.46,.1,.1,-190],[.62,.08,.14,-190],[.7,.2,.06,-310],[.82,.12,.12,-190],[.2,.2,.03,120],[.57,.25,.03,120],[.95,.2,.02,120]]});
HANG['skirt back']=({role:'l',base:520,L:[[540,744],[478,880],[398,1070],[330,1270]],R:[[678,744],[732,880],[772,1060],[796,1220]],border:Object.assign([.86,.86]),hem:[[0,120],[.12,-30],[.24,80],[.31,-160],[.46,90],[.56,-40],[.62,-190],[.78,120],[.86,-40],[1,20]],
 folds:[[.06,.1,.1,-190],[.24,.1,.16,-300],[.44,.1,.2,-300],[.7,.1,.14,-190],[.86,.15,.1,-190],[.19,.3,.03,130],[.66,.3,.03,130]]});
HANG['skirt near']=({role:'m',base:720,L:[[528,756],[468,850],[404,980],[346,1130]],R:[[628,770],[640,860],[622,970],[592,1080]],border:[.8,.9],hem:[[0,170],[.2,-10],[.3,90],[.36,-150],[.47,40],[.58,120],[.66,-90],[.86,60],[.92,-40],[1,10]],
 folds:[[.08,.12,.13,-180],[.3,.05,.16,-180],[.37,.25,.06,-300],[.56,.1,.12,-180],[.78,.08,.2,-180],[.88,.3,.08,-300],[.24,.25,.03,200],[.52,.3,.02,200]],lines:[[.18,.05,.5,1.8],[.7,.04,.45,1.8],[.48,.03,.3,1.6]]});
HANG['skirt far']=({role:'m',base:720,L:[[634,770],[660,860],[682,950],[690,1040]],R:[[704,752],[752,840],[798,930],[836,1030]],border:[.8,.9],hem:[[0,10],[.1,-60],[.36,80],[.46,-110],[.62,-10],[1,120]],
 folds:[[.12,.1,.18,-180],[.42,.1,.2,-180],[.52,.3,.08,-300],[.78,.1,.12,-180]],lines:[[.34,.05,.5,1.8]]});
HANG.sash=SASH;for(const[k,o]of Object.entries(HANG)){const go=q=>k=='skirt far'?dim(hang(q)):hang(q);parts[k]=go(o);parts[k+' whole']=go({...o,whole:true})}
parts.scarf=cel('M548 470C536 500 540 536 566 552C606 572 652 566 684 536C696 510 692 476 672 456C640 480 584 486 548 470Z','@c680',{...tones('c',680),sh:['M620 450C650 490 650 540 624 580L710 570L700 440Z','M540 512C580 534 640 532 692 498L692 520C640 552 580 552 542 530Z'],in:B([[546,494,0],[600,512,3.4],[686,484,0]])+B([[548,524,0],[610,540,3],[684,520,0]])});
const pin=[[-66,60],[-42,80],[-16,70],[10,50]].map(([a,l])=>`<g transform="translate(536 196) rotate(${a-52})">${cel(`M-7 0C-10 ${-l*.4} -4 ${-l*.75} 3 ${-l}C5 ${-l*.6} 9 ${-l*.3} 7 0Z`,'@e380',{w:2.2,sh:[`M0 0L3 ${-l}L12 0Z`],shade:'@e240',in:B([[-2,-4,0],[-3,-l*.5,1.6],[2,-l*.9,0]],'@t700')})}</g>`).join('')+gem(536,196,15,22);
export const SMALL=.76;const DROP=26;
parts.pin=`<g transform="translate(${f(604*(1-SMALL))} ${f(420*(1-SMALL)+DROP)}) scale(${SMALL})">${pin}</g>`;
// The crown: a band of dark metal around the brow, with a low point in front and long, uneven thorns. In the units of the large head, as the pin.
const onHead=x=>`<g transform="translate(${f(604*(1-SMALL))} ${f(420*(1-SMALL)+DROP)}) scale(${SMALL})">${x}</g>`;
const thorn=(x,y,w,tx,ty,b=0)=>{const mx=(x+tx)/2+b,my=(y+ty)/2,q=(u,v)=>`Q${f(mx+u)} ${f(my)} ${f(tx)} ${f(ty)}`;
 return P(`M${f(x-w)} ${f(y)}${q(-w*.4)}Q${f(mx+w*.4)} ${f(my)} ${f(x+w)} ${f(y)}Z`,'@e330',`stroke="${INK}" stroke-width="2.6" stroke-linejoin="round"`)
 +P(`M${f(x-w*.75)} ${f(y)}${q(-w*.28)}Q${f(mx)} ${f(my)} ${f(x-w*.05)} ${f(y)}Z`,'@e720')+P(`M${f(x-w*.75)} ${f(y)}${q(-w*.28)}Q${f(mx-w*.12)} ${f(my)} ${f(x-w*.48)} ${f(y)}Z`,'@e930')};
const brow=[[470,196],[500,220],[546,236],[600,240],[656,232],[704,216],[742,192]];
const over=u=>{const c=curve(brow,60);return c[Math.round(u*60)]};
const band=()=>{const c=curve(brow,40),h=u=>11+15*Math.exp(-(((u-.66)/.09)**2)),up=c.map(([x,y],i)=>[x,y-9]),lo=c.map(([x,y],i)=>[x,y+h(i/40)]).reverse();
 return cel(poly([...up,...lo]),'@e400',{sh:[poly([...c.map(([x,y])=>[x,y+3]),...lo])],hi:[poly([...c.map(([x,y])=>[x,y-7]),...c.map(([x,y])=>[x,y-3]).reverse()])],shade:'@e230',light:'@e880'})
 +trim(c.filter((_,i)=>i%4==0).map(([x,y])=>[x,y-8]),2.6)+[.12,.26,.4,.52,.8,.92].map(u=>{const[x,y]=over(u);return rivet(x,y+2,2.6)}).join('')+gem(...over(.66).map((v,i)=>v+(i?6:0)),8,14)};
const thorns=[[.04,7,-58,-34,-6],[.12,9,-66,-92,-10],[.2,7,-34,-58,-4],[.29,10,-46,-140,-10],[.38,7,-16,-74,-3],[.47,10,-14,-172,-6],[.56,7,2,-84,0],[.66,12,10,-206,4],[.75,7,16,-80,4],[.83,10,34,-146,8],[.91,7,32,-62,5],[.97,8,58,-88,9]];
const crown=thorns.map(([u,w,dx,dy,b])=>{const[x,y]=over(u);return thorn(x,y,w,x+dx,y+dy,b)}).join('')+band();
parts.crown=onHead(crown);
// As a mask, shards also hang over the near eye, with light in the gaps between them.
const shard=(p,hi)=>P(poly(p),'@e330',`stroke="${INK}" stroke-width="2.6" stroke-linejoin="round"`)+P(poly(hi),'@e760');
parts.mask=onHead(shard([[528,236],[562,244],[566,318],[548,372],[534,300]],[[533,242],[545,245],[550,310],[547,352],[539,298]])
 +shard([[570,246],[600,250],[606,330],[592,398],[574,324]],[[575,252],[586,253],[590,326],[591,374],[580,320]])
 +shard([[608,250],[636,246],[640,300],[626,352],[612,306]],[[613,255],[622,254],[626,300],[625,330],[617,302]])
 +trim([[541,250],[553,300],[548,350]],1.6));
parts['mask light']=onHead([[[566,256],[571,300],[574,356],[568,304]],[[603,258],[609,302],[609,352],[604,306]],[[588,288],[592,306],[588,338],[583,306]]].map(p=>P(poly(p),'@a760')+P(poly(p.map(([x,y])=>[(x+p[0][0]*0+(p[1][0]+p[3][0])/2)/2,(y+306)/2])),'@a940')).join('')+[[556,384,5],[600,410,6],[634,364,5],[528,330,4],[650,322,3.6]].map(([x,y,w])=>P(`M${x} ${y-w*2}L${x+w} ${y}L${x} ${y+w*2}L${x-w} ${y}Z`,'@a740')).join(''));

// ---- how it stands and runs
bones.find(b=>b.name=='head').at=[606,424];
const of=n=>animations.find(a=>a.name==n);
Object.assign(of('Idle').keys,{hips:[[0,2,0,2],[.5,2,0,4],[1,2,0,2]],chest:[[0,-3,0,0],[.5,-4,0,-3],[1,-3,0,0]],neck:[[0,2],[1,2]],head:[[0,5],[.25,6.4],[.5,5.4],[.75,4],[1,5]],'near arm':[[0,-20],[.5,-18],[1,-20]],'near forearm':[[0,34],[.5,37],[1,34]],'far arm':[[0,10],[.5,9],[1,10]],'far forearm':[[0,30],[.5,33],[1,30]],'near thigh':[[0,-13],[1,-13]],'near shin':[[0,-4],[1,-4]],'near foot':[[0,14],[1,14]],'far thigh':[[0,11],[1,11]],'far shin':[[0,-10],[1,-10]],'far foot':[[0,-2],[1,-2]]});
const eight=q=>q.map((v,i)=>[i/8,...[v].flat()]),half=q=>q.map((_,i)=>q[(i+4)%8]),round=q=>eight([...q,q[0]]);
const thigh=[40,30,4,-22,-30,6,50,66],shin=[-14,-40,-34,-10,-40,-102,-114,-72],foot=[10,6,2,-22,-34,-20,-4,8],arm=[-58,-44,-6,34,54,46,8,-36],fore=[66,70,84,104,112,108,92,74];
Object.assign(of('Run'),{seconds:.66,keys:{hips:round([[-6,0,4],[-8,0,18],[-6,0,2],[-4,0,-16],[-6,0,4],[-8,0,18],[-6,0,2],[-4,0,-16]]),chest:round([-13,-17,-15,-11,-13,-17,-15,-11]),neck:round([4,5,4,3,4,5,4,3]),head:round([12,9,11,14,12,9,11,14]),
 'near thigh':round(thigh),'near shin':round(shin),'near foot':round(foot),'far thigh':round(half(thigh)),'far shin':round(half(shin)),'far foot':round(half(foot)),'near arm':round(arm),'near forearm':round(fore),'far arm':round(half(arm)),'far forearm':round(half(fore))}});

const head='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 1850" width="1200" height="1850"><defs>'+defs+'</defs>\n';
if(process.argv[2]=='--look'){
 const full=process.argv.includes('full'),none=process.argv.includes('none'),C={m:'#ecdfd6',s:'#4a414c',a:'#ee8a3a',l:'#81303a',t:'#d99a3c',e:'#8d8c98',k:'#f9dccd',c:'#a3262c',p:'#81303a'};
 // near enough to the tones that the engine makes
 const mix=(h,t)=>{const v=[1,3,5].map(i=>(parseInt(h.slice(i,i+2),16)/255)**2.2);const k=t<=700?(t/700)**1.9:1,w=t>700?(t-700)/300:0;return'#'+v.map((x,i)=>Math.round(255*((x*k*(t<700?[.96,.94,1.08][i]:1)*(1-w)+w)**(1/2.2))).toString(16).padStart(2,'0')).map(x=>x.length>2?'ff':x).join('')};
 const list=['cape',...(full?['far vambrace','far great pauldron']:['far forearm','far arm']),'skirt back',...['far','near'].flatMap(s=>[s+' thigh',s+' shin',...(none?[]:[s+' greave']),...(s=='far'?['sash']:[])]),'skirt far','torso','skirt near',...(full?['far faulds','near faulds','breastplate']:none?[]:['tasset']),'belt','collar',...(none?['near forearm','near arm']:['near vambrace',full?'near great pauldron':'near pauldron'])];
 const dark=s=>s.replace(/@([a-z])(\d{3})/g,(_,k,t)=>mix(C[k],+t));
 fs.writeFileSync(process.argv[3],dark(head+'<rect width="1200" height="1850" fill="#8a8aa0"/>'+list.map(k=>parts[k]).join('\n')+'</svg>'));
}else{const out=process.argv[2];fs.writeFileSync(path.join(out,'wardrobe.svgz'),zlib.gzipSync(head+Object.entries(parts).map(([k,v])=>`<g id="${k}">${v}</g>`).join('\n')+'\n</svg>\n',{level:9}));
 fs.writeFileSync(path.join(out,'figure.json'),JSON.stringify({bones,animations}).replaceAll('},{','},\n{')+'\n');console.log(Object.keys(parts).join(', '),(fs.statSync(path.join(out,'wardrobe.svgz')).size/1e6).toFixed(2)+' MB')}
