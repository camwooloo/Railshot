import fs from 'fs';import {luck} from './paint.mjs';const r=luck(31),ops=[],EVE=process.argv[2]=='dusk';
ops.push({op:'scene',clear:true,name:EVE?'Summer road at dusk':'Summer road',spawn:[0,.1,0],spawn_yaw:-90,scripts:['rules'],player:{kind:'side_view',walk_speed:3.2,run_speed:5.6,jump_height:1.7,gravity:20,camera_distance:6.6,air_control:.6,fov:46}});
ops.push({op:'environment',style:'anime-2d',environment:EVE?{sky_top:'#262d74',sky_horizon:'#ff9c86',sky_strength:1.25,sky_ground:'#7a5a86',stars:.5,sun_color:'#ff9a5c',sun_strength:3.2,sun_height:14,sun_turn:-62,drawing_tint:'#8d80bd',bloom:.3,vignette:.4,shafts:.6}:{}});
const low=()=>one('summer-grass','summer-grass-2','summer-grass-2'),high=()=>one('tall-grass','tall-grass-2','tall-grass-2');
const flip=()=>r()<.5?[0,180,0]:[0,0,0],one=(...a)=>a[r(0,a.length)|0];
const m=(model,x,y,z,o={})=>ops.push({op:'add',object:{name:o.name??model,model,position:[x,0,z],stand_on:y,solid:false,locked:true,...o}});
const box=(x0,x1,top,d=3.2)=>ops.push({op:'add',object:{name:'Ground',shape:'box',material:'stone',visible:false,size:[x1-x0,1,d],position:[(x0+x1)/2,top-.55,-.4],solid:true,locked:true}});
// far away
if(EVE)m('sun-glow',150,-40,-440,{size:[150,150,.02],name:'Sun glow',tint:'#ffd0a0'});else m('sun-glow',150,46,-560,{size:[120,120,.02],name:'Sun glow',tint:'#c8a8a0'});
m('sky-cloud-tower',-20,4,-520,{name:'Cloud',size:[330,198,.02]});m('sky-cloud-tower',300,-4,-540,{name:'Cloud',size:[300,180,.02]});m('sky-cloud-bank',150,14,-500,{name:'Cloud',size:[210,68,.02]});m('sky-cloud-bank',-190,20,-490,{name:'Cloud',size:[190,61,.02]});m('sky-cloud-small',80,120,-480,{name:'Cloud',size:[90,33,.02]});m('sky-cloud-small',-95,150,-480,{name:'Cloud',size:[70,26,.02]});m('sky-cloud-small',230,130,-480,{name:'Cloud',size:[110,41,.02]});
m('sea-view',60,-147,-430,{name:'Sea'});
m('far-wood',-70,-24,-190,{size:[110,36,.02]});m('far-wood',190,-26,-200,{size:[120,39,.02]});
for(let i=-1;i<3;i++){m('town-row-far',i*108,-10.5,-150-i*.1,{size:[110,16.9,.02]});m('town-row-middle',i*84+30,-8.4,-100-i*.1,{size:[86,13.2,.02]});m('town-row-near',i*56+12,-6.2,-58-i*.1,{size:[58,8.9,.02]})}
for(let i=-1;i<4;i++)m('far-wood',i*62+20,-15.5,-104+i*.1,{size:[70,11,.02]});for(let i=-1;i<4;i++)m('far-wood',i*47,-11,-60+i*.1,{size:[52,8.4,.02]});
for(let x=-40;x<150;x+=17)m('far-wood',x,-9.4,-36-r(0,3),{size:[24,7.8,.02],rotation:flip()});
// the slope behind the road
for(let x=-24;x<130;x+=r(5,9))m('leafy-bush',x,-1.3,r(-9,-6.4),{rotation:flip(),size:[r(3.4,5),r(1.5,2.1),.02]});
const trees=[[-9,'leafy-tree',-5.4],[7.5,'blossom-tree',-4.6],[17,'leafy-tree-2',-6.6],[29,'leafy-tree',-5.2],[39,'blossom-tree',-5.0],[46,'blossom-tree',-7],[58,'leafy-tree-2',-5.2],[70,'leafy-tree',-6],[80,'blossom-tree',-4.7],[88,'blossom-tree',-6.4],[98,'leafy-tree',-5]];
for(const[x,k,z]of trees)m(k,x,-.25,z);
for(let x=-14;x<100;x+=12)m('power-pole',x,0,-2.75);
for(let x=-16;x<102;x+=4)if(!(x>18&&x<24)&&!(x>60&&x<70))m('white-railing',x+2,0,-2.3);
m('drink-machine',11.2,0,-1.9);m('drink-machine',12.4,0,-1.9,{tint:'#bcd6ff'});m('blue-bench',14.4,0,-1.7);m('blue-bench',52,0,-1.7);
for(const x of[60.5,69.5,86,92])m('stone-lantern',x,0,-1.8);
// the road
for(let x=-28;x<108;x+=8){m('stone-road',x+4,-1.4,-.55,{rotation:[-90,0,0],position:[x+4,.0,-.6],stand_on:undefined,size:[8.02,4.3,.02],name:'Road'});m('stone-wall',x+4,-2.24,1.52,{name:'Wall',size:[8.04,2.27,.02]})}
box(-28,108,0);
// the way over steps
for(const[x,n]of[[21,1],[24,2],[27,3],[34,2],[44,1],[47,2],[63,2],[66,3],[75,1]]){m('stone-block-'+n,x,-.03,.22,{name:'Step'});m('stone-road',x,-9,0,{name:'Step top',rotation:[-90,0,0],position:[x,n*.5+.005,-.28],stand_on:undefined,size:[2.96,1.05,.02]});m(low(),x,n*.5-.04,-.74,{name:'Grass',size:[2.9,.3,.02]})
 ops.push({op:'add',object:{name:'Step',shape:'box',material:'stone',visible:false,size:[2.9,n*.5,.8],position:[x,n*.25,-.3],locked:true}})}
