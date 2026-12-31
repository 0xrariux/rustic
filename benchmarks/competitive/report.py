"""Restitution française. Aucune exécution d'un langage dans ce module."""
import csv
import os
import statistics as st
from collections import Counter, defaultdict
from pathlib import Path
import charts
from analysis import audit, divergence, export, read_blocks, table
from build import digest
from charts import NAMES
from corpus import CASES, BATCH, ENGINES, ALL, HERE
from parity import require
from run import read, HORIZONS

LABELS={
    "pass":"Passage simple", "integer":"Entier", "physics":"Physique f64",
    "decisions":"Décisions", "host1":"Un appel hôte", "host9":"Neuf appels hôtes",
    "cache32":"Télémétrie 32 chargée","cache256":"Télémétrie 256 chargée",
    "copy32":"Télémétrie 32 transférée","copy256":"Télémétrie 256 transférée",
    "hvac":"HVAC par tick","path":"HVAC, parcours complet","ok":"Succès [20, 22]",
    "missing":"Absence [0]","first":"Premier zéro [0, 0]","second":"Second zéro [7, 0]",
    "ok_var":"Succès variable","first_var":"Premier zéro, autre valeur variable",
    "second_var":"Second zéro, autre valeur variable","batch_int":"Lot entier",
    "batch_fp":"Lot physique","batch_dec":"Lot de décisions","floor":"Pilote vide",
}
LABELS.update({"wide_"+k:"M5 · "+LABELS[k] for k in CASES if "wide_"+k in CASES})
COMMON=[k for k in CASES if not k.startswith("wide_")]
WIDE=[k for k in CASES if k.startswith("wide_")]
SINGLE=[k for k in COMMON if k not in BATCH]
AB=(1,2)

def f(x,n=None):
    if n is None:
        n=3 if abs(x)<1 else 2 if abs(x)<100 else 1 if abs(x)<1000 else 0
    return f"{x:,.{n}f}".replace(",","\u202f").replace(".",",")

def pair(values):
    return " / ".join(values)

def grid(headers,rows):
    def line(v): return "| "+" | ".join(map(str,v))+" |"
    return "\n".join([line(headers),line(["---"]+["---:"]*(len(headers)-1)),*(line(row) for row in rows)])

def spread(r,div=1):
    if r is None: return "s.o."
    return f'{f(r["median"]/div)} [{f(r["q1"]/div)} – {f(r["q3"]/div)}]'+(
        "" if r["n"]==21 else f' n={r["n"]}')

def ci(p):
    if not p: return "n.d."
    flag="†" if p["cross"] and (p["lo"]!=1 or p["hi"]!=1) else ""
    if p["n"]!=21: flag+=f' (n={p["n"]})'
    def number(x):
        return f(x,3 if .9<x<1.1 else None)
    return f'{number(p["median"])} [{number(p["lo"])} – {number(p["hi"])}]{flag}'

def field(s,c,e,m="hot",h=0):
    return [s[a,c,h,m,e] for a in AB]

def med(s,c,e,div=1,m="hot",h=0):
    return pair(f(r["median"]/div) for r in field(s,c,e,m,h))

def ratio(s,c,e,base="native",m="hot",h=0):
    return pair(f(r[base]["median"]) if r[base] else "n.d." for r in field(s,c,e,m,h))

def comparison(s,c,e,m="hot",h=0):
    rows=field(s,c,e,m,h)
    return pair(ci(r["vm"]) for r in rows)

def win(s,c,e,m="hot",h=0):
    rows=field(s,c,e,m,h)
    p=[r["vm"] for r in rows]
    if not all(p): return "?"
    if max(x["hi"] for x in p)<1: return "<"
    if min(x["lo"] for x in p)>1: return ">"
    if any(x["cross"] for x in p): return "≈"
    return "↔"

