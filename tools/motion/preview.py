"""Pictures of a movement at several moments, without the engine: python preview.py lamplighter_moves walk strike:0,.15,.29,.5 [-o folder]
Another body: --shape file.json, made by the test `shape_for_movements` in crates/engine/src/kit/anime.rs."""
import sys,os,struct,json,math
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[HERE,os.path.join(HERE,'../heroes')]
import numpy as np
from PIL import Image, ImageDraw
from numba import njit
from look import _draw
from motion import *
D=os.path.join(HERE,'../../crates/engine/src/kit/hero/lamplighter/')
def load():
    b=open(D+'shape.glb','rb').read(); n=struct.unpack_from('<I',b,12)[0]; j=json.loads(b[20:20+n]); bl=b[28+n:]
    def acc(i):
        a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; t={5126:np.float32,5121:np.uint8,5125:np.uint32}[a['componentType']]; c={'SCALAR':1,'VEC3':3,'VEC4':4,'VEC2':2}[a['type']]
        return np.frombuffer(bl,t,a['count']*c,v['byteOffset']).reshape(-1,c)
    V,N,J,W,F,C=[],[],[],[],[],[]; o=0; cols=dict(skin=(.6,.38,.25),cloth=(.16,.28,.3),leather=(.34,.2,.12),metal=(.45,.38,.22),glow=(.4,1,.9))
    for p in j['meshes'][0]['primitives']:
        a=p['attributes']; nm=j['materials'][p['material']]['name']; v=acc(a['POSITION']); V.append(v); N.append(acc(a['NORMAL'])); J.append(acc(a['JOINTS_0'])); W.append(acc(a['WEIGHTS_0'])/255.); F.append(acc(p['indices']).reshape(-1,3).astype(np.int64)+o); o+=len(v)
        col=cols[nm.split('/')[0]]
        if 'trousers' in nm: col=(.32,.3,.31)
        if 'scarf' in nm: col=(.6,.36,.1)
        if 'beard' in nm: col=(.6,.58,.54)
        C.append(np.tile(col,(len(v),1)))
    return [np.concatenate(x) for x in (V,N,J,W,F,C)]
@njit(fastmath=True)
def skin(V,N,J,W,R,T,oV,oN):
    for i in range(len(V)):
        for k in range(4):
            w=W[i,k]
            if w==0: continue
            j=J[i,k]
            for a in range(3):
                oV[i,a]+=w*(R[j,a,0]*V[i,0]+R[j,a,1]*V[i,1]+R[j,a,2]*V[i,2]+T[j,a]); oN[i,a]+=w*(R[j,a,0]*N[i,0]+R[j,a,1]*N[i,1]+R[j,a,2]*N[i,2])
def mat(q): x,y,z,w=q; return np.array([[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]])
SHAPE=sys.argv[sys.argv.index('--shape')+1] if '--shape' in sys.argv else None
def load_json(d):
    """Pieces with their corners, and the bones that hold them."""
    cols=dict(Face=(.9,.72,.6),Skin=(.9,.72,.6),Neck=(.9,.72,.6),Hair=(.75,.75,.8),Coat=(.2,.22,.3),Lining=(.45,.1,.14),Scarf=(.55,.12,.16),Trousers=(.22,.2,.24),Boots=(.34,.24,.2),Gold=(.8,.62,.25),Steel=(.6,.63,.68),Gem=(.3,.7,.9))
    V,N,J,W,F,C=[],[],[],[],[],[]; o=0
    for p in d['pieces']:
        v=np.array(p['at'],float); f=np.array(p['triangles'],np.int64).reshape(-1,3); n=np.zeros_like(v); c=np.cross(v[f[:,1]]-v[f[:,0]],v[f[:,2]]-v[f[:,0]])
        for k in range(3): np.add.at(n,f[:,k],c)
        V.append(v); N.append(n/np.maximum(np.linalg.norm(n,axis=1,keepdims=True),1e-12)); J.append(np.array(p['bones'],np.int64)); W.append(np.array(p['parts'],float)/255.); F.append(f+o); C.append(np.tile(cols.get(p['name'],(.5,.5,.5)),(len(v),1))); o+=len(v)
    return [np.concatenate(x) for x in (V,N,J,W,F,C)]
if SHAPE:
    _d=json.load(open(SHAPE)); M=load_json(_d); B=Body([(b['name'],b['parent'],b['at']) for b in _d['bones']],heel=-.055,ball=.094)
else:
    B=Body([(b['name'],b['parent'],b['at']) for b in json.load(open(D+'hero.json'))['bones']]); M=load()
def draw(turns,hips,view,size=(260,300),high=2.35,mid=(0,1.08,0),shift=(0,0,0)):
    Wq,P=B.globals(turns,hips); R=np.array([mat(a) for a in Wq]); T=np.array([p-r@a for p,r,a in zip(P,R,B.at)]); V,N,J,W,F,C=M; oV=np.zeros((len(V),3)); oN=np.zeros((len(V),3)); skin(V.astype(float),N.astype(float),J,W,R,T,oV,oN)
    w,h=size; c,s=math.cos(view),math.sin(view); X=np.array([[c,0,-s],[0,1,0],[s,0,c]]); v=(oV+np.array(shift)-np.array(mid))@X.T; z=h/high; Pp=np.stack([w/2+v[:,0]*z,h/2-v[:,1]*z,v[:,2]],1); dep=np.full((h,w),-1e9); out=np.zeros((h,w,6)); _draw(Pp,oN@X.T,C,F,w,h,dep,out)
    n=out[...,:3]; n/=np.maximum(np.linalg.norm(n,axis=-1,keepdims=True),1e-9); lam=lambda d:np.clip((n*(np.array(d)/np.linalg.norm(d))).sum(-1),0,1)[...,None]
    im=np.where(dep[...,None]>-1e8,np.clip(out[...,3:]*(lam((.5,.7,.6))*1.2+lam((-.8,.3,-.3))*.4+.3),0,1)**(1/2.2),.62); gy=int(h/2+mid[1]*z); im[gy:gy+1]=.35
    return Image.fromarray((im*255).astype(np.uint8))
def sheet(m,file,n=8,views=(-math.pi/2,-.5),times=None,size=(260,300)):
    T,H,S,c,note=B.bake(m); ts=times if times is not None else np.linspace(0,m.seconds*(1-1/n if m.loop else 1),n); o=Image.new('RGB',(size[0]*len(ts),size[1]*len(views)))
    for i,t in enumerate(ts):
        k=min(round(t/m.seconds*m.n),m.n)
        for j,v in enumerate(views): im=draw(T[k],H[k],v,size); ImageDraw.Draw(im).text((4,4),f'{m.name} {t:.2f}',fill=(255,255,255)); o.paste(im,(size[0]*i,size[1]*j))
    o.save(file)

if __name__=='__main__':
    import importlib
    a=sys.argv[1:]; out='.'
    if '-o' in a: i=a.index('-o'); out=a[i+1]; del a[i:i+2]
    if '--shape' in a: i=a.index('--shape'); del a[i:i+2]
    L=importlib.import_module(a[0])
    for x in a[1:]: nm,*t=x.split(':'); sheet(getattr(L,nm)() if hasattr(L,nm) else next(m for m in L.all_moves() if m.name==nm),f'{out}/{nm}.png',times=[float(v) for v in t[0].split(',')] if t else None)
