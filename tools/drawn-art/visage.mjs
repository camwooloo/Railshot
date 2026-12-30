// A grown-up anime face, seen from a little to the side and looking right. A few settings change who it is.
import {H,brush} from './face.mjs';const {lin,P,f,clip,blur}=H;
export function visage({skin=['#fdeadd','#f7d5c4','#dba49c','#b87478'],line='#5a343c',iris=['#3a1418','#9a4a1c','#e59a34','#ffe49a'],lash='#24121c',brow='#8d7674',size=1,narrow=.46,tilt=.12,jaw=0,chin=428,mouth=0}={}){
 const [lit,base,shade,deep]=skin,out={};
 // the outline: forehead, brow, a soft cheekbone, then a long line to a small chin
 const D=`M524 220C522 150 566 112 624 112C686 112 720 156 720 218C720 240 716 254 713 266C711 280 715 294 714 312C713 332 ${707+jaw} 352 ${697+jaw} 370C686 390 670 412 658 ${chin-4}C650 ${chin+2} 641 ${chin+1} 633 ${chin-5}C612 412 584 392 ${566-jaw} 368C546 338 527 268 524 220Z`;
 const c=clip('vf',D),soft=blur('vb',5),soft2=blur('vb2',10);
 let o=P('M541 276C530 260 511 260 512 282C514 306 528 330 547 334Z',base,`stroke="${line}" stroke-width="2"`)+P('M537 286C528 274 519 276 521 288C524 304 533 318 543 322Z',shade)+brush([[534,282,0],[525,281,1.5],[527,297,1.5],[536,308,0]],deep);
 o+=P(D,base)+`<g ${c}>`
  +P('M590 250L712 250L716 330C704 366 680 400 654 420C628 406 602 384 588 350Z',lit,`opacity=".8" ${soft2}`)
  +`<ellipse cx="596" cy="342" rx="26" ry="10" fill="#f0827e" opacity=".3" ${soft}/><ellipse cx="694" cy="341" rx="15" ry="9" fill="#f0827e" opacity=".3" ${soft}/>`
  // the shade of the hair, with a crisp edge, and of the side of the head
  +P('M500 90H740V286L728 308L716 268L706 256L692 282L684 266L668 258L660 296L646 264L628 250L612 280L604 258L584 262L570 312L556 292L552 340C560 366 580 388 604 408L560 430L490 400Z',shade,'opacity=".72"')
  +P('M500 90H740V262L716 250L690 246L664 244L630 238L600 246L574 262L556 300L548 330L500 330Z',deep,'opacity=".32"')
  // under the lower lip and along the jaw
  +P(`M560 366C586 394 612 412 636 ${chin-3}L620 ${chin+8}L540 390Z`,shade,`opacity=".55" ${blur('vb3',3)}`)
  +P(`M664 ${chin-10}C684 396 700 372 710 340L724 350L690 ${chin}Z`,'#fff4ea','opacity=".5"')+'</g>'
  +brush([[719,222,.8],[713,264,1.8],[715,306,2],[707+jaw,350,2],[690+jaw,382,2],[658,chin-4,2.6],[645,chin,2.6],[633,chin-5,2.4],[602,404,2],[568-jaw,370,1.8],[550,336,.6]],line);
 out.head=o;
 // g: 1 when the outer corner lies left, -1 when right
 const eye=(id,cx,cy,w,g)=>{const h=w*(g>0?1:1.5)*narrow*.5,a=w/2,X=u=>cx+u*a*g,Y=(v,u=0)=>cy+v*h+u*tilt*h*1.6,m=(u,v)=>f(X(u))+' '+f(Y(v,u));
  const shape=`M${m(1,.42)}C${m(.82,-.4)} ${m(.45,-1)} ${m(-.02,-1)}C${m(-.5,-1)} ${m(-.86,-.72)} ${m(-1,-.12)}C${m(-.88,.52)} ${m(-.5,.96)} ${m(.02,.96)}C${m(.5,.96)} ${m(.82,.78)} ${m(1,.42)}Z`;
  const cc=clip('ve'+id,shape),ix=cx+(g>0?w*.06:w*.02),rx=(g>0?w*.275:w*.36),ry=h*1.22,iy=cy-h*.16;let s=P(shape,'#fffaf6')+`<g ${cc}>`;
  s+=`<ellipse cx="${f(ix)}" cy="${f(iy)}" rx="${f(rx)}" ry="${f(ry)}" fill="${lin('vi'+id,0,iy-ry,0,iy+ry,[[0,iris[0]],[.34,iris[1]],[.62,iris[2]],[1,iris[3]]])}" stroke="${iris[0]}" stroke-width="1.7"/>`;
  for(let i=0;i<26;i++){const t=i/26*6.283,q=.5+.12*(i%3);s+=brush([[ix+Math.cos(t)*rx*q,iy+Math.sin(t)*ry*q,0],[ix+Math.cos(t)*rx*.8,iy+Math.sin(t)*ry*.8,.8],[ix+Math.cos(t)*rx*.95,iy+Math.sin(t)*ry*.95,0]],Math.sin(t)>0?(i%2?'#fff2b8':iris[1]):iris[0],'opacity=".6"')}
  s+=`<ellipse cx="${f(ix)}" cy="${f(iy)}" rx="${f(rx*.36)}" ry="${f(ry*.42)}" fill="#1c080e"/><ellipse cx="${f(ix)}" cy="${f(iy+ry*.62)}" rx="${f(rx*.52)}" ry="${f(ry*.16)}" fill="#fffbe0" opacity=".8"/>`;
  // the lid throws a shade over white and iris
  s+=P(`M${m(-1.2,-1.4)}L${m(1.2,-1.4)}L${m(1.1,.1)}C${m(.7,-.5)} ${m(.3,-.66)} ${m(-.05,-.64)}C${m(-.5,-.62)} ${m(-.8,-.3)} ${m(-1.1,.1)}Z`,'#5a3458','opacity=".5"');
  s+=`<ellipse cx="${f(ix-rx*.42)}" cy="${f(iy-ry*.3)}" rx="${f(rx*.24)}" ry="${f(ry*.17)}" fill="#fff"/><circle cx="${f(ix+rx*.42)}" cy="${f(iy+ry*.36)}" r="${f(rx*.1)}" fill="#fff"/></g>`;
  // the upper lid: one strong, tapering stroke that ends in a wing of lashes
  s+=brush([[X(1.04),Y(.5,1),0],[X(.84),Y(-.28,.84),w*.035],[X(.42),Y(-.9,.42),w*.06],[X(-.05),Y(-1.06,-.05),w*.078],[X(-.55),Y(-.95,-.55),w*.09],[X(-.92),Y(-.5,-.92),w*.085],[X(-1.26),Y(-.32,-1.2),0]],lash);
  for(const[u,v,p,q,k]of[[-.98,-.3,-1.34,.12,.05],[-.88,-.6,-1.36,-.86,.055],[-.66,-.9,-1.02,-1.42,.045],[-.36,-1.04,-.54,-1.52,.034]])s+=brush([[X(u),Y(v,u),w*k],[X((u+p)/2-.03),Y((v+q)/2+.08,u),w*k*.6],[X(p),Y(q,u),0]],lash);
  s+=brush([[X(-1),Y(-.05,-1),0],[X(-.8),Y(.56,-.8),1.7],[X(-.36),Y(.98,-.36),1.3],[X(.12),Y(1.02,.12),0]],line)+brush([[X(-.74),Y(.7,-.74),1.4],[X(-.88),Y(1.08,-.8),0]],line);
  // the crease of the lid, and a touch of red at the corner
  s+=brush([[X(-1.02),Y(-1.02,-1),0],[X(-.5),Y(-1.5,-.5),1.5],[X(.1),Y(-1.56,.1),1.5],[X(.74),Y(-1.06,.74),0]],deep)+brush([[X(-1.2),Y(.02,-1),0],[X(-1),Y(.3,-1),2.4],[X(-.7),Y(.95,-.7),0]],'#e0605c','opacity=".5"');return s};
 out['eye near']=eye('n',603,310,72*size,1);out['eye far']=eye('f',691,309,45*size,-1);
 // nose and mouth stay small. A few strokes of red on the cheeks
 let t=P('M671 348L684 350L675 358Z',shade)+brush([[681,342,0],[685,350,1.6],[679,355,0]],deep)+brush([[676,316,0],[679,332,1.5],[681,342,0]],'#fff8f0');
 t+=brush([[643,384,0],[650,385.2+mouth,1.9],[658,384.2,1.4],[666,385+mouth,1.8],[672,383.4,0]],line)+brush([[651,394,0],[658,395.4,2],[664,394,0]],shade)+brush([[653,389.6,0],[658,390.4,1.8],[663,389.4,0]],'#f3a79c');
 for(const[x,y]of[[586,340],[593,342],[600,343],[607,342],[688,342],[694,341],[700,339]])t+=brush([[x+2,y-4,0],[x,y,1],[x-2,y+4,0]],'#d8615f','opacity=".6"');
 t+=brush([[562,278,.6],[588,267,4],[618,270,4.4],[643,283,.5]],brow)+brush([[674,283,.6],[692,272,4.2],[713,272,.4]],brow);
 out.features=t;return out}