// grass, from the slope to the front
for(let x=-26;x<106;x+=2.5){const j=()=>x+r(-.6,.6);m(high(),j(),-.75,-5.4+r(-.3,.3),{name:'Grass',rotation:flip()});m(high(),j(),-.5,-4.3+r(-.3,.3),{name:'Grass',rotation:flip()});m(r()<.6?high():low(),j(),-.14,-3.3+r(-.2,.2),{name:'Grass',rotation:flip()});m(low(),j(),-.06,-2.6+r(-.1,.1),{name:'Grass',rotation:flip()});m(low(),j(),-.05,-2.02+r(-.08,.08),{name:'Grass',rotation:flip(),size:[3.2,r(.2,.4),.02]});m(low(),x+r(-.2,.2),-.04,1.56,{name:'Grass',rotation:flip(),size:[3.1,r(.32,.5),.02]})}
for(let x=-20;x<104;x+=r(3,7))m(one('tall-grass','tall-grass-2'),x,-1.35,2.9+r(0,.3),{name:'Front grass',rotation:flip(),size:[3.4,r(.9,1.4),.02],tint:'#7f98b8'});
for(let x=-10;x<104;x+=20)m('blossom-petals',x,-1,r(.4,1.2),{name:'Petals'});
for(const x of[4,36,76])m('sun-beams',x,-.6,-3.6,{name:'Sunbeams'});
// lamps
if(EVE){const lamp=(x,y,z,color,intensity,range,o={})=>ops.push({op:'add',object:{name:'Lamp light',shape:'none',solid:false,locked:true,position:[x,y,z],light:{kind:'point',color,intensity,range,shadows:false,...o.light},...o.object}});
 for(let x=-14;x<100;x+=12)lamp(x+.78,4.6,-1.6,'#ffc27a',34,9.5,{light:{kind:'spot',angle:130,shadows:x>-10&&x<96},object:{rotation:[-90,0,0]}});
 for(const x of[60.5,69.5,86,92]){lamp(x,1.5,.35,'#ff9a48',7,5)}lamp(11.8,1.3,1.5,'#bfe0ff',8,5);
 for(let x=-14;x<100;x+=6)if(x<18||x>34&&x<64||x>76)m('paper-lanterns',x,0,-1.25,{name:'Paper lanterns'});for(let x=-11;x<100;x+=6)if(x<18||x>34&&x<64||x>76)lamp(x,2.5,.3,'#ffa45c',9,6.5);
 for(let x=-10;x<104;x+=22)m('fireflies',x,.1,-.9,{name:'Fireflies'});lamp(95,3.2,-.2,'#ff8a5a',10,7)}
// stars and the gate
for(const[x,y]of[[5,.5],[8,.5],[16,.6],[21,1.1],[24,1.6],[27,2.1],[30.5,2.4],[34,1.6],[41,.6],[47,1.6],[55,.6],[63,1.6],[66,2.1],[72,2.0],[80,.6]])m('gold-star',x,y,.0,{name:'Star',script:'coin',data:{kind:'star'},locked:false,size:[.5,.5,.02]});
m('shrine-gate',96,0,-.9,{name:'Gate'});ops.push({op:'add',object:{name:'Goal',shape:'none',solid:false,position:[96,1.5,0],size:[1,4,2],script:'goal',data:{words:'You found the old gate!'}}});m('blossom-tree',101,-.2,-2.2);
ops.push({op:'add',object:{name:'Traveller',model:'traveller',position:[0,.84,0],solid:false}});
const id=ops.filter(o=>o.op=='add').length;ops.push({op:'scene',player:{body:id}});fs.writeFileSync(EVE?'dusk.json':'scene.json',JSON.stringify({ops}));console.log(ops.length);
