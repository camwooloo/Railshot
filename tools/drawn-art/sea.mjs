import {Canvas,luck,hex,mix3,ss,clamp,fbm,noise,ramp,mix} from './paint.mjs';
const w=2000,h=300,r=luck(5);
{const c=new Canvas(w,h);const P=[[0,hex('#cfe6ee')],[.05,hex('#8cc6e2')],[.3,hex('#4c9fd4')],[1,hex('#2b78bd')]];
c.each((x,y)=>{const t=y/h;let k=ramp(P,t);const s=1+t*14;const wv=fbm(x/(40*s**.6),y/(1.2+t*5),3,4)-.5;k=mix3(k,hex('#bfe6f4'),ss(.10,.2,wv)*.55);k=mix3(k,hex('#235f9f'),ss(.08,.24,-wv)*.4);
 const sun=Math.exp(-(((x-w*.63)/(110+t*330))**2));const g=noise(x/(5+t*16),y/(1+t*3.2),7);k=mix3(k,hex('#fff4d8'),sun*ss(.62-.16*sun,.74,g)*.95);return k});c.png('pics/sea.png');
 const l=new Canvas(w,h);c.d;l.each((x,y)=>{const t=y/h,sun=Math.exp(-(((x-w*.63)/(90+t*300))**2));const g=noise(x/(4+t*13),y/(1+t*2.6),31);const a=sun*ss(.74,.84,g);return a>.02?[1,.93,.78,a]:0});l.png('pics/glitter.png')}
{const W=2000,H=360;const c=new Canvas(W,H);for(const[i,[a,b,cc,am,sd]]of[['#a9c1e6','#c9d3ee','#ffe2d2',.55,3],['#7fa3d4','#a7bfe2','#ffd9c4',.42,11],['#5b87b8','#86acc9','#f2d3b8',.26,29]].entries()){const A=hex(a),B=hex(b),C=hex(cc);const top=x=>H*(1-am*(.35+.9*Math.pow(fbm(x/(420-i*90),sd,sd,5),1.3)))*1+ (x<W*.0?0:0);const T=Array.from({length:W+4},(_,x)=>top(x));
 c.each((x,y)=>{if(y<T[x]-.5)return 0;const e=clamp(y-T[x]+.5);const d=(y-T[x])/H;const rid=fbm((x+y*.9)/34,y/52,sd+7,4)-.5+(T[x+3]-T[x])*.12;let k=mix3(A,B,ss(0,.4,d));k=mix3(k,C,ss(.06,.16,rid)*(1-ss(0,.38,d))*.75);k=mix3(k,mix3(A,[.2,.3,.6],.2),ss(.06,.2,-rid)*.5*(1-ss(0,.3,d)));return[...k,e]})}
 const N=W-160,o=new Canvas(N,H);for(let y=0;y<H;y++)for(let x=0;x<N;x++)for(let k=0;k<4;k++){const a=c.d[(y*W+x)*4+k],b=x<160?c.d[(y*W+N+x)*4+k]:0;o.d[(y*N+x)*4+k]=x<160?mix(b,a,ss(0,160,x)):a}o.png('pics/mountains.png')}
// sun glow: light only
{const c=new Canvas(512,512);c.each((x,y)=>{const d=Math.hypot(x-256,y-256)/256;const a=Math.pow(clamp(1-d),2.6);return a>.02?[1,.86,.64,Math.pow(a,1.7)]:0});c.png('pics/glow.png')}
// beams
{const c=new Canvas(900,900);c.each((x,y)=>{const u=(x+y*.62)/900,v=y/900;const s=fbm(u*9,0,3,3);const a=ss(.5,.72,s)*Math.sin(Math.PI*clamp(v))*Math.sin(Math.PI*clamp(x/900))*.8;return a>.02?[1,.9,.7,Math.pow(a,1.7)*1.3]:0});c.blur(4);c.png('pics/beams.png')}
// the road from above: grass, earth, paving with the shadows of leaves
{const W=1600,H=520,c=new Canvas(W,H),q=luck(77);const stone=['#c9b8b4','#b7a9b4','#d8c8ba','#a99fb3','#e4d5c2'].map(hex);
 c.each((x,y)=>mix3(hex('#4c8a4c'),hex('#7fb552'),fbm(x/50,y/30,5,4)));
 const rows=9;for(let j=0;j<rows;j++){let x=-q(0,60);const y0=H*.2+j*(H*.62/rows),hh=H*.62/rows;while(x<W+40){const ww=q(56,120);const k=stone[q(0,5)|0],s=q(0,99);const x0=x,g=4;for(let y=Math.floor(y0);y<y0+hh;y++)for(let X=Math.max(0,Math.floor(x0));X<Math.min(W,x0+ww);X++){const e=Math.min(X-x0,x0+ww-X,y-y0,y0+hh-y)+ (fbm(X/9,y/9,s|0,2)-.5)*5;if(e<g*.6)c.over(X,y,hex('#6d6a7c'),.9);else{const n=fbm(X/28,y/16,s|0,4);let m=mix3(k,hex('#fff1dc'),ss(.52,.7,n)*.4);m=mix3(m,hex('#8b83a0'),ss(.5,.3,n)*.4);if(e<g*1.5&&y-y0<hh*.5)m=mix3(m,[1,.97,.9],.5);c.over(X,y,m,1)}}x+=ww}}
 c.each((x,y)=>{const s=fbm(x/70,y/34,41,3)+(noise(x/11,y/6,42)-.5)*.22;const a=ss(.5,.56,s)*.42;return a>.01?[.24,.24,.5,a]:0});
 for(let i=0;i<9000;i++){const x=q(0,W),side=q()<.5,t=Math.pow(q(),2.2);const y=side?H*(.2-.2*(1-t)+q(-.02,.045)):H*(.82+.18*(1-t)*q()+q(-.045,.02));c.leaf(x,y,q(5,13),q(1.2,2.4),-Math.PI/2+q(-.7,.7),mix3(hex('#2f7048'),hex('#c5dc62'),q()**1.4))}
 for(let i=0;i<260;i++){const x=q(0,W),y=q(H*.2,H*.82);c.leaf(x,y,q(4,8),q(2,3.6),q(0,6),[hex('#f3a6c4'),hex('#ffd7df'),hex('#e9c45c'),hex('#8bbf57')][q(0,4)|0])}
 // both ends fit together
 const o=new Canvas(W,H);o.d.set(c.d);for(let y=0;y<H;y++)for(let x=0;x<120;x++){const t=ss(0,1,x/120);for(let k=0;k<4;k++){const a=(y*W+x)*4+k,b=(y*W+(W-120+x))*4+k;o.d[b]=mix(c.d[b],c.d[a],t)}}
 const p=new Canvas(W-120,H);for(let y=0;y<H;y++)p.d.set(o.d.subarray((y*W+120)*4,(y*W+W)*4),y*(W-120)*4);p.png('pics/road.png')}
