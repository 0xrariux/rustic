"""SVG autonomes. Toutes les valeurs viennent des statistiques par campagne."""
from html import escape
from math import log10
from corpus import ENGINES
from run import HORIZONS

NAMES={"native":"Rust natif","ast":"Rustic AST","vm":"Rustic VM","rhai":"Rhai AST",
       "rune":"Rune","mimas":"Mimas","lua":"Lua","grain":"Rhai Grain","floor":"Pilote"}
COLORS=dict(zip(ENGINES,["#3f4a61","#a83f00","#09634f","#794bb1","#3462aa","#bc305c","#00799f"]))
INK="#172435"
MUTED="#4e6075"
GRID="#d9e2e8"
PAPER="#ffffff"

class Canvas:
    def __init__(self,width,height,title,description):
        self.items=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-labelledby="title description">',
                    f'<title id="title">{escape(title)}</title><desc id="description">{escape(description)}</desc>',
                    '<style>text{font-family:system-ui,sans-serif;font-variant-numeric:tabular-nums}</style>',
                    f'<rect width="100%" height="100%" fill="{PAPER}"/>']
        self.text(24,36,title,23,bold=True)
        self.text(24,62,description,14,color=MUTED)

    def text(self,x,y,label,size=13,color=INK,anchor="start",bold=False):
        weight=700 if bold else 450
        self.items.append(f'<text x="{x:.2f}" y="{y:.2f}" font-size="{size}" fill="{color}" text-anchor="{anchor}" font-weight="{weight}">{escape(str(label))}</text>')

    def line(self,x,y,a,b,color=GRID,width=1,dash="none",opacity=1):
        self.items.append(f'<line x1="{x:.2f}" y1="{y:.2f}" x2="{a:.2f}" y2="{b:.2f}" stroke="{color}" stroke-width="{width}" stroke-dasharray="{dash}" opacity="{opacity}"/>')

    def mark(self,x,y,e,campaign,title,r=4):
        col=COLORS[e]
        label=f'<title>{escape(title)}</title>'
        if campaign==1:
            self.items.append(f'<circle cx="{x:.2f}" cy="{y:.2f}" r="{r}" fill="{col}">{label}</circle>')
        else:
            self.items.append(f'<rect x="{x-r:.2f}" y="{y-r:.2f}" width="{2*r}" height="{2*r}" stroke="{col}" stroke-width="1.8" fill="white">{label}</rect>')

    def legend(self,y):
        for j,e in enumerate(ENGINES):
            x=24+159*j
            self.line(x,y,x+19,y,COLORS[e],3)
            self.text(x+26,y+5,NAMES[e],14)

    def save(self,p):
        p.write_text("\n".join(self.items+["</svg>"])+"\n")

def label(x):
    return f"{x:g}".replace(".",",")

def scale(x,lo,hi,a,b):
    if not lo<=x<=hi:
        raise ValueError(f"{x} hors échelle graphique [{lo},{hi}]")
    return a+(b-a)*log10(x/lo)/log10(hi/lo)

def dots(root,stats,cold):
    cases=[("decisions","Décisions"),("hvac","HVAC"),("integer","Entier"),
           ("physics","Physique"),("host9","9 appels hôtes"),("copy256","Transfert 256"),
           ("ok_var","Succès variable"),("batch_int","Lot entier"),("batch_fp","Lot physique")]
    if cold: cases=cases[:6]
    title="Du moteur neuf au premier résultat" if cold else "Temps par opération rapporté au Rust natif"
    desc=("µs, échelle logarithmique · traits de Q1 à Q3" if cold else
          "Rapport apparié, échelle logarithmique · traits pour les IC à 95 %")
    desc+=" · cercle plein pour A, carré creux pour B"
    c=Canvas(1150,123+((len(cases)+2)//3)*289,title,desc)
    if cold:
        ticks=[.1,1,10,100,1000,10000]
    else:
        ticks=[1,10,100,1000,10000]
    for j,(case,name) in enumerate(cases):
        left=22+(j%3)*377
        top=108+(j//3)*289
        start=left+99
        end=left+340
        c.text(left,top,name,17,bold=True)
        def x(t): return scale(t,ticks[0],ticks[-1],start,end)
        for t in ticks:
            c.line(x(t),top+15,x(t),top+223)
            c.text(x(t),top+242,label(t),11,MUTED,"middle")
        for i,e in enumerate(ENGINES):
            y=top+31+i*30
            c.text(left,y+4,NAMES[e],13,COLORS[e],bold=e=="vm")
            for camp in (1,2):
                r=stats[camp,case,0,"direct" if cold else "hot",e]
                if cold: lo,mid,hi=(r[k]/1000 for k in ("q1","median","q3"))
                else: lo,mid,hi=(r["native"][k] for k in ("lo","median","hi"))
                y0=y+(-5 if camp==1 else 5)
                c.line(x(lo),y0,x(hi),y0,COLORS[e],2)
                c.mark(x(mid),y0,e,camp,f"{NAMES[e]} · {mid:.3g} [{lo:.3g} – {hi:.3g}]",3.5)
    c.save(root/("first.svg" if cold else "relative.svg"))

def horizons(root,stats):
    c=Canvas(1150,585,"Budget total depuis un moteur neuf",
             "Deux axes logarithmiques · médianes observées en µs · A en trait plein, B en pointillés · aucune extrapolation")
    c.legend(94)
    for j,(case,name) in enumerate([("decisions","Décisions"),("hvac","HVAC")]):
        left=90+j*551
        right=left+460
        top=160
        bottom=520
        c.text(left,136,name,18,bold=True)
        def x(h): return scale(h,1,1000,left,right)
        def y(t): return scale(t,.1,10000,bottom,top)
        for t in (.1,1,10,100,1000,10000):
            c.line(left,y(t),right,y(t))
            c.text(left-10,y(t)+4,label(t),12,MUTED,"end")
        for h in HORIZONS:
            c.line(x(h),top,x(h),bottom)
            c.text(x(h),bottom+23,label(h),13,MUTED,"middle")
        c.text((left+right)/2,bottom+49,"Nombre d’appels",14,MUTED,"middle")
        for e in ENGINES:
            for camp in (1,2):
                pts=[(h,stats[camp,case,h,"usage",e]["median"]/1000) for h in HORIZONS]
                for (u,a),(v,b) in zip(pts,pts[1:]):
                    c.line(x(u),y(a),x(v),y(b),COLORS[e],2.2 if camp==1 else 1.6,
                           "none" if camp==1 else "6 4",.9)
                for h,t in pts:
                    c.mark(x(h),y(t),e,camp,f"{NAMES[e]} · {h} appels · {t:.3g} µs",3 if camp==2 else 4)
    c.save(root/"usage.svg")

def generate(root,stats):
    dots(root,stats,False)
    dots(root,stats,True)
    horizons(root,stats)
