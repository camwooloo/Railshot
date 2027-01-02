"""Pictures of a movement at several moments, without the engine: python preview.py lamplighter_moves walk strike:0,.15,.29,.5 [-o folder]. HERO=name for another."""
import sys,os,struct,json,math
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[HERE,os.path.join(HERE,'../heroes')]
import numpy as np
from PIL import Image, ImageDraw
from numba import njit
from look import _draw
from motion import *
D=os.path.join(HERE,'../../crates/engine/src/kit/hero/'+os.environ.get('HERO','lamplighter')+'/')
def load():
    b=open(D+'shape.glb','rb').read(); n=struct.unpack_from('<I',b,12)[0]; j=json.loads(b[20:20+n]); bl=b[28+n:]
    def acc(i):
        a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; t={5126:np.float32,5121:np.uint8,5125:np.uint32,5123:np.uint16,5122:np.int16,5120:np.int8}[a['componentType']]; c={'SCALAR':1,'VEC3':3,'VEC4':4,'VEC2':2}[a['type']]
        w=v.get('byteStride',0)//np.dtype(t).itemsize or c
        return np.frombuffer(bl,t,a['count']*w,v['byteOffset']).reshape(-1,w)[:,:c]
    V,N,J,W,F,C=[],[],[],[],[],[]; o=0; cols=dict(skin=(.6,.38,.25),cloth=(.16,.28,.3),leather=(.34,.2,.12),metal=(.45,.38,.22),glow=(.4,1,.9))
    for p in j['meshes'][0]['primitives']:
        a=p['attributes']; nm=j['materials'][p['material']]['name']; v=acc(a['POSITION']); V.append(v); N.append(acc(a['NORMAL'])/32767.); J.append(acc(a['JOINTS_0'])); W.append(acc(a['WEIGHTS_0'])/255.); F.append(acc(p['indices']).reshape(-1,3).astype(np.int64)+o); o+=len(v)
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
B=Body([(b['name'],b['parent'],b['at']) for b in json.load(open(D+'hero.json'))['bones']])
M=load()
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
    L=importlib.import_module(a[0])
    for x in a[1:]: nm,*t=x.split(':'); sheet(getattr(L,nm)(),f'{out}/{nm}.png',times=[float(v) for v in t[0].split(',')] if t else None)
