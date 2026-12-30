// The town by the sea, as SVG: rows of houses with tiled roofs, windows, balconies, poles and trees.
import {luck,hex,mix3,fbm} from './paint.mjs';import fs from 'fs';
const r=luck(42),f=v=>v.toFixed(1),css=c=>'#'+c.map(v=>Math.max(0,Math.min(255,Math.round(v*255))).toString(16).padStart(2,'0')).join('');
let air=0;const AIR=hex('#b9cdea');const K=(h,to='#000000',t=0)=>css(mix3(mix3(hex(h),hex(to),t),AIR,air));
const P=(pts,c,x='')=>`<path d="M${pts.map(p=>f(p[0])+' '+f(p[1])).join('L')}Z" fill="${c}" ${x}/>`,R=(x,y,w,h,c,e='')=>`<rect x="${f(x)}" y="${f(y)}" width="${f(w)}" height="${f(h)}" fill="${c}" ${e}/>`,Li=(pts,c,w,o='')=>`<path d="M${pts.map(p=>f(p[0])+' '+f(p[1])).join('L')}" fill="none" stroke="${c}" stroke-width="${w}" ${o}/>`;
const walls=['#e8ddd8','#d9cfd8','#f0e2cc','#cfd4e4','#e6cdbd','#d5dcd6'],roofs=['#4a5f8f','#7a4a5a','#53698c','#8f5a52','#3f6a78','#5c5078'];
const pick=a=>a[r(0,a.length)|0];
export function house(x,b,w,h,floors){let o='';const s=w*.34,up=s*.18,wall=pick(walls),roof=pick(roofs),rh=h*.30+w*.06,ov=w*.07;const fl=h/floors;
 // front in shade, side in the sun
 o+=P([[x,b],[x+w,b],[x+w,b-h],[x,b-h]],K(wall,'#7a80b8',.36));o+=P([[x+w,b],[x+w+s,b-up],[x+w+s,b-h-up],[x+w,b-h]],K(wall,'#ffe2b8',.55));
 o+=R(x,b-h,w,h*.09,K(wall,'#4a4f8a',.6));o+=R(x,b-h*.06,w,h*.06,K('#8a86a4'));
 for(let i=0;i<5;i++)o+=Li([[x+r(0,w),b-r(0,h*.8)],[x+r(0,w),b-r(0,h*.8)]].map((p,j,a)=>[a[0][0],p[1]]),K(wall,'#666a9a',.5),.7,'opacity=".6"');
 for(let k=0;k<floors;k++){const y=b-fl*(k+1)+fl*.3,n=Math.max(2,Math.round(w/34)),ww=w/n;
  for(let i=0;i<n;i++){const wx=x+i*ww+ww*.2,W=ww*.6,H=fl*.44;if(k==0&&i==n-1&&r()<.7){o+=R(wx,b-fl*.72,W*.8,fl*.72,K('#5d4a58'))+R(wx+W*.1,b-fl*.62,W*.6,fl*.25,K('#8a7480'))+`<circle cx="${f(wx+W*.68)}" cy="${f(b-fl*.3)}" r="1" fill="${K('#e8d49a')}"/>`;continue}
   const lit=r()<.3,g=lit?'#ffd58a':'#5876ac';o+=R(wx-1.6,y-1.6,W+3.2,H+3.2,K('#f3ecec','#7a80b8',.25));o+=R(wx,y,W,H,K(g));if(lit)glow.push([wx,y,W,H]);
   if(!lit)o+=P([[wx,y],[wx+W*.55,y],[wx+W*.2,y+H],[wx,y+H]],K('#a9c8ea'))+P([[wx+W*.7,y],[wx+W*.82,y],[wx+W*.5,y+H],[wx+W*.38,y+H]],K('#86a8d8'));else o+=P([[wx,y],[wx+W*.3,y],[wx+W*.22,y+H],[wx,y+H]],K('#fff0c8'))+R(wx+W*.6,y+H*.5,W*.2,H*.5,K('#b87a5a'));
   o+=Li([[wx+W/2,y],[wx+W/2,y+H]],K('#e8e0e4','#7a80b8',.3),1.3)+Li([[wx,y+H*.42],[wx+W,y+H*.42]],K('#e8e0e4','#7a80b8',.3),.9);o+=R(wx-2.4,y+H+1.4,W+4.8,2,K('#8d88a8'));
   if(r()<.18)o+=R(wx+W+2,y+H*.6,9,7,K('#cfd2dd'))+`<circle cx="${f(wx+W+6)}" cy="${f(y+H*.6+3.5)}" r="2.5" fill="${K('#7c829c')}"/>`}
  if(k>0&&r()<.55){const y1=b-fl*k-fl*.02;o+=R(x+w*.06,y1-fl*.30,w*.88,fl*.05,K('#f0e6e2'));for(let i=0;i<=w/4.4;i++)o+=R(x+w*.06+i*3.9,y1-fl*.28,1,fl*.28,K('#cfc6d6'));o+=R(x+w*.03,y1,w*.94,fl*.07,K('#a59fba'));
   if(r()<.7){for(let i=0;i<4;i++){const c=pick(['#ffffff','#e67a7a','#7ab0e0','#f3d27a','#f0c0d0']);o+=P([[x+w*(.15+i*.17),y1-fl*.42],[x+w*(.15+i*.17)+w*.1,y1-fl*.42],[x+w*(.15+i*.17)+w*.095,y1-fl*.16],[x+w*(.15+i*.17)+w*.01,y1-fl*.17]],K(c))}o+=Li([[x+w*.1,y1-fl*.42],[x+w*.9,y1-fl*.42]],K('#6a6484'),.7)}}
  // window on the sunny side
  o+=P([[x+w+s*.3,b-fl*k-fl*.3-up*.3],[x+w+s*.72,b-fl*k-fl*.3-up*.72],[x+w+s*.72,b-fl*k-fl*.72-up*.72],[x+w+s*.3,b-fl*k-fl*.72-up*.3]],K('#7fa6d6'))+P([[x+w+s*.3,b-fl*k-fl*.5-up*.3],[x+w+s*.72,b-fl*k-fl*.6-up*.72],[x+w+s*.72,b-fl*k-fl*.72-up*.72],[x+w+s*.3,b-fl*k-fl*.72-up*.3]],K('#fff0d0'))}
 // roof
 const y=b-h,A=[x-ov,y+2],B=[x+w+ov*.4,y+2],C=[x+w+s*.5,y-rh-up*.5],D=[x+s*.5-ov*.6,y-rh-up*.5];o+=P([A,B,C,D],K(roof,'#2c2f66',.18));
 o+=P([[x+w+ov*.2,y+2],[x+w+s+ov*.5,y-up+2],[x+w+s*.5,y-rh-up*.5]],K(wall,'#ffdcae',.6));
 const rows=Math.max(5,Math.round(rh/4.2));for(let i=0;i<rows;i++){const t=i/rows,L=[A[0]+(D[0]-A[0])*t,A[1]+(D[1]-A[1])*t],Q=[B[0]+(C[0]-B[0])*t,B[1]+(C[1]-B[1])*t];o+=Li([L,Q],K(roof,i%2?'#9fb2e0':'#20244c',i%2?.4:.45),i%2?.9:1.2);const n=Math.round(w/5.5);let d='';for(let j=0;j<=n;j++){const u=(j+(i%2)*.5)/n;if(u<=1)d+=`M${f(L[0]+(Q[0]-L[0])*u)} ${f(L[1])}l${f((D[0]-A[0])/rows)} ${f((D[1]-A[1])/rows)}`}o+=`<path d="${d}" stroke="${K(roof,'#20244c',.35)}" stroke-width=".7" fill="none"/>`}
 for(let i=0;i<5;i++){const u=r(.1,.85),v=r(.1,.7),px=A[0]+(B[0]-A[0])*u+(D[0]-A[0])*v,py=A[1]+(D[1]-A[1])*v;o+=P([[px,py],[px+w*.09,py],[px+w*.10,py-3.4],[px+w*.01,py-3.4]],K(roof,'#ffd9b0',.35),'opacity=".7"')}
 o+=Li([D,C],K(roof,'#ffe6c4',.62),3.2)+Li([[B[0],B[1]],[C[0],C[1]]],K(roof,'#ffe6c4',.7),2.4)+Li([[C[0],C[1]],[x+w+s+ov*.5,y-up+2]],K(roof,'#ffe6c4',.5),3)+Li([A,B],K(roof,'#1c1f48',.55),2.4);
 if(r()<.4){const ax=x+w*r(.3,.7),ay=y-rh*.8;o+=Li([[ax,ay],[ax,ay-26]],K('#565a80'),1.2)+[0,6,12].map(i=>Li([[ax-9+i*.4,ay-25+i],[ax+9-i*.4,ay-25+i]],K('#565a80'),1)).join('')}
 if(r()<.25){const ax=x+w*.4;o+=R(ax,y-rh*.75-12,15,15,K('#c8ccd8'))+R(ax+10,y-rh*.75-12,5,15,K('#fff0da'))}
 return o}
