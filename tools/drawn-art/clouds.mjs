import {Canvas,balls,luck,hex,mix,mix3,ss,clamp,fbm,noise,norm,ramp} from './paint.mjs';
const [,,seed='1',W='1500',H='900',out='pics/cloud1.png',kind='tower']=process.argv;const w=+W,h=+H,r=luck(+seed*7919);
const list=[],base=h*.86;
const grow=(x,y,R,z,deep)=>{list.push({x,y,r:R,z});if(deep<=0||R<5)return;if(deep>1)for(let i=0;i<4;i++){const q=R*r(.3,.52),a=r(0,6.283),d=R*r(.15,.7);const nx=x+Math.cos(a)*d,ny=y+Math.sin(a)*d*.8;if(ny<base-q*.3)grow(nx,ny,q,z+Math.sqrt(R*R-d*d)*.86-q*.45,deep-2)}const n=deep>2?6:5;for(let i=0;i<n;i++){const a=-Math.PI/2+r(-1.75,1.75),q=R*r(.34,.62),d=R*r(.72,1.0);const nx=x+Math.cos(a)*d*1.05,ny=y+Math.sin(a)*d*.9;if(ny>base-q*.2)continue;grow(nx,ny,q,z+r(-.1,.75)*R*.6,deep-1)}};
if(kind=='tower'){// big heaps, highest a little left of the middle
 for(let i=0;i<9;i++)grow(w*(.14+.72*i/8)+r(-15,15),base-h*.1,h*r(.11,.15),r(-40,0),3);
 for(const[fx,fy,fr]of[[.40,.40,.17],[.52,.52,.18],[.30,.60,.17],[.62,.66,.15],[.18,.72,.12],[.74,.75,.11],[.44,.68,.2],[.86,.8,.07],[.08,.81,.06],[.45,.27,.11]])grow(w*(fx+r(-.02,.02)),h*(fy+r(-.02,.02)),h*fr*1.05,r(-20,20),4);
}else{const n=9;for(let i=0;i<n;i++){const f=i/(n-1),s=Math.sin(f*Math.PI);grow(w*(.08+.84*f)+r(-20,20),base-h*(.12+.2*s*r(.6,1)),h*(.1+.17*s)*r(.8,1.1),r(-10,10),4)}}
const g=balls(w,h,list,{rough:.24,grain:2.2}),big=balls(w,h,list.filter(b=>b.r>h*.075),{rough:.1});
const L=norm([.72,-.62,.42]),c=new Canvas(w,h);
const deep=hex('#7f93cf'),shade=hex('#a3b4e4'),soft=hex('#d3d3f2'),warm=hex('#ffe3cf'),lit=hex('#fff8ea'),low=hex('#c9b6dc');
c.each((x,y)=>{const p=y*w+x,e=g.edge[p];if(e<=0)return;
 const s=g.nx[p]*L[0]+g.ny[p]*L[1]+g.nz[p]*L[2],S=big.z[p]>-1e8?big.nx[p]*L[0]+big.ny[p]*L[1]+big.nz[p]*L[2]:s;
 const f=fbm(x/46,y/46,3,5)-.5,fine=fbm(x/9,y/9,9,3)-.5;const height=clamp((base-y)/(base-h*.1));
 let l=s*.5+S*.62+f*.5+fine*.2+height*.24-.1;
 // clear steps with soft paint edges
 let k=mix3(deep,shade,ss(-.02,.14,l));k=mix3(k,soft,ss(.30,.38,l));k=mix3(k,warm,ss(.46,.52,l));k=mix3(k,lit,ss(.58,.70,l));
 k=mix3(k,low,ss(.35,0,height)*.55);
 const b=ss(base+h*.05*(f*3+fine*2),base-h*.13,y+ (f*h*.16));// the underside dissolves
 const wisp=clamp(e)*b;return[...k,wisp]});
// thin veils drawn over it
c.each((x,y)=>{const v=fbm(x/260,y/38,21,5),m=ss(.5,.82,v)*ss(h*.55,h*.8,y)*ss(h,h*.9,y)*Math.sin(Math.PI*x/w);return m>.01?[...mix3(soft,warm,.4),m*.55]:0});
c.png(out);
