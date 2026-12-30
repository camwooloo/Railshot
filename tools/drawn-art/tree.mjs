import {Canvas,balls,luck,hex,mix,mix3,ss,clamp,fbm,norm,ramp} from './paint.mjs';
const [,,seed='1',W='1100',H='1200',out='pics/tree1.png',kind='tree',hue='green']=process.argv;const w=+W,h=+H,r=luck(+seed*104729),c=new Canvas(w,h),clumps=[];
const P={gold:['#4a2a22','#7f4a1c','#c07a1e','#eaa72c','#ffd45e','#fff2b4'],green:['#12323f','#1c5148','#2f7a4a','#63a845','#b4d65a','#f4f0a0'],far:['#3d6a8c','#4a7f93','#5e9a95','#86b792','#bcd79a','#f3ecc0'],cherry:['#5d3a6e','#99528a','#d57aa8','#f3a6c4','#ffd0dc','#fff3ea']}[hue].map(hex);
const pal=t=>ramp(P.map((k,i)=>[i/(P.length-1),k]),t);
const bark=[hex('#241a33'),hex('#5b4048'),hex('#c99a72')];
const branch=(x,y,a,len,wd,deep)=>{const pts=[[x,y]];let A=a;for(let i=0;i<7;i++){A+=r(-.16,.16);x+=Math.cos(A)*len/7;y+=Math.sin(A)*len/7;pts.push([x,y])}
 c.stroke(pts,wd,wd*.62,(v,t)=>{const s=clamp(v*.5+.5);return s>.78?bark[2]:mix3(bark[0],bark[1],ss(.2,.75,s+(fbm(x/9+v*3,t*40,4)-.5)*.6))});
 if(deep<=0){return}
 const n=deep>2?3:2+(r()>.5);for(let i=0;i<n;i++)branch(x,y,a+(i-(n-1)/2)*r(.55,.8)+r(-.15,.15),len*r(.5,.66),wd*.58,deep-1);};
if(kind=='tree'){
 const x0=w*.5,y0=h*.985;branch(x0,y0,-Math.PI/2+r(-.05,.05),h*.27,w*.058,4);
 for(const k of[-1,1])c.stroke([[x0+k*w*.055,y0],[x0+k*w*.028,y0-h*.03],[x0+k*w*.012,y0-h*.09]],w*.03,w*.02,bark[k>0?1:0]);
 const n=34;for(let i=0;i<n;i++){const a=i*2.399,q=Math.sqrt((i+.5)/n);clumps.push({x:w*.5+Math.cos(a)*q*w*.36,y:h*.37+Math.sin(a)*q*h*.265,z:(1-q)*w*.12+r(-30,30),r:w*r(.07,.125)})}
}else if(kind=='bush'){for(let i=0;i<16;i++){const f=(i+.5)/16,s=Math.sin(f*Math.PI);clumps.push({x:w*(.08+.84*f),y:h*(.94-.42*s*r(.5,1)),z:r(-20,30),r:h*(.14+.13*s)})}for(let i=0;i<9;i++)clumps.push({x:w*r(.15,.85),y:h*r(.8,.92),z:30,r:h*.16})}
else{// a wood seen from far away: rows of round tops
 for(let row=0;row<4;row++)for(let i=0;i<26;i++){const x=(i+r(0,.9))/26*w*1.04-w*.02;const ends=Math.pow(Math.abs(x/w*2-1),4)*.62;const top=h*(.2+ends+.13*row+.13*Math.sin(x/w*7+ +seed)+.07*Math.sin(x/w*17+ +seed*2));const R=h*r(.07,.13);clumps.push({x,y:top+R,z:row*60+r(0,20),r:R});for(let k=1;k<5;k++)clumps.push({x:x+r(-R,R)*.5,y:top+R+k*R*.95,z:row*60-20,r:R*1.05})}}
const L=norm([.68,-.6,.42]),dabs=[],size=kind=='wood'?h*.0072:w*.0088;
const cy=clumps.reduce((a,b)=>a+b.y,0)/clumps.length,top=Math.min(...clumps.map(b=>b.y-b.r)),bot=Math.max(...clumps.map(b=>b.y+b.r));
for(const b of clumps){const n=Math.round(b.r*b.r/(size*size)*(kind=='wood'?1.7:3.0));for(let i=0;i<n;i++){const a=r(0,6.283),u=Math.sqrt(r())*1.12,nx=Math.cos(a)*u,ny=Math.sin(a)*u,nz=Math.sqrt(Math.max(0,1-u*u));const x=b.x+nx*b.r,y=b.y+ny*b.r;
 const gx=(x-w/2)/(w*.45),gy=(y-cy)/((bot-top)*.5);
 let l=(nx*L[0]+ny*L[1]+nz*L[2])*.56+.10+(kind=='wood'?0:(gx*L[0]*.24+gy*L[1]*.3))+(fbm(x/40,y/40,8,3)-.5)*.35+r(-.09,.09);
 if(kind=='wood')l+=.12-(y-top)/(bot-top)*.35;
 // steps of tone, as painters put them down in groups
 if(nx*L[0]+ny*L[1]>.82&&l>.5)l+=.22;l=clamp(l);const st=Math.floor(l*7)/7;l=mix(l,st,.6);
 dabs.push({x,y,z:b.z+nz*b.r*.6+l*24+r(-7,7),l,a:Math.atan2(ny,nx)+r(-.9,.9)+.5,s:size*r(.7,1.35)})}}
dabs.sort((a,b)=>a.z-b.z);
if(kind!='tree')for(const b of clumps)for(let i=0;i<40;i++){const a=r(0,6.283),u=r(0,.8);c.leaf(b.x+Math.cos(a)*u*b.r,b.y+Math.sin(a)*u*b.r,size*2.6,size*1.6,r(0,6),P[0])}
for(const d of dabs){const k=pal(d.l*.98),v=fbm(d.x/60,d.y/60,33,2)-.5;c.leaf(d.x,d.y,d.s,d.s*.52,d.a,[clamp(k[0]+v*.10),clamp(k[1]+v*.03),clamp(k[2]-v*.08)],1)}
if(process.argv[8])c.blur(+process.argv[8]);
c.png(out);
