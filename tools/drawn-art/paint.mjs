// A small painter: clouds out of balls, trees out of leaves, all on plain arrays. No libraries.
import fs from 'fs';import zlib from 'zlib';
export const clamp=(v,a=0,b=1)=>v<a?a:v>b?b:v, mix=(a,b,t)=>a+(b-a)*t, ss=(a,b,x)=>{const t=clamp((x-a)/(b-a));return t*t*(3-2*t)};
export const hex=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16)/255), mix3=(a,b,t)=>[mix(a[0],b[0],t),mix(a[1],b[1],t),mix(a[2],b[2],t)];
export function luck(seed){let s=seed>>>0||1;return (a=0,b=1)=>{s=(Math.imul(s,1664525)+1013904223)>>>0;let x=s;x^=x>>>15;x=Math.imul(x,0x2c1b3c6d);x^=x>>>12;return a+(b-a)*((x>>>0)/4294967296)}}
const h2=(x,y,s)=>{let n=Math.imul(x,374761393)+Math.imul(y,668265263)+Math.imul(s,1274126177);n=Math.imul(n^(n>>>13),1274126177);return ((n^(n>>>16))>>>0)/4294967296};
export function noise(x,y,s=0){const i=Math.floor(x),j=Math.floor(y);let u=x-i,v=y-j;u=u*u*(3-2*u);v=v*v*(3-2*v);return mix(mix(h2(i,j,s),h2(i+1,j,s),u),mix(h2(i,j+1,s),h2(i+1,j+1,s),u),v)}
export function fbm(x,y,s=0,n=5){let a=.5,r=0,t=0;for(let i=0;i<n;i++){r+=a*noise(x,y,s+i*17);t+=a;a*=.5;x=x*2.03+11.3;y=y*2.03+7.1}return r/t}
export const ramp=(stops,t)=>{t=clamp(t);for(let i=1;i<stops.length;i++)if(t<=stops[i][0]){const[a,ca]=stops[i-1],[b,cb]=stops[i];return mix3(ca,cb,(t-a)/(b-a||1))}return stops.at(-1)[1]};
export class Canvas{
 constructor(w,h){this.w=w;this.h=h;this.d=new Float32Array(w*h*4)}
 over(x,y,c,a){if(x<0||y<0||x>=this.w||y>=this.h||a<=0)return;const i=(y*this.w+x)*4,d=this.d,k=1-a;d[i]=c[0]*a+d[i]*k;d[i+1]=c[1]*a+d[i+1]*k;d[i+2]=c[2]*a+d[i+2]*k;d[i+3]=a+d[i+3]*k}
 each(f){for(let y=0;y<this.h;y++)for(let x=0;x<this.w;x++){const r=f(x,y);if(r)this.over(x,y,r,r[3]??1)}}
 // a leaf: a pointed oval
 leaf(cx,cy,len,wid,turn,c,a=1){const co=Math.cos(turn),si=Math.sin(turn),R=Math.ceil(len+1);for(let y=Math.floor(cy-R);y<=cy+R;y++)for(let x=Math.floor(cx-R);x<=cx+R;x++){const dx=x+.5-cx,dy=y+.5-cy,u=(dx*co+dy*si)/len,v=(-dx*si+dy*co);if(u<-1||u>1)continue;const w=wid*(1-u*u)*(1-.35*u);const k=clamp(w-Math.abs(v)+.5);if(k>0)this.over(x,y,c,a*k)}}
 stroke(p,w0,w1,c,a=1){for(let i=1;i<p.length;i++){const[ax,ay]=p[i-1],[bx,by]=p[i],n=Math.max(1,Math.ceil(Math.hypot(bx-ax,by-ay)*1.2));for(let k=0;k<n;k++){const t=k/n,T=(i-1+t)/(p.length-1),r=mix(w0,w1,T)/2,cx=mix(ax,bx,t),cy=mix(ay,by,t);const R=Math.ceil(r+1);for(let y=Math.floor(cy-R);y<=cy+R;y++)for(let x=Math.floor(cx-R);x<=cx+R;x++){const q=clamp(r-Math.hypot(x+.5-cx,y+.5-cy)+.5);if(q>0)this.over(x,y,typeof c=='function'?c((x+.5-cx)/r,T):c,a*q)}}}}
 blur(r){const box=(s,t,w,h,sx,sy)=>{for(let y=0;y<h;y++){for(let k=0;k<4;k++){let sum=0;const at=i=>s[(y*sy+clamp(i,0,w-1)*sx)*4+k];for(let i=-r;i<=r;i++)sum+=at(i);for(let x=0;x<w;x++){t[(y*sy+x*sx)*4+k]=sum/(2*r+1);sum+=at(x+r+1)-at(x-r)}}}};let a=this.d,b=new Float32Array(a.length);for(let i=0;i<2;i++){box(a,b,this.w,this.h,1,this.w);box(b,a,this.h,this.w,this.w,1)}return this}
 png(file,scale){const{w,h,d}=this,row=w*4+1,raw=Buffer.alloc(row*h);for(let y=0;y<h;y++){let p=y*row;raw[p++]=0;for(let x=0;x<w;x++){const i=(y*w+x)*4,a=d[i+3],n=(h2(x,y,5)-.5)*.9;if(a<.004){p+=4;continue}for(let k=0;k<3;k++)raw[p++]=clamp(Math.round(d[i+k]/a*255+n),0,255);raw[p++]=clamp(Math.round(a*255),0,255)}}
  // each row as the difference from the one above packs better
  const f=Buffer.alloc(raw.length);for(let y=h-1;y>=0;y--){f[y*row]=2;for(let i=1;i<row;i++)f[y*row+i]=(raw[y*row+i]-(y?raw[(y-1)*row+i]:0))&255}
  const crc=b=>zlib.crc32(b)>>>0,part=(t,b)=>{const o=Buffer.alloc(12+b.length);o.writeUInt32BE(b.length);o.write(t,4,'latin1');b.copy(o,8);o.writeUInt32BE(crc(o.subarray(4,8+b.length)),8+b.length);return o};
  const H=Buffer.alloc(13);H.writeUInt32BE(w);H.writeUInt32BE(h,4);H[8]=8;H[9]=6;
  fs.writeFileSync(file,Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),part('IHDR',H),part('IDAT',zlib.deflateSync(f,{level:9})),part('IEND',Buffer.alloc(0))]));console.log(file.split('/').pop(),w,h,(fs.statSync(file).size/1e6).toFixed(2)+' MB')}
}
export const norm=v=>{const l=Math.hypot(...v);return v.map(x=>x/l)};
/// Balls with rough edges: the height and the slope of each dot.
export function balls(w,h,list,{rough=.3,grain=2.6}={}){const z=new Float32Array(w*h).fill(-1e9),nx=new Float32Array(w*h),ny=new Float32Array(w*h),nz=new Float32Array(w*h),edge=new Float32Array(w*h);
 list.forEach((b,i)=>{const R=Math.ceil(b.r*(1+rough));for(let y=Math.max(0,Math.floor(b.y-R));y<Math.min(h,b.y+R);y++)for(let x=Math.max(0,Math.floor(b.x-R));x<Math.min(w,b.x+R);x++){
  const n=fbm(x/b.r*grain,y/b.r*grain,i%97,3),r=b.r*(1+rough*(n-.5)*2),dx=x+.5-b.x,dy=y+.5-b.y,d=Math.hypot(dx,dy);const p=y*w+x;const e=clamp(r-d+.5);if(e>edge[p])edge[p]=e;if(d>=r)continue;const hh=Math.sqrt(r*r-d*d),q=b.z+hh;if(q>z[p]){z[p]=q;nx[p]=dx/r;ny[p]=dy/r;nz[p]=hh/r}}});
 return{z,nx,ny,nz,edge}}
