#!/usr/bin/env python3
"""Progress of the plan: by release, phase and track, from the ticked
milestones and stories. Run from the repository root: python3 plan/status.py"""
import os,re
P='plan'
ML=re.compile(r"^\* \[([ x])\] \*\*Milestone (\d+) — ([^*]+)\*\* \(\[[^\]]+\]\(([^)]+)\)\) — (\d+) pts?")
SL=re.compile(r"^\* \[([ x])\] \[([^\]]+)\]\(([^)]+)\) — (\d+) pts?")
ms={}
for t in sorted(os.listdir(P)):
    r=os.path.join(P,t,'README.md')
    if not os.path.isfile(r): continue
    for line in open(r):
        m=ML.match(line)
        if not m: continue
        done=m.group(1)=='x'; n=int(m.group(2)); f=os.path.join(P,t,m.group(4))
        st=[]
        for l in open(f):
            s=SL.match(l)
            if s: st.append((s.group(1)=='x',int(s.group(4))))
        ms[f"{t} {n}"]=dict(done=done,name=m.group(3).strip(),stories=st)
readme=open(os.path.join(P,'README.md')).read()
phase={}
for line in readme.splitlines():
    m=re.match(r"\| (\d+) \| ((?:[a-z]+ \d+, )*[a-z]+ \d+) \|$",line)
    if m:
        for k in m.group(2).split(', '): phase[k]=int(m.group(1))
def bar(a,b,w=20):
    f=round(w*a/b) if b else 0
    return '█'*f+'░'*(w-f)
def row(label,keys):
    md=sum(ms[k]['done'] for k in keys); mt=len(keys)
    sd=sum(d for k in keys for d,_ in ms[k]['stories']); stt=sum(len(ms[k]['stories']) for k in keys)
    pd=sum(p for k in keys for d,p in ms[k]['stories'] if d); pt=sum(p for k in keys for d,p in ms[k]['stories'])
    print(f"{label:26} {bar(pd,pt)} {100*pd//pt if pt else 0:3d}%  pts {pd:4d}/{pt:<4d} stories {sd:3d}/{stt:<3d} milestones {md:2d}/{mt}")
missing=[k for k in ms if k not in phase]
if missing: print("milestones with no phase:",missing)
REL_FIRST=True
names={1:'1 First light',2:'2 Navigator',3:'3 Daily driver = 0.1',4:'4 Pager+project = 0.2',5:'5 Code+agents = 0.3',6:'6 Diagrams+reading = 0.4',7:'7 Lang. servers = 0.5',8:'8 Own keys = 0.6',9:'9 Installing+rest = 0.7',10:'10 Plugins and web'}
for p in range(1,11): row("Phase "+names[p],[k for k in ms if phase.get(k)==p])
print()
tracks=sorted({k.split()[0] for k in ms})
for t in tracks: row("Track "+t,[k for k in ms if k.split()[0]==t])
print()
row("v0.1 (phases 1-3)",[k for k in ms if phase.get(k,99)<=3])
row("v0.2 (phases 1-4)",[k for k in ms if phase.get(k,99)<=4])
row("v0.3 (phases 1-5)",[k for k in ms if phase.get(k,99)<=5])
row("v0.4 (phases 1-6)",[k for k in ms if phase.get(k,99)<=6])
row("v0.5 (phases 1-7)",[k for k in ms if phase.get(k,99)<=7])
row("v0.6 (phases 1-8)",[k for k in ms if phase.get(k,99)<=8])
row("v0.7 (phases 1-9)",[k for k in ms if phase.get(k,99)<=9])
row("All",list(ms))
print()
for p in range(3,11):
    print("phase",p,"open:",", ".join(f"{k} ({sum(1 for d,_ in ms[k]['stories'] if not d)} open)" for k in ms if phase.get(k)==p and not ms[k]['done']))