let glow=[];
const tuft=(x,b,q)=>{let o='';const n=70;const L=[];for(let i=0;i<n;i++){const a=r(0,6.283),u=Math.sqrt(r());L.push([x+Math.cos(a)*u*q,b-q*.8+Math.sin(a)*u*q*.85,Math.cos(a)*u*.6-Math.sin(a)*u*.7])}L.sort((p,s)=>p[2]-s[2]);o+=`<ellipse cx="${f(x)}" cy="${f(b-q*.7)}" rx="${f(q*.92)}" ry="${f(q*.8)}" fill="${K('#1f4a55')}"/>`;for(const[a,c,l]of L){const t=l+r(-.2,.2);const k=t>.45?'#d9de78':t>.15?'#86b858':t>-.2?'#47885a':'#2a6058';const z=q*r(.12,.2);o+=`<ellipse cx="${f(a)}" cy="${f(c)}" rx="${f(z)}" ry="${f(z*.62)}" transform="rotate(${r(-50,50)|0} ${f(a)} ${f(c)})" fill="${K(k)}"/>`}return o};
const pole=(x,b,h)=>{let o=R(x-2,b-h,4,h,K('#5a5570'))+R(x+.8,b-h,1.2,h,K('#e6cdb8'));for(const[i,w]of[[8,26],[17,20]])o+=R(x-w/2,b-h+i,w,2.2,K('#4a4664'))+[-.45,-.2,.2,.45].map(k=>R(x+w*k-1,b-h+i-4,2,4,K('#e8e4ea'))).join('');o+=R(x+3,b-h+24,8,13,K('#8a88a4'));return o};
const rowOf=(w,b,scale,a,fl)=>{air=a;glow=[];let o='';let x=-r(0,30);while(x<w){if(r()<.17){const q=r(26,40)*scale;o+=tuft(x+q,b,q);x+=q*1.7;continue}const W=r(62,112)*scale,n=r()<fl?3:2;o+=house(x,b+r(-3,3),W,n*r(29,34)*scale,n);x+=W*1.42+r(-4,12);if(r()<.5)o+=tuft(x-6,b+2,r(12,22)*scale)}
 const q=[];for(let p=90;p<w;p+=r(240,330)){q.push(p);o+=pole(p,b,150*scale)}
 for(let i=1;i<q.length;i++)for(const k of[8,9,17,18]){const y=b-150*scale+k-4,dx=(k%2?-1:1)*9;o+=`<path d="M${f(q[i-1]+dx)} ${f(y)}Q${f((q[i-1]+q[i])/2)} ${f(y+20*scale)} ${f(q[i]+dx)} ${f(y)}" fill="none" stroke="${K('#3c3a5a')}" stroke-width=".9"/>`}
 return[o,glow.map(([x,y,w,h])=>R(x,y,w,h,'#ffd58a')).join('')]};
export function town(){const o=[];const S=[['row far',1500,400,.62,.5,.3],['row mid',1500,400,.82,.27,.3],['row near',1500,400,1.08,.06,.2]];for(const[n,w,b,s,a,fl]of S){const[g,l]=rowOf(w,b,s,a,fl);o.push([n,g],[n+' windows',l])}return o}
if(process.argv[2]){const o=town();fs.writeFileSync('town.svg',`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1500 900" width="1500" height="900"><rect width="1500" height="900" fill="#9cc7ee"/><g transform="translate(0,-160)">${o[0][1]}</g><g transform="translate(0,40)">${o[2][1]}</g><g transform="translate(0,470)">${o[4][1]}</g></svg>`)}