def intro(s,blocks,ident,prefix):
    def row(e):
        return [NAMES[e],med(s,"decisions",e,1000,"usage",1),
                med(s,"decisions",e),med(s,"batch_int",e),
                med(s,"hvac",e),med(s,"hvac",e,1000,"usage",1000)]
    t=grid(["Moteur","1 décision, µs","Décision chaude, ns","Entier en lot, ns/calcul",
            "Tick chaud, ns","1 000 ticks, µs"],[row(e) for e in ENGINES])
    control=" · ".join(row("grain"))
    return f"""# Rustic M5 face à Rhai, Rune, Mimas et Lua

## Synthèse pour le choix du moteur

**Lua pour un script unique, Rustic VM pour un contrôleur HVAC déjà prêt.** Pour une boucle de jeu, Lua est le plus rapide des scripts sur nos calculs entiers et physiques. Rustic VM est la plus rapide des interpréteurs sur le passage simple et l’appel hôte isolé. Rust natif constitue la référence quand l’application peut être recompilée.

Sur ce Mac Apple M5, chaque paire de nombres indique **A / B**, deux campagnes indépendantes. Les colonnes à 1 et 1 000 appels comprennent la mise en route. Les colonnes chaudes commencent avec une fonction prête. Chaque lot entier fait 256 calculs dans le script.

{t}

**Contrôle séparé**, dans le même ordre de colonnes · {control}.

- **Script unique.** Pour une décision depuis un moteur neuf, Lua prend {med(s,"decisions","lua",1000,"usage",1)} µs. Rustic AST et VM coûtent respectivement {ratio(s,"decisions","ast","native","usage",1)}× et {ratio(s,"decisions","vm","native","usage",1)}× le natif déjà compilé. Le premier appel natif dure seulement {med(s,"decisions","native",1000,"usage",1)} µs, d’où des ratios sensibles au chronomètre.
- **Boucle de jeu.** À chaud, la décision coûte {ratio(s,"decisions","ast")}× et {ratio(s,"decisions","vm")}× le natif en AST et VM. Le natif est proche du pilote vide. En lot entier, les facteurs sont {ratio(s,"batch_int","ast")}× et {ratio(s,"batch_int","vm")}×. En physique, ils atteignent {ratio(s,"batch_fp","ast")}× et {ratio(s,"batch_fp","vm")}×. Pour le passage minimal seul, la VM prend {med(s,"pass","vm")} ns.
- **HVAC.** Le tick préparé coûte {ratio(s,"hvac","ast")}× et {ratio(s,"hvac","vm")}× le natif. Lua prend {ratio(s,"hvac","lua","vm")}× le temps de la VM à chaud. Depuis un moteur neuf, le budget mesuré à 1 000 ticks favorise encore Lua. L’avantage de la VM sur l’AST est confirmé dès l’horizon de 100 appels dans les deux usages. Les cas du test imposent l’état de chaque tick.
- **Priorité d’optimisation.** Dans la série qui précède la chauffe, la préparation de la VM prend {med(s,"decisions","vm",1000,"prep")} µs sur un total direct de {med(s,"decisions","vm",1000,"direct")} µs pour la décision. Le même programme prêt répond ensuite en {med(s,"decisions","vm")} ns. Profiler d’abord la création des tables et la vérification pour les scripts courts. Pour le calcul intensif, profiler la boucle d’instructions et les opérations numériques. Les chronos isolent la phase coûteuse, sans attribuer son coût à une instruction particulière.

Les [graphiques](#graphiques), les [budgets directs](#budgets-depuis-un-moteur-neuf) et les [tableaux à chaud](#temps-en-regime-etabli) détaillent ces choix. Les [mesures brutes]({prefix}/full/blocks.jsonl) couvrent {f(len(blocks),0)} blocs et {f(sum(len(b["rows"]) for b in blocks),0)} processus chronométrés, hors passe rapide. Aucune moyenne globale.

## Graphiques

Les deux campagnes sont représentées séparément. Les traits horizontaux indiquent les intervalles des rapports ou les quartiles des temps selon la figure. Les axes logarithmiques sont indiqués dans chaque SVG. Les tableaux comprennent aussi les scénarios absents des figures.

![Rapports de temps au natif et intervalles à 95 %]({prefix}/relative.svg)

![Microsecondes depuis la création au premier retour]({prefix}/first.svg)

![Temps total des cinq préfixes de décisions et de ticks]({prefix}/usage.svg)
"""

