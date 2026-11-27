"""transplant.py apply|restore <to cap> <from cap> to_id=from_id ...: copy a resource's recorded bytes from one capture into another (same layout), keeping a backup."""
import sys, os, json
mode, to, fr = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
pairs=[tuple(map(int,a.split('='))) for a in sys.argv[4:]]
def rows(c):
    d={}
    for l in open(f'G:/victory-caps/hashes-{c}.tsv',encoding='utf-8',errors='replace'):
        f=l.rstrip('\n').split('\t')
        d.setdefault(int(f[0]),[]).append(f)
    return d
bk=f'G:/victory-caps/transplant-backup-{to}.json'
path=f'G:/victory-caps/capture-{to}/contents.bin'
if mode=='restore':
    saved=json.load(open(bk))
    with open(path,'r+b') as fh:
        for off,hexdata in saved: fh.seek(off); fh.write(bytes.fromhex(hexdata))
    os.remove(bk); print('restored',len(saved)); sys.exit()
T,F=rows(to),rows(fr); saved=[]
src=open(f'G:/victory-caps/capture-{fr}/contents.bin','rb')
with open(path,'r+b') as fh:
    for a,b in pairs:
        for ft,ff in zip(T[a],F[b]):
            assert ft[3]==ff[3] and ft[5]==ff[5] and ft[7]==ff[7] and ft[9]==ff[9], (ft,ff)
            n=int(ft[9]); ot=int(ft[12]); of=int(ff[12])
            fh.seek(ot); saved.append((ot,fh.read(n).hex()))
            src.seek(of); data=src.read(n); fh.seek(ot); fh.write(data)
            print(f'#{a} <- #{b} {ft[3]} f{ft[5]} {n} bytes')
json.dump(saved,open(bk,'w'))
