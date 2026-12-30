import fs from 'fs';
let seed=7; export const rnd=()=>{seed=(seed*1664525+1013904223)>>>0;return seed/4294967296}; const R=(a,b)=>a+(b-a)*rnd();
const f=n=>n.toFixed(1);
let defs='';
const lin=(id,x1,y1,x2,y2,st)=>{defs+=`<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${st.map(([o,c,a=1])=>`<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join('')}</linearGradient>`;return `url(#${id})`};
const rad=(id,x,y,r,st,t='')=>{defs+=`<radialGradient id="${id}" gradientUnits="userSpaceOnUse" cx="${x}" cy="${y}" r="${r}" ${t}>${st.map(([o,c,a=1])=>`<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join('')}</radialGradient>`;return `url(#${id})`};
const blur=(id,s)=>{defs+=`<filter id="${id}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="${s}"/></filter>`;return `filter="url(#${id})"`};
const clip=(id,d)=>{defs+=`<clipPath id="${id}"><path d="${d}"/></clipPath>`;return `clip-path="url(#${id})"`};
const P=(d,fill,x='')=>`<path d="${d}" fill="${fill}" ${x}/>`;
// tapered stroke along a cubic/polyline of points [x,y,w]
export function brush(pts,fill,x=''){const n=pts.length;const L=[],Q=[];
 // catmull sample
 const S=[];for(let i=0;i<n-1;i++){const p=[pts[Math.max(i-1,0)],pts[i],pts[i+1],pts[Math.min(i+2,n-1)]];for(let k=0;k<8;k++){const t=k/8;S.push([0,1,2].map(j=>{const[a,b,c,d]=p.map(q=>q[j]);return .5*(2*b+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t*t*t)}))}}S.push(pts[n-1]);
 S.forEach((p,i)=>{const a=S[Math.max(i-1,0)],b=S[Math.min(i+1,S.length-1)];let dx=b[0]-a[0],dy=b[1]-a[1];const l=Math.hypot(dx,dy)||1;dx/=l;dy/=l;const w=Math.max(p[2],0)/2;L.push([p[0]-dy*w,p[1]+dx*w]);Q.push([p[0]+dy*w,p[1]-dx*w])});
 return P('M'+L.concat(Q.reverse()).map(p=>f(p[0])+' '+f(p[1])).join('L')+'Z',fill,x)}
// A second face for the same head: calm, with narrower amber eyes and a closed mouth.
const calm=process.env.FACE=='calm';
const ink=calm?'#3a2430':'#4a2436', skin=calm?'#f8d8c8':'#ffe9dc', sh=calm?'#e9b7ae':'#f3b9ab', sh2='#d98d8b';
let o='';
const faceD='M520 225 C518 160 560 118 620 116 C684 116 722 160 721 222 C721 240 716 252 714 264 C712 277 717 290 718 304 C718 322 710 342 696 361 C682 379 664 396 652 402 C644 406 636 404 626 398 C600 384 570 362 552 336 C534 306 522 262 520 225Z'.replace(/C718 322.*/,m=>calm?'C719 326 711 348 697 365 C685 381 668 394 655 398 C645 401 636 400 625 394 C602 383 576 368 558 346 C537 314 522 262 520 225Z':m);
// neck
o+=P('M574 340 L572 440 C570 466 540 484 500 496 L700 498 C664 486 636 466 634 440 L636 398Z',skin,`stroke="${ink}" stroke-width="2.4"`);
o+=P('M574 340 L573 400 C592 428 620 438 635 432 L637 392 L600 340Z',lin('nk',0,380,0,440,calm?[[0,'#a8646e'],[1,'#d9a39c']]:[[0,'#d9898c'],[1,sh]]));
const neck=o;const P2={};const cut=n=>{P2[n]=o;o=""};o="";
o+=P(faceD,lin('sk',540,180,716,380,calm?[[0,'#fbe2d4'],[.6,skin],[1,'#f0c2b2']]:[[0,'#ffeee3'],[.6,skin],[1,'#ffdfd0']]));
const fc=clip('fc',faceD); const b8=blur('b8',9), b3=blur('b3',2.2), b16=blur('b16',16);
o+=`<g ${fc}>`+P('M500 100 L740 100 L735 235 C700 250 690 226 668 240 C640 256 620 222 596 246 C574 262 566 300 560 350 L500 360Z',sh,`opacity=".85" ${b3}`)
 +(calm?`<ellipse cx="604" cy="298" rx="56" ry="26" fill="#9a5a78" opacity=".3" ${b8}/><ellipse cx="694" cy="296" rx="32" ry="24" fill="#9a5a78" opacity=".3" ${b8}/><ellipse cx="600" cy="334" rx="32" ry="14" fill="#f0646c" opacity=".34" ${b8}/><ellipse cx="696" cy="332" rx="20" ry="12" fill="#f0646c" opacity=".32" ${b8}/><ellipse cx="677" cy="328" rx="9" ry="6" fill="#f0787a" opacity=".4" ${b3}/>`+P('M676 262 C672 290 668 312 662 330 C668 336 674 338 680 338 C680 312 680 286 684 262Z','#c98088',`opacity=".28" ${b3}`)+P('M640 402 C668 396 694 374 712 340 L726 350 L690 410Z','#b8a0d8',`opacity=".35" ${b3}`)+P('M500 90 L740 90 L742 330 L727 344 L718 300 L706 292 L690 298 L676 302 L667 342 L652 300 L632 290 L612 304 L596 290 L578 296 L560 350 L548 312 L534 336 L528 372 C540 392 552 404 560 420 L500 420Z','#b4697a','opacity=".62"')+P('M548 300 C560 340 590 372 626 394 L600 400 L530 370Z','#c98088',`opacity=".5" ${b8}`):'')+P('M515 300 C545 345 585 382 632 408 L560 420 L500 350Z',sh,`opacity=".8" ${b3}`)
 +`<ellipse cx="596" cy="338" rx="30" ry="13" fill="#ff8f8f" opacity="${calm?.16:.42}" ${b8}/><ellipse cx="697" cy="336" rx="18" ry="12" fill="#ff8f8f" opacity=".42" ${b8}/>`
 +`<ellipse cx="668" cy="318" rx="9" ry="5" fill="#fff" opacity=".7" ${b3}/>`+`</g>`;
// softer skin: the bridge of the nose, cheeks, brow and chin catch the light
o+=`<g ${fc}>`+brush([[676,246,3],[679,282,7],[680,316,8]],'#fff6ef',`opacity=".75" ${b3}`)+brush([[662,262,0],[668,292,8],[671,320,5]],'#eaa498',`opacity=".5" ${blur('b5',4)}`)+`<ellipse cx="600" cy="316" rx="24" ry="9" fill="#fff8f2" opacity=".55" ${b3}/><ellipse cx="656" cy="392" rx="12" ry="5" fill="#fff4ec" opacity=".8" ${b3}/>`+P('M552 330 C566 362 604 388 640 402 L640 416 L540 400Z','#d98d8b',`opacity=".38" ${blur('b7',7)}`)+`</g>`;
for(const x of calm?[]:[582,590,598,606])o+=brush([[x+3,331,0],[x,337,1.5],[x-3,343,0]],'#e06a72','opacity=".55"');
for(const x of calm?[]:[692,699,706])o+=brush([[x+3,331,0],[x,336,1.4],[x-2,342,0]],'#e06a72','opacity=".55"');
// contour ink
o+=brush(calm?[[721,222,1],[715,262,2],[718,304,2.4],[711,344,2.4],[688,376,2.4],[655,399,3.2],[636,399,3],[600,381,2.4],[568,356,2.4],[548,330,1]]:[[721,222,1],[715,262,2.4],[718,304,2.8],[709,342,2.6],[684,376,2.6],[652,402,3.8],[636,403,3.4],[600,383,2.6],[566,352,2.6],[548,326,1]],ink);
// ear
o+=P('M541 270 C528 252 506 252 508 278 C510 304 526 330 546 330Z',skin,`stroke="${ink}" stroke-width="2.4"`)+P('M536 280 C526 266 515 268 517 282 C520 300 530 314 540 316Z',sh)+brush([[534,276,1],[522,274,2],[524,292,2],[534,304,1]],sh2);
cut("head");
// nose, mouth
o+=calm?brush([[679,324,0],[683,330,1.8],[677,334,0]],'#a4606a')+P('M666 336 L681 332 L673 341Z','#d98d92','opacity=".55"')+brush([[584,336,0],[590,346,2.6],[593,360,0]],'#d8963e')+brush([[577,334,0],[581,341,2],[583,350,0]],'#d8963e'):brush([[676,322,0],[683,331,2.6],[675,335,0]],'#a4505a')+P('M668 336 L681 334 L672 341Z',sh2,'opacity=".7"');
if(calm)o+=brush([[640,365,0],[648,367.6,2.2],[656,366,1.6],[663,367.4,2],[671,365.6,0]],ink)+brush([[648,376,0],[657,378,2.6],[666,375.5,0]],'#c06a70','opacity=".7"')+P('M643 367 C650 364 654 363.6 657 365 C661 363.6 666 364 670 366.4 C664 374 650 375 643 367Z','#d8606a','opacity=".5"');
else o+=P('M642 361 C652 366 664 365 674 359 C671 374 662 379 654 377 C647 375 643 369 642 361Z','#8f2f44')+P('M648 372 C654 367 664 368 668 370 C664 378 655 379 648 372Z','#f27f86')+P('M646 362.5 C654 366.5 664 366 671 361 L670 364.5 C662 369 654 369 648 366Z','#fff')
 +brush([[636,358,0],[643,361.5,2.6],[657,365.5,2.2],[672,360.5,2.6],[678,357,0]],ink)+brush([[650,384,0],[658,386,1.8],[666,383,0]],sh2)+brush([[650,377,0],[657,380.5,3.4],[666,376.5,0]],'#f08a8c','opacity=".7"')+brush([[653,378,0],[658,379.4,1.5],[662,378,0]],'#fff','opacity=".85"');
// eyes
function eye(id,cx,cy,w,h,far){let s='';const X=u=>cx+u*w/2,Y=v=>cy+v*h/2;const m=(u,v)=>f(X(u))+' '+f(Y(v));
 const white=`M${m(-1,.05)} C${m(-.8,-.75)} ${m(-.2,-1.05)} ${m(.25,-.98)} C${m(.7,-.9)} ${m(.95,-.4)} ${m(.98,.1)} C${m(.92,.6)} ${m(.6,.98)} ${m(.1,1)} C${m(-.45,1)} ${m(-.85,.55)} ${m(-1,.05)}Z`;
 const c=clip('e'+id,white);const ix=X(far?.12:.1),iy=Y(calm?-.2:.03),rx=w*(calm?(far?.38:.335):far?.36:.335),ry=h*(calm?.68:.53),q=calm?1.3:1;
 s+=P(white,lin('w'+id,0,Y(-1),0,Y(1),[[0,'#b9b4d2'],[.38,'#e9e6f3'],[.6,'#fffdfd'],[1,'#fff']]));
 s+=`<g ${c}><ellipse cx="${f(ix)}" cy="${f(iy)}" rx="${f(rx)}" ry="${f(ry)}" fill="${lin('i'+id,0,iy-ry,0,iy+ry,calm?[[0,'#2a0e18'],[.3,'#6a2818'],[.55,'#c06a20'],[.76,'#f0a83c'],[.92,'#ffdc84'],[1,'#fff4c4']]:[[0,'#101a4c'],[.35,'#1c4596'],[.65,'#2f8fd6'],[.88,'#77e2f0'],[1,'#c4fff2']])}"/>`;
 for(let k=0;k<(calm?170:90);k++){const a=k/90*6.283+R(-.03,.03),r1=R(.42,.6),r2=R(.72,.98);const low=Math.sin(a);s+=brush([[ix+Math.cos(a)*rx*r1,iy+Math.sin(a)*ry*r1,.2],[ix+Math.cos(a)*rx*(r1+r2)/2,iy+Math.sin(a)*ry*(r1+r2)/2,R(.5,1.3)],[ix+Math.cos(a)*rx*r2,iy+Math.sin(a)*ry*r2,.1]],low>.1?(k%3?(calm?'#ffe9a0':'#b8fbff'):calm?'#a8541c':'#1f6fc0'):(k%2?(calm?'#2c0f18':'#0b1238'):calm?'#b0602c':'#3e6fd0'),`opacity="${f(R(.35,.8))}"`)}
 s+=`<ellipse cx="${f(ix)}" cy="${f(iy)}" rx="${f(rx*.97)}" ry="${f(ry*.97)}" fill="none" stroke="${calm?'#2a0c14':'#0d1440'}" stroke-width="${f(w*.035)}"/>`;
 s+=`<ellipse cx="${f(ix)}" cy="${f(iy-ry*.04)}" rx="${f(rx*.4)}" ry="${f(ry*.42)}" fill="${rad('p'+id,ix,iy,ry*.45,calm?[[0,'#12040a'],[.75,'#240810'],[1,'#6a2414']]:[[0,'#060922'],[.75,'#0a1033'],[1,'#14306e']])}"/>`;
 s+=`<path d="M${f(ix-rx*.75)} ${f(iy+ry*.45)} Q${f(ix)} ${f(iy+ry*1.15)} ${f(ix+rx*.75)} ${f(iy+ry*.45)} Q${f(ix)} ${f(iy+ry*.8)} ${f(ix-rx*.75)} ${f(iy+ry*.45)}Z" fill="${calm?'#fff3c0':'#dcfffb'}" opacity=".75" ${b3}/>`;
 s+=P(`M${m(-1.1,-1.2)} L${m(1.1,-1.2)} L${m(1.1,-.25)} C${m(.6,-.62)} ${m(-.4,-.68)} ${m(-1.1,-.05)}Z`,'#1a1440',calm?'opacity=".6"':'opacity=".42"');
 s+=`<ellipse cx="${f(ix-rx*.42)}" cy="${f(iy-ry*.42)}" rx="${f(rx*.3)}" ry="${f(ry*.24)}" fill="#fff" transform="rotate(-18 ${f(ix-rx*.42)} ${f(iy-ry*.42)})"/><circle cx="${f(ix+rx*.45)}" cy="${f(iy+ry*.36)}" r="${f(rx*.13)}" fill="#fff"/><circle cx="${f(ix+rx*.22)}" cy="${f(iy+ry*.6)}" r="${f(rx*.07)}" fill="#fff"/><ellipse cx="${f(ix+rx*.35)}" cy="${f(iy-ry*.55)}" rx="${f(rx*.22)}" ry="${f(ry*.1)}" fill="${calm?'#d9b4e8':'#9fc6ff'}" opacity=".8"/></g>`;
 // lashes
 const lash=lin('l'+id,0,Y(-1.2),0,Y(.3),calm?[[0,'#170a18'],[.75,'#24101e'],[1,'#8a3a34']]:[[0,'#1d1230'],[.7,'#2b1530'],[1,'#7a3040']]);
 s+=brush(far?[[X(-.98),Y(-.1),1],[X(-.75),Y(-.62),w*.07*q],[X(-.1),Y(-1.03),w*.12*q],[X(.55),Y(-.95),w*.15*q],[X(1.02),Y(-.35),w*.13*q],[X(1.2),Y(.08),0]]:[[X(-1.28),Y(.12),0],[X(-1.06),Y(-.12),w*.11*q],[X(-.72),Y(-.7),w*.13*q],[X(.05),Y(-1.06),w*.115*q],[X(.65),Y(-.88),w*.085*q],[X(.98),Y(-.2),w*.03],[X(1),Y(0),0]],lash);
 const Ls=calm?(far?[[.2,-1.03,.34,-1.3],[.45,-1,.72,-1.36],[.66,-.9,1.04,-1.22],[.82,-.72,1.24,-.96],[.95,-.5,1.42,-.62],[1.05,-.2,1.45,-.16],[1.08,.05,1.36,.16]]:[[-1.05,-.05,-1.42,.14],[-.98,-.3,-1.52,-.3],[-.9,-.48,-1.44,-.66],[-.78,-.66,-1.24,-1],[-.62,-.82,-.98,-1.24],[-.42,-.94,-.68,-1.36],[-.2,-1.02,-.36,-1.36],[.05,-1.05,-.02,-1.32],[.3,-1.02,.32,-1.24]]):far?[[.95,-.5,1.42,-.62],[.7,-.86,1.12,-1.18],[1.05,-.2,1.45,-.12],[.35,-1.02,.55,-1.4]]:[[-.98,-.3,-1.5,-.38],[-.82,-.62,-1.32,-.92],[-.55,-.88,-.88,-1.32],[-.2,-1.02,-.36,-1.42],[-1.05,-.05,-1.45,.12]];
 for(const[a,b,cx2,d]of Ls)s+=brush([[X(a),Y(b),w*(calm?.05:.075)],[X((a+cx2)/2+(far?.02:-.02)),Y((b+d)/2+.06),w*(calm?.03:.05)],[X(cx2),Y(d),0]],lash);
 s+=brush(far?[[X(-.35),Y(.98),0],[X(.2),Y(1.05),2.2],[X(.7),Y(.85),2.6],[X(.98),Y(.4),0]]:[[X(-.98),Y(.3),0],[X(-.72),Y(.75),3],[X(-.2),Y(1.05),2.2],[X(.3),Y(1.04),0]],'#7a3040');
 for(const q of far?[.35,.6,.8]:[-.75,-.55,-.35])s+=brush([[X(q),Y(1.02-Math.abs(q)*.32),1.6],[X(q+(far?.05:-.05)),Y(1.2-Math.abs(q)*.3),0]],'#7a3040');
 s+=brush([[X(-.95),Y(-.85),0],[X(-.45),Y(-1.34),2.2],[X(.3),Y(-1.4),2.4],[X(.9),Y(-1.02),0]],'#c56f72');
 return s}
cut("head2");o+=eye("n",604,calm?296:290,calm?84:77,calm?38:57,false);cut("eye near");o+=eye("f",692,calm?294:288,calm?50:46,calm?37:55,true);cut("eye far");if(calm)o+=`<path d="M560 262C580 247 622 246 648 262M676 262C692 251 712 252 720 260" stroke="#8a4a52" stroke-width="1.5" fill="none" opacity=".8"/>`+[[590,334],[597,337],[604,338],[611,337],[684,333],[690,332],[696,330]].map(([x,y])=>brush([[x,y-5,0],[x-2,y,1.3],[x-4,y+5,0]],"#d2646a","opacity=\".6\"")).join("")+brush([[655,372,0],[664,374,2.2],[671,372,0]],"#fff2ea","opacity=\".8\"")+brush([[672,300,0],[676,314,2],[677,322,0]],"#fffaf4","opacity=\".9\"");
o+=brush(calm?[[556,246,1],[585,237,5.4],[620,243,6.4],[650,259,0]]:[[560,232,1],[585,217,5],[620,214,5.5],[645,221,0]],calm?'#7d6468':'#5b6a93')+brush(calm?[[676,257,1],[697,243,6],[717,238,0]]:[[680,219,1],[698,212,5],[714,218,0]],calm?'#7d6468':'#5b6a93');


cut("brows");
export const pieces=()=>({neck,head:P2.head,'eye near':P2['eye near'],'eye far':P2['eye far'],features:P2.head2+P2.brows});
export const face=k=>k?P2.head+P2['eye near']+P2['eye far']+P2.head2+P2.brows:neck;
export const getDefs=()=>defs, H={lin,rad,blur,clip,P,R,f,b3,b8};