def design(root,ident,blocks,s,prefix):
    a=blocks[0]["rows"][0]["start"]
    b=blocks[-1]["rows"][-1]["start"]
    duration=[r["ns"]/1e6 for block in blocks for r in block["rows"] if not r["horizon"]]
    below=sum(x<100 for x in duration)
    above=sum(x>300 for x in duration)
    q=read(root/"parity.json")
    branches=q["decisions"]["native"]["branches"]
    floor=field(s,"floor","floor")
    near=[LABELS[k] for k in SINGLE if any(
         s[j,k,0,"hot","native"]["median"]<=2*floor[j-1]["median"] for j in AB)]
    return f"""## Ce qui a été mesuré

Les sources de la livraison ~{ident["m5"]}~ ont été comparées à ~{ident["tested"]}~. Les 24 fichiers du delta concernent la documentation, les résultats et le programme autonome de validation ~docs/m5/limits.rs~, rejoué séparément. Aucun changement des sources compilées, du manifeste, du verrou principal, des scripts de mesure ou des données de test. Le repère M4 ~c72b54999be831d6f4a6cc4be3ee4fdf2662fe10~ n’entre dans aucune paire. La branche locale ~bench/post-m5~ contient le protocole ~{ident["protocol"]}~ puis le harnais mesuré ~{ident["harness"]}~.

- Modèle {ident["hardware"][0]}, {ident["hardware"][2]}, {int(ident["hardware"][1])//2**30} Gio, macOS {ident["os"].splitlines()[1].split()[-1]}, {ident["system"]}. ARM64 natif, drapeau de traduction {ident["hardware"][3]}, sur secteur. Premiers et derniers lancements UTC {a} et {b}. Les [versions exactes]({prefix}/manifest.json) incluent {ident["rustc"].splitlines()[0]}, {ident["cargo"]} et {ident["cc"][0]}.
- Release commune, optimisation 3, 16 unités de génération, symboles retirés, aucune compilation pendant les campagnes. Rhai standard 1.28.0, Rune 0.14.2, Mimas 0.4.0, mlua 0.12.3, PUC Lua 5.5.1 vendored compilé à -O3 et lié statiquement. Grain utilise Rhai 1.28.0 dans son propre binaire. Les 22 cas Grain ont zéro résidu signalé.
- Le [guide](../benchmarks/competitive/README.md) détaille les API, les limites, le GC et les portages. Le [contrôle de parité]({prefix}/parity.json) couvre les 176 couples communs et les 21 de l’annexe, plus le pilote. Sur 256 décisions, les branches 0 à 3 ont {", ".join(str(branches[f"m{i};"]) for i in range(4))} passages. Comparaison exacte des états, effets ordonnés et validations, tolérance absolue 10⁻¹² pour les doubles finis. Aucun calcul de script délégué à Rust hors fonctions hôtes prévues.
- Un processus par moteur et par bloc, exécution séquentielle. Graine 73105, 21 blocs par cas et campagne. Chacune des sept références occupe chacune des sept positions trois fois, Grain intercalé à part. Les [positions]({prefix}/positions.csv) de l’annexe à trois moteurs varient de six à neuf, une source possible de biais. Une minute de pause entre campagnes. Aucune élimination des extrêmes.
- Sources et données déjà lues, préparation et premier retour mesurés directement. Puis trois cycles complets de chauffe. Après calibration, même nombre de cycles par couple dans les deux campagnes. Parmi {f(len(duration),0)} lots, médiane {f(st.median(duration))} ms, étendue {f(min(duration))} à {f(max(duration))} ms. {below} durent moins de 100 ms et {above} dépassent 300 ms. Les observations hors cible restent dans les séries.
- Les cases temporelles donnent la **médiane [Q1 – Q3]** de 21 observations par campagne, sauf effectif explicite. À chaud, ce sont des moyennes de lot par opération. Les débits sont l’inverse de la médiane. Le témoin vaut {pair(spread(r) for r in floor)} ns/appel. Le natif est à moins de deux fois ce plancher dans au moins une campagne pour {", ".join(near)}. Conserver les temps absolus pour ces comparaisons. Aucun temps n’est soustrait.
- **× natif** est le temps du moteur divisé par celui du natif. **× VM** divise par le temps Rustic VM. Au-dessus de 1, la VM est plus rapide. La ligne AST donne le gain interne. Les ratios sont formés par bloc sur les temps par opération, puis résumés par médiane et IC percentile à 95 % sur 10 000 rééchantillonnages de paires, graines 731051 et 731052. Le signe † indique un intervalle qui touche 1 avant arrondi. Les temps non résolus ne servent pas aux rapports. Un rapport indisponible est indiqué n.d. Les tests multiples et le bruit du système limitent les conclusions.
- Les [statistiques en ns]({prefix}/statistics.csv) donnent les unités et effectifs par lot, les [ratios]({prefix}/ratios.csv) tous les intervalles et les divergences. La passe rapide et les répétitions du CLI restent en dehors de ces fichiers.
""".replace("~",chr(96))

def stability(s):
    out=["## Écarts entre campagnes et concurrents",
         "Les lettres A et B désignent les campagnes dans leur ordre d’exécution. Les écarts relatifs de fin de campagne comparent, pour chaque couple du corpus commun, la médiane des sept derniers blocs à celle des sept premiers. Ils ne mesurent pas la température du processeur."]
    rows=[]
    for e in ENGINES+["grain"]:
        v=[sorted(s[a,c,0,"hot",e]["drift"]*100 for c in COMMON) for a in AB]
        rows.append([NAMES[e],*[f"{f(st.median(x))} % [{f(x[0])} à {f(x[-1])}]" for x in v]])
    out.extend([grid(["Moteur","Dérive médiane A [min à max]","Dérive médiane B [min à max]"],rows[:7]),
                "Contrôle Grain · "+" / ".join(rows[-1][1:])+"."])
    for m,title in [("hot","En régime établi"),("direct","Au premier résultat")]:
        out.append("### "+title)
        out.append("Les cas favorables à un concurrent ont une borne haute du rapport concurrent/VM inférieure à 1 dans **les deux** campagnes. Les cas indécis comprennent les inversions et les intervalles touchant 1. Sur les cas restants la VM devance ce moteur deux fois.")
        for e in ["rhai","rune","mimas","lua","grain"]:
            wins=[LABELS[k] for k in COMMON if win(s,k,e,m)=="<"]
            unclear=[LABELS[k] for k in COMMON if win(s,k,e,m) in ("≈","↔","?")]
            label=NAMES[e] if e!="grain" else "Contrôle Rhai Grain"
            verdict="ne devance la VM sur aucun cas"
            if wins:
                verdict=f"devance la VM sur {len(wins)} cas"
                if len(wins)==len(COMMON):
                    verdict="devance la VM sur les 22 cas"
                else:
                    verdict+=" ("+" · ".join(wins)+")"
            out.append(f'- **{label}** {verdict}. Cas indécis · {" · ".join(unclear) or "aucun"}.')
        changes=defaultdict(list)
        for k in COMMON:
            for e in ["ast","rhai","rune","mimas","lua","grain"]:
                a,b=field(s,k,e,m)
                problem=divergence(a["vm"],b["vm"])
                if problem:
                    changes[problem].append(f"{NAMES[e]} ({LABELS[k]})")
        out.append("Inversions des médianes de part et d’autre de 1 · "+
                   (", ".join(changes["inversion"]) or "aucune")+". "
                   f'Nombre de rapports de même sens avec des intervalles disjoints · {len(changes["IC disjoints"])}. '
                   "Le fichier ratios.csv les identifie individuellement.")
    return "\n\n".join(out)

