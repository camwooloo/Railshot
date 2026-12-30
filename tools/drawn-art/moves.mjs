// The bones and movements that the figures share.
export const bones=[['hips',null,600,900],['chest','hips',600,740],['neck','chest',604,480],['head','neck',606,400],
['near thigh','hips',588,930],['near shin','near thigh',586,1350],['near foot','near shin',590,1700],
['far thigh','hips',646,930],['far shin','far thigh',646,1350],['far foot','far shin',650,1700],
['near arm','chest',518,530],['near forearm','near arm',510,716],['near hand','near forearm',508,890],
['far arm','chest',682,530],['far forearm','far arm',678,716],['far hand','far forearm',676,890]].map(([name,parent,x,y])=>({name,...(parent?{parent}:{}),at:[x,y]}));
const W=(a,b)=>[[0,a[0]],[.25,a[1]],[.5,a[2]],[.75,a[3]],[1,a[0]]].map(([t,v])=>[(t+b)%1.0001,v]);
const k=(...v)=>v.map((x,i)=>[i/(v.length-1),...(Array.isArray(x)?x:[x])]);
const shift=(q)=>{const n=q.length-1;const h=n/2;const r=[];for(let i=0;i<=n;i++){r.push([i/n,...q[(i+h)%n].slice(1)])}return r};
const thW=k(26,16,0,-16,-24,-12,14,30,26),shW=k(-4,-14,-8,-6,-22,-52,-54,-20,-4),ftW=k(6,-2,0,2,-16,-8,4,10,6);
const thR=k(40,20,-6,-28,-36,-10,34,54,40),shR=k(-18,-34,-22,-18,-60,-104,-96,-46,-18),ftR=k(8,-4,2,4,-26,-16,0,10,8);
const anim=(name,seconds,keys,x={})=>({name,seconds,...x,keys});
export const animations=[
 anim('Idle',3.6,{chest:k([0,0,0],[-.6,0,-3],[0,0,0]),neck:k(0,.5,0),head:k(0,1.4,.4,-1,0),'near arm':k(-3,-1.6,-3),'near forearm':k(6,8,6),'far arm':k(3,2,3),'far forearm':k(5,7,5),hips:k([0,0,0],[0,0,2],[0,0,0])}),
 anim('Walk',1.0,{hips:k([-2,0,6],[-2,0,-4],[-2,0,-8],[-2,0,2],[-2,0,6],[-2,0,-4],[-2,0,-8],[-2,0,2],[-2,0,6]),chest:k(-1,0,-1,0,-1),head:k(1,2,1,2,1),
  'near thigh':thW,'near shin':shW,'near foot':ftW,'far thigh':shift(thW),'far shin':shift(shW),'far foot':shift(ftW),
  'near arm':k(-26,-4,22,0,-26),'near forearm':k(8,14,30,16,8),'far arm':k(22,0,-26,-4,22),'far forearm':k(30,16,8,14,30)}),
 anim('Run',.62,{hips:k([-9,0,8],[-9,0,14],[-9,0,-12],[-9,0,-16],[-9,0,8],[-9,0,14],[-9,0,-12],[-9,0,-16],[-9,0,8]),chest:k(-5,-7,-5,-7,-5),head:k(9,11,9,11,9),
  'near thigh':thR,'near shin':shR,'near foot':ftR,'far thigh':shift(thR),'far shin':shift(shR),'far foot':shift(ftR),
  'near arm':k(-52,-10,44,6,-52),'near forearm':k(62,80,96,84,62),'far arm':k(44,6,-52,-10,44),'far forearm':k(96,84,62,80,96)}),
 anim('Jump',.5,{hips:k([-3,0,14],[-6,0,0],[-6,0,0]),chest:k(-2,-5,-4),head:k(4,8,6),'near thigh':k(20,52,46),'near shin':k(-50,-84,-74),'near foot':k(0,-14,-14),'far thigh':k(-20,-14,-8),'far shin':k(-20,-34,-38),'far foot':k(-20,-28,-24),'near arm':k(20,-34,-40),'near forearm':k(30,48,44),'far arm':k(40,96,88),'far forearm':k(30,30,34)},{once:true}),
 anim('Fall',.5,{hips:k([-6,0,0],[-2,0,0],[-2,0,0]),chest:k(-4,2,2),head:k(6,-3,-3),'near thigh':k(46,34,32),'near shin':k(-74,-46,-42),'near foot':k(-14,4,4),'far thigh':k(-8,6,6),'far shin':k(-38,-30,-28),'far foot':k(-24,-4,-4),'near arm':k(-40,-58,-62),'near forearm':k(44,30,28),'far arm':k(88,112,116),'far forearm':k(34,24,24)},{once:true}),
 anim('Wave',2.0,{chest:k(0,1,1,1,0),head:k(0,3,2,3,0),'near arm':k(-3,-3,-3,-3,-3),'near forearm':k(6,8,8,8,6),'far arm':k(3,128,132,128,3),'far forearm':k([5],[22],[52],[14],[52],[18],[5])}),
];