// the stone wall below the road, seen from the front
{const W=1480,H=420,c=new Canvas(W,H),q=luck(9);const S=['#8f8aa6','#a69cb0','#7d7c9c','#b9aab2','#9a91a0'].map(hex);c.each(()=>hex('#3a3a58'));
 const rows=6;for(let j=0;j<rows;j++){const hh=H/rows,n=13+(j%2),ww=W/n;for(let i=-1;i<=n;i++){const x0=i*ww+(j%2?ww*.5:0)+q(-9,9),y0=j*hh+q(-5,5),k=S[q(0,5)|0],s=q(0,99)|0,cx=x0+ww/2,cy=y0+hh/2,rx=ww*q(.47,.51),ry=hh*q(.46,.51);for(let y=Math.max(0,Math.floor(y0-8));y<Math.min(H,y0+hh+8);y++)for(let X=Math.floor(x0-8);X<x0+ww+8;X++){const x=((X%W)+W)%W,dx=(X-cx)/rx,dy=(y-cy)/ry,d=(Math.abs(dx)**4+Math.abs(dy)**4)**.25+(fbm(X/20,y/20,s,3)-.5)*.16;if(d>1)continue;const n1=fbm(X/24,y/18,s+3,5);let l=.45+dx*.22-dy*.42+(n1-.5)*1.3;let m=mix3(mix3(k,hex('#3d3f66'),.45),k,ss(.2,.4,l));m=mix3(m,mix3(k,hex('#ffe9cf'),.55),ss(.66,.76,l));m=mix3(m,hex('#5d8f58'),ss(.56,.7,fbm(X/60,y/44,61,4)+(1-y/H)*.18)*.7);if(d>.93)m=mix3(m,hex('#34345a'),.5);c.over(x,y,m,1)}}}
 for(let i=0;i<5200;i++){const x=q(0,W),t=Math.pow(q(),2.4),hang=40+70*fbm(x/60,1,8,3);const y=t*hang;c.leaf(x,y,q(8,20),q(1.4,2.8),Math.PI/2+q(-.6,.6),mix3(hex('#2c6a48'),hex('#bfd95e'),clamp(1-t*1.1+q(-.3,.15))))}
 c.png('pics/wall.png');
 // blocks to stand on: the same stones, 3 m by half a metre a step
 for(const n of[1,2,3]){const w=555,h=Math.round(92.5*n)+12,o=new Canvas(w,h),x0=n*170,y0=56;for(let y=0;y<h;y++)for(let x=0;x<w;x++){const e=Math.min(x,w-1-x,h-1-y)+(fbm(x/14,y/14,n,3)-.5)*9;if(e<2)continue;const i=((y+y0)*W+x+x0)*4;let k=[c.d[i],c.d[i+1],c.d[i+2]];k=mix3(k,hex('#2f2d55'),ss(14,2,Math.min(x,h-1-y))*.45+(1-x/w)*.12);if(w-x<9)k=mix3(k,hex('#ffe9cf'),.35);o.over(x,y,k,clamp(e-2))}
 for(let i=0;i<1500;i++){const x=q(3,w-3),t=Math.pow(q(),2),hang=16+34*fbm(x/50,2,n,3);c.leaf;o.leaf(x,5+t*hang,q(6,15),q(1.3,2.6),Math.PI/2+q(-.7,.7),mix3(hex('#2c6a48'),hex('#cfe56a'),clamp(1-t*1.2+q(-.3,.15))))}
 o.png('pics/block'+n+'.png')}}