def threshold(s,c,e):
    signs=[win(s,c,e,"usage",h) for h in HORIZONS]
    sustained=next((str(h) for i,h in enumerate(HORIZONS) if
                    all(x==">" for x in signs[i:]) and win(s,c,e)==">"),"aucun")
    return " ".join(signs)+f" · {sustained}"

def time_grid(s,c,m,h=0,engines=ENGINES):
    hot=m=="hot"
    scale=(1e6 if c=="path" else 1) if hot else 1000
    titles=["Moteur","Temps A","Temps B"]
    if hot: titles.append("Opérations/s A / B")
    titles+=["× natif A","× natif B","× VM A","× VM B"]
    rows=[]
    for e in engines:
        if (1,c,h,m,e) not in s:
            rows.append([NAMES[e],"Non pris en charge"]+["—"]*(len(titles)-2))
            continue
        r=field(s,c,e,m,h)
        row=[NAMES[e],*[spread(t,scale) for t in r]]
        if hot: row.append(pair(f(t["rate"],0 if t["rate"]>100 else 2) for t in r))
        for base in ("native","vm"):
            row.extend("1" if e==base else ci(t[base]) for t in r)
        rows.append(row)
    return grid(titles,rows)

def usage(s):
    rows=[[NAMES[e],threshold(s,"decisions",e),threshold(s,"hvac",e)]
          for e in ["native","ast","rhai","rune","mimas","lua","grain"]]
    rows.insert(2,["Rustic VM","Référence","Référence"])
    result=["## Budgets depuis un moteur neuf",
            """Les horizons sont des séries indépendantes, sans chauffe ni somme de phases. Les cinq signes suivent 1, 10, 30, 100 et 1 000 appels. **>** signifie que le concurrent prend plus de temps que la VM avec les deux IC au-dessus de 1. **<** indique l’inverse. **≈** signale un IC touchant 1 et **↔** un changement de sens. Le dernier nombre indique le premier horizon observé où la VM garde son avantage à tous les points suivants avec un gain chaud confirmé. « Aucun » signifie que cette condition n’est pas observée jusqu’à 1 000. Un seul point final ne localise pas un seuil continu.""",
            grid(["Comparaison à la VM","Décisions · premier horizon","HVAC · premier horizon"],rows[:7]),
            "Contrôle Grain · décisions "+rows[-1][1]+" et HVAC "+rows[-1][2]+".",
            "Le premier horizon avec un avantage durable de la VM sur l’AST est **100** dans les deux scénarios. À 100 appels, le rapport AST/VM vaut "+comparison(s,"decisions","ast","usage",100)+" sur les décisions et "+comparison(s,"hvac","ast","usage",100)+" sur HVAC. Lua conserve l’avantage à 1 000 ticks, avec un rapport Lua/VM de "+comparison(s,"hvac","lua","usage",1000)+". Cette campagne ne localise pas le croisement avec Lua.",
            "Les préfixes courts du régulateur commencent en mode Off et couvrent moins de branches que le cycle complet. Ils caractérisent cette chronologie imposée. Aucune extrapolation au-delà du dernier horizon."]
    for c in ("decisions","hvac"):
        for h in HORIZONS:
            result+=[f"### {'Décisions' if c=='decisions' else 'HVAC'} · {f(h,0)} appel{'s' if h>1 else ''}, µs totales",
                     time_grid(s,c,"usage",h)]
    result+=["### Contrôle Grain · horizons en µs",
             control_times(s,[(c,"usage",h) for c in ("decisions","hvac") for h in HORIZONS])]
    return "\n\n".join(result)

