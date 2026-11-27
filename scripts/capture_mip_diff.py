"""Match BC textures across captures by their smallest level's bytes and
compare what each capture holds of them."""
import sys, hashlib, collections
BPB={**{f:8 for f in (70,71,72,79,80,81)}, **{f:16 for f in (73,74,75,76,77,78,82,83,84,94,95,96,97,98,99)}}
def align(x,a): return (x+a-1)//a*a
def layout(w,h,mips,fmt):
    out=[]; off=0
    for i in range(mips):
        mw,mh=max(1,w>>i),max(1,h>>i)
        rb=(mw+3)//4*BPB[fmt]; rows=(mh+3)//4; pitch=align(rb,256)
        off=align(off,512); out.append((off,rb,rows,pitch)); off+=pitch*(rows-1)+rb
    return out
def load(c):
    rows=[l.rstrip('\n').split('\t') for l in open(f'G:/victory-caps/hashes-{c}.tsv',encoding='utf-8',errors='replace')]
    fh=open(f'G:/victory-caps/capture-{c}/contents.bin','rb')
    tex={}
    for f in rows:
        if len(f)<13 or f[2]!='3' or f[6]!='0x0': continue
        fmt=int(f[5]); 
        if fmt not in BPB or f[7]!='0': continue
        w,h,_=map(int,f[3].split('x')); mips=int(f[4]); count=int(f[8]); fileoff=int(f[12])
        if count!=mips or fileoff==2**64-1: continue
        lay=layout(w,h,mips,fmt)
        fh.seek(fileoff); data=fh.read(int(f[9]))
        hs=[]
        for off,rb,nr,pitch in lay:
            m=hashlib.blake2b(digest_size=8)
            for r in range(nr): m.update(data[off+r*pitch:off+r*pitch+rb])
            hs.append(m.hexdigest())
        name=f[1]; base=int(name.split('from level ')[1].split()[0]) if 'from level' in name else -1
        key=(fmt,hs[-1],max(1,w>>(mips-1)),max(1,h>>(mips-1)))
        tex.setdefault(key,[]).append(dict(w=w,h=h,mips=mips,base=base,hs=hs,again='made again' in name,name=name))
    return tex
clean=[int(x) for x in sys.argv[1].split(',')]; por=int(sys.argv[2])
C=[load(c) for c in clean]; P=load(por)
print('BC textures (by smallest level):', len(P), [len(c) for c in C])
fewer=[]; other=[]
for k,pl in P.items():
    if not all(k in c for c in C): continue
    p=max(pl,key=lambda t:t['w'])
    cw=[max(c[k],key=lambda t:t['w']) for c in C]
    if all(t['w']==cw[0]['w'] for t in cw) and p['w']<cw[0]['w']:
        fewer.append((k,p,cw[0]))
    # same size: compare level contents
    if all(t['w']==p['w'] and t['hs']==cw[0]['hs'] for t in cw) and p['w']==cw[0]['w'] and p['hs']!=cw[0]['hs']:
        bad=[i for i,(a,b) in enumerate(zip(p['hs'],cw[0]['hs'])) if a!=b]
        other.append((k,p,bad))
print('held at a smaller size in porcelain than in every clean capture:',len(fewer))
for k,p,c in sorted(fewer,key=lambda x:-x[2]['w'])[:40]:
    print(f"   fmt {k[0]} full {c['w']}x{c['h']} (clean, base {c['base']}) -> porcelain {p['w']}x{p['h']} base {p['base']}{' made again' if p['again'] else ''}  {p['name'][:40]}")
print('same size, other bytes in porcelain (levels differing):',len(other))
for k,p,bad in other[:30]: print(f"   fmt {k[0]} {p['w']}x{p['h']} levels {bad}{' made again' if p['again'] else ''} {p['name'][:40]}")
