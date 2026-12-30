// Writes the drawing for the engine: art.svg with one group for each part, and drawing.json with bones, hair and animations.
import fs from 'fs';import path from 'path';
import {parts,extraDefs} from './body.mjs';import {pieces,getDefs} from './face.mjs';import {clumps} from './hair.mjs';import {bones,animations} from './moves.mjs';
const out=process.argv[2];fs.mkdirSync(out,{recursive:true});
const all={...parts,...pieces()};
fs.writeFileSync(path.join(out,'art.svg'),`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 1850" width="1200" height="1850"><defs>${getDefs()}${extraDefs}</defs>\n${Object.entries(all).map(([k,v])=>`<g id="${k}">${v}</g>`).join('\n')}\n</svg>\n`);
const hair=(layer,x)=>({hair:clumps.filter(c=>c.layer==layer).map(({layer,...c})=>({...c,fine:c.fine?Math.round(c.fine*1.7):0,loose:c.loose?c.loose+2:0,...(layer=='back'?{}:{sway:layer=='side'?.6:.35}),points:c.points.map(p=>p.map(v=>Math.round(v)))})),color:'hair',bone:'head',...x});
const pic=(picture,bone,x={})=>({picture,bone,...x});
const limb=(a,b,x={})=>pic(a,a,{next:b,soft:26,...x});
const tail=(points,width)=>({points,width,fine:3,loose:0,wave:7,tone:1,shine:.3,root:.7,sway:1.5});
const list=[hair('back',{depth:-14}),{hair:[tail([[590,505],[520,560],[470,660],[430,770],[372,860]],46),tail([[596,512],[540,600],[508,720],[486,830],[440,930]],52)],color:'scarf',bone:'neck'},pic('far forearm','far forearm'),limb('far arm','far forearm'),
 pic('coat back','hips',{next:'far thigh',soft:420,follow:.35,sway:{from:760,to:1280,much:.55}}),
 limb('far thigh','far shin'),pic('far shin','far shin',{next:'far foot',soft:30}),limb('near thigh','near shin'),pic('near shin','near shin',{next:'near foot',soft:30}),
 pic('coat far','hips',{next:'far thigh',soft:420,follow:.55,sway:{from:760,to:1280,much:.4}}),
 pic('neck','neck'),pic('torso','chest',{next:'hips',soft:90}),pic('coat near','hips',{next:'near thigh',soft:420,follow:.55,sway:{from:760,to:1280,much:.45}}),
 pic('scarf','neck'),pic('head','head'),
 pic('eye near','head',{depth:7,lid:306}),pic('eye far','head',{depth:7,lid:304}),pic('features','head',{depth:8}),
 hair('side',{depth:3}),hair('cap',{depth:2}),hair('front',{depth:12}),
 pic('near forearm','near forearm'),limb('near arm','near forearm')];
fs.writeFileSync(path.join(out,'drawing.json'),JSON.stringify({about:'A young traveller with very long hair, a blue coat and a red scarf. Looks to the right in the drawing',source:'Made for Railshot in code, under the licence of the engine',height:1.68,top:70,feet:[600,1788],sharpness:2,art:'art.svg',bones,
 colors:{hair:['#4a5596','#a3b7ea','#eef4ff','#6fc7e8','#2b2f66','#ffffff'],scarf:['#7a1734','#d63a40','#ff8a74','#ef5a4e','#4a0a2c','#ffd9c4']},parts:list,animations},null,1).replace(/\[\s+(-?[\d.]+(?:,\s+-?[\d.]+)*)\s+\]/g,(_,a)=>'['+a.replace(/\s+/g,' ')+']'));
console.log(fs.statSync(path.join(out,'drawing.json')).size,fs.statSync(path.join(out,'art.svg')).size);