def control_times(s,requests):
    hot=requests[0][1]=="hot"
    cols=["Scénario","A","B"]+(["Opérations/s A / B"] if hot else [])+["× natif A","× natif B","× VM A","× VM B"]
    rows=[]
    for c,m,h in requests:
        r=field(s,c,"grain",m,h)
        scale=(1e6 if c=="path" else 1) if m=="hot" else 1000
        row=[LABELS[c]+(f" · {h}" if h else ""),*[spread(t,scale) for t in r]]
        if hot: row.append(pair(f(t["rate"],0) for t in r))
        row.extend(ci(t[base]) for base in ("native","vm") for t in r)
        rows.append(row)
    return grid(cols,rows)

def hot(s,prefix):
    result=["<a id=\"temps-en-regime-etabli\"></a>\n\n## Temps en régime établi",
            "Un passage par appel, conversions comprises. Chaque temps est en ns par appel, sauf le parcours complet en ms. La télémétrie chargée reste disponible dans le script, la fenêtre transférée varie à chaque invocation. Les erreurs sont mesurées ici sur des valeurs bornées en 64 bits."]
    for c in SINGLE:
        unit="ms par parcours de 1 590 entrées" if c=="path" else "ns par appel"
        result += [f"### {LABELS[c]} · {unit}",time_grid(s,c,"hot")]
    result+=["### Contrôle Grain · aller-retour",
             "Même unité que les tableaux précédents, dont la ligne parcours en ms.",
             control_times(s,[(c,"hot",0) for c in SINGLE]),
             "## Lots internes de 256 calculs",
             "Un passage par lot, avec transfert d’un tableau, boucle du script et cumul final. Les temps et débits sont ramenés au calcul utile. Les décisions incluent la lecture de deux entiers par élément. Le choix de l’API change aussi les copies de tableaux. Ces mesures ne permettent pas d’isoler un coût d’interpréteur par soustraction."]
    for c in BATCH:
        result+=[f"### {LABELS[c]} · ns par calcul",time_grid(s,c,"hot")]
    result+=["### Contrôle Grain · ns par calcul",control_times(s,[(c,"hot",0) for c in BATCH])]
    result.append(f"""### Ce que montrent les lots

La décision VM passe de {med(s,"decisions","vm")} ns par appel à {med(s,"batch_dec","vm")} ns par élément en lot. Ici il faut transférer deux entiers par décision, indexer le tableau et exécuter la boucle interne. Une économie de passages de frontière ne garantit donc pas un gain net. Pour l’entier VM, les temps équivalents sont {med(s,"integer","vm")} et {med(s,"batch_int","vm")} ns. La physique reste également coûteuse dans la boucle interne. Ces mesures motivent un profilage des accès au tableau et de la boucle numérique.

Le lot natif de décisions atteint {med(s,"batch_dec","native")} ns par calcul utile. Ce chiffre est inférieur à un aller-retour du pilote vide. Un seul passage couvre 256 calculs. L’[assemblage ARM64]({prefix}/native-assembly.txt) montre la lecture et les comparaisons vectorisées, le cumul SIMD, la récurrence entière, les opérations f64 et neuf appels dépendants à h. Les épisodes rapides sont conservés.""")
    return "\n\n".join(result)

def phases(s,c,e,ab):
    def observed(k):
        return pair(spread(s.get((a,c,0,k,e)),1000) for a in ab)
    return [observed("init") if e!="mimas" else "fusionnée",
            observed("combined" if e=="mimas" else "prep"),
            observed("first"),observed("direct"),
            pair(ci(s[a,c,0,"direct",e]["native"]) for a in ab),
            pair(ci(s[a,c,0,"direct",e]["vm"]) for a in ab)]

def cold(s,cases):
    out=["## Coûts du premier résultat",
         """Toutes les durées sont en µs et les colonnes affichent A / B. L’initialisation couvre le moteur et l’enregistrement des fonctions hôtes. La préparation va du source en mémoire à la fonction appelable. Mimas réunit ces phases dans la colonne préparation. Le natif est déjà compilé. Pour Rustic, l’initialisation sélectionne une API statique, les allocations des tables font partie de la préparation. Les phases très courtes peuvent tomber sur le même pas d’horloge et valoir zéro. Le total est un chronométrage direct au premier retour, avant la chauffe. Les rapports portent sur ce total. L’appel initial d’un lot interne renvoie la somme des 256 calculs, celui du parcours HVAC correspond à init. Les répétitions entre scénarios avec un programme identique restent séparées.

La colonne « 1 décision » de la synthèse vient de la série indépendante des budgets. Son processus s’arrête après le préfixe demandé. Le premier retour ci-dessous précède un lot chaud dans un autre processus. Pour la VM, ces totaux diffèrent de plusieurs dizaines de microsecondes. L’ordre des processus et la disponibilité des pages sont des explications possibles. Il serait incorrect de soustraire la préparation d’une série du budget de l’autre."""]
    headers=["Moteur","Initialisation","Préparation","Appel seul","Total direct","Total × natif","Total × VM"]
    for c in cases:
        out.append("### "+LABELS[c]+" · premier retour")
        out.append(grid(headers,[[NAMES[e],*phases(s,c,e,AB)] for e in ENGINES]))
    out+=["### Contrôle Grain · µs au premier retour",
          grid(["Scénario"]+headers[1:],[[LABELS[c],*phases(s,c,"grain",AB)] for c in cases])]
    return "\n\n".join(out)

def wide(s):
    out=["## Annexe de capacités sur 128 bits",
         """Les cinq fonctions de examples/errors.rs sont inchangées. Le pilote fournit un tableau opaque de deux mots et la longueur logique à une enveloppe qui forme la tranche. L’appel mesuré contient report, sans les assertions de main. Au contrôle, les six résultats communs sont [20,22] → (0,42), [] → (1,0), [7] → (1,0), [0] → (1,0), [0,0] → (2,0), [7,0] → (2,1). Le septième est [u64::MAX,1] → (0,18 446 744 073 709 551 616). Le premier zéro coupe la seconde validation après vérification de la présence des deux valeurs. Les autres moteurs n’exécutent pas cette source M5 avec un u128 natif dans les configurations retenues. Aucun élargissement flottant ni calcul délégué à Rust. Le banc commun mesure un contrat complet avec des représentations différentes, sans isoler le coût de ? ou du u128.""",
         "Les sept séries de temps ci-dessous conservent les entrées historiques ou leurs variantes bornées. L’addition large et les 340 cas arithmétiques sont des contrôles de capacité hors chronomètre."]
    for c in WIDE:
        out.extend([f"### {LABELS[c]} · ns/appel",time_grid(s,c,"hot")])
    out+=["### Premier résultat large · µs, A / B",
          grid(["Scénario","Moteur","Initialisation","Préparation","Appel seul","Total direct","Total × natif","Total × VM"],
               [[LABELS[c],NAMES[e],*phases(s,c,e,AB)] for c in WIDE for e in ENGINES[:3]])]
    return "\n\n".join(out)

def historical(root,s,prefix):
    series=defaultdict(dict)
    with (root/"history/cli.csv").open() as fh:
        for r in csv.DictReader(fh):
            series[r["case"],r["engine"]][int(r["pair"])]=int(r["hot_ns"])/int(r["iterations"])
    old={"success":(763,348),"absence":(466,209),"error":(744,341)}
    link={"success":"wide_ok","absence":"wide_missing","error":"wide_second"}
    def hist(case):
        def stats(t):
            q=st.quantiles(t,n=4,method="inclusive")
            return f"{f(st.median(t))} [{f(q[0])} – {f(q[2])}]"
        a,b=[series[case,e] for e in ("ast","bytecode")]
        require(a.keys()==b.keys()==set(range(1,17)),case)
        return [case,stats(a.values()),stats(b.values()),stats([a[i]/b[i] for i in a])]
    def delta(c):
        a,b=old[c]
        ra,rb=[st.median(series[c,e].values()) for e in ("ast","bytecode")]
        return [c,f"{a} / {b}",f"{f(100*(ra/a-1))} %",f"{f(100*(rb/b-1))} %",
                f(a/b),f(ra/rb),med(s,link[c],"ast"),med(s,link[c],"vm")]
    return "\n\n".join(["## Vérification de la livraison",
        f"""Le [journal de contrôle]({prefix}/history/checks.log) compte 224 tests réussis en AST et 260 avec bytecode, zéro échec et deux ignorés dans chaque configuration, en debug puis en release. Le test Point vérifie 42. Les tests différentiels de la livraison imposent 1 590 entrées HVAC et 340 cas arithmétiques sur 128 bits. Les sept résultats de examples/errors.rs et les limites sont vérifiés en natif et avec les deux moteurs. Le bootstrap QEMU et la CI distante sont hors de cette campagne locale.

Le [rejeu du CLI]({prefix}/history/cli.csv) conserve les 100 appels de chauffe, les itérations par scénario et les assertions des pilotes historiques. Les huit premiers cas conservent leurs propres entrées et peuvent réaliser plusieurs opérations par appel. Les trois derniers ont 50 000 appels par observation. Médianes et quartiles sur 16 paires. Ces lignes ne participent à aucun classement concurrentiel.""",
        grid(["Pilote historique","AST ns/appel","VM ns/appel","AST/VM apparié"],
             [hist(c) for c in dict.fromkeys(k[0] for k in series)]),
        "Les colonnes de variation utilisent les [médianes M5 arrondies](m5/performance.md). Ici les deux quotients historiques comparent les niveaux publiés et rejoués, séparément des ratios appariés ci-dessus. Les deux dernières colonnes montrent le nouveau périmètre large sans assertions, en ns/appel.",
        grid(["Cas","M5 AST / VM","Δ AST","Δ VM","Quotient M5","Quotient rejoué",
              "Banc AST A / B","Banc VM A / B"],[delta(c) for c in old]),
        """La machine, la chaîne 1.100.0 et le build release du CLI sont équivalents à ceux du relevé M5. Les deux moteurs ont ralenti en valeur absolue dans ce rejeu. Le quotient reste proche car les deux durées ont bougé dans le même sens. Cette variation ne permet pas de diagnostiquer une régression du code livré, identique au code mesuré. La charge du système et la fréquence du processeur sont des explications possibles non instrumentées. Entre M4 et M5, l’AST avait lui-même gagné 11,9 à 15,9 % sur les quatre cas historiques. Un changement du rapport interne ne suffit donc pas à établir une variation de la VM.

Le nouveau profil est celui du workspace isolé. Le CLI historique recherche l’entrée main, construit ses tableaux dans le script et vérifie les assertions. Le banc résout d’avance les indices Rustic, passe les tableaux depuis Rust, matérialise la tranche et contrôle les valeurs à l’extérieur du chrono. Ces différences de frontière, de conversions, de chauffe et d’édition de liens empêchent d’assimiler les durées des deux séries."""])

def memory(root,prefix):
    data=read(root/"memory.json")
    require(data["harness"]==read(root/"manifest.json")["identity"]["harness"],"mémoire périmée")
    groups=defaultdict(list)
    for r in data["rows"]:
        groups[r["engine"],r["instances"],r["keep"]].append(r)
    require(len(groups)==15 and all(len(g)==7 for g in groups.values()),"mémoire incomplète")
    def rss(e,n=1,keep=False):
        g=groups[e,n,keep]
        def current(k):
            return f(st.median(v["current_KiB"][k] for v in g),0) if k in g[0]["current_KiB"] else "n.d."
        return [NAMES[e]+(" gardée" if keep else ""),n,*map(current,["init","ready","warm"]),
                f(st.median(v["peak_bytes"]/1024 for v in g),0)]
    hdr=["Moteur","Instances","Après init","Prêt","Après chauffe","Pic"]
    layout=groups["vm",1,False][0]["layout_bytes"]
    def num(k): return f(layout[k],0)
    def row(e): return rss(e)
    normal=groups["vm",1,False]
    held=groups["vm",1,True]
    require(len({tuple(r["checksum"]) for r in normal+held})==1,"effets différents")
    code=layout["storage"]
    require(code==sum(layout[k] for k in ("code","descriptors","entries","data")),"double compte")
    return "\n\n".join(["## Mémoire sur les ticks HVAC",
       f"""[Relevés Darwin]({prefix}/memory.json), médianes de sept répétitions en **Kio**. Les trois colonnes courantes proviennent de ps, processus arrêté à chaque point de mesure par le pilote. Le maximum provient de /usr/bin/time -l sur un processus distinct, sans synchronisation, en octets divisés par 1 024. Les deux processus suivent les mêmes entrées et les mêmes appels. Le pic d’un autre processus ne borne pas chaque colonne courante. L’initialisation séparée est sans objet pour le natif et indisponible pour Mimas. Chaque processus inclut son pilote et les vecteurs en mémoire.""",
       grid(hdr,[row(e) for e in ENGINES]),
       "### Contrôles de résidence et partage",
       grid(hdr,[row("floor"),row("grain"),rss("vm",1,True),*[rss(e,4) for e in ("ast","vm","rhai","grain","rune")]]),
       f"""La VM avec restitution occupe {rss("vm")[4]} Kio après chauffe, contre {rss("vm",1,True)[4]} Kio avec les tables gardées. Les pics médians sont {rss("vm")[5]} et {rss("vm",1,True)[5]} Kio. Les écarts de résidence observés sont petits devant la taille logique des tables. Le même maximum médian avec quatre instances ne signifie pas que leurs piles sont gratuites. La réutilisation de pages est une hypothèse à vérifier séparément.

Le pilote témoin lit les mêmes ticks et retourne un entier. La VM gardée maintient les deux tables en vie jusqu’après les appels. La VM normale les restitue avant la création des piles. Le cumul des états et le nombre d’effets sont identiques dans les deux processus. Les quatre instances Rustic alternent leurs appels sur les mêmes tables AST ou le même Program. Rhai AST partage son Engine et son AST entre quatre Scope, Grain maintient quatre VM et Scope sur un même Program. Rune partage le RuntimeContext et l’Unit, avec quatre VM et leurs fonctions résolues. Les appels de Function ont leurs cadres propres. Ce contrôle n’est pas une charge simultanée. Lua lie ses fonctions à un état et Mimas à la VM d’origine. Ces configurations ne partagent pas un programme préparé entre quatre états indépendants par l’API utilisée. Le natif n’a pas d’instance de script.

### Comptabilité des structures Rustic

Les unités suivantes sont des **octets**, indépendamment des pages résidentes. Les sous-postes du tampon commun ne sont pas ajoutés une seconde fois à son total.""",
       grid(["Poste HVAC","Utilisé ou occupé","Réservé","Périmètre"],
            [["Instructions exécutables",num("code"),"commun","Tampon VM"],
             ["Entrées",num("entries"),"commun","Tampon VM"],
             ["Descripteurs",num("descriptors"),"commun","Tampon VM"],
             ["Données internes",num("data"),"commun","Tampon VM"],
             ["Total du tampon",num("storage"),num("capacity"),"Partagé"],
             ["En-tête Program",num("program"),num("program"),"Partagé"],
             ["Chaînes de l’hôte",num("strings"),num("strings"),"Entrées et octets du dictionnaire"],
             ["Objet Host",num("host"),num("host"),"En-têtes et identifiants"],
             ["VM + Stacks","n.d.",num("instance"),"Par instance"],
             ["Instance AST","n.d.",num("ast_instance"),"Par instance"],
             ["Mem",num("mem_active"),num("mem"),"Temporaire VM, conservé AST"],
             ["Chk",num("chk_active"),num("chk"),"Temporaire VM, conservé AST"]]),
       f"""Les colonnes d’activité de Mem et Chk additionnent les tranches occupées des tableaux publics, y compris types et résolutions du préfixe de nœuds. Elles excluent champs privés, alignement, compteurs et espaces de travail transitoires. Les moteurs n’exposent pas le maximum d’occupation des piles ni une décomposition comparable par octets pour chaque concurrent. Leurs tailles internes manquantes restent indéterminées. Le texte présent pour les diagnostics, les vecteurs du pilote, les indices de fonctions et les métadonnées d’allocateur restent hors de ce tableau.

Le [relevé M5](m5/performance.md) passait de 2 294 488 à 159 618 octets conservés, soit 2 134 870 octets de moins (93,04 %). Le total historique final additionne la réserve du tampon, l’en-tête du programme, l’instance, 250 octets de chaînes et 144 octets de noms. Le compilateur du banc libère aussi {f(layout["mem"]+layout["chk"],0)} octets de tables. L’adaptateur conserve les indices et sa propre structure Host au lieu du vecteur de noms du CLI. Le pic historique de 6 272 Kio concernait tout le processus. Restituer les tables peut laisser des pages chez l’allocateur et ne change pas le besoin maximal de compilation."""])

def integration(root,prefix):
    inventory=read(root/"integration.json")
    def row(e):
        name="rustic" if e in ("ast","vm") else e
        a=inventory[name]
        d=a["dependencies"]
        label="Rustic sans VM" if e=="ast-only" else NAMES[e]
        size=a["bytes"]
        libs=", ".join(Path(x).name for x in a["dylibs"])
        return [label,f(size,0),f(size-inventory["floor"]["bytes"],0),
                ", ".join(d["normal"]["direct"]) or "aucune",
                len(d["normal"]["indirect"]),len(d["normal,build"]["indirect"]),libs]
    hdr=["Adaptateur","Octets","Δ pilote","Directes normales","Transitives","Avec build","Bibliothèques dynamiques"]
    return "\n\n".join(["## Coût d’intégration",
        f"""Fichiers Mach-O de release avec symboles retirés. Les versions distinctes d’un paquet sont comptées séparément. La colonne « Avec build » reprend les transitives en ajoutant les arêtes de compilation. Les bibliothèques macOS sont des dépendances dynamiques directes observées avec otool. Les [arbres Cargo]({prefix}/trees/) et [l’inventaire par exécutable]({prefix}/integration.json) contiennent versions, fonctionnalités et liaison C.""",
        grid(hdr,[row(e) for e in ENGINES]),"### Témoins et contrôle Grain",
        grid(hdr,[row(e) for e in ("floor","ast-only","grain")]),
        f"""Activer le bytecode ajoute {f(inventory["rustic"]["bytes"]-inventory["ast-only"]["bytes"],0)} octets à cet exécutable. Les deux lignes Rustic du tableau principal utilisent exactement ce même binaire. Les écarts au pilote englobent aussi les adaptateurs et la génération de code des pilotes spécialisés. Le cœur Rustic conserve zéro dépendance. Le verrou du banc contient les unions nécessaires aux différents builds, sans activation de Grain dans le témoin Rhai AST."""])

def generate(root):
    blocks=read_blocks(root)
    positions=audit(blocks)
    s=table(blocks)
    export(root,s,positions)
    charts.generate(root,s)
    doc=HERE.parents[1]/"docs/benchmark-concurrents-m5.md"
    prefix=os.path.relpath(root,doc.parent)
    ident=read(root/"manifest.json")["identity"]
    chapters=[intro(s,blocks,ident,prefix),design(root,ident,blocks,s,prefix),stability(s),usage(s),
              hot(s,prefix),cold(s,COMMON),memory(root,prefix),integration(root,prefix),
              historical(root,s,prefix),wide(s)]
    doc.write_text("\n\n".join(chapter.strip() for chapter in chapters)+"\n")
    print(len(blocks),"blocs vérifiés,",len(s),"distributions, 3 SVG et rapport régénérés")
