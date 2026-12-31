# Rustic M5 face à Rhai, Rune, Mimas et Lua

## Synthèse pour le choix du moteur

**Lua pour un script unique, Rustic VM pour un contrôleur HVAC déjà prêt.** Pour une boucle de jeu, Lua est le plus rapide des scripts sur nos calculs entiers et physiques. Rustic VM est la plus rapide des interpréteurs sur le passage simple et l’appel hôte isolé. Rust natif constitue la référence quand l’application peut être recompilée.

Sur ce Mac Apple M5, chaque paire de nombres indique **A / B**, deux campagnes indépendantes. Les colonnes à 1 et 1 000 appels comprennent la mise en route. Les colonnes chaudes commencent avec une fonction prête. Chaque lot entier fait 256 calculs dans le script.

| Moteur | 1 décision, µs | Décision chaude, ns | Entier en lot, ns/calcul | Tick chaud, ns | 1 000 ticks, µs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,208 / 0,250 | 0,752 / 0,770 | 284,1 / 283,4 | 14,96 / 14,95 | 15,75 / 15,79 |
| Rustic AST | 281,9 / 262,8 | 86,92 / 86,01 | 11 860 / 11 858 | 402,3 / 401,6 | 704,0 / 707,0 |
| Rustic VM | 259,6 / 257,3 | 36,89 / 36,84 | 2 981 / 2 935 | 205,6 / 205,6 | 505,2 / 507,0 |
| Rhai AST | 251,4 / 247,4 | 253,3 / 251,4 | 16 086 / 16 019 | 1 212 / 1 226 | 1 512 / 1 504 |
| Rune | 1 942 / 1 953 | 82,34 / 82,71 | 4 076 / 4 061 | 555,6 / 566,1 | 2 709 / 2 678 |
| Mimas | 724,9 / 722,0 | 70,70 / 70,36 | 877,8 / 876,7 | 399,8 / 399,1 | 1 602 / 1 610 |
| Lua | 69,12 / 68,62 | 27,05 / 27,03 | 774,9 / 774,1 | 298,6 / 300,6 | 408,6 / 413,3 |

**Contrôle séparé**, dans le même ordre de colonnes · Rhai Grain · 265,5 / 267,9 · 157,3 / 156,2 · 10 108 / 10 104 · 965,1 / 963,0 · 1 336 / 1 330.

- **Script unique.** Pour une décision depuis un moteur neuf, Lua prend 69,12 / 68,62 µs. Rustic AST et VM coûtent respectivement 1 320 / 1 171× et 1 218 / 1 121× le natif déjà compilé. Le premier appel natif dure seulement 0,208 / 0,250 µs, d’où des ratios sensibles au chronomètre.
- **Boucle de jeu.** À chaud, la décision coûte 115,2 / 113,0× et 49,16 / 48,61× le natif en AST et VM. Le natif est proche du pilote vide. En lot entier, les facteurs sont 41,85 / 41,72× et 10,50 / 10,37×. En physique, ils atteignent 106,4 / 106,0× et 27,26 / 27,15×. Pour le passage minimal seul, la VM prend 16,25 / 16,07 ns.
- **HVAC.** Le tick préparé coûte 26,93 / 26,88× et 13,76 / 13,80× le natif. Lua prend 1,45 / 1,46× le temps de la VM à chaud. Depuis un moteur neuf, le budget mesuré à 1 000 ticks favorise encore Lua. L’avantage de la VM sur l’AST est confirmé dès l’horizon de 100 appels dans les deux usages. Les cas du test imposent l’état de chaque tick.
- **Priorité d’optimisation.** Dans la série qui précède la chauffe, la préparation de la VM prend 277,1 / 285,0 µs sur un total direct de 278,1 / 286,0 µs pour la décision. Le même programme prêt répond ensuite en 36,89 / 36,84 ns. Profiler d’abord la création des tables et la vérification pour les scripts courts. Pour le calcul intensif, profiler la boucle d’instructions et les opérations numériques. Les chronos isolent la phase coûteuse, sans attribuer son coût à une instruction particulière.

Les [graphiques](#graphiques), les [budgets directs](#budgets-depuis-un-moteur-neuf) et les [tableaux à chaud](#temps-en-regime-etabli) détaillent ces choix. Les [mesures brutes](../benchmarks/competitive/results/full/blocks.jsonl) couvrent 1 680 blocs et 11 676 processus chronométrés, hors passe rapide. Aucune moyenne globale.

## Graphiques

Les deux campagnes sont représentées séparément. Les traits horizontaux indiquent les intervalles des rapports ou les quartiles des temps selon la figure. Les axes logarithmiques sont indiqués dans chaque SVG. Les tableaux comprennent aussi les scénarios absents des figures.

![Rapports de temps au natif et intervalles à 95 %](../benchmarks/competitive/results/relative.svg)

![Microsecondes depuis la création au premier retour](../benchmarks/competitive/results/first.svg)

![Temps total des cinq préfixes de décisions et de ticks](../benchmarks/competitive/results/usage.svg)

## Ce qui a été mesuré

Les sources de la livraison `ade375ab097947070e3488e316ec43e2092e0e27` ont été comparées à `db9a92c5907733d3d2cdad910764e37b5d4dadeb`. Les 24 fichiers du delta concernent la documentation, les résultats et le programme autonome de validation `docs/m5/limits.rs`, rejoué séparément. Aucun changement des sources compilées, du manifeste, du verrou principal, des scripts de mesure ou des données de test. Le repère M4 `c72b54999be831d6f4a6cc4be3ee4fdf2662fe10` n’entre dans aucune paire. La branche locale `bench/post-m5` contient le protocole `02df11b23167f435254ecb67f26f48f6cfb57004` puis le harnais mesuré `47759786466fa48ae2926fff5a98358a8487ab8f`.

- Modèle Mac17,4, Apple M5, 32 Gio, macOS 27.3.1, Darwin 27.3.0 arm64. ARM64 natif, drapeau de traduction 0, sur secteur. Premiers et derniers lancements UTC 2026-12-31T15:08:36.974+00:00 et 2026-12-31T15:27:39.612+00:00. Les [versions exactes](../benchmarks/competitive/results/manifest.json) incluent rustc 1.100.0 (0ef1bc386 2026-11-09), cargo 1.100.0 (3acc79c0c 2026-11-05) et Apple clang version 21.0.0 (clang-2100.5.3.3).
- Release commune, optimisation 3, 16 unités de génération, symboles retirés, aucune compilation pendant les campagnes. Rhai standard 1.28.0, Rune 0.14.2, Mimas 0.4.0, mlua 0.12.3, PUC Lua 5.5.1 vendored compilé à -O3 et lié statiquement. Grain utilise Rhai 1.28.0 dans son propre binaire. Les 22 cas Grain ont zéro résidu signalé.
- Le [guide](../benchmarks/competitive/README.md) détaille les API, les limites, le GC et les portages. Le [contrôle de parité](../benchmarks/competitive/results/parity.json) couvre les 176 couples communs et les 21 de l’annexe, plus le pilote. Sur 256 décisions, les branches 0 à 3 ont 91, 105, 32, 28 passages. Comparaison exacte des états, effets ordonnés et validations, tolérance absolue 10⁻¹² pour les doubles finis. Aucun calcul de script délégué à Rust hors fonctions hôtes prévues.
- Un processus par moteur et par bloc, exécution séquentielle. Graine 73105, 21 blocs par cas et campagne. Chacune des sept références occupe chacune des sept positions trois fois, Grain intercalé à part. Les [positions](../benchmarks/competitive/results/positions.csv) de l’annexe à trois moteurs varient de six à neuf, une source possible de biais. Une minute de pause entre campagnes. Aucune élimination des extrêmes.
- Sources et données déjà lues, préparation et premier retour mesurés directement. Puis trois cycles complets de chauffe. Après calibration, même nombre de cycles par couple dans les deux campagnes. Parmi 8 316 lots, médiane 124,5 ms, étendue 48,91 à 217,0 ms. 195 durent moins de 100 ms et 0 dépassent 300 ms. Les observations hors cible restent dans les séries.
- Les cases temporelles donnent la **médiane [Q1 – Q3]** de 21 observations par campagne, sauf effectif explicite. À chaud, ce sont des moyennes de lot par opération. Les débits sont l’inverse de la médiane. Le témoin vaut 0,646 [0,643 – 0,652] / 0,645 [0,643 – 0,648] ns/appel. Le natif est à moins de deux fois ce plancher dans au moins une campagne pour Passage simple, Décisions, Succès [20, 22], Absence [0], Premier zéro [0, 0], Second zéro [7, 0], Succès variable, Premier zéro, autre valeur variable, Second zéro, autre valeur variable. Conserver les temps absolus pour ces comparaisons. Aucun temps n’est soustrait.
- **× natif** est le temps du moteur divisé par celui du natif. **× VM** divise par le temps Rustic VM. Au-dessus de 1, la VM est plus rapide. La ligne AST donne le gain interne. Les ratios sont formés par bloc sur les temps par opération, puis résumés par médiane et IC percentile à 95 % sur 10 000 rééchantillonnages de paires, graines 731051 et 731052. Le signe † indique un intervalle qui touche 1 avant arrondi. Les temps non résolus ne servent pas aux rapports. Un rapport indisponible est indiqué n.d. Les tests multiples et le bruit du système limitent les conclusions.
- Les [statistiques en ns](../benchmarks/competitive/results/statistics.csv) donnent les unités et effectifs par lot, les [ratios](../benchmarks/competitive/results/ratios.csv) tous les intervalles et les divergences. La passe rapide et les répétitions du CLI restent en dehors de ces fichiers.

## Écarts entre campagnes et concurrents

Les lettres A et B désignent les campagnes dans leur ordre d’exécution. Les écarts relatifs de fin de campagne comparent, pour chaque couple du corpus commun, la médiane des sept derniers blocs à celle des sept premiers. Ils ne mesurent pas la température du processeur.

| Moteur | Dérive médiane A [min à max] | Dérive médiane B [min à max] |
| --- | ---: | ---: |
| Rust natif | 0,292 % [-0,433 à 4,26] | 0,274 % [-0,703 à 6,62] |
| Rustic AST | 0,355 % [-1,76 à 1,60] | 0,772 % [-1,28 à 1,85] |
| Rustic VM | 0,191 % [-1,59 à 1,31] | 0,715 % [-0,415 à 2,25] |
| Rhai AST | -0,365 % [-2,40 à 0,946] | -0,728 % [-3,23 à 0,928] |
| Rune | -0,079 % [-2,74 à 4,23] | 0,100 % [-3,21 à 5,24] |
| Mimas | -0,489 % [-5,99 à 1,11] | -0,375 % [-2,75 à 1,95] |
| Lua | 0,120 % [-3,39 à 2,51] | -0,119 % [-2,45 à 4,05] |

Contrôle Grain · 0,262 % [-1,83 à 1,15] / 0,331 % [-2,91 à 3,29].

### En régime établi

Les cas favorables à un concurrent ont une borne haute du rapport concurrent/VM inférieure à 1 dans **les deux** campagnes. Les cas indécis comprennent les inversions et les intervalles touchant 1. Sur les cas restants la VM devance ce moteur deux fois.

- **Rhai AST** ne devance la VM sur aucun cas. Cas indécis · aucun.

- **Rune** devance la VM sur 1 cas (Lot de décisions). Cas indécis · Télémétrie 256 transférée.

- **Mimas** devance la VM sur 10 cas (Entier · Physique f64 · Neuf appels hôtes · Télémétrie 32 chargée · Télémétrie 256 chargée · Télémétrie 32 transférée · Télémétrie 256 transférée · Lot entier · Lot physique · Lot de décisions). Cas indécis · aucun.

- **Lua** devance la VM sur 18 cas (Entier · Physique f64 · Décisions · Neuf appels hôtes · Télémétrie 32 chargée · Télémétrie 256 chargée · Télémétrie 32 transférée · Télémétrie 256 transférée · Succès [20, 22] · Absence [0] · Premier zéro [0, 0] · Second zéro [7, 0] · Succès variable · Premier zéro, autre valeur variable · Second zéro, autre valeur variable · Lot entier · Lot physique · Lot de décisions). Cas indécis · aucun.

- **Contrôle Rhai Grain** ne devance la VM sur aucun cas. Cas indécis · aucun.

Inversions des médianes de part et d’autre de 1 · Rune (Télémétrie 256 transférée). Nombre de rapports de même sens avec des intervalles disjoints · 3. Le fichier ratios.csv les identifie individuellement.

### Au premier résultat

Les cas favorables à un concurrent ont une borne haute du rapport concurrent/VM inférieure à 1 dans **les deux** campagnes. Les cas indécis comprennent les inversions et les intervalles touchant 1. Sur les cas restants la VM devance ce moteur deux fois.

- **Rhai AST** devance la VM sur 4 cas (Passage simple · Décisions · Un appel hôte · Neuf appels hôtes). Cas indécis · Entier · Physique f64 · Télémétrie 32 chargée · Télémétrie 32 transférée · HVAC par tick · HVAC, parcours complet · Succès [20, 22] · Absence [0] · Premier zéro [0, 0] · Second zéro [7, 0] · Succès variable · Premier zéro, autre valeur variable · Second zéro, autre valeur variable.

- **Rune** ne devance la VM sur aucun cas. Cas indécis · aucun.

- **Mimas** devance la VM sur 1 cas (Lot entier). Cas indécis · Lot physique.

- **Lua** devance la VM sur les 22 cas. Cas indécis · aucun.

- **Contrôle Rhai Grain** ne devance la VM sur aucun cas. Cas indécis · Passage simple · Entier · Physique f64 · Décisions · Un appel hôte · Neuf appels hôtes · Télémétrie 32 chargée · Télémétrie 32 transférée · Premier zéro, autre valeur variable.

Inversions des médianes de part et d’autre de 1 · Rustic AST (Décisions), Rhai Grain (Un appel hôte), Rhai AST (Succès [20, 22]), Rhai AST (Absence [0]), Rustic AST (Premier zéro [0, 0]), Rhai AST (Premier zéro [0, 0]), Rustic AST (Second zéro [7, 0]), Rhai AST (Premier zéro, autre valeur variable), Rustic AST (Second zéro, autre valeur variable). Nombre de rapports de même sens avec des intervalles disjoints · 1. Le fichier ratios.csv les identifie individuellement.

## Budgets depuis un moteur neuf

Les horizons sont des séries indépendantes, sans chauffe ni somme de phases. Les cinq signes suivent 1, 10, 30, 100 et 1 000 appels. **>** signifie que le concurrent prend plus de temps que la VM avec les deux IC au-dessus de 1. **<** indique l’inverse. **≈** signale un IC touchant 1 et **↔** un changement de sens. Le dernier nombre indique le premier horizon observé où la VM garde son avantage à tous les points suivants avec un gain chaud confirmé. « Aucun » signifie que cette condition n’est pas observée jusqu’à 1 000. Un seul point final ne localise pas un seuil continu.

| Comparaison à la VM | Décisions · premier horizon | HVAC · premier horizon |
| --- | ---: | ---: |
| Rust natif | < < < < < · aucun | < < < < < · aucun |
| Rustic AST | ≈ ≈ ≈ > > · 100 | ≈ ≈ ≈ > > · 100 |
| Rustic VM | Référence | Référence |
| Rhai AST | < ≈ ≈ > > · 100 | > > > > > · 1 |
| Rune | > > > > > · 1 | > > > > > · 1 |
| Mimas | > > > > > · 1 | > > > > > · 1 |
| Lua | < < < < < · aucun | < < < < < · aucun |

Contrôle Grain · décisions ≈ ≈ ≈ > > · 100 et HVAC > > > > > · 1.

Le premier horizon avec un avantage durable de la VM sur l’AST est **100** dans les deux scénarios. À 100 appels, le rapport AST/VM vaut 1,072 [1,044 – 1,095] / 1,082 [1,060 – 1,13] sur les décisions et 1,069 [1,044 – 1,089] / 1,073 [1,053 – 1,13] sur HVAC. Lua conserve l’avantage à 1 000 ticks, avec un rapport Lua/VM de 0,817 [0,804 – 0,829] / 0,814 [0,801 – 0,829]. Cette campagne ne localise pas le croisement avec Lua.

Les préfixes courts du régulateur commencent en mode Off et couvrent moins de branches que le cycle complet. Ils caractérisent cette chronologie imposée. Aucune extrapolation au-delà du dernier horizon.

### Décisions · 1 appel, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,208 [0,208 – 0,250] | 0,250 [0,208 – 0,250] | 1 | 1 | 0,001 [0,001 – 0,001] | 0,001 [0,001 – 0,001] |
| Rustic AST | 281,9 [270,9 – 298,3] | 262,8 [255,3 – 275,3] | 1 320 [1 253 – 1 357] | 1 171 [1 101 – 1 221] | 1,052 [1,028 – 1,13] | 1,047 [0,991 – 1,054]† |
| Rustic VM | 259,6 [253,2 – 271,2] | 257,3 [252,8 – 262,8] | 1 218 [1 186 – 1 287] | 1 121 [1 027 – 1 221] | 1 | 1 |
| Rhai AST | 251,4 [246,7 – 257,6] | 247,4 [243,8 – 250,1] | 1 188 [1 147 – 1 211] | 1 091 [999,5 – 1 172] | 0,963 [0,929 – 0,997] | 0,969 [0,935 – 0,984] |
| Rune | 1 942 [1 929 – 1 973] | 1 953 [1 921 – 1 987] | 9 292 [9 041 – 9 342] | 8 163 [7 946 – 9 184] | 7,42 [7,31 – 7,59] | 7,64 [7,43 – 7,74] |
| Mimas | 724,9 [718,4 – 735,3] | 722,0 [710,7 – 732,3] | 3 454 [3 241 – 3 492] | 3 122 [2 888 – 3 435] | 2,77 [2,71 – 2,84] | 2,83 [2,75 – 2,88] |
| Lua | 69,12 [68,29 – 71,42] | 68,62 [67,38 – 71,96] | 328,5 [322,7 – 335,9] | 290,5 [277,3 – 322,4] | 0,266 [0,259 – 0,274] | 0,266 [0,263 – 0,277] |

### Décisions · 10 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,333 [0,292 – 0,333] | 0,333 [0,292 – 0,334] | 1 | 1 | 0,001 [0,001 – 0,001] | 0,001 [0,001 – 0,001] |
| Rustic AST | 271,3 [265,5 – 283,5] | 268,9 [263,8 – 273,7] | 850,8 [812,4 – 894,8] | 811,9 [761,5 – 855,2] | 1,034 [0,994 – 1,079]† | 1,044 [1,020 – 1,054] |
| Rustic VM | 260,3 [253,7 – 268,5] | 257,4 [250,2 – 267,1] | 788,7 [768,6 – 872,3] | 779,7 [749,9 – 856,9] | 1 | 1 |
| Rhai AST | 255,0 [247,8 – 258,5] | 253,6 [249,6 – 258,6] | 767,0 [744,0 – 822,6] | 770,3 [738,7 – 806,5] | 0,973 [0,922 – 1,001]† | 0,994 [0,941 – 1,017]† |
| Rune | 1 932 [1 919 – 1 949] | 1 944 [1 925 – 1 951] | 5 849 [5 781 – 6 191] | 5 814 [5 758 – 5 865] | 7,37 [7,21 – 7,70] | 7,55 [7,27 – 7,79] |
| Mimas | 719,3 [711,3 – 727,0] | 725,3 [709,5 – 742,5] | 2 183 [2 150 – 2 246] | 2 230 [2 131 – 2 414] | 2,73 [2,68 – 2,84] | 2,81 [2,73 – 2,87] |
| Lua | 69,08 [67,33 – 70,33] | 69,79 [68,58 – 72,67] | 207,8 [203,5 – 220,2] | 210,8 [202,2 – 223,1] | 0,263 [0,248 – 0,275] | 0,271 [0,259 – 0,287] |

### Décisions · 30 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,459 [0,417 – 0,500] | 0,459 [0,458 – 0,500] | 1 | 1 | 0,002 [0,002 – 0,002] | 0,002 [0,002 – 0,002] |
| Rustic AST | 269,2 [262,9 – 288,0] | 270,8 [264,2 – 277,4] | 580,9 [550,5 – 645,7] | 581,3 [576,3 – 590,5] | 1,022 [0,980 – 1,088]† | 1,049 [1,007 – 1,10] |
| Rustic VM | 268,0 [256,1 – 273,0] | 257,3 [251,6 – 263,5] | 569,1 [545,1 – 607,1] | 557,9 [525,2 – 572,1] | 1 | 1 |
| Rhai AST | 262,5 [258,8 – 268,5] | 258,3 [251,3 – 260,6] | 565,3 [529,8 – 602,2] | 560,6 [514,2 – 567,2] | 0,985 [0,961 – 1,042]† | 0,996 [0,941 – 1,010]† |
| Rune | 1 946 [1 940 – 1 973] | 1 931 [1 908 – 1 996] | 4 219 [4 027 – 4 307] | 4 166 [4 030 – 4 230] | 7,27 [7,19 – 7,61] | 7,56 [7,35 – 7,72] |
| Mimas | 730,5 [720,2 – 739,5] | 718,8 [714,4 – 738,6] | 1 567 [1 467 – 1 658] | 1 560 [1 457 – 1 588] | 2,78 [2,65 – 2,82] | 2,80 [2,72 – 2,86] |
| Lua | 72,25 [71,00 – 73,62] | 71,38 [68,00 – 72,42] | 157,4 [145,1 – 159,8] | 148,2 [143,5 – 155,6] | 0,272 [0,262 – 0,280] | 0,269 [0,258 – 0,281] |

### Décisions · 100 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,792 [0,791 – 0,875] | 0,792 [0,791 – 0,875] | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 284,5 [276,3 – 298,9] | 285,3 [276,8 – 291,0] | 349,3 [333,6 – 366,5] | 349,3 [321,7 – 373,1] | 1,072 [1,044 – 1,095] | 1,082 [1,060 – 1,13] |
| Rustic VM | 268,5 [257,5 – 276,5] | 259,9 [250,9 – 272,9] | 330,4 [325,2 – 346,0] | 321,8 [308,0 – 328,1] | 1 | 1 |
| Rhai AST | 281,0 [276,9 – 286,5] | 279,8 [274,7 – 285,5] | 349,1 [337,2 – 357,8] | 335,1 [320,1 – 353,3] | 1,068 [1,036 – 1,075] | 1,084 [1,028 – 1,10] |
| Rune | 1 957 [1 937 – 1 990] | 1 951 [1 926 – 1 980] | 2 427 [2 333 – 2 540] | 2 380 [2 283 – 2 514] | 7,50 [7,11 – 7,66] | 7,52 [7,28 – 7,66] |
| Mimas | 731,5 [725,8 – 747,9] | 723,5 [716,3 – 731,0] | 914,4 [874,6 – 939,5] | 899,3 [827,6 – 922,7] | 2,79 [2,66 – 2,87] | 2,81 [2,74 – 2,87] |
| Lua | 72,75 [72,33 – 74,12] | 74,42 [71,38 – 75,46] | 91,50 [86,98 – 95,85] | 90,66 [83,28 – 95,22] | 0,276 [0,264 – 0,283] | 0,278 [0,273 – 0,287] |

### Décisions · 1 000 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 2,62 [2,58 – 2,71] | 2,71 [2,62 – 2,92] | 1 | 1 | 0,009 [0,009 – 0,009] | 0,009 [0,009 – 0,010] |
| Rustic AST | 359,3 [351,9 – 376,0] | 365,2 [355,4 – 369,0] | 138,8 [130,8 – 142,1] | 137,2 [127,7 – 140,2] | 1,20 [1,19 – 1,21] | 1,25 [1,21 – 1,27] |
| Rustic VM | 300,4 [293,7 – 306,5] | 292,9 [284,8 – 304,0] | 114,4 [108,1 – 115,5] | 108,8 [100,2 – 113,4] | 1 | 1 |
| Rhai AST | 506,6 [500,5 – 514,7] | 503,0 [492,5 – 513,4] | 194,2 [189,0 – 197,5] | 187,1 [170,5 – 196,5] | 1,70 [1,67 – 1,72] | 1,72 [1,65 – 1,77] |
| Rune | 2 027 [2 003 – 2 042] | 2 044 [2 009 – 2 089] | 764,3 [752,0 – 787,9] | 746,9 [721,5 – 777,8] | 6,80 [6,63 – 6,89] | 6,86 [6,73 – 7,15] |
| Mimas | 795,0 [787,0 – 810,2] | 794,3 [781,9 – 810,8] | 297,2 [289,1 – 313,7] | 298,9 [275,5 – 303,9] | 2,67 [2,60 – 2,73] | 2,71 [2,63 – 2,75] |
| Lua | 99,71 [98,29 – 102,8] | 100,5 [98,38 – 102,3] | 37,39 [36,30 – 39,16] | 37,46 [35,85 – 38,97] | 0,338 [0,323 – 0,340] | 0,336 [0,325 – 0,344] |

### HVAC · 1 appel, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,375 [0,291 – 0,375] | 0,334 [0,292 – 0,375] | 1 | 1 | 0,001 [0,001 – 0,001] | 0,001 [0,001 – 0,001] |
| Rustic AST | 302,1 [292,5 – 306,7] | 302,8 [293,5 – 308,0] | 840,0 [788,8 – 997,4] | 906,4 [821,3 – 979,9] | 1,001 [0,989 – 1,073]† | 1,021 [0,981 – 1,056]† |
| Rustic VM | 297,1 [284,8 – 306,0] | 297,2 [289,6 – 304,4] | 842,7 [792,3 – 996,4] | 858,0 [800,6 – 981,8] | 1 | 1 |
| Rhai AST | 327,8 [319,3 – 333,2] | 327,5 [324,4 – 332,8] | 893,9 [818,2 – 1 137] | 972,9 [887,3 – 1 106] | 1,12 [1,068 – 1,14] | 1,12 [1,087 – 1,13] |
| Rune | 2 135 [2 125 – 2 162] | 2 150 [2 132 – 2 190] | 6 164 [5 682 – 7 309] | 6 398 [5 840 – 7 248] | 7,24 [6,96 – 7,46] | 7,28 [7,09 – 7,49] |
| Mimas | 1 211 [1 200 – 1 237] | 1 207 [1 195 – 1 214] | 3 342 [3 198 – 4 207] | 3 589 [3 226 – 4 018] | 4,08 [3,98 – 4,25] | 4,10 [3,98 – 4,16] |
| Lua | 106,0 [104,8 – 108,6] | 107,1 [105,7 – 109,2] | 304,4 [280,7 – 365,0] | 316,7 [287,0 – 355,6] | 0,360 [0,346 – 0,369] | 0,367 [0,361 – 0,372] |

### HVAC · 10 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,750 [0,667 – 0,875] | 0,666 [0,625 – 0,834] | 1 | 1 | 0,002 [0,002 – 0,003] | 0,002 [0,002 – 0,003] |
| Rustic AST | 304,2 [296,5 – 311,4] | 309,4 [297,2 – 314,3] | 408,9 [359,0 – 450,0] | 464,7 [376,1 – 481,5] | 0,985 [0,974 – 1,018]† | 1,055 [0,992 – 1,070]† |
| Rustic VM | 305,8 [293,0 – 316,3] | 295,5 [288,1 – 305,4] | 409,4 [364,1 – 453,1] | 442,7 [384,6 – 456,8] | 1 | 1 |
| Rhai AST | 342,3 [339,6 – 349,2] | 343,1 [341,2 – 348,0] | 465,7 [396,9 – 512,7] | 513,1 [482,0 – 550,1] | 1,11 [1,080 – 1,17] | 1,17 [1,12 – 1,19] |
| Rune | 2 150 [2 131 – 2 159] | 2 139 [2 112 – 2 166] | 2 866 [2 485 – 3 195] | 3 214 [2 784 – 3 395] | 7,05 [6,86 – 7,34] | 7,24 [6,94 – 7,43] |
| Mimas | 1 213 [1 204 – 1 254] | 1 212 [1 209 – 1 229] | 1 628 [1 391 – 1 837] | 1 814 [1 538 – 1 934] | 4,08 [3,85 – 4,18] | 4,04 [4,02 – 4,27] |
| Lua | 109,7 [109,2 – 112,5] | 111,4 [109,6 – 111,9] | 148,9 [129,0 – 164,2] | 167,2 [139,3 – 175,3] | 0,369 [0,357 – 0,374] | 0,375 [0,364 – 0,386] |

### HVAC · 30 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 1,04 [0,958 – 1,17] | 1,00 [0,917 – 1,12] | 1 | 1 | 0,003 [0,003 – 0,004] | 0,003 [0,003 – 0,004] |
| Rustic AST | 308,3 [304,1 – 316,4] | 316,0 [304,5 – 329,8] | 300,3 [269,5 – 319,0] | 317,8 [289,9 – 331,0] | 0,987 [0,965 – 1,013]† | 0,999 [0,952 – 1,030]† |
| Rustic VM | 309,6 [302,7 – 319,5] | 314,6 [306,1 – 320,5] | 302,1 [276,4 – 315,8] | 307,7 [283,7 – 328,4] | 1 | 1 |
| Rhai AST | 369,2 [364,8 – 381,8] | 365,9 [358,9 – 373,2] | 354,7 [323,3 – 372,6] | 359,5 [349,0 – 385,5] | 1,20 [1,16 – 1,22] | 1,15 [1,15 – 1,17] |
| Rune | 2 149 [2 140 – 2 183] | 2 155 [2 142 – 2 187] | 2 051 [1 977 – 2 208] | 2 144 [2 056 – 2 313] | 6,98 [6,69 – 7,10] | 6,82 [6,72 – 7,08] |
| Mimas | 1 240 [1 225 – 1 251] | 1 231 [1 208 – 1 271] | 1 171 [1 106 – 1 256] | 1 220 [1 131 – 1 317] | 3,97 [3,87 – 4,09] | 3,94 [3,85 – 4,00] |
| Lua | 119,0 [116,0 – 119,7] | 119,4 [116,6 – 125,6] | 112,4 [100,3 – 119,3] | 121,0 [110,2 – 124,8] | 0,378 [0,371 – 0,388] | 0,378 [0,372 – 0,393] |

### HVAC · 100 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 2,17 [2,08 – 2,21] | 2,08 [2,04 – 2,21] | 1 | 1 | 0,007 [0,006 – 0,007] | 0,007 [0,007 – 0,007] |
| Rustic AST | 350,5 [338,3 – 356,0] | 345,2 [334,7 – 350,9] | 162,2 [155,3 – 166,9] | 160,7 [156,4 – 170,4] | 1,069 [1,044 – 1,089] | 1,073 [1,053 – 1,13] |
| Rustic VM | 325,7 [314,2 – 334,9] | 314,8 [309,0 – 325,9] | 151,6 [146,2 – 156,9] | 145,2 [143,9 – 151,4] | 1 | 1 |
| Rhai AST | 447,4 [441,2 – 452,4] | 444,3 [438,3 – 449,0] | 208,5 [202,0 – 214,7] | 207,2 [200,1 – 213,6] | 1,38 [1,36 – 1,44] | 1,40 [1,35 – 1,43] |
| Rune | 2 210 [2 192 – 2 228] | 2 189 [2 172 – 2 201] | 1 034 [1 003 – 1 064] | 1 038 [1 001 – 1 054] | 6,87 [6,65 – 7,00] | 6,93 [6,77 – 6,99] |
| Mimas | 1 250 [1 232 – 1 267] | 1 242 [1 237 – 1 252] | 584,7 [567,8 – 601,0] | 593,7 [564,6 – 612,7] | 3,88 [3,76 – 3,98] | 3,95 [3,83 – 4,03] |
| Lua | 142,0 [139,2 – 144,0] | 139,1 [136,7 – 142,0] | 66,45 [65,06 – 68,52] | 66,16 [62,80 – 68,72] | 0,441 [0,434 – 0,454] | 0,432 [0,424 – 0,441] |

### HVAC · 1 000 appels, µs totales

| Moteur | Temps A | Temps B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 15,75 [15,67 – 15,88] | 15,79 [15,67 – 15,88] | 1 | 1 | 0,031 [0,031 – 0,032] | 0,031 [0,031 – 0,031] |
| Rustic AST | 704,0 [696,0 – 710,0] | 707,0 [701,8 – 721,8] | 44,42 [43,98 – 45,18] | 44,65 [44,45 – 45,26] | 1,39 [1,37 – 1,41] | 1,39 [1,37 – 1,41] |
| Rustic VM | 505,2 [491,9 – 517,9] | 507,0 [499,7 – 517,8] | 31,86 [31,74 – 32,26] | 32,32 [31,84 – 32,52] | 1 | 1 |
| Rhai AST | 1 512 [1 504 – 1 535] | 1 504 [1 496 – 1 521] | 95,88 [95,09 – 96,52] | 95,43 [93,96 – 96,78] | 3,01 [2,96 – 3,05] | 2,96 [2,90 – 3,00] |
| Rune | 2 709 [2 664 – 2 752] | 2 678 [2 657 – 2 749] | 170,5 [169,4 – 173,7] | 170,5 [168,1 – 172,6] | 5,32 [5,25 – 5,41] | 5,31 [5,27 – 5,37] |
| Mimas | 1 602 [1 591 – 1 627] | 1 610 [1 594 – 1 654] | 102,3 [101,0 – 103,3] | 102,5 [100,9 – 103,7] | 3,22 [3,17 – 3,25] | 3,19 [3,13 – 3,23] |
| Lua | 408,6 [406,0 – 415,8] | 413,3 [410,2 – 419,5] | 25,88 [25,68 – 26,13] | 26,30 [25,96 – 26,51] | 0,817 [0,804 – 0,829] | 0,814 [0,801 – 0,829] |

### Contrôle Grain · horizons en µs

| Scénario | A | B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Décisions · 1 | 265,5 [261,5 – 268,7] | 267,9 [263,2 – 277,7] | 1 256 [1 165 – 1 276] | 1 153 [1 079 – 1 270] | 1,017 [0,983 – 1,032]† | 1,039 [1,012 – 1,068] |
| Décisions · 10 | 268,9 [265,5 – 275,5] | 267,1 [261,3 – 270,4] | 820,6 [802,4 – 892,4] | 802,9 [773,5 – 831,7] | 1,032 [1,010 – 1,064] | 1,038 [0,986 – 1,061]† |
| Décisions · 30 | 272,2 [270,2 – 276,1] | 268,9 [259,8 – 273,8] | 589,9 [552,2 – 628,2] | 579,8 [541,4 – 595,1] | 1,045 [0,985 – 1,054]† | 1,040 [0,996 – 1,075]† |
| Décisions · 100 | 285,4 [281,4 – 288,6] | 280,7 [279,0 – 283,8] | 356,8 [340,8 – 369,2] | 353,4 [320,4 – 359,2] | 1,068 [1,035 – 1,11] | 1,077 [1,064 – 1,10] |
| Décisions · 1000 | 429,0 [425,4 – 433,4] | 429,0 [426,8 – 437,2] | 162,6 [156,4 – 167,7] | 159,5 [153,4 – 163,4] | 1,45 [1,41 – 1,46] | 1,46 [1,41 – 1,48] |
| HVAC par tick · 1 | 374,2 [370,2 – 382,0] | 375,9 [372,5 – 379,1] | 1 044 [997,8 – 1 230] | 1 131 [999,7 – 1 236] | 1,27 [1,24 – 1,30] | 1,26 [1,24 – 1,29] |
| HVAC par tick · 10 | 390,3 [384,8 – 392,6] | 385,9 [381,9 – 390,4] | 514,9 [457,8 – 576,8] | 578,6 [480,1 – 618,5] | 1,28 [1,25 – 1,33] | 1,31 [1,25 – 1,34] |
| HVAC par tick · 30 | 408,0 [400,2 – 418,9] | 406,6 [400,9 – 409,9] | 398,6 [353,1 – 416,8] | 399,6 [385,0 – 418,4] | 1,33 [1,29 – 1,34] | 1,30 [1,27 – 1,33] |
| HVAC par tick · 100 | 469,4 [465,1 – 475,5] | 471,5 [464,8 – 474,9] | 219,5 [213,7 – 227,4] | 222,2 [214,5 – 226,5] | 1,47 [1,43 – 1,49] | 1,48 [1,45 – 1,50] |
| HVAC par tick · 1000 | 1 336 [1 326 – 1 344] | 1 330 [1 326 – 1 339] | 84,59 [83,95 – 85,66] | 84,64 [84,22 – 84,76] | 2,67 [2,61 – 2,72] | 2,62 [2,58 – 2,66] |

<a id="temps-en-regime-etabli"></a>

## Temps en régime établi

Un passage par appel, conversions comprises. Chaque temps est en ns par appel, sauf le parcours complet en ms. La télémétrie chargée reste disponible dans le script, la fenêtre transférée varie à chaque invocation. Les erreurs sont mesurées ici sur des valeurs bornées en 64 bits.

### Passage simple · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,641 [0,640 – 0,647] | 0,640 [0,639 – 0,641] | 1 559 607 375 / 1 561 790 856 | 1 | 1 | 0,040 [0,039 – 0,040] | 0,040 [0,039 – 0,040] |
| Rustic AST | 30,25 [30,06 – 30,92] | 30,16 [29,84 – 30,42] | 33 057 462 / 33 157 000 | 46,92 [46,76 – 47,76] | 47,03 [46,72 – 47,22] | 1,88 [1,86 – 1,90] | 1,87 [1,85 – 1,88] |
| Rustic VM | 16,25 [16,08 – 16,39] | 16,07 [15,93 – 16,33] | 61 552 230 / 62 210 687 | 25,20 [24,98 – 25,44] | 25,12 [24,89 – 25,36] | 1 | 1 |
| Rhai AST | 116,5 [115,7 – 118,1] | 116,9 [115,7 – 120,1] | 8 580 918 / 8 550 944 | 180,6 [180,1 – 182,1] | 182,7 [180,4 – 186,3] | 7,19 [7,12 – 7,25] | 7,25 [7,12 – 7,46] |
| Rune | 54,06 [53,47 – 57,14] | 54,59 [54,03 – 56,87] | 18 497 982 / 18 317 585 | 84,24 [83,43 – 88,77] | 85,35 [84,64 – 86,84] | 3,35 [3,32 – 3,50] | 3,42 [3,36 – 3,45] |
| Mimas | 27,97 [26,95 – 28,27] | 27,71 [27,03 – 29,05] | 35 756 379 / 36 087 842 | 42,77 [41,88 – 43,87] | 43,27 [42,30 – 45,05] | 1,70 [1,67 – 1,74] | 1,74 [1,68 – 1,79] |
| Lua | 25,13 [24,89 – 25,31] | 25,01 [24,82 – 25,36] | 39 788 766 / 39 978 477 | 38,88 [38,56 – 39,30] | 38,89 [38,78 – 39,22] | 1,55 [1,53 – 1,56] | 1,55 [1,54 – 1,57] |

### Entier · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 285,5 [284,5 – 286,1] | 284,9 [284,7 – 285,2] | 3 502 859 / 3 510 248 | 1 | 1 | 0,099 [0,097 – 0,100] | 0,098 [0,097 – 0,099] |
| Rustic AST | 11 611 [11 474 – 11 784] | 11 491 [11 402 – 11 601] | 86 129 / 87 028 | 40,73 [40,42 – 41,26] | 40,45 [39,95 – 40,73] | 4,02 [3,96 – 4,06] | 3,95 [3,91 – 4,01] |
| Rustic VM | 2 880 [2 837 – 2 957] | 2 910 [2 856 – 2 938] | 347 220 / 343 635 | 10,13 [10,02 – 10,34] | 10,21 [10,09 – 10,29] | 1 | 1 |
| Rhai AST | 15 909 [15 866 – 15 956] | 15 870 [15 788 – 15 936] | 62 858 / 63 013 | 55,91 [55,66 – 56,08] | 55,69 [55,52 – 55,97] | 5,52 [5,47 – 5,60] | 5,47 [5,43 – 5,53] |
| Rune | 4 079 [4 058 – 4 176] | 4 097 [4 055 – 4 148] | 245 183 / 244 084 | 14,35 [14,22 – 14,70] | 14,46 [14,25 – 14,53] | 1,43 [1,38 – 1,45] | 1,41 [1,39 – 1,43] |
| Mimas | 874,4 [873,0 – 876,1] | 875,6 [872,8 – 876,8] | 1 143 677 / 1 142 098 | 3,07 [3,06 – 3,10] | 3,07 [3,06 – 3,08] | 0,304 [0,298 – 0,308] | 0,302 [0,300 – 0,305] |
| Lua | 788,9 [787,3 – 790,3] | 786,9 [785,9 – 789,2] | 1 267 528 / 1 270 825 | 2,77 [2,76 – 2,78] | 2,76 [2,76 – 2,77] | 0,274 [0,267 – 0,278] | 0,271 [0,268 – 0,275] |

### Physique f64 · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 94,87 [94,68 – 94,94] | 94,66 [94,59 – 94,78] | 10 541 019 / 10 563 996 | 1 | 1 | 0,037 [0,037 – 0,038] | 0,037 [0,037 – 0,037] |
| Rustic AST | 9 996 [9 904 – 10 079] | 9 934 [9 828 – 10 045] | 100 041 / 100 663 | 105,4 [105,2 – 106,3] | 104,9 [104,0 – 105,8] | 3,92 [3,90 – 4,02] | 3,91 [3,85 – 3,96] |
| Rustic VM | 2 541 [2 516 – 2 564] | 2 549 [2 532 – 2 570] | 393 601 / 392 386 | 26,86 [26,59 – 27,04] | 26,93 [26,76 – 27,15] | 1 | 1 |
| Rhai AST | 13 275 [13 196 – 13 350] | 13 250 [13 196 – 13 332] | 75 329 / 75 474 | 140,1 [139,0 – 140,8] | 139,9 [139,2 – 140,5] | 5,22 [5,18 – 5,27] | 5,20 [5,17 – 5,24] |
| Rune | 3 152 [3 139 – 3 163] | 3 142 [3 130 – 3 149] | 317 234 / 318 318 | 33,18 [33,10 – 33,38] | 33,14 [33,06 – 33,28] | 1,24 [1,23 – 1,25] | 1,23 [1,22 – 1,24] |
| Mimas | 673,8 [672,5 – 674,6] | 669,9 [668,5 – 673,6] | 1 484 094 / 1 492 830 | 7,10 [7,08 – 7,12] | 7,08 [7,06 – 7,11] | 0,265 [0,263 – 0,267] | 0,263 [0,262 – 0,264] |
| Lua | 469,3 [462,1 – 480,8] | 467,2 [459,0 – 475,3] | 2 131 039 / 2 140 636 | 4,95 [4,92 – 5,03] | 4,93 [4,85 – 4,99] | 0,186 [0,182 – 0,188] | 0,183 [0,181 – 0,185] |

### Décisions · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,752 [0,749 – 0,757] | 0,770 [0,752 – 0,785] | 1 330 171 073 / 1 298 169 355 | 1 | 1 | 0,020 [0,020 – 0,020] | 0,021 [0,020 – 0,021] |
| Rustic AST | 86,92 [85,86 – 87,62] | 86,01 [85,46 – 87,07] | 11 504 456 / 11 626 040 | 115,2 [114,9 – 116,1] | 113,0 [110,4 – 113,6] | 2,34 [2,32 – 2,36] | 2,33 [2,32 – 2,35] |
| Rustic VM | 36,89 [36,86 – 37,05] | 36,84 [36,73 – 37,15] | 27 107 621 / 27 145 483 | 49,16 [49,01 – 49,29] | 48,61 [47,42 – 49,03] | 1 | 1 |
| Rhai AST | 253,3 [250,3 – 257,6] | 251,4 [249,9 – 257,0] | 3 947 740 / 3 977 831 | 335,7 [331,8 – 338,4] | 327,4 [323,0 – 331,7] | 6,85 [6,77 – 6,91] | 6,79 [6,77 – 6,85] |
| Rune | 82,34 [82,23 – 82,78] | 82,71 [82,42 – 83,06] | 12 144 469 / 12 090 575 | 109,5 [108,7 – 110,2] | 107,1 [105,4 – 109,1] | 2,23 [2,23 – 2,24] | 2,24 [2,22 – 2,25] |
| Mimas | 70,70 [70,27 – 71,07] | 70,36 [70,13 – 70,94] | 14 143 960 / 14 212 727 | 93,70 [93,06 – 94,21] | 90,28 [89,53 – 93,79] | 1,91 [1,90 – 1,92] | 1,91 [1,90 – 1,92] |
| Lua | 27,05 [26,90 – 27,12] | 27,03 [26,83 – 27,14] | 36 971 084 / 36 990 581 | 35,89 [35,43 – 36,07] | 35,28 [34,40 – 35,72] | 0,731 [0,729 – 0,735] | 0,730 [0,726 – 0,733] |

### Un appel hôte · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 3,06 [3,04 – 3,10] | 3,06 [3,03 – 3,20] | 327 282 026 / 326 453 669 | 1 | 1 | 0,120 [0,118 – 0,120] | 0,119 [0,117 – 0,121] |
| Rustic AST | 34,50 [34,23 – 34,68] | 34,44 [34,31 – 34,83] | 28 985 638 / 29 037 683 | 11,25 [11,10 – 11,32] | 11,25 [11,18 – 11,33] | 1,33 [1,32 – 1,36] | 1,33 [1,32 – 1,35] |
| Rustic VM | 25,76 [25,41 – 26,25] | 25,92 [25,45 – 26,34] | 38 818 169 / 38 578 929 | 8,34 [8,31 – 8,45] | 8,38 [8,23 – 8,55] | 1 | 1 |
| Rhai AST | 185,0 [184,5 – 186,1] | 187,7 [185,1 – 190,2] | 5 403 988 / 5 327 343 | 60,44 [60,09 – 60,89] | 61,05 [58,82 – 61,79] | 7,19 [7,05 – 7,29] | 7,27 [7,21 – 7,34] |
| Rune | 59,18 [58,89 – 59,45] | 60,16 [59,09 – 61,23] | 16 899 005 / 16 622 922 | 19,33 [19,08 – 19,42] | 19,65 [19,27 – 20,12] | 2,30 [2,28 – 2,34] | 2,32 [2,29 – 2,36] |
| Mimas | 34,92 [34,23 – 37,17] | 35,42 [34,15 – 36,76] | 28 633 197 / 28 234 183 | 11,31 [11,16 – 11,48] | 11,44 [11,26 – 11,68] | 1,35 [1,33 – 1,39] | 1,36 [1,34 – 1,41] |
| Lua | 38,98 [38,73 – 39,31] | 38,78 [38,52 – 39,13] | 25 654 582 / 25 786 242 | 12,71 [12,66 – 12,79] | 12,59 [12,43 – 12,71] | 1,53 [1,49 – 1,55] | 1,51 [1,48 – 1,52] |

### Neuf appels hôtes · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 40,28 [40,24 – 40,35] | 40,20 [40,17 – 40,23] | 24 828 732 / 24 877 242 | 1 | 1 | 0,167 [0,167 – 0,168] | 0,168 [0,166 – 0,168] |
| Rustic AST | 766,9 [754,1 – 772,1] | 760,2 [758,2 – 767,5] | 1 303 917 / 1 315 364 | 19,03 [18,72 – 19,13] | 18,91 [18,85 – 19,01] | 3,17 [3,14 – 3,20] | 3,17 [3,16 – 3,20] |
| Rustic VM | 240,5 [239,5 – 242,6] | 239,8 [238,5 – 242,4] | 4 157 332 / 4 170 006 | 5,97 [5,96 – 6,01] | 5,97 [5,94 – 6,02] | 1 | 1 |
| Rhai AST | 1 436 [1 433 – 1 441] | 1 436 [1 431 – 1 448] | 696 447 / 696 545 | 35,64 [35,57 – 35,72] | 35,66 [35,58 – 35,76] | 5,96 [5,94 – 5,99] | 5,99 [5,94 – 6,02] |
| Rune | 356,3 [355,3 – 357,6] | 358,8 [357,4 – 365,2] | 2 806 580 / 2 787 279 | 8,84 [8,79 – 8,88] | 8,91 [8,89 – 8,97] | 1,48 [1,47 – 1,49] | 1,50 [1,48 – 1,50] |
| Mimas | 144,0 [142,6 – 144,7] | 143,2 [142,3 – 143,8] | 6 946 005 / 6 985 241 | 3,58 [3,54 – 3,60] | 3,57 [3,55 – 3,57] | 0,598 [0,591 – 0,602] | 0,596 [0,587 – 0,601] |
| Lua | 165,6 [163,7 – 166,8] | 165,2 [164,0 – 166,5] | 6 038 660 / 6 054 447 | 4,11 [4,07 – 4,14] | 4,10 [4,09 – 4,13] | 0,688 [0,680 – 0,692] | 0,688 [0,683 – 0,693] |

### Télémétrie 32 chargée · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 8,62 [8,61 – 8,67] | 8,59 [8,59 – 8,61] | 116 000 119 / 116 423 759 | 1 | 1 | 0,006 [0,006 – 0,006] | 0,006 [0,006 – 0,006] |
| Rustic AST | 4 951 [4 921 – 4 974] | 4 963 [4 928 – 4 994] | 201 994 / 201 489 | 571,0 [570,2 – 576,0] | 575,7 [571,0 – 579,0] | 3,19 [3,18 – 3,22] | 3,21 [3,20 – 3,23] |
| Rustic VM | 1 548 [1 544 – 1 554] | 1 541 [1 537 – 1 543] | 645 955 / 648 955 | 179,4 [178,4 – 179,7] | 179,0 [178,4 – 179,6] | 1 | 1 |
| Rhai AST | 6 342 [6 313 – 6 515] | 6 313 [6 294 – 6 327] | 157 685 / 158 397 | 735,0 [731,4 – 755,6] | 733,3 [732,5 – 735,0] | 4,11 [4,09 – 4,19] | 4,10 [4,08 – 4,11] |
| Rune | 1 755 [1 750 – 1 760] | 1 758 [1 747 – 1 770] | 569 907 / 568 905 | 203,6 [202,5 – 204,1] | 204,3 [203,4 – 205,0] | 1,14 [1,13 – 1,14] | 1,14 [1,13 – 1,15] |
| Mimas | 766,0 [764,3 – 771,0] | 768,2 [764,9 – 776,7] | 1 305 444 / 1 301 687 | 88,89 [88,35 – 88,98] | 89,46 [88,99 – 89,81] | 0,496 [0,492 – 0,498] | 0,499 [0,497 – 0,504] |
| Lua | 156,4 [155,2 – 158,6] | 157,2 [156,2 – 160,1] | 6 395 884 / 6 360 059 | 18,14 [17,90 – 18,33] | 18,27 [18,18 – 18,37] | 0,101 [0,100 – 0,102] | 0,102 [0,102 – 0,102] |

### Télémétrie 256 chargée · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 24,05 [24,00 – 24,09] | 23,98 [23,97 – 24,01] | 41 576 620 / 41 696 806 | 1 | 1 | 0,002 [0,002 – 0,002] | 0,002 [0,002 – 0,002] |
| Rustic AST | 38 580 [38 219 – 38 821] | 38 488 [38 349 – 38 664] | 25 920 / 25 982 | 1 600 [1 595 – 1 609] | 1 606 [1 599 – 1 610] | 3,26 [3,24 – 3,28] | 3,27 [3,27 – 3,29] |
| Rustic VM | 11 823 [11 704 – 11 857] | 11 767 [11 712 – 11 777] | 84 577 / 84 985 | 491,7 [487,1 – 493,1] | 490,8 [488,4 – 491,3] | 1 | 1 |
| Rhai AST | 48 129 [47 890 – 49 466] | 47 833 [47 733 – 49 083] | 20 777 / 20 906 | 2 008 [1 993 – 2 053] | 1 995 [1 992 – 1 999] | 4,12 [4,08 – 4,17] | 4,08 [4,06 – 4,15] |
| Rune | 12 546 [12 471 – 12 585] | 12 501 [12 432 – 12 576] | 79 705 / 79 991 | 521,6 [519,2 – 522,9] | 521,3 [519,1 – 523,7] | 1,065 [1,059 – 1,070] | 1,066 [1,059 – 1,071] |
| Mimas | 4 724 [4 710 – 4 761] | 4 713 [4 693 – 4 726] | 211 689 / 212 160 | 196,2 [195,9 – 196,8] | 196,5 [195,8 – 197,0] | 0,402 [0,399 – 0,403] | 0,400 [0,398 – 0,402] |
| Lua | 1 010 [988,1 – 1 029] | 1 011 [995,6 – 1 038] | 989 818 / 988 711 | 41,98 [41,23 – 42,87] | 42,25 [41,76 – 42,96] | 0,085 [0,085 – 0,087] | 0,087 [0,085 – 0,088] |

### Télémétrie 32 transférée · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 5,37 [4,95 – 5,38] | 5,36 [4,93 – 5,37] | 186 263 101 / 186 728 590 | 1 | 1 | 0,004 [0,003 – 0,004] | 0,003 [0,003 – 0,004] |
| Rustic AST | 4 982 [4 941 – 5 012] | 4 951 [4 927 – 5 012] | 200 742 / 201 994 | 932,4 [924,3 – 936,4] | 936,1 [925,5 – 995,5] | 3,25 [3,23 – 3,27] | 3,25 [3,23 – 3,27] |
| Rustic VM | 1 528 [1 523 – 1 534] | 1 526 [1 519 – 1 533] | 654 303 / 655 361 | 285,1 [284,2 – 288,0] | 298,1 [283,8 – 306,8] | 1 | 1 |
| Rhai AST | 6 396 [6 385 – 6 565] | 6 399 [6 371 – 6 591] | 156 349 / 156 275 | 1 205 [1 187 – 1 231] | 1 234 [1 226 – 1 289] | 4,18 [4,17 – 4,21] | 4,20 [4,18 – 4,23] |
| Rune | 1 616 [1 609 – 1 633] | 1 621 [1 603 – 1 634] | 618 711 / 617 073 | 303,5 [299,9 – 306,0] | 310,7 [301,7 – 327,0] | 1,059 [1,056 – 1,061] | 1,064 [1,059 – 1,067] |
| Mimas | 661,8 [658,5 – 665,4] | 665,2 [661,6 – 668,7] | 1 510 993 / 1 503 391 | 123,9 [123,0 – 125,0] | 126,2 [124,6 – 133,7] | 0,433 [0,430 – 0,435] | 0,436 [0,430 – 0,438] |
| Lua | 304,4 [303,0 – 306,2] | 305,5 [304,1 – 307,7] | 3 285 546 / 3 272 962 | 56,95 [56,44 – 57,86] | 59,69 [57,08 – 61,17] | 0,199 [0,199 – 0,200] | 0,200 [0,199 – 0,201] |

### Télémétrie 256 transférée · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 39,39 [39,21 – 39,86] | 39,33 [39,15 – 39,73] | 25 386 041 / 25 423 267 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 38 264 [37 862 – 38 577] | 38 391 [38 261 – 38 656] | 26 134 / 26 048 | 970,6 [960,7 – 976,8] | 973,2 [967,5 – 978,7] | 3,30 [3,28 – 3,33] | 3,31 [3,29 – 3,34] |
| Rustic VM | 11 619 [11 546 – 11 667] | 11 568 [11 501 – 11 616] | 86 063 / 86 447 | 291,4 [290,8 – 296,3] | 294,4 [291,0 – 295,7] | 1 | 1 |
| Rhai AST | 48 052 [47 843 – 48 266] | 48 048 [47 883 – 49 260] | 20 811 / 20 813 | 1 217 [1 207 – 1 229] | 1 221 [1 218 – 1 241] | 4,14 [4,13 – 4,21] | 4,18 [4,14 – 4,19] |
| Rune | 11 568 [11 535 – 11 647] | 11 548 [11 501 – 11 606] | 86 444 / 86 598 | 293,7 [292,3 – 294,5] | 292,4 [291,3 – 293,8] | 0,998 [0,992 – 1,006]† | 1,000 [0,993 – 1,005]† |
| Mimas | 3 781 [3 770 – 3 792] | 3 781 [3 766 – 3 793] | 264 490 / 264 470 | 96,12 [95,22 – 96,30] | 96,13 [95,64 – 96,28] | 0,325 [0,325 – 0,327] | 0,327 [0,326 – 0,329] |
| Lua | 1 707 [1 679 – 1 717] | 1 691 [1 675 – 1 713] | 585 899 / 591 380 | 42,95 [42,66 – 43,31] | 43,07 [42,79 – 43,21] | 0,146 [0,146 – 0,148] | 0,146 [0,145 – 0,148] |

### HVAC par tick · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 14,96 [14,94 – 15,00] | 14,95 [14,92 – 14,96] | 66 843 352 / 66 885 154 | 1 | 1 | 0,073 [0,073 – 0,073] | 0,072 [0,072 – 0,073] |
| Rustic AST | 402,3 [400,6 – 404,5] | 401,6 [399,7 – 402,8] | 2 485 738 / 2 489 776 | 26,93 [26,82 – 27,12] | 26,88 [26,78 – 26,98] | 1,96 [1,95 – 1,97] | 1,95 [1,94 – 1,96] |
| Rustic VM | 205,6 [203,9 – 206,3] | 205,6 [204,8 – 207,4] | 4 862 883 / 4 862 731 | 13,76 [13,64 – 13,78] | 13,80 [13,72 – 13,90] | 1 | 1 |
| Rhai AST | 1 212 [1 198 – 1 215] | 1 226 [1 213 – 1 228] | 825 116 / 815 718 | 81,12 [80,51 – 81,37] | 81,69 [81,25 – 82,18] | 5,89 [5,83 – 5,93] | 5,95 [5,90 – 5,97] |
| Rune | 555,6 [553,3 – 557,8] | 566,1 [555,6 – 573,3] | 1 799 888 / 1 766 524 | 37,11 [37,01 – 37,27] | 37,82 [37,26 – 38,36] | 2,70 [2,69 – 2,71] | 2,76 [2,70 – 2,77] |
| Mimas | 399,8 [397,8 – 408,7] | 399,1 [396,3 – 407,9] | 2 501 392 / 2 505 773 | 26,67 [26,59 – 27,27] | 26,83 [26,62 – 27,10] | 1,94 [1,93 – 1,97] | 1,94 [1,93 – 1,98] |
| Lua | 298,6 [296,1 – 304,5] | 300,6 [298,6 – 303,7] | 3 348 514 / 3 326 711 | 20,09 [19,94 – 20,36] | 20,22 [20,03 – 20,35] | 1,45 [1,44 – 1,48] | 1,46 [1,45 – 1,48] |

### HVAC, parcours complet · ms par parcours de 1 590 entrées

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,024 [0,024 – 0,024] | 0,024 [0,024 – 0,024] | 42 149 / 42 213 | 1 | 1 | 0,073 [0,072 – 0,073] | 0,073 [0,072 – 0,073] |
| Rustic AST | 0,642 [0,638 – 0,643] | 0,637 [0,635 – 0,646] | 1 558 / 1 569 | 27,08 [26,86 – 27,25] | 26,97 [26,82 – 27,44] | 1,97 [1,96 – 1,99] | 1,98 [1,96 – 1,99] |
| Rustic VM | 0,326 [0,324 – 0,326] | 0,325 [0,322 – 0,327] | 3 072 / 3 081 | 13,67 [13,63 – 13,85] | 13,76 [13,61 – 13,85] | 1 | 1 |
| Rhai AST | 1,93 [1,92 – 1,93] | 1,94 [1,92 – 1,96] | 519 / 517 | 81,30 [80,89 – 82,48] | 81,85 [81,27 – 82,78] | 5,94 [5,91 – 5,97] | 5,93 [5,91 – 6,02] |
| Rune | 0,888 [0,879 – 0,913] | 0,883 [0,877 – 0,893] | 1 126 / 1 132 | 37,57 [37,07 – 38,46] | 37,21 [36,96 – 37,61] | 2,73 [2,70 – 2,75] | 2,74 [2,68 – 2,76] |
| Mimas | 0,637 [0,634 – 0,658] | 0,639 [0,631 – 0,651] | 1 571 / 1 564 | 26,92 [26,72 – 27,36] | 26,82 [26,71 – 27,45] | 1,96 [1,94 – 2,00] | 1,96 [1,94 – 2,00] |
| Lua | 0,474 [0,468 – 0,480] | 0,477 [0,472 – 0,483] | 2 111 / 2 097 | 20,01 [19,82 – 20,30] | 20,16 [20,03 – 20,42] | 1,46 [1,45 – 1,47] | 1,48 [1,46 – 1,49] |

### Succès [20, 22] · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,812 [0,811 – 0,815] | 0,813 [0,810 – 0,818] | 1 231 588 252 / 1 230 595 901 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 676,6 [671,0 – 680,2] | 674,7 [672,1 – 678,1] | 1 477 988 / 1 482 241 | 833,3 [826,9 – 836,6] | 831,5 [821,0 – 833,2] | 2,19 [2,18 – 2,20] | 2,18 [2,16 – 2,22] |
| Rustic VM | 309,6 [306,8 – 311,6] | 309,0 [304,7 – 311,2] | 3 230 132 / 3 236 488 | 381,3 [376,9 – 382,3] | 375,8 [373,5 – 378,9] | 1 | 1 |
| Rhai AST | 2 692 [2 659 – 2 703] | 2 691 [2 679 – 2 716] | 371 412 / 371 602 | 3 303 [3 275 – 3 328] | 3 291 [3 258 – 3 329] | 8,70 [8,60 – 8,78] | 8,74 [8,67 – 8,80] |
| Rune | 781,5 [772,9 – 792,6] | 784,6 [777,4 – 793,5] | 1 279 558 / 1 274 568 | 960,7 [951,6 – 970,3] | 961,0 [953,2 – 973,4] | 2,53 [2,50 – 2,57] | 2,54 [2,52 – 2,58] |
| Mimas | 551,8 [543,7 – 565,8] | 561,6 [550,1 – 567,8] | 1 812 303 / 1 780 591 | 677,9 [669,3 – 688,6] | 684,8 [675,1 – 695,7] | 1,80 [1,77 – 1,83] | 1,81 [1,79 – 1,85] |
| Lua | 158,3 [156,7 – 158,7] | 158,9 [157,3 – 161,5] | 6 318 993 / 6 294 333 | 194,7 [193,2 – 195,7] | 194,7 [193,2 – 198,4] | 0,511 [0,508 – 0,513] | 0,519 [0,510 – 0,524] |

### Absence [0] · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,668 [0,666 – 0,670] | 0,665 [0,664 – 0,668] | 1 495 963 852 / 1 502 996 939 | 1 | 1 | 0,004 [0,004 – 0,004] | 0,004 [0,004 – 0,004] |
| Rustic AST | 389,2 [386,5 – 395,3] | 389,1 [387,5 – 392,1] | 2 569 507 / 2 570 309 | 581,8 [577,4 – 588,3] | 584,5 [581,9 – 585,5] | 2,12 [2,11 – 2,14] | 2,14 [2,13 – 2,17] |
| Rustic VM | 183,8 [181,3 – 185,1] | 181,4 [179,9 – 182,4] | 5 439 751 / 5 511 814 | 274,6 [270,6 – 276,4] | 271,6 [270,4 – 273,2] | 1 | 1 |
| Rhai AST | 1 736 [1 723 – 1 767] | 1 757 [1 737 – 1 794] | 575 971 / 569 188 | 2 583 [2 569 – 2 610] | 2 632 [2 622 – 2 673] | 9,49 [9,35 – 9,61] | 9,64 [9,60 – 9,89] |
| Rune | 536,1 [533,3 – 541,7] | 540,1 [532,1 – 552,8] | 1 865 462 / 1 851 497 | 801,0 [793,6 – 806,0] | 812,9 [803,0 – 830,2] | 2,92 [2,89 – 2,95] | 3,02 [2,94 – 3,04] |
| Mimas | 389,7 [388,0 – 393,6] | 396,0 [390,5 – 401,6] | 2 565 921 / 2 525 113 | 584,4 [583,2 – 588,8] | 592,2 [584,8 – 601,9] | 2,11 [2,10 – 2,15] | 2,18 [2,16 – 2,22] |
| Lua | 129,9 [129,4 – 130,3] | 130,2 [129,0 – 133,0] | 7 697 672 / 7 679 205 | 194,1 [193,3 – 194,8] | 196,1 [194,4 – 198,9] | 0,708 [0,700 – 0,716] | 0,722 [0,717 – 0,733] |

### Premier zéro [0, 0] · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,724 [0,720 – 0,731] | 0,721 [0,718 – 0,725] | 1 382 086 953 / 1 386 118 308 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 554,2 [548,8 – 558,2] | 550,4 [547,0 – 553,0] | 1 804 449 / 1 816 825 | 765,1 [758,4 – 770,8] | 759,7 [755,7 – 763,1] | 2,06 [2,05 – 2,07] | 2,04 [2,03 – 2,07] |
| Rustic VM | 269,2 [266,8 – 270,5] | 269,9 [265,3 – 271,8] | 3 714 720 / 3 705 406 | 369,4 [368,2 – 375,3] | 371,5 [368,8 – 373,6] | 1 | 1 |
| Rhai AST | 2 196 [2 186 – 2 238] | 2 213 [2 194 – 2 283] | 455 288 / 451 962 | 3 029 [3 004 – 3 072] | 3 057 [3 047 – 3 159] | 8,19 [8,08 – 8,23] | 8,26 [8,14 – 8,51] |
| Rune | 597,2 [592,4 – 603,6] | 603,7 [597,1 – 611,1] | 1 674 362 / 1 656 371 | 819,9 [812,5 – 837,1] | 836,7 [829,4 – 851,8] | 2,22 [2,20 – 2,25] | 2,25 [2,22 – 2,29] |
| Mimas | 418,2 [412,0 – 421,5] | 418,6 [416,3 – 422,7] | 2 391 431 / 2 388 773 | 572,9 [563,7 – 581,7] | 580,3 [576,9 – 585,0] | 1,55 [1,53 – 1,57] | 1,56 [1,53 – 1,58] |
| Lua | 146,1 [145,6 – 149,8] | 147,2 [145,6 – 148,4] | 6 843 726 / 6 793 935 | 202,8 [200,7 – 203,6] | 204,5 [201,8 – 205,7] | 0,544 [0,541 – 0,551] | 0,550 [0,536 – 0,555] |

### Second zéro [7, 0] · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,812 [0,811 – 0,813] | 0,812 [0,810 – 0,815] | 1 230 790 533 / 1 232 015 754 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 660,6 [657,5 – 665,8] | 655,4 [648,8 – 660,4] | 1 513 707 / 1 525 678 | 812,1 [804,6 – 818,8] | 805,8 [801,2 – 811,5] | 2,17 [2,16 – 2,19] | 2,15 [2,11 – 2,16] |
| Rustic VM | 304,4 [302,1 – 305,6] | 306,1 [302,1 – 308,6] | 3 285 060 / 3 266 834 | 373,5 [371,1 – 375,8] | 375,7 [372,8 – 379,2] | 1 | 1 |
| Rhai AST | 2 612 [2 601 – 2 643] | 2 641 [2 610 – 2 681] | 382 912 / 378 691 | 3 212 [3 193 – 3 236] | 3 223 [3 202 – 3 300] | 8,63 [8,56 – 8,69] | 8,69 [8,58 – 8,79] |
| Rune | 701,3 [694,4 – 720,8] | 703,4 [699,0 – 720,2] | 1 426 003 / 1 421 727 | 864,8 [854,6 – 886,0] | 864,7 [858,9 – 880,3] | 2,32 [2,30 – 2,34] | 2,32 [2,29 – 2,35] |
| Mimas | 515,8 [508,0 – 521,6] | 517,2 [515,1 – 525,8] | 1 938 624 / 1 933 620 | 633,1 [625,4 – 640,0] | 635,3 [631,8 – 644,4] | 1,69 [1,67 – 1,71] | 1,69 [1,68 – 1,72] |
| Lua | 157,4 [156,8 – 159,5] | 158,5 [156,7 – 160,7] | 6 351 883 / 6 308 178 | 193,8 [192,9 – 194,8] | 194,4 [192,3 – 196,8] | 0,519 [0,516 – 0,525] | 0,519 [0,511 – 0,524] |

### Succès variable · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,818 [0,815 – 0,820] | 0,816 [0,813 – 0,823] | 1 222 954 294 / 1 224 763 732 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 677,1 [673,7 – 682,1] | 676,2 [671,1 – 680,6] | 1 476 797 / 1 478 906 | 828,1 [824,1 – 835,3] | 825,4 [818,6 – 828,6] | 2,18 [2,17 – 2,21] | 2,16 [2,16 – 2,19] |
| Rustic VM | 310,1 [308,0 – 311,9] | 311,6 [309,3 – 313,3] | 3 225 079 / 3 209 281 | 378,5 [375,1 – 380,6] | 381,3 [375,4 – 383,5] | 1 | 1 |
| Rhai AST | 2 679 [2 644 – 2 712] | 2 669 [2 649 – 2 693] | 373 273 / 374 710 | 3 269 [3 242 – 3 299] | 3 273 [3 228 – 3 305] | 8,62 [8,54 – 8,75] | 8,62 [8,50 – 8,76] |
| Rune | 775,4 [769,8 – 786,5] | 786,1 [777,2 – 790,9] | 1 289 647 / 1 272 108 | 949,1 [942,9 – 955,8] | 960,8 [949,5 – 964,8] | 2,50 [2,47 – 2,54] | 2,53 [2,50 – 2,55] |
| Mimas | 551,2 [545,7 – 557,4] | 555,1 [545,2 – 561,8] | 1 814 277 / 1 801 453 | 670,9 [665,7 – 682,2] | 678,7 [666,0 – 688,9] | 1,78 [1,76 – 1,81] | 1,78 [1,75 – 1,82] |
| Lua | 158,6 [156,9 – 160,4] | 159,2 [157,7 – 161,2] | 6 304 329 / 6 283 203 | 194,4 [191,6 – 196,0] | 194,3 [192,5 – 195,7] | 0,511 [0,506 – 0,521] | 0,515 [0,508 – 0,521] |

### Premier zéro, autre valeur variable · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,726 [0,720 – 0,728] | 0,720 [0,717 – 0,725] | 1 377 346 437 / 1 388 315 381 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 550,6 [545,5 – 559,7] | 552,3 [546,9 – 555,7] | 1 816 075 / 1 810 549 | 760,0 [752,7 – 769,1] | 765,2 [762,8 – 770,4] | 2,06 [2,04 – 2,07] | 2,07 [2,06 – 2,08] |
| Rustic VM | 267,0 [264,0 – 271,6] | 265,7 [264,3 – 267,8] | 3 745 689 / 3 763 196 | 367,4 [365,1 – 374,1] | 368,9 [367,1 – 370,6] | 1 | 1 |
| Rhai AST | 2 202 [2 185 – 2 250] | 2 227 [2 199 – 2 263] | 454 114 / 449 049 | 3 044 [3 009 – 3 070] | 3 088 [3 065 – 3 116] | 8,24 [8,14 – 8,48] | 8,38 [8,29 – 8,43] |
| Rune | 595,7 [590,3 – 601,7] | 600,6 [595,7 – 609,0] | 1 678 731 / 1 665 133 | 819,7 [818,5 – 829,5] | 834,3 [822,0 – 846,8] | 2,24 [2,21 – 2,26] | 2,26 [2,25 – 2,27] |
| Mimas | 419,2 [410,9 – 425,8] | 419,5 [411,4 – 426,9] | 2 385 482 / 2 383 938 | 575,9 [570,1 – 580,6] | 575,8 [572,2 – 584,6] | 1,58 [1,53 – 1,59] | 1,57 [1,55 – 1,60] |
| Lua | 145,9 [145,6 – 147,6] | 147,2 [146,1 – 149,0] | 6 854 620 / 6 795 423 | 201,9 [200,3 – 203,6] | 204,1 [202,3 – 206,1] | 0,551 [0,537 – 0,555] | 0,553 [0,548 – 0,558] |

### Second zéro, autre valeur variable · ns par appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,813 [0,812 – 0,815] | 0,818 [0,812 – 0,823] | 1 229 374 320 / 1 221 813 176 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 660,9 [656,9 – 664,0] | 657,9 [653,2 – 660,9] | 1 513 053 / 1 519 904 | 811,3 [808,1 – 815,0] | 804,0 [796,2 – 806,4] | 2,18 [2,16 – 2,19] | 2,15 [2,15 – 2,17] |
| Rustic VM | 303,4 [301,6 – 306,5] | 304,5 [302,6 – 306,6] | 3 296 355 / 3 284 307 | 371,8 [370,8 – 373,2] | 372,6 [370,3 – 373,6] | 1 | 1 |
| Rhai AST | 2 637 [2 612 – 2 688] | 2 663 [2 603 – 2 688] | 379 218 / 375 499 | 3 232 [3 198 – 3 278] | 3 221 [3 186 – 3 281] | 8,67 [8,57 – 8,82] | 8,74 [8,60 – 8,81] |
| Rune | 699,2 [690,9 – 702,4] | 697,3 [692,5 – 709,2] | 1 430 198 / 1 434 196 | 856,4 [846,2 – 863,5] | 854,4 [848,7 – 866,4] | 2,29 [2,28 – 2,31] | 2,31 [2,28 – 2,33] |
| Mimas | 512,8 [508,7 – 523,6] | 520,1 [514,3 – 527,5] | 1 950 051 / 1 922 867 | 630,0 [625,1 – 636,4] | 633,0 [628,3 – 643,8] | 1,69 [1,67 – 1,73] | 1,71 [1,69 – 1,73] |
| Lua | 157,8 [156,7 – 158,3] | 157,5 [156,7 – 160,0] | 6 337 538 / 6 350 653 | 193,4 [192,7 – 194,1] | 193,6 [190,8 – 194,4] | 0,520 [0,516 – 0,523] | 0,520 [0,514 – 0,524] |

### Contrôle Grain · aller-retour

Même unité que les tableaux précédents, dont la ligne parcours en ms.

| Scénario | A | B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Passage simple | 91,07 [90,12 – 91,52] | 91,20 [90,43 – 91,68] | 10 980 682 / 10 965 206 | 140,9 [139,9 – 142,2] | 142,5 [141,2 – 142,8] | 5,57 [5,52 – 5,67] | 5,68 [5,64 – 5,72] |
| Entier | 9 715 [9 661 – 9 789] | 9 717 [9 679 – 9 750] | 102 937 / 102 916 | 34,14 [33,87 – 34,30] | 34,13 [33,96 – 34,26] | 3,37 [3,31 – 3,42] | 3,36 [3,32 – 3,38] |
| Physique f64 | 7 951 [7 930 – 8 016] | 7 955 [7 929 – 7 987] | 125 776 / 125 708 | 84,06 [83,81 – 84,34] | 84,10 [83,77 – 84,22] | 3,15 [3,12 – 3,16] | 3,13 [3,11 – 3,14] |
| Décisions | 157,3 [157,0 – 157,8] | 156,2 [155,7 – 157,4] | 6 357 756 / 6 400 379 | 209,1 [207,7 – 210,1] | 204,9 [199,8 – 207,8] | 4,26 [4,25 – 4,28] | 4,24 [4,23 – 4,26] |
| Un appel hôte | 144,6 [144,1 – 145,5] | 144,8 [144,0 – 147,4] | 6 917 831 / 6 906 194 | 47,46 [46,96 – 47,63] | 47,04 [46,53 – 47,48] | 5,60 [5,52 – 5,69] | 5,61 [5,55 – 5,69] |
| Neuf appels hôtes | 1 054 [1 052 – 1 059] | 1 055 [1 053 – 1 058] | 949 025 / 948 045 | 26,16 [26,13 – 26,24] | 26,24 [26,16 – 26,31] | 4,38 [4,37 – 4,39] | 4,40 [4,38 – 4,43] |
| Télémétrie 32 chargée | 4 422 [4 398 – 4 435] | 4 423 [4 399 – 4 440] | 226 165 / 226 107 | 512,3 [509,6 – 514,3] | 513,3 [511,1 – 515,6] | 2,86 [2,85 – 2,87] | 2,87 [2,86 – 2,87] |
| Télémétrie 256 chargée | 33 260 [33 143 – 33 463] | 33 046 [32 979 – 33 186] | 30 066 / 30 261 | 1 384 [1 377 – 1 389] | 1 379 [1 375 – 1 381] | 2,83 [2,81 – 2,84] | 2,81 [2,81 – 2,82] |
| Télémétrie 32 transférée | 4 345 [4 330 – 4 393] | 4 353 [4 338 – 4 404] | 230 163 / 229 751 | 817,0 [808,1 – 839,8] | 832,4 [813,0 – 875,8] | 2,85 [2,84 – 2,87] | 2,86 [2,84 – 2,87] |
| Télémétrie 256 transférée | 32 922 [32 804 – 33 040] | 32 869 [32 813 – 33 036] | 30 375 / 30 424 | 833,9 [828,4 – 838,1] | 834,8 [828,4 – 838,9] | 2,83 [2,82 – 2,85] | 2,85 [2,82 – 2,86] |
| HVAC par tick | 965,1 [958,7 – 968,0] | 963,0 [961,0 – 967,7] | 1 036 200 / 1 038 386 | 64,41 [63,97 – 64,84] | 64,37 [64,21 – 64,93] | 4,68 [4,66 – 4,71] | 4,69 [4,63 – 4,71] |
| HVAC, parcours complet | 1,52 [1,52 – 1,54] | 1,53 [1,53 – 1,53] | 656 / 654 | 64,39 [64,11 – 65,09] | 64,50 [64,40 – 64,91] | 4,69 [4,66 – 4,71] | 4,73 [4,67 – 4,77] |
| Succès [20, 22] | 2 058 [2 049 – 2 074] | 2 077 [2 048 – 2 108] | 485 797 / 481 375 | 2 535 [2 516 – 2 547] | 2 544 [2 513 – 2 592] | 6,69 [6,59 – 6,75] | 6,77 [6,67 – 6,91] |
| Absence [0] | 1 139 [1 130 – 1 142] | 1 138 [1 133 – 1 164] | 877 783 / 879 006 | 1 700 [1 687 – 1 711] | 1 708 [1 703 – 1 746] | 6,20 [6,14 – 6,26] | 6,34 [6,27 – 6,39] |
| Premier zéro [0, 0] | 1 600 [1 590 – 1 613] | 1 618 [1 611 – 1 634] | 624 810 / 617 982 | 2 205 [2 174 – 2 239] | 2 240 [2 226 – 2 271] | 5,97 [5,93 – 6,00] | 6,06 [5,94 – 6,14] |
| Second zéro [7, 0] | 1 942 [1 932 – 1 969] | 1 972 [1 947 – 1 992] | 514 909 / 506 985 | 2 387 [2 377 – 2 395] | 2 422 [2 395 – 2 439] | 6,41 [6,35 – 6,47] | 6,45 [6,37 – 6,50] |
| Succès variable | 2 065 [2 050 – 2 090] | 2 081 [2 048 – 2 109] | 484 363 / 480 609 | 2 523 [2 498 – 2 544] | 2 539 [2 523 – 2 580] | 6,65 [6,59 – 6,77] | 6,73 [6,62 – 6,76] |
| Premier zéro, autre valeur variable | 1 595 [1 584 – 1 607] | 1 610 [1 594 – 1 622] | 626 861 / 621 051 | 2 193 [2 178 – 2 211] | 2 226 [2 206 – 2 256] | 5,97 [5,91 – 6,02] | 6,07 [5,98 – 6,11] |
| Second zéro, autre valeur variable | 1 950 [1 936 – 1 975] | 1 956 [1 951 – 1 978] | 512 895 / 511 128 | 2 390 [2 380 – 2 432] | 2 397 [2 375 – 2 413] | 6,43 [6,39 – 6,49] | 6,44 [6,40 – 6,52] |

## Lots internes de 256 calculs

Un passage par lot, avec transfert d’un tableau, boucle du script et cumul final. Les temps et débits sont ramenés au calcul utile. Les décisions incluent la lecture de deux entiers par élément. Le choix de l’API change aussi les copies de tableaux. Ces mesures ne permettent pas d’isoler un coût d’interpréteur par soustraction.

### Lot entier · ns par calcul

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 284,1 [283,5 – 284,2] | 283,4 [283,1 – 284,0] | 3 519 453 / 3 527 994 | 1 | 1 | 0,095 [0,095 – 0,096] | 0,096 [0,096 – 0,097] |
| Rustic AST | 11 860 [11 719 – 11 914] | 11 858 [11 775 – 11 970] | 84 317 / 84 329 | 41,85 [41,31 – 42,15] | 41,72 [41,51 – 42,09] | 3,97 [3,93 – 4,01] | 4,01 [4,00 – 4,06] |
| Rustic VM | 2 981 [2 934 – 2 997] | 2 935 [2 906 – 2 974] | 335 442 / 340 693 | 10,50 [10,45 – 10,57] | 10,37 [10,26 – 10,46] | 1 | 1 |
| Rhai AST | 16 086 [16 043 – 16 159] | 16 019 [15 987 – 16 076] | 62 164 / 62 427 | 56,71 [56,60 – 56,81] | 56,46 [56,30 – 56,66] | 5,40 [5,37 – 5,50] | 5,44 [5,41 – 5,51] |
| Rune | 4 076 [4 054 – 4 082] | 4 061 [4 054 – 4 094] | 245 341 / 246 251 | 14,37 [14,28 – 14,43] | 14,34 [14,31 – 14,38] | 1,37 [1,35 – 1,38] | 1,38 [1,37 – 1,40] |
| Mimas | 877,8 [875,9 – 879,6] | 876,7 [874,8 – 878,7] | 1 139 252 / 1 140 705 | 3,09 [3,09 – 3,11] | 3,09 [3,08 – 3,10] | 0,295 [0,293 – 0,297] | 0,299 [0,296 – 0,301] |
| Lua | 774,9 [772,6 – 776,1] | 774,1 [772,5 – 780,3] | 1 290 415 / 1 291 822 | 2,73 [2,73 – 2,75] | 2,73 [2,72 – 2,75] | 0,261 [0,259 – 0,264] | 0,264 [0,262 – 0,267] |

### Lot physique · ns par calcul

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 95,43 [95,18 – 95,49] | 95,33 [95,12 – 95,71] | 10 479 258 / 10 489 864 | 1 | 1 | 0,037 [0,036 – 0,037] | 0,037 [0,037 – 0,037] |
| Rustic AST | 10 154 [10 079 – 10 197] | 10 159 [10 074 – 10 263] | 98 486 / 98 432 | 106,4 [105,8 – 107,5] | 106,0 [105,3 – 107,3] | 3,92 [3,88 – 3,95] | 3,91 [3,88 – 3,92] |
| Rustic VM | 2 598 [2 581 – 2 606] | 2 596 [2 586 – 2 616] | 384 856 / 385 242 | 27,26 [27,12 – 27,43] | 27,15 [27,07 – 27,31] | 1 | 1 |
| Rhai AST | 13 436 [13 416 – 13 448] | 13 434 [13 419 – 13 464] | 74 429 / 74 435 | 140,9 [140,7 – 141,5] | 141,1 [140,9 – 141,3] | 5,17 [5,16 – 5,20] | 5,19 [5,17 – 5,20] |
| Rune | 3 106 [3 101 – 3 116] | 3 102 [3 090 – 3 118] | 321 922 / 322 412 | 32,58 [32,55 – 32,65] | 32,51 [32,45 – 32,59] | 1,20 [1,19 – 1,20] | 1,20 [1,19 – 1,20] |
| Mimas | 666,9 [666,3 – 668,0] | 666,0 [664,9 – 666,8] | 1 499 579 / 1 501 479 | 7,00 [6,99 – 7,01] | 6,99 [6,97 – 6,99] | 0,257 [0,256 – 0,258] | 0,257 [0,256 – 0,257] |
| Lua | 468,1 [460,9 – 474,8] | 472,2 [463,6 – 480,0] | 2 136 200 / 2 117 733 | 4,95 [4,86 – 4,97] | 4,91 [4,88 – 4,97] | 0,179 [0,178 – 0,183] | 0,181 [0,178 – 0,184] |

### Lot de décisions · ns par calcul

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,317 [0,316 – 0,318] | 0,316 [0,315 – 0,316] | 3 156 549 720 / 3 167 842 626 | 1 | 1 | 0,002 [0,002 – 0,002] | 0,002 [0,002 – 0,002] |
| Rustic AST | 532,7 [530,2 – 534,3] | 532,2 [529,2 – 533,1] | 1 877 107 / 1 879 125 | 1 679 [1 672 – 1 681] | 1 684 [1 678 – 1 689] | 3,16 [3,13 – 3,24] | 3,14 [3,13 – 3,15] |
| Rustic VM | 169,6 [163,9 – 170,4] | 169,2 [168,9 – 169,6] | 5 896 589 / 5 910 660 | 527,1 [517,0 – 536,8] | 536,6 [535,5 – 537,5] | 1 | 1 |
| Rhai AST | 531,2 [529,2 – 536,6] | 533,9 [526,9 – 538,3] | 1 882 552 / 1 872 939 | 1 674 [1 662 – 1 683] | 1 689 [1 680 – 1 705] | 3,13 [3,12 – 3,23] | 3,17 [3,12 – 3,20] |
| Rune | 107,4 [107,0 – 108,0] | 107,5 [106,7 – 108,0] | 9 313 287 / 9 305 076 | 339,0 [337,1 – 340,5] | 340,1 [338,5 – 341,4] | 0,637 [0,633 – 0,654] | 0,634 [0,631 – 0,640] |
| Mimas | 59,46 [59,18 – 59,60] | 59,41 [59,15 – 59,83] | 16 817 831 / 16 830 819 | 187,3 [186,5 – 188,0] | 188,2 [187,8 – 189,1] | 0,350 [0,349 – 0,361] | 0,351 [0,349 – 0,354] |
| Lua | 22,57 [22,33 – 22,65] | 22,43 [22,27 – 22,61] | 44 306 371 / 44 576 743 | 70,69 [70,29 – 71,42] | 71,06 [70,70 – 71,50] | 0,133 [0,132 – 0,136] | 0,133 [0,132 – 0,134] |

### Contrôle Grain · ns par calcul

| Scénario | A | B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Lot entier | 10 108 [10 045 – 10 134] | 10 104 [10 049 – 10 127] | 98 928 / 98 968 | 35,57 [35,48 – 35,79] | 35,59 [35,42 – 35,66] | 3,41 [3,37 – 3,45] | 3,43 [3,40 – 3,44] |
| Lot physique | 8 205 [8 171 – 8 251] | 8 187 [8 175 – 8 212] | 121 880 / 122 139 | 86,27 [85,98 – 86,48] | 85,95 [85,88 – 86,14] | 3,17 [3,15 – 3,19] | 3,17 [3,15 – 3,18] |
| Lot de décisions | 351,9 [347,3 – 353,6] | 351,5 [350,4 – 355,7] | 2 841 577 / 2 845 027 | 1 108 [1 098 – 1 114] | 1 113 [1 109 – 1 123] | 2,08 [2,05 – 2,14] | 2,08 [2,07 – 2,10] |

### Ce que montrent les lots

La décision VM passe de 36,89 / 36,84 ns par appel à 169,6 / 169,2 ns par élément en lot. Ici il faut transférer deux entiers par décision, indexer le tableau et exécuter la boucle interne. Une économie de passages de frontière ne garantit donc pas un gain net. Pour l’entier VM, les temps équivalents sont 2 880 / 2 910 et 2 981 / 2 935 ns. La physique reste également coûteuse dans la boucle interne. Ces mesures motivent un profilage des accès au tableau et de la boucle numérique.

Le lot natif de décisions atteint 0,317 / 0,316 ns par calcul utile. Ce chiffre est inférieur à un aller-retour du pilote vide. Un seul passage couvre 256 calculs. L’[assemblage ARM64](../benchmarks/competitive/results/native-assembly.txt) montre la lecture et les comparaisons vectorisées, le cumul SIMD, la récurrence entière, les opérations f64 et neuf appels dépendants à h. Les épisodes rapides sont conservés.

## Coûts du premier résultat

Toutes les durées sont en µs et les colonnes affichent A / B. L’initialisation couvre le moteur et l’enregistrement des fonctions hôtes. La préparation va du source en mémoire à la fonction appelable. Mimas réunit ces phases dans la colonne préparation. Le natif est déjà compilé. Pour Rustic, l’initialisation sélectionne une API statique, les allocations des tables font partie de la préparation. Les phases très courtes peuvent tomber sur le même pas d’horloge et valoir zéro. Le total est un chronométrage direct au premier retour, avant la chauffe. Les rapports portent sur ce total. L’appel initial d’un lot interne renvoie la somme des 256 calculs, celui du parcours HVAC correspond à init. Les répétitions entre scénarios avec un programme identique restent séparées.

La colonne « 1 décision » de la synthèse vient de la série indépendante des budgets. Son processus s’arrête après le préfixe demandé. Le premier retour ci-dessous précède un lot chaud dans un autre processus. Pour la VM, ces totaux diffèrent de plusieurs dizaines de microsecondes. L’ordre des processus et la disponibilité des pages sont des explications possibles. Il serait incorrect de soustraire la préparation d’une série du budget de l’autre.

### Passage simple · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,959 [0,917 – 1,04] / 0,959 [0,875 – 1,12] | 1,08 [1,00 – 1,12] / 1,04 [0,959 – 1,17] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,004 – 0,004] |
| Rustic AST | 0,041 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 284,0 [275,9 – 303,7] / 296,1 [286,7 – 302,2] | 2,88 [2,79 – 3,04] / 3,08 [2,88 – 3,38] | 287,0 [278,6 – 306,4] / 299,5 [289,8 – 305,5] | 275,6 [260,3 – 294,9] / 282,6 [256,5 – 296,0] | 1,077 [1,047 – 1,099] / 1,11 [1,013 – 1,14] |
| Rustic VM | 0,041 [0,000 – 0,042] / 0,041 [0,041 – 0,042] | 266,2 [254,6 – 275,9] / 268,0 [258,5 – 298,0] | 0,833 [0,750 – 0,875] / 0,875 [0,750 – 1,04] | 267,0 [255,3 – 276,8] / 269,0 [259,5 – 299,2] | 254,3 [247,2 – 269,0] / 264,8 [229,6 – 279,3] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 196,9 [190,6 – 208,0] / 204,3 [195,3 – 210,7] | 39,83 [39,08 – 43,29] / 43,04 [39,08 – 45,17] | 10,46 [10,00 – 11,46] / 11,17 [10,12 – 11,71] | 245,8 [240,3 – 263,8] / 259,5 [243,5 – 266,6] | 243,4 [227,0 – 250,8] / 238,0 [223,5 – 261,3] | 0,950 [0,905 – 0,981] / 0,918 [0,848 – 0,984] |
| Rune | 1 843 [1 822 – 1 859] / 1 864 [1 824 – 1 902] | 87,00 [86,67 – 89,88] / 89,67 [88,21 – 90,58] | 7,58 [7,42 – 7,67] / 7,67 [7,58 – 7,88] | 1 937 [1 916 – 1 958] / 1 958 [1 920 – 2 000] | 1 816 [1 770 – 1 921] / 1 844 [1 703 – 1 925] | 7,26 [6,99 – 7,54] / 7,29 [6,43 – 7,50] |
| Mimas | fusionnée | 666,0 [655,0 – 681,9] / 683,3 [665,2 – 697,4] | 2,29 [2,21 – 2,33] / 2,38 [2,33 – 2,46] | 668,4 [657,3 – 684,2] / 685,6 [667,7 – 699,5] | 631,7 [607,0 – 682,4] / 657,9 [607,0 – 686,1] | 2,53 [2,48 – 2,63] / 2,51 [2,29 – 2,64] |
| Lua | 53,92 [52,96 – 55,67] / 55,75 [52,62 – 59,62] | 11,83 [11,38 – 12,33] / 12,67 [11,96 – 13,75] | 0,666 [0,583 – 0,708] / 0,625 [0,542 – 0,708] | 66,83 [64,96 – 69,12] / 67,96 [65,12 – 75,17] | 64,25 [63,07 – 66,56] / 62,62 [61,40 – 72,76] | 0,255 [0,245 – 0,262] / 0,254 [0,222 – 0,261] |

### Entier · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,334 [0,333 – 0,375] / 0,334 [0,333 – 0,375] | 1,42 [1,33 – 1,46] / 1,33 [1,29 – 1,42] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,005 [0,005 – 0,005] / 0,005 [0,005 – 0,005] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 273,8 [264,7 – 283,3] / 285,0 [275,3 – 301,5] | 16,54 [16,25 – 16,75] / 16,62 [16,38 – 17,04] | 290,5 [279,9 – 300,0] / 301,7 [291,8 – 318,3] | 205,8 [198,7 – 211,7] / 225,8 [218,3 – 235,5] | 1,042 [1,005 – 1,074] / 1,11 [1,071 – 1,14] |
| Rustic VM | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 270,2 [261,5 – 280,7] / 272,6 [264,6 – 289,0] | 4,42 [4,29 – 4,58] / 4,33 [4,25 – 4,46] | 274,6 [265,7 – 285,0] / 277,0 [269,0 – 293,4] | 198,2 [186,9 – 210,8] / 203,9 [197,3 – 219,5] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 190,5 [189,4 – 201,7] / 194,3 [190,9 – 208,4] | 47,75 [47,08 – 51,62] / 48,38 [47,50 – 51,79] | 29,29 [28,83 – 29,96] / 29,46 [29,04 – 30,88] | 267,5 [265,3 – 284,7] / 272,5 [267,7 – 291,8] | 192,9 [188,1 – 201,7] / 206,0 [199,6 – 213,8] | 0,981 [0,954 – 1,017]† / 0,995 [0,965 – 1,033]† |
| Rune | 1 830 [1 803 – 1 851] / 1 851 [1 813 – 1 878] | 113,5 [111,6 – 115,2] / 114,0 [112,1 – 115,8] | 13,92 [13,79 – 14,38] / 14,21 [13,92 – 14,75] | 1 959 [1 929 – 1 984] / 1 978 [1 938 – 2 010] | 1 391 [1 381 – 1 424] / 1 496 [1 444 – 1 556] | 7,13 [6,85 – 7,23] / 7,10 [6,91 – 7,30] |
| Mimas | fusionnée | 713,8 [704,8 – 730,5] / 718,3 [708,2 – 730,2] | 3,88 [3,83 – 3,96] / 3,88 [3,79 – 4,08] | 717,5 [708,5 – 734,6] / 722,2 [711,9 – 734,4] | 511,3 [500,0 – 530,1] / 549,3 [533,1 – 559,0] | 2,58 [2,56 – 2,68] / 2,60 [2,55 – 2,72] |
| Lua | 53,83 [52,29 – 55,58] / 55,67 [52,79 – 56,50] | 15,25 [14,83 – 15,92] / 15,38 [14,92 – 15,88] | 1,75 [1,67 – 1,83] / 1,75 [1,71 – 1,92] | 71,42 [69,17 – 73,12] / 72,79 [69,92 – 74,21] | 50,52 [48,27 – 52,79] / 54,61 [52,22 – 56,02] | 0,258 [0,245 – 0,264] / 0,256 [0,251 – 0,265] |

### Physique f64 · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,292 [0,250 – 0,292] / 0,292 [0,250 – 0,292] | 1,29 [1,21 – 1,42] / 1,33 [1,21 – 1,38] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,005 [0,004 – 0,005] / 0,004 [0,004 – 0,005] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,041 [0,000 – 0,042] | 284,5 [280,4 – 302,2] / 286,6 [270,8 – 312,4] | 15,12 [14,83 – 15,67] / 15,62 [15,29 – 16,17] | 300,1 [294,9 – 318,3] / 302,5 [286,6 – 327,8] | 235,9 [219,6 – 250,6] / 227,2 [211,1 – 271,4] | 1,044 [1,006 – 1,097] / 1,070 [0,972 – 1,14]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,041 [0,041 – 0,042] | 283,3 [269,1 – 303,3] / 283,3 [270,3 – 296,6] | 4,04 [3,88 – 4,17] / 4,00 [3,88 – 4,21] | 287,5 [273,2 – 307,5] / 287,3 [275,2 – 300,6] | 217,2 [205,0 – 237,9] / 225,0 [212,3 – 232,2] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 199,8 [194,3 – 207,2] / 205,4 [191,2 – 211,5] | 54,54 [52,17 – 56,79] / 54,83 [52,00 – 59,54] | 27,29 [26,96 – 28,83] / 28,25 [27,12 – 29,04] | 279,3 [273,8 – 292,8] / 292,8 [272,1 – 299,2] | 226,4 [204,8 – 232,1] / 220,1 [211,7 – 228,2] | 0,966 [0,908 – 1,043]† / 0,985 [0,905 – 1,037]† |
| Rune | 1 839 [1 820 – 1 867] / 1 836 [1 825 – 1 857] | 119,6 [116,8 – 121,7] / 120,8 [119,7 – 123,5] | 13,08 [12,83 – 13,42] / 12,83 [12,58 – 13,08] | 1 974 [1 961 – 2 000] / 1 970 [1 962 – 1 998] | 1 545 [1 453 – 1 628] / 1 504 [1 417 – 1 623] | 6,89 [6,47 – 7,09] / 6,95 [6,69 – 7,11] |
| Mimas | fusionnée | 736,2 [722,4 – 754,9] / 726,5 [716,0 – 732,9] | 3,83 [3,62 – 4,17] / 3,88 [3,67 – 4,29] | 740,2 [726,1 – 759,3] / 730,3 [719,7 – 736,9] | 580,6 [554,8 – 607,4] / 552,4 [533,3 – 586,5] | 2,59 [2,39 – 2,68] / 2,58 [2,42 – 2,64] |
| Lua | 53,67 [52,79 – 55,92] / 57,71 [55,08 – 59,83] | 17,88 [17,42 – 18,71] / 19,38 [17,54 – 21,08] | 1,71 [1,62 – 1,79] / 1,79 [1,71 – 1,92] | 73,00 [72,29 – 75,79] / 77,92 [74,25 – 83,92] | 56,82 [54,64 – 60,28] / 61,47 [57,75 – 64,38] | 0,256 [0,236 – 0,267] / 0,268 [0,249 – 0,282] |

### Décisions · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,042 [0,041 – 0,083] / 0,083 [0,042 – 0,084] | 0,209 [0,208 – 0,250] / 0,250 [0,208 – 0,292] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,001 [0,001 – 0,001] / 0,001 [0,001 – 0,001] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,000 – 0,042] | 284,4 [280,0 – 301,4] / 289,5 [281,8 – 300,2] | 3,21 [3,12 – 3,42] / 3,42 [3,21 – 3,58] | 289,5 [283,2 – 304,5] / 293,0 [285,2 – 303,6] | 1 324 [1 200 – 1 396] / 1 307 [1 100 – 1 433] | 1,039 [0,997 – 1,059]† / 0,984 [0,930 – 1,077]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,041 [0,041 – 0,042] | 277,1 [267,3 – 293,8] / 285,0 [271,4 – 303,1] | 1,08 [1,00 – 1,17] / 1,12 [1,08 – 1,25] | 278,1 [268,4 – 295,1] / 286,0 [272,5 – 304,5] | 1 250 [1 166 – 1 324] / 1 296 [1 080 – 1 372] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 193,3 [189,7 – 202,9] / 203,8 [193,6 – 213,3] | 49,38 [48,33 – 52,33] / 49,08 [48,29 – 53,88] | 10,71 [10,46 – 10,92] / 10,92 [10,46 – 12,21] | 253,7 [248,9 – 269,3] / 264,5 [252,9 – 277,6] | 1 202 [1 007 – 1 232] / 1 185 [973,9 – 1 249] | 0,919 [0,870 – 0,951] / 0,928 [0,857 – 0,960] |
| Rune | 1 830 [1 806 – 1 861] / 1 827 [1 815 – 1 843] | 113,2 [112,2 – 115,4] / 113,2 [111,0 – 115,2] | 8,29 [8,04 – 8,46] / 8,21 [8,04 – 8,38] | 1 950 [1 929 – 1 984] / 1 954 [1 937 – 1 965] | 9 215 [7 736 – 9 418] / 8 115 [7 678 – 9 412] | 6,94 [6,63 – 7,32] / 6,86 [6,45 – 7,11] |
| Mimas | fusionnée | 724,0 [713,3 – 741,8] / 732,2 [724,3 – 744,6] | 3,17 [3,12 – 3,38] / 3,29 [3,17 – 3,58] | 727,1 [716,6 – 745,0] / 735,5 [727,8 – 748,2] | 3 393 [2 910 – 3 483] / 3 174 [2 864 – 3 519] | 2,61 [2,51 – 2,68] / 2,54 [2,43 – 2,72] |
| Lua | 53,71 [52,54 – 56,33] / 55,79 [53,58 – 58,29] | 15,25 [14,62 – 15,96] / 16,08 [15,29 – 16,67] | 0,792 [0,708 – 0,875] / 0,833 [0,750 – 0,916] | 69,71 [67,92 – 73,71] / 72,79 [69,54 – 76,54] | 326,5 [289,8 – 333,5] / 315,6 [276,0 – 367,2] | 0,246 [0,242 – 0,257] / 0,252 [0,238 – 0,271] |

### Un appel hôte · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,083 [0,083 – 0,084] / 0,083 [0,042 – 0,084] | 1,08 [1,04 – 1,12] / 1,04 [1,04 – 1,08] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,004 – 0,004] |
| Rustic AST | 0,042 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 283,0 [278,3 – 290,9] / 295,2 [281,4 – 303,8] | 2,00 [1,83 – 2,08] / 2,04 [1,88 – 2,12] | 285,0 [280,4 – 292,8] / 297,2 [283,5 – 305,9] | 270,1 [256,5 – 283,6] / 266,9 [261,1 – 293,5] | 1,066 [1,025 – 1,11] / 1,049 [1,029 – 1,13] |
| Rustic VM | 0,041 [0,041 – 0,042] / 0,041 [0,041 – 0,042] | 270,7 [257,1 – 284,2] / 280,4 [260,5 – 285,8] | 0,916 [0,834 – 1,08] / 0,834 [0,750 – 1,00] | 271,6 [257,8 – 285,3] / 281,2 [261,0 – 286,8] | 257,8 [238,1 – 267,5] / 268,1 [250,0 – 277,3] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 199,6 [192,0 – 207,4] / 208,4 [195,5 – 213,6] | 37,79 [36,50 – 41,62] / 39,38 [37,25 – 42,62] | 9,50 [8,92 – 10,33] / 9,67 [9,29 – 10,67] | 247,6 [237,9 – 260,4] / 255,0 [243,4 – 266,2] | 221,1 [212,6 – 243,5] / 237,9 [230,2 – 252,6] | 0,926 [0,875 – 0,967] / 0,936 [0,885 – 0,954] |
| Rune | 1 830 [1 808 – 1 869] / 1 844 [1 817 – 1 863] | 90,38 [88,71 – 91,17] / 90,00 [88,71 – 90,71] | 7,62 [7,58 – 7,92] / 7,71 [7,50 – 8,17] | 1 928 [1 907 – 1 967] / 1 942 [1 915 – 1 960] | 1 828 [1 749 – 1 850] / 1 851 [1 788 – 1 874] | 7,14 [6,93 – 7,36] / 6,94 [6,71 – 7,31] |
| Mimas | fusionnée | 680,2 [665,3 – 688,3] / 680,5 [666,2 – 713,8] | 2,54 [2,46 – 2,75] / 2,58 [2,50 – 2,71] | 682,6 [667,8 – 691,0] / 683,0 [668,7 – 716,5] | 646,2 [614,4 – 662,2] / 642,3 [623,7 – 682,0] | 2,55 [2,42 – 2,59] / 2,51 [2,37 – 2,65] |
| Lua | 54,33 [53,33 – 56,21] / 56,00 [53,21 – 58,17] | 12,17 [11,79 – 12,42] / 12,62 [11,79 – 13,25] | 1,29 [1,17 – 1,38] / 1,33 [1,21 – 1,46] | 68,38 [66,67 – 69,92] / 69,54 [66,62 – 73,12] | 61,94 [60,02 – 67,98] / 65,58 [62,40 – 67,66] | 0,256 [0,241 – 0,264] / 0,251 [0,245 – 0,265] |

### Neuf appels hôtes · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,125 – 0,208] | 1,17 [1,08 – 1,21] / 1,17 [1,08 – 1,21] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,004 – 0,004] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 281,9 [269,0 – 308,9] / 304,0 [284,0 – 313,9] | 4,33 [4,17 – 4,75] / 4,58 [4,21 – 4,75] | 286,5 [273,3 – 314,0] / 308,7 [287,9 – 318,7] | 252,0 [228,8 – 268,5] / 267,6 [250,8 – 277,9] | 1,031 [0,990 – 1,071]† / 1,056 [1,015 – 1,11] |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 274,6 [270,8 – 288,4] / 284,1 [273,5 – 297,6] | 1,62 [1,50 – 1,71] / 1,62 [1,54 – 1,71] | 276,3 [272,5 – 290,0] / 285,8 [275,2 – 299,1] | 248,7 [229,1 – 261,5] / 246,3 [234,3 – 259,6] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 194,3 [191,8 – 201,7] / 198,6 [194,6 – 215,2] | 45,79 [45,12 – 49,08] / 48,88 [45,67 – 50,92] | 15,83 [15,54 – 16,46] / 16,33 [15,58 – 17,79] | 256,0 [253,1 – 269,6] / 262,4 [254,6 – 282,8] | 231,2 [209,5 – 243,7] / 242,7 [225,1 – 244,6] | 0,928 [0,900 – 0,945] / 0,943 [0,898 – 0,967] |
| Rune | 1 831 [1 818 – 1 862] / 1 862 [1 811 – 1 878] | 116,9 [115,1 – 118,5] / 117,6 [115,7 – 122,9] | 10,08 [9,88 – 10,29] / 10,50 [9,96 – 10,79] | 1 961 [1 945 – 1 990] / 1 991 [1 947 – 2 004] | 1 740 [1 610 – 1 795] / 1 720 [1 671 – 1 771] | 7,04 [6,76 – 7,21] / 6,93 [6,77 – 7,30] |
| Mimas | fusionnée | 714,5 [705,5 – 728,0] / 735,0 [709,3 – 761,6] | 3,29 [3,21 – 3,42] / 3,38 [3,17 – 3,54] | 717,8 [709,0 – 731,3] / 738,4 [712,5 – 765,5] | 620,9 [598,4 – 672,7] / 636,8 [620,3 – 675,0] | 2,62 [2,46 – 2,64] / 2,57 [2,49 – 2,60] |
| Lua | 54,04 [52,92 – 57,38] / 56,67 [53,46 – 59,29] | 13,96 [13,62 – 14,96] / 14,54 [13,33 – 15,04] | 1,79 [1,62 – 1,96] / 1,79 [1,62 – 1,88] | 69,71 [68,12 – 75,62] / 73,42 [69,04 – 76,50] | 64,86 [59,63 – 67,44] / 64,62 [58,80 – 66,43] | 0,254 [0,246 – 0,260] / 0,254 [0,243 – 0,269] |

### Télémétrie 32 chargée · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,167 [0,167 – 0,209] / 0,208 [0,208 – 0,209] | 1,21 [1,04 – 1,29] / 1,21 [1,17 – 1,29] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,005] / 0,004 [0,004 – 0,004] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 288,5 [282,1 – 315,1] / 295,1 [273,1 – 310,9] | 9,79 [9,50 – 10,08] / 9,92 [9,54 – 10,17] | 298,1 [291,7 – 324,9] / 305,5 [282,8 – 321,1] | 267,6 [240,1 – 286,1] / 255,5 [227,3 – 269,5] | 1,074 [1,002 – 1,097] / 1,032 [0,940 – 1,084]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 282,3 [274,2 – 297,9] / 299,5 [285,0 – 315,5] | 3,25 [3,12 – 3,46] / 3,46 [3,25 – 3,54] | 285,6 [277,5 – 301,2] / 303,0 [288,5 – 319,2] | 243,0 [219,1 – 267,5] / 253,0 [235,0 – 259,9] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 195,3 [191,3 – 207,9] / 202,2 [193,0 – 209,2] | 60,96 [60,46 – 66,12] / 65,92 [61,50 – 69,04] | 18,88 [18,54 – 20,00] / 19,21 [18,25 – 20,54] | 274,6 [270,5 – 294,6] / 287,3 [271,5 – 296,8] | 238,4 [215,7 – 260,0] / 234,6 [222,4 – 248,5] | 0,967 [0,929 – 1,030]† / 0,955 [0,920 – 0,973] |
| Rune | 1 825 [1 816 – 1 881] / 1 858 [1 824 – 1 897] | 156,5 [153,4 – 163,3] / 159,8 [154,5 – 165,5] | 12,62 [12,33 – 12,92] / 12,62 [12,33 – 13,21] | 1 994 [1 987 – 2 048] / 2 025 [1 992 – 2 067] | 1 700 [1 583 – 1 900] / 1 685 [1 581 – 1 750] | 7,04 [6,72 – 7,35] / 6,73 [6,60 – 6,84] |
| Mimas | fusionnée | 764,2 [758,3 – 792,2] / 803,8 [785,0 – 824,2] | 4,33 [4,25 – 4,42] / 4,71 [4,25 – 4,92] | 768,6 [762,7 – 796,3] / 808,5 [789,2 – 829,3] | 645,4 [610,5 – 715,9] / 671,6 [626,6 – 702,0] | 2,66 [2,60 – 2,73] / 2,66 [2,57 – 2,76] |
| Lua | 54,79 [52,88 – 56,25] / 56,17 [54,83 – 57,00] | 19,67 [19,38 – 20,29] / 20,67 [19,25 – 22,54] | 1,38 [1,33 – 1,50] / 1,42 [1,33 – 1,71] | 75,83 [73,88 – 78,21] / 78,38 [75,08 – 81,62] | 64,53 [57,86 – 70,86] / 65,84 [61,47 – 67,84] | 0,264 [0,251 – 0,284] / 0,256 [0,251 – 0,269] |

### Télémétrie 256 chargée · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,291 [0,208 – 0,375] / 0,250 [0,209 – 0,333] | 2,12 [1,96 – 2,38] / 2,04 [1,92 – 2,21] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,007 [0,006 – 0,008] / 0,006 [0,006 – 0,007] |
| Rustic AST | 0,042 [0,042 – 0,042] / 0,041 [0,000 – 0,042] | 297,5 [285,1 – 307,1] / 303,1 [284,8 – 333,3] | 44,88 [44,38 – 45,67] / 45,50 [44,62 – 46,21] | 341,9 [330,8 – 351,8] / 349,1 [331,2 – 377,8] | 159,0 [146,2 – 174,9] / 169,1 [158,1 – 179,8] | 1,091 [1,064 – 1,15] / 1,087 [1,026 – 1,17] |
| Rustic VM | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 294,2 [286,0 – 307,6] / 309,4 [297,0 – 323,4] | 13,50 [13,21 – 13,92] / 13,83 [13,50 – 14,17] | 308,5 [299,5 – 321,2] / 323,9 [311,3 – 337,2] | 143,9 [133,0 – 157,4] / 160,2 [149,2 – 168,6] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 194,1 [190,7 – 204,3] / 198,8 [193,5 – 212,0] | 82,58 [81,33 – 86,42] / 84,92 [82,67 – 90,79] | 61,25 [60,25 – 63,46] / 61,58 [60,88 – 63,38] | 337,8 [333,1 – 361,0] / 345,1 [337,9 – 366,9] | 156,5 [147,4 – 170,7] / 172,4 [164,4 – 180,0] | 1,097 [1,070 – 1,18] / 1,080 [1,043 – 1,11] |
| Rune | 1 834 [1 815 – 1 881] / 1 864 [1 851 – 1 921] | 234,8 [231,5 – 240,6] / 241,5 [232,7 – 246,8] | 24,21 [24,04 – 24,96] / 24,29 [23,92 – 25,33] | 2 097 [2 073 – 2 140] / 2 128 [2 109 – 2 194] | 1 002 [896,1 – 1 074] / 1 049 [985,7 – 1 109] | 6,80 [6,48 – 6,99] / 6,69 [6,35 – 6,78] |
| Mimas | fusionnée | 863,8 [847,7 – 876,0] / 873,0 [857,2 – 889,4] | 9,04 [8,67 – 9,58] / 9,04 [8,38 – 9,58] | 872,9 [856,5 – 885,0] / 882,0 [867,4 – 897,7] | 416,2 [367,0 – 442,1] / 431,5 [422,3 – 462,9] | 2,81 [2,77 – 2,91] / 2,74 [2,65 – 2,78] |
| Lua | 55,17 [53,29 – 56,54] / 55,42 [53,17 – 59,46] | 29,25 [28,54 – 30,46] / 28,83 [28,54 – 32,08] | 2,54 [2,46 – 2,75] / 2,67 [2,46 – 2,88] | 87,29 [85,00 – 89,50] / 86,88 [84,25 – 94,92] | 41,88 [36,75 – 43,56] / 42,58 [39,73 – 43,95] | 0,280 [0,275 – 0,294] / 0,272 [0,257 – 0,278] |

### Télémétrie 32 transférée · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,916 [0,875 – 0,917] / 0,958 [0,917 – 1,00] | 2,04 [1,88 – 2,12] / 2,08 [1,96 – 2,25] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,007 [0,007 – 0,007] / 0,007 [0,007 – 0,008] |
| Rustic AST | 0,042 [0,041 – 0,125] / 0,041 [0,000 – 0,042] | 282,2 [268,4 – 298,2] / 287,5 [276,2 – 309,8] | 9,71 [9,54 – 10,21] / 9,50 [9,33 – 9,96] | 293,1 [278,2 – 308,6] / 297,1 [285,2 – 320,1] | 144,4 [136,3 – 152,5] / 146,7 [138,5 – 150,4] | 1,014 [0,996 – 1,098]† / 1,058 [1,006 – 1,11] |
| Rustic VM | 0,042 [0,000 – 0,083] / 0,042 [0,041 – 0,042] | 274,6 [269,0 – 292,9] / 280,2 [267,0 – 294,7] | 3,33 [3,21 – 3,46] / 3,38 [3,21 – 3,54] | 278,3 [272,2 – 296,7] / 283,5 [270,5 – 298,2] | 140,0 [135,3 – 143,4] / 135,7 [131,6 – 148,6] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 197,2 [188,0 – 202,1] / 202,3 [192,6 – 210,3] | 51,04 [50,21 – 52,54] / 54,42 [50,83 – 57,29] | 20,58 [20,33 – 21,25] / 21,58 [20,79 – 22,92] | 271,2 [259,5 – 276,3] / 281,9 [264,0 – 291,7] | 130,0 [124,6 – 138,5] / 137,3 [129,8 – 141,8] | 0,954 [0,912 – 0,989] / 0,980 [0,946 – 1,018]† |
| Rune | 1 839 [1 825 – 1 863] / 1 834 [1 811 – 1 875] | 126,3 [123,5 – 132,6] / 126,0 [123,4 – 128,2] | 15,42 [15,00 – 17,00] / 15,33 [15,17 – 15,88] | 1 987 [1 970 – 2 008] / 1 971 [1 954 – 2 011] | 978,6 [957,2 – 1 023] / 960,0 [927,7 – 1 016] | 7,14 [6,94 – 7,27] / 7,06 [6,69 – 7,34] |
| Mimas | fusionnée | 744,3 [734,6 – 755,5] / 754,0 [735,5 – 766,1] | 4,38 [4,17 – 4,71] / 4,21 [4,12 – 4,33] | 748,6 [738,9 – 759,6] / 758,2 [739,8 – 770,2] | 365,6 [358,4 – 403,0] / 367,1 [353,2 – 387,0] | 2,70 [2,59 – 2,77] / 2,72 [2,58 – 2,80] |
| Lua | 55,33 [52,21 – 56,62] / 55,17 [53,46 – 56,92] | 17,04 [16,58 – 17,92] / 17,96 [17,04 – 18,46] | 1,83 [1,71 – 2,04] / 1,96 [1,79 – 2,04] | 73,92 [71,29 – 76,04] / 75,42 [72,33 – 78,04] | 37,05 [33,82 – 38,44] / 37,41 [33,21 – 38,02] | 0,261 [0,250 – 0,271] / 0,261 [0,250 – 0,285] |

### Télémétrie 256 transférée · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,084 [0,083 – 0,125] / 0,125 [0,083 – 0,125] | 1,25 [1,21 – 1,33] / 1,25 [1,21 – 1,38] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,005] / 0,004 [0,004 – 0,005] |
| Rustic AST | 0,042 [0,041 – 0,083] / 0,042 [0,041 – 0,042] | 282,5 [272,5 – 295,3] / 281,1 [266,0 – 294,4] | 45,08 [44,17 – 45,42] / 45,12 [44,54 – 45,88] | 328,1 [315,9 – 340,1] / 325,0 [310,4 – 340,1] | 253,9 [241,7 – 272,6] / 256,9 [239,8 – 274,2] | 1,17 [1,13 – 1,20] / 1,15 [1,087 – 1,21] |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 264,6 [260,2 – 271,2] / 267,3 [255,2 – 285,7] | 13,50 [13,25 – 13,67] / 13,42 [13,17 – 13,67] | 277,7 [273,6 – 284,8] / 281,6 [268,6 – 299,1] | 223,9 [215,4 – 226,8] / 222,4 [216,1 – 236,1] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 193,0 [189,7 – 201,9] / 191,8 [187,3 – 201,7] | 51,50 [50,58 – 53,21] / 50,96 [50,21 – 52,25] | 63,75 [63,21 – 65,88] / 64,17 [63,38 – 66,21] | 307,2 [304,5 – 322,2] / 305,3 [302,0 – 320,2] | 249,0 [231,7 – 258,3] / 250,2 [240,1 – 256,1] | 1,13 [1,11 – 1,13] / 1,10 [1,075 – 1,14] |
| Rune | 1 796 [1 782 – 1 804] / 1 811 [1 773 – 1 836] | 124,8 [123,0 – 126,2] / 123,4 [122,5 – 125,6] | 25,71 [25,50 – 26,21] / 25,75 [25,50 – 25,88] | 1 946 [1 925 – 1 959] / 1 958 [1 924 – 1 986] | 1 563 [1 497 – 1 589] / 1 562 [1 443 – 1 642] | 6,99 [6,83 – 7,09] / 7,10 [6,81 – 7,37] |
| Mimas | fusionnée | 732,8 [726,1 – 763,5] / 765,8 [749,0 – 784,8] | 8,38 [8,04 – 8,67] / 8,38 [8,04 – 8,71] | 741,1 [734,1 – 772,2] / 774,5 [757,4 – 792,1] | 601,6 [569,1 – 617,8] / 616,8 [584,6 – 643,4] | 2,68 [2,63 – 2,75] / 2,78 [2,64 – 2,86] |
| Lua | 53,58 [52,96 – 55,58] / 56,08 [53,46 – 59,71] | 17,21 [16,33 – 19,12] / 17,38 [16,83 – 18,54] | 3,71 [3,58 – 3,79] / 3,79 [3,67 – 3,88] | 74,62 [73,54 – 77,08] / 77,67 [74,46 – 81,75] | 61,68 [57,35 – 63,02] / 61,56 [58,09 – 63,64] | 0,270 [0,264 – 0,281] / 0,273 [0,259 – 0,277] |

### HVAC par tick · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,292 [0,209 – 0,292] / 0,250 [0,250 – 0,333] | 0,417 [0,375 – 0,459] / 0,333 [0,292 – 0,458] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,001 [0,001 – 0,001] / 0,001 [0,001 – 0,001] |
| Rustic AST | 0,041 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 307,4 [301,2 – 323,3] / 307,0 [295,4 – 318,0] | 4,75 [4,62 – 5,00] / 4,71 [4,42 – 4,92] | 312,2 [304,7 – 328,7] / 311,2 [300,2 – 323,1] | 775,1 [717,6 – 831,5] / 880,8 [715,7 – 1 027] | 0,947 [0,886 – 1,004]† / 0,955 [0,939 – 1,002]† |
| Rustic VM | 0,041 [0,000 – 0,042] / 0,041 [0,041 – 0,042] | 326,5 [315,0 – 352,3] / 322,0 [312,4 – 340,6] | 2,50 [2,29 – 2,58] / 2,62 [2,46 – 2,79] | 328,8 [317,3 – 354,7] / 324,3 [315,0 – 343,5] | 825,7 [744,1 – 879,8] / 927,1 [830,9 – 1 074] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 191,4 [189,9 – 204,1] / 197,8 [190,5 – 206,5] | 120,8 [119,7 – 126,3] / 123,7 [120,2 – 127,4] | 16,67 [16,08 – 17,00] / 16,71 [16,12 – 18,00] | 328,8 [325,8 – 349,1] / 336,8 [328,6 – 350,8] | 785,8 [731,4 – 877,1] / 988,5 [772,9 – 1 121] | 1,009 [0,947 – 1,063]† / 1,020 [0,997 – 1,052]† |
| Rune | 1 815 [1 804 – 1 833] / 1 840 [1 816 – 1 879] | 310,1 [304,6 – 314,5] / 309,9 [302,8 – 315,7] | 12,58 [12,17 – 12,96] / 12,58 [12,29 – 12,96] | 2 143 [2 128 – 2 157] / 2 179 [2 133 – 2 204] | 5 139 [4 580 – 5 799] / 6 525 [5 064 – 7 252] | 6,47 [6,12 – 6,78] / 6,61 [6,40 – 6,88] |
| Mimas | fusionnée | 1 214 [1 196 – 1 268] / 1 223 [1 195 – 1 245] | 6,54 [6,42 – 6,83] / 6,50 [6,25 – 6,67] | 1 221 [1 202 – 1 274] / 1 229 [1 201 – 1 251] | 2 927 [2 619 – 3 409] / 3 544 [2 956 – 4 009] | 3,74 [3,60 – 3,84] / 3,79 [3,59 – 3,91] |
| Lua | 54,33 [53,42 – 57,62] / 56,04 [53,75 – 56,71] | 50,58 [49,00 – 52,12] / 50,29 [48,62 – 51,46] | 2,83 [2,79 – 2,96] / 3,00 [2,88 – 3,46] | 109,8 [105,7 – 111,2] / 108,8 [106,5 – 111,0] | 266,6 [237,9 – 295,3] / 322,2 [254,3 – 348,7] | 0,325 [0,316 – 0,338] / 0,329 [0,318 – 0,343] |

### HVAC, parcours complet · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 0,166 [0,125 – 0,167] / 0,084 [0,083 – 0,166] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,001 [0,000 – 0,001] / 0,000 [0,000 – 0,000] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,041 [0,000 – 0,042] | 313,0 [305,5 – 324,7] / 319,7 [305,9 – 337,5] | 2,08 [1,96 – 2,25] / 2,00 [1,88 – 2,29] | 315,2 [307,2 – 326,9] / 321,6 [307,6 – 340,1] | 1 899 [1 821 – 2 579] / 3 706 [2 037 – 4 031] | 1,037 [1,007 – 1,064] / 1,026 [0,952 – 1,063]† |
| Rustic VM | 0,041 [0,000 – 0,042] / 0,000 [0,000 – 0,041] | 305,8 [298,8 – 309,7] / 320,2 [300,9 – 336,9] | 0,833 [0,709 – 0,875] / 0,833 [0,750 – 0,916] | 306,6 [299,7 – 310,7] / 321,2 [301,6 – 337,9] | 1 860 [1 748 – 2 485] / 3 500 [2 229 – 3 901] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 193,5 [189,8 – 202,4] / 195,2 [192,2 – 199,0] | 121,7 [119,5 – 125,7] / 123,8 [120,9 – 126,0] | 6,04 [5,96 – 6,25] / 6,12 [5,96 – 6,33] | 321,5 [316,0 – 329,4] / 326,1 [317,5 – 330,5] | 1 999 [1 896 – 2 586] / 3 795 [1 997 – 3 969] | 1,065 [1,037 – 1,080] / 1,027 [0,988 – 1,070]† |
| Rune | 1 829 [1 815 – 1 871] / 1 834 [1 814 – 1 856] | 305,7 [302,7 – 311,0] / 306,2 [303,5 – 312,5] | 7,46 [7,29 – 7,54] / 7,38 [7,25 – 7,46] | 2 146 [2 124 – 2 194] / 2 149 [2 124 – 2 169] | 13 196 [12 675 – 17 001] / 24 978 [13 184 – 25 620] | 7,03 [6,89 – 7,14] / 6,75 [6,42 – 6,98] |
| Mimas | fusionnée | 1 214 [1 195 – 1 235] / 1 214 [1 204 – 1 250] | 3,62 [3,54 – 3,75] / 3,62 [3,50 – 3,71] | 1 218 [1 199 – 1 239] / 1 218 [1 207 – 1 254] | 7 461 [7 143 – 9 670] / 13 965 [7 932 – 14 653] | 3,99 [3,90 – 4,11] / 3,92 [3,70 – 4,01] |
| Lua | 54,79 [53,50 – 57,88] / 56,25 [54,17 – 58,21] | 49,92 [48,88 – 51,58] / 50,12 [48,83 – 51,50] | 0,417 [0,334 – 0,459] / 0,375 [0,333 – 0,458] | 106,3 [103,5 – 108,1] / 107,6 [103,4 – 110,7] | 643,0 [618,5 – 862,0] / 1 184 [662,9 – 1 294] | 0,344 [0,336 – 0,355] / 0,332 [0,326 – 0,355] |

### Succès [20, 22] · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,084 [0,083 – 0,125] / 0,125 [0,125 – 0,125] | 1,08 [1,04 – 1,17] / 1,12 [1,04 – 1,17] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,003 – 0,004] |
| Rustic AST | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 300,7 [289,5 – 310,9] / 304,3 [289,2 – 326,9] | 5,12 [4,58 – 5,46] / 5,29 [4,92 – 5,54] | 305,0 [293,7 – 316,4] / 309,5 [294,5 – 333,0] | 276,6 [263,8 – 288,5] / 273,2 [266,6 – 298,9] | 1,038 [1,019 – 1,12] / 1,035 [0,943 – 1,099]† |
| Rustic VM | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 287,4 [276,0 – 303,2] / 298,2 [287,1 – 310,7] | 2,29 [2,21 – 2,42] / 2,29 [2,25 – 2,50] | 289,6 [278,5 – 305,4] / 300,5 [289,4 – 313,2] | 268,0 [261,7 – 277,2] / 275,3 [255,5 – 298,1] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 195,5 [192,2 – 205,6] / 195,8 [190,8 – 207,2] | 80,04 [79,08 – 84,33] / 81,17 [80,46 – 86,08] | 20,83 [20,46 – 21,33] / 21,29 [20,50 – 22,04] | 297,2 [291,6 – 304,0] / 298,1 [290,4 – 315,3] | 277,2 [264,2 – 286,9] / 268,0 [255,5 – 288,9] | 1,027 [1,004 – 1,044] / 0,974 [0,955 – 1,021]† |
| Rune | 1 838 [1 825 – 1 860] / 1 839 [1 820 – 1 865] | 202,1 [197,2 – 204,6] / 200,3 [197,2 – 207,8] | 16,21 [15,96 – 16,58] / 15,83 [15,46 – 16,50] | 2 051 [2 042 – 2 089] / 2 056 [2 038 – 2 091] | 1 910 [1 820 – 1 966] / 1 854 [1 762 – 1 906] | 7,09 [6,72 – 7,36] / 6,74 [6,58 – 7,20] |
| Mimas | fusionnée | 971,8 [964,8 – 1 009] / 981,9 [974,7 – 1 004] | 5,38 [5,17 – 5,62] / 5,54 [5,25 – 6,00] | 977,4 [970,0 – 1 015] / 987,4 [980,3 – 1 010] | 914,2 [866,7 – 938,0] / 897,5 [844,5 – 929,7] | 3,36 [3,30 – 3,42] / 3,28 [3,20 – 3,36] |
| Lua | 52,71 [52,25 – 55,50] / 54,88 [53,04 – 56,79] | 23,96 [23,58 – 24,38] / 24,96 [23,92 – 26,12] | 1,96 [1,92 – 2,08] / 2,12 [2,04 – 2,29] | 78,88 [77,50 – 81,50] / 81,50 [78,96 – 84,88] | 73,62 [68,89 – 75,55] / 73,55 [69,19 – 78,50] | 0,274 [0,262 – 0,280] / 0,271 [0,260 – 0,289] |

### Absence [0] · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,084 [0,083 – 0,125] / 0,083 [0,083 – 0,125] | 1,08 [1,04 – 1,17] / 1,08 [1,04 – 1,12] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,003 [0,003 – 0,004] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 298,8 [284,4 – 317,1] / 303,6 [289,2 – 315,6] | 4,46 [3,75 – 4,58] / 4,50 [4,25 – 4,71] | 303,2 [288,8 – 320,9] / 307,8 [293,5 – 319,8] | 278,3 [251,0 – 293,1] / 280,7 [264,4 – 295,3] | 1,042 [0,980 – 1,052]† / 1,023 [0,938 – 1,071]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 297,0 [284,4 – 305,7] / 303,9 [289,1 – 319,4] | 1,92 [1,83 – 2,04] / 2,00 [1,83 – 2,08] | 298,5 [286,5 – 307,8] / 305,9 [291,3 – 321,7] | 264,5 [256,0 – 277,9] / 286,2 [275,3 – 297,1] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 194,6 [190,2 – 201,2] / 201,2 [194,0 – 206,3] | 80,79 [79,08 – 83,54] / 81,17 [80,17 – 87,83] | 19,12 [18,62 – 20,42] / 19,75 [18,67 – 21,25] | 295,4 [288,2 – 305,2] / 306,5 [294,2 – 311,2] | 272,7 [248,1 – 291,8] / 276,1 [269,6 – 282,6] | 1,001 [0,975 – 1,033]† / 0,971 [0,942 – 1,057]† |
| Rune | 1 852 [1 832 – 1 884] / 1 827 [1 815 – 1 855] | 198,7 [197,1 – 201,7] / 199,3 [197,5 – 204,5] | 15,29 [14,88 – 15,54] / 15,17 [14,83 – 15,67] | 2 065 [2 048 – 2 098] / 2 046 [2 030 – 2 077] | 1 884 [1 755 – 2 005] / 1 871 [1 805 – 1 914] | 6,94 [6,75 – 7,11] / 6,69 [6,51 – 7,03] |
| Mimas | fusionnée | 971,9 [962,0 – 994,0] / 996,3 [966,8 – 1 003] | 4,79 [4,62 – 5,08] / 4,96 [4,62 – 5,33] | 976,8 [967,0 – 999,7] / 1 001 [971,8 – 1 008] | 885,6 [868,3 – 959,4] / 895,2 [883,3 – 937,6] | 3,30 [3,14 – 3,43] / 3,23 [3,11 – 3,44] |
| Lua | 54,92 [52,96 – 55,54] / 55,75 [53,46 – 57,17] | 24,79 [24,08 – 25,12] / 25,04 [24,08 – 26,12] | 1,79 [1,71 – 1,83] / 1,88 [1,79 – 2,08] | 81,25 [79,29 – 82,29] / 82,71 [79,42 – 85,83] | 73,15 [69,69 – 78,97] / 76,02 [72,37 – 79,25] | 0,273 [0,262 – 0,284] / 0,262 [0,259 – 0,288] |

### Premier zéro [0, 0] · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,084 [0,083 – 0,125] / 0,125 [0,083 – 0,125] | 1,04 [1,00 – 1,12] / 1,12 [1,04 – 1,17] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| Rustic AST | 0,042 [0,042 – 0,083] / 0,041 [0,000 – 0,042] | 303,0 [286,8 – 318,2] / 313,1 [306,4 – 322,6] | 5,21 [4,96 – 5,33] / 5,25 [4,88 – 5,71] | 308,2 [291,2 – 323,6] / 318,7 [311,6 – 328,2] | 283,4 [272,2 – 299,0] / 283,3 [274,1 – 305,9] | 0,975 [0,938 – 1,034]† / 1,063 [1,019 – 1,11] |
| Rustic VM | 0,041 [0,000 – 0,042] / 0,042 [0,041 – 0,042] | 305,2 [287,5 – 321,4] / 293,4 [283,5 – 311,8] | 2,33 [2,21 – 2,62] / 2,25 [2,08 – 2,46] | 307,5 [289,5 – 324,2] / 295,0 [285,7 – 314,0] | 274,5 [266,5 – 313,8] / 276,8 [262,6 – 298,2] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 196,9 [191,7 – 207,5] / 202,2 [193,0 – 208,6] | 81,08 [78,17 – 84,71] / 82,17 [79,08 – 85,79] | 20,46 [20,08 – 21,08] / 20,75 [19,83 – 22,08] | 299,1 [289,8 – 310,0] / 303,3 [291,9 – 317,1] | 281,8 [266,8 – 296,7] / 275,1 [272,0 – 293,3] | 0,998 [0,940 – 1,032]† / 1,022 [0,925 – 1,10]† |
| Rune | 1 848 [1 815 – 1 867] / 1 859 [1 825 – 1 878] | 199,1 [196,4 – 204,4] / 198,3 [196,8 – 203,8] | 15,67 [14,96 – 15,83] / 15,38 [15,04 – 15,79] | 2 063 [2 033 – 2 083] / 2 078 [2 035 – 2 092] | 1 983 [1 863 – 2 058] / 1 870 [1 794 – 1 970] | 6,70 [6,45 – 7,12] / 6,98 [6,63 – 7,26] |
| Mimas | fusionnée | 970,9 [956,3 – 992,8] / 993,4 [972,4 – 1 011] | 5,17 [4,96 – 5,33] / 5,46 [5,12 – 5,75] | 975,8 [961,2 – 998,5] / 999,5 [977,4 – 1 017] | 930,4 [887,5 – 979,4] / 911,2 [885,1 – 938,0] | 3,23 [3,04 – 3,32] / 3,34 [3,25 – 3,39] |
| Lua | 53,00 [52,79 – 54,08] / 55,75 [53,00 – 61,79] | 24,25 [23,96 – 25,08] / 25,50 [24,08 – 27,17] | 1,92 [1,71 – 2,04] / 2,04 [1,88 – 2,25] | 78,96 [78,75 – 81,21] / 84,83 [79,21 – 89,42] | 76,65 [73,00 – 78,83] / 78,77 [75,06 – 80,75] | 0,260 [0,256 – 0,275] / 0,279 [0,274 – 0,296] |

### Second zéro [7, 0] · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,084 – 0,125] | 1,08 [1,04 – 1,17] / 1,12 [1,04 – 1,21] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| Rustic AST | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 301,5 [293,6 – 307,4] / 310,2 [281,2 – 327,4] | 5,58 [5,21 – 5,88] / 5,38 [4,83 – 5,58] | 307,2 [299,2 – 313,4] / 314,6 [286,5 – 333,0] | 283,4 [270,9 – 291,4] / 273,9 [252,0 – 295,3] | 1,053 [0,972 – 1,072]† / 0,968 [0,931 – 1,046]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 291,4 [286,0 – 309,7] / 306,2 [291,5 – 325,1] | 2,50 [2,38 – 2,62] / 2,54 [2,33 – 2,71] | 293,7 [288,4 – 312,4] / 308,8 [294,0 – 327,5] | 269,2 [264,0 – 288,5] / 267,1 [253,1 – 286,7] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 195,5 [192,5 – 201,3] / 200,3 [191,4 – 206,2] | 80,08 [78,62 – 81,42] / 80,38 [77,71 – 85,71] | 20,88 [20,42 – 21,50] / 22,08 [20,88 – 22,96] | 295,8 [291,6 – 306,3] / 305,1 [290,8 – 312,8] | 273,1 [260,3 – 285,3] / 261,2 [244,5 – 282,4] | 0,996 [0,982 – 1,025]† / 0,964 [0,919 – 1,039]† |
| Rune | 1 828 [1 815 – 1 839] / 1 847 [1 818 – 1 861] | 199,0 [197,9 – 202,4] / 201,0 [198,7 – 204,0] | 15,96 [15,83 – 16,12] / 15,79 [15,42 – 16,46] | 2 042 [2 029 – 2 054] / 2 071 [2 028 – 2 088] | 1 865 [1 785 – 1 958] / 1 811 [1 713 – 1 916] | 6,95 [6,57 – 7,05] / 6,77 [6,34 – 6,95] |
| Mimas | fusionnée | 978,6 [969,3 – 1 002] / 967,7 [959,1 – 1 009] | 5,29 [5,12 – 5,46] / 5,29 [5,12 – 5,71] | 984,5 [974,6 – 1 008] / 973,0 [964,5 – 1 014] | 901,9 [887,2 – 944,9] / 861,9 [803,3 – 933,8] | 3,36 [3,15 – 3,43] / 3,24 [3,04 – 3,26] |
| Lua | 54,88 [52,42 – 57,04] / 55,42 [52,50 – 57,00] | 24,50 [24,08 – 25,17] / 24,88 [24,29 – 25,50] | 1,96 [1,88 – 2,17] / 2,04 [1,88 – 2,17] | 81,88 [78,92 – 84,17] / 81,92 [79,71 – 85,04] | 72,78 [71,33 – 78,38] / 71,91 [65,93 – 77,00] | 0,278 [0,256 – 0,286] / 0,273 [0,249 – 0,278] |

### Succès variable · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,084 [0,083 – 0,125] / 0,125 [0,083 – 0,125] | 1,12 [1,08 – 1,17] / 1,08 [1,00 – 1,21] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 298,6 [286,4 – 324,2] / 306,8 [290,0 – 319,6] | 5,33 [4,96 – 5,54] / 5,25 [4,92 – 5,54] | 303,2 [292,1 – 329,2] / 312,4 [295,2 – 325,0] | 269,5 [261,4 – 289,7] / 272,4 [265,8 – 318,8] | 1,038 [0,966 – 1,077]† / 1,052 [0,926 – 1,11]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 290,7 [282,6 – 315,5] / 295,2 [285,9 – 316,7] | 2,21 [2,08 – 2,38] / 2,42 [2,21 – 2,42] | 293,6 [284,9 – 317,7] / 297,7 [288,1 – 319,1] | 275,9 [255,0 – 293,0] / 274,9 [251,0 – 295,7] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 198,0 [193,6 – 202,0] / 200,0 [194,5 – 210,4] | 81,42 [79,54 – 85,50] / 81,62 [79,04 – 88,83] | 20,58 [20,04 – 21,42] / 21,04 [20,75 – 23,38] | 299,6 [294,0 – 308,5] / 299,0 [294,4 – 326,5] | 272,2 [259,7 – 284,9] / 282,5 [270,3 – 298,9] | 1,017 [0,932 – 1,050]† / 1,021 [0,987 – 1,059]† |
| Rune | 1 845 [1 823 – 1 865] / 1 845 [1 817 – 1 864] | 201,1 [196,8 – 207,7] / 199,6 [196,4 – 201,5] | 16,17 [15,71 – 16,58] / 16,33 [16,21 – 16,54] | 2 059 [2 040 – 2 103] / 2 060 [2 036 – 2 091] | 1 855 [1 841 – 1 955] / 1 863 [1 745 – 2 008] | 7,00 [6,64 – 7,16] / 6,80 [6,47 – 7,19] |
| Mimas | fusionnée | 976,3 [967,8 – 987,8] / 981,7 [973,4 – 999,8] | 5,33 [5,12 – 5,46] / 5,50 [5,29 – 5,75] | 981,4 [973,2 – 993,2] / 987,9 [979,2 – 1 005] | 880,5 [853,6 – 916,2] / 927,4 [840,1 – 948,1] | 3,32 [3,18 – 3,46] / 3,32 [3,21 – 3,47] |
| Lua | 54,79 [52,75 – 56,92] / 55,62 [54,46 – 58,50] | 25,08 [24,25 – 26,04] / 24,83 [24,12 – 25,46] | 2,17 [2,00 – 2,29] / 2,08 [2,00 – 2,38] | 82,33 [79,96 – 84,50] / 83,67 [80,75 – 85,71] | 74,11 [72,11 – 77,64] / 75,22 [68,12 – 79,49] | 0,276 [0,266 – 0,287] / 0,277 [0,260 – 0,281] |

### Premier zéro, autre valeur variable · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,084 [0,083 – 0,125] | 1,08 [1,00 – 1,17] / 1,12 [1,08 – 1,12] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 298,7 [288,6 – 310,6] / 313,4 [296,3 – 354,1] | 5,17 [5,08 – 5,46] / 5,04 [4,54 – 5,75] | 304,1 [292,7 – 316,2] / 319,2 [301,4 – 359,1] | 281,5 [269,3 – 292,8] / 293,1 [276,6 – 326,4] | 1,024 [0,982 – 1,054]† / 1,013 [0,987 – 1,061]† |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 292,7 [285,5 – 301,1] / 303,4 [296,3 – 335,8] | 2,29 [2,08 – 2,42] / 2,46 [2,21 – 2,58] | 294,8 [287,6 – 303,5] / 305,6 [298,7 – 338,5] | 269,4 [259,8 – 289,2] / 282,2 [262,4 – 302,7] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 194,8 [191,1 – 199,7] / 202,4 [188,9 – 213,5] | 80,42 [79,58 – 82,17] / 80,33 [78,79 – 87,29] | 20,50 [20,00 – 20,79] / 20,62 [19,71 – 23,33] | 296,2 [291,0 – 300,1] / 307,5 [287,7 – 322,4] | 273,5 [261,2 – 296,3] / 276,1 [261,7 – 295,5] | 1,013 [0,960 – 1,041]† / 0,969 [0,939 – 1,027]† |
| Rune | 1 844 [1 815 – 1 867] / 1 848 [1 838 – 1 870] | 199,0 [195,9 – 202,9] / 198,6 [197,2 – 203,4] | 15,92 [15,71 – 16,21] / 15,58 [15,04 – 16,04] | 2 059 [2 030 – 2 081] / 2 066 [2 051 – 2 084] | 1 885 [1 798 – 1 941] / 1 854 [1 835 – 1 903] | 6,99 [6,85 – 7,18] / 6,69 [6,22 – 6,96] |
| Mimas | fusionnée | 980,8 [957,0 – 1 007] / 993,2 [969,3 – 1 022] | 5,08 [4,88 – 5,46] / 5,46 [5,25 – 5,71] | 986,0 [962,1 – 1 013] / 999,4 [974,6 – 1 028] | 894,8 [867,6 – 949,6] / 897,8 [871,1 – 945,7] | 3,31 [3,23 – 3,38] / 3,21 [3,03 – 3,36] |
| Lua | 53,12 [52,46 – 57,71] / 56,33 [55,17 – 59,00] | 24,12 [23,71 – 24,83] / 25,50 [24,46 – 26,62] | 1,79 [1,75 – 1,92] / 1,92 [1,88 – 2,21] | 79,71 [78,54 – 83,21] / 83,25 [81,75 – 87,29] | 74,56 [69,82 – 80,90] / 76,14 [74,00 – 78,60] | 0,273 [0,266 – 0,278] / 0,269 [0,266 – 0,283] |

### Second zéro, autre valeur variable · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,084 – 0,125] | 1,04 [1,00 – 1,17] / 1,08 [1,00 – 1,21] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,000 – 0,042] | 297,2 [288,4 – 327,2] / 298,5 [289,8 – 306,9] | 5,46 [5,04 – 5,67] / 5,33 [5,17 – 5,92] | 303,0 [292,8 – 332,3] / 304,6 [294,6 – 312,8] | 285,4 [280,8 – 310,7] / 281,1 [258,7 – 293,1] | 1,025 [0,954 – 1,087]† / 0,965 [0,942 – 1,058]† |
| Rustic VM | 0,042 [0,000 – 0,042] / 0,042 [0,041 – 0,042] | 301,7 [289,3 – 321,6] / 299,7 [287,2 – 315,4] | 2,58 [2,50 – 2,79] / 2,54 [2,38 – 2,67] | 304,2 [292,0 – 324,2] / 302,3 [289,9 – 318,2] | 280,2 [253,1 – 311,5] / 278,2 [256,5 – 306,2] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 194,8 [190,2 – 202,4] / 199,6 [193,3 – 207,0] | 82,08 [79,71 – 86,42] / 84,42 [80,79 – 87,50] | 20,46 [20,00 – 20,88] / 21,46 [20,96 – 22,67] | 297,7 [289,5 – 309,4] / 304,4 [297,0 – 325,1] | 276,2 [256,8 – 287,2] / 282,7 [256,5 – 304,4] | 0,978 [0,933 – 1,057]† / 0,999 [0,956 – 1,077]† |
| Rune | 1 836 [1 820 – 1 845] / 1 850 [1 830 – 1 875] | 199,9 [196,6 – 204,2] / 200,4 [197,7 – 203,6] | 15,96 [15,71 – 16,33] / 15,67 [15,29 – 16,00] | 2 049 [2 032 – 2 063] / 2 068 [2 048 – 2 094] | 1 941 [1 791 – 2 019] / 1 875 [1 711 – 2 064] | 6,80 [6,56 – 7,03] / 6,78 [6,53 – 6,98] |
| Mimas | fusionnée | 975,8 [962,4 – 995,6] / 985,8 [969,5 – 1 006] | 5,25 [5,08 – 5,42] / 5,42 [5,21 – 5,67] | 981,0 [968,0 – 1 001] / 991,5 [974,9 – 1 011] | 925,7 [851,6 – 974,3] / 951,6 [840,5 – 995,1] | 3,19 [3,12 – 3,36] / 3,22 [3,13 – 3,40] |
| Lua | 53,50 [52,42 – 58,29] / 53,21 [52,71 – 55,25] | 24,67 [24,00 – 26,04] / 24,25 [23,79 – 25,04] | 2,00 [1,92 – 2,17] / 1,88 [1,79 – 2,08] | 79,96 [78,92 – 86,12] / 80,38 [78,83 – 82,46] | 76,33 [68,22 – 84,97] / 74,04 [68,64 – 80,54] | 0,268 [0,250 – 0,284] / 0,263 [0,255 – 0,277] |

### Lot entier · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 72,50 [72,42 – 72,58] / 72,46 [72,38 – 72,46] | 73,50 [73,38 – 73,62] / 73,50 [73,38 – 73,58] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,068 [0,067 – 0,068] / 0,069 [0,067 – 0,071] |
| Rustic AST | 0,042 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 290,3 [278,2 – 306,5] / 293,8 [284,6 – 303,4] | 3 131 [3 088 – 3 171] / 3 107 [3 075 – 3 174] | 3 437 [3 376 – 3 461] / 3 414 [3 377 – 3 451] | 46,30 [45,80 – 46,84] / 46,33 [45,83 – 46,92] | 3,12 [3,07 – 3,17] / 3,17 [3,06 – 3,20] |
| Rustic VM | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,083] | 280,6 [270,0 – 302,1] / 286,9 [268,5 – 301,4] | 807,9 [799,2 – 819,6] / 795,1 [770,3 – 806,2] | 1 094 [1 077 – 1 105] / 1 074 [1 043 – 1 116] | 14,77 [14,64 – 14,90] / 14,58 [14,17 – 14,98] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 195,6 [191,0 – 202,2] / 199,7 [194,2 – 207,6] | 55,50 [54,25 – 57,21] / 58,42 [54,46 – 60,21] | 4 134 [4 118 – 4 149] / 4 129 [4 109 – 4 146] | 4 391 [4 375 – 4 401] / 4 383 [4 365 – 4 421] | 59,69 [59,35 – 59,84] / 59,62 [59,50 – 59,95] | 4,02 [3,97 – 4,06] / 4,05 [3,96 – 4,21] |
| Rune | 1 849 [1 819 – 1 886] / 1 859 [1 831 – 1 881] | 134,0 [132,5 – 138,9] / 135,0 [133,9 – 136,4] | 1 065 [1 044 – 1 094] / 1 068 [1 045 – 1 091] | 3 049 [2 999 – 3 118] / 3 059 [3 037 – 3 104] | 41,29 [40,83 – 42,16] / 41,58 [41,29 – 42,23] | 2,81 [2,78 – 2,84] / 2,83 [2,78 – 2,95] |
| Mimas | fusionnée | 779,5 [762,8 – 811,5] / 786,2 [768,6 – 799,8] | 227,7 [226,4 – 229,5] / 227,8 [226,9 – 229,1] | 1 009 [991,8 – 1 039] / 1 013 [1 001 – 1 028] | 13,74 [13,51 – 14,01] / 13,79 [13,61 – 13,98] | 0,933 [0,911 – 0,945] / 0,953 [0,906 – 0,961] |
| Lua | 55,96 [53,67 – 58,75] / 57,04 [54,75 – 59,92] | 19,42 [18,17 – 20,21] / 19,17 [18,42 – 20,21] | 199,8 [199,2 – 201,2] / 200,7 [199,4 – 210,9] | 275,1 [271,5 – 280,2] / 277,7 [274,2 – 288,5] | 3,71 [3,69 – 3,79] / 3,77 [3,73 – 3,88] | 0,252 [0,249 – 0,258] / 0,259 [0,252 – 0,269] |

### Lot physique · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 24,50 [24,46 – 24,54] / 24,50 [24,46 – 24,58] | 25,58 [25,46 – 25,71] / 25,62 [25,50 – 25,88] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,026 [0,026 – 0,027] / 0,026 [0,026 – 0,027] |
| Rustic AST | 0,042 [0,042 – 0,083] / 0,041 [0,000 – 0,042] | 297,6 [276,4 – 314,3] / 305,0 [289,1 – 312,0] | 2 672 [2 655 – 2 693] / 2 700 [2 668 – 2 722] | 2 964 [2 936 – 3 013] / 3 014 [2 974 – 3 035] | 115,8 [115,3 – 116,7] / 116,7 [114,7 – 117,3] | 3,05 [3,01 – 3,11] / 3,09 [3,03 – 3,13] |
| Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 290,6 [275,9 – 311,6] / 286,6 [275,3 – 311,7] | 687,8 [666,4 – 697,5] / 674,3 [664,2 – 685,3] | 976,4 [959,4 – 997,4] / 972,4 [941,3 – 997,9] | 38,16 [37,32 – 38,65] / 37,76 [36,81 – 38,57] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 198,7 [191,0 – 212,6] / 197,3 [192,3 – 201,6] | 60,71 [59,54 – 65,08] / 59,62 [59,29 – 62,54] | 3 462 [3 450 – 3 501] / 3 465 [3 459 – 3 476] | 3 724 [3 710 – 3 752] / 3 725 [3 716 – 3 739] | 145,6 [144,6 – 147,4] / 145,3 [144,3 – 146,4] | 3,82 [3,78 – 3,87] / 3,84 [3,73 – 3,97] |
| Rune | 1 849 [1 818 – 1 908] / 1 852 [1 827 – 1 894] | 140,5 [138,2 – 142,3] / 144,0 [139,3 – 150,2] | 812,4 [805,3 – 816,0] / 809,4 [800,1 – 814,0] | 2 803 [2 762 – 2 877] / 2 804 [2 783 – 2 852] | 108,8 [108,1 – 111,6] / 109,3 [108,3 – 110,0] | 2,90 [2,84 – 2,95] / 2,90 [2,84 – 2,95] |
| Mimas | fusionnée | 789,6 [773,6 – 804,2] / 807,6 [794,9 – 832,5] | 174,3 [172,0 – 183,1] / 176,2 [172,3 – 182,2] | 967,8 [949,5 – 983,9] / 980,1 [974,1 – 1 007] | 37,84 [37,23 – 38,22] / 38,23 [37,89 – 38,63] | 1,000 [0,972 – 1,009]† / 1,013 [1,000 – 1,043]† |
| Lua | 55,00 [54,62 – 58,04] / 57,42 [55,12 – 58,54] | 20,96 [20,46 – 22,67] / 22,12 [21,08 – 23,21] | 120,3 [118,9 – 122,7] / 123,7 [119,9 – 127,1] | 197,2 [195,3 – 206,1] / 203,4 [199,0 – 207,1] | 7,71 [7,58 – 7,99] / 7,90 [7,73 – 7,99] | 0,204 [0,200 – 0,210] / 0,209 [0,205 – 0,214] |

### Lot de décisions · premier retour

| Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | s.o. / s.o. | s.o. / s.o. | 0,208 [0,167 – 0,250] / 0,208 [0,167 – 0,250] | 1,21 [1,12 – 1,29] / 1,21 [1,12 – 1,25] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,003 [0,003 – 0,004] |
| Rustic AST | 0,000 [0,000 – 0,042] / 0,042 [0,041 – 0,083] | 293,4 [276,4 – 306,7] / 296,6 [279,3 – 316,3] | 145,9 [144,8 – 148,2] / 146,2 [144,7 – 148,2] | 439,2 [422,6 – 451,7] / 441,2 [427,3 – 460,3] | 361,3 [348,3 – 382,2] / 366,2 [339,3 – 401,8] | 1,30 [1,26 – 1,36] / 1,29 [1,23 – 1,35] |
| Rustic VM | 0,042 [0,000 – 0,042] / 0,042 [0,041 – 0,042] | 283,8 [276,7 – 293,4] / 286,2 [275,3 – 321,0] | 47,33 [46,33 – 48,08] / 47,67 [47,12 – 47,83] | 331,8 [324,8 – 340,0] / 334,6 [322,4 – 368,5] | 279,1 [252,4 – 301,2] / 287,6 [273,3 – 328,0] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| Rhai AST | 196,0 [192,6 – 202,9] / 199,1 [189,6 – 206,3] | 59,54 [58,96 – 62,50] / 59,54 [58,38 – 63,54] | 159,2 [156,5 – 163,4] / 158,0 [156,7 – 160,2] | 414,9 [411,5 – 428,8] / 416,6 [407,0 – 431,5] | 343,2 [336,7 – 367,4] / 338,8 [334,9 – 369,7] | 1,25 [1,22 – 1,29] / 1,24 [1,17 – 1,28] |
| Rune | 1 828 [1 818 – 1 863] / 1 841 [1 824 – 1 880] | 143,5 [141,7 – 145,0] / 144,6 [141,5 – 154,6] | 41,21 [40,62 – 42,00] / 42,62 [42,00 – 43,46] | 2 025 [2 001 – 2 056] / 2 026 [2 008 – 2 078] | 1 676 [1 603 – 1 784] / 1 726 [1 617 – 1 789] | 6,18 [5,92 – 6,33] / 6,05 [5,69 – 6,18] |
| Mimas | fusionnée | 807,4 [796,9 – 828,6] / 838,1 [805,0 – 865,2] | 21,54 [21,17 – 22,62] / 21,71 [21,17 – 22,33] | 832,1 [820,2 – 850,1] / 859,4 [826,5 – 887,1] | 696,8 [657,8 – 728,5] / 692,9 [682,5 – 758,1] | 2,55 [2,45 – 2,58] / 2,50 [2,33 – 2,57] |
| Lua | 55,33 [54,17 – 57,79] / 55,96 [54,33 – 58,46] | 21,38 [20,79 – 22,00] / 21,38 [20,33 – 22,38] | 9,29 [9,04 – 9,46] / 9,46 [9,25 – 9,67] | 85,79 [84,75 – 89,75] / 86,29 [84,88 – 91,08] | 71,80 [69,43 – 76,52] / 76,44 [69,03 – 79,88] | 0,262 [0,254 – 0,268] / 0,253 [0,247 – 0,267] |

### Contrôle Grain · µs au premier retour

| Scénario | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Passage simple | 191,2 [190,0 – 196,7] / 198,2 [188,6 – 204,5] | 59,00 [58,25 – 63,54] / 60,58 [57,67 – 65,25] | 6,08 [5,92 – 6,21] / 6,17 [5,92 – 6,88] | 257,3 [254,7 – 266,3] / 266,7 [253,2 – 279,2] | 244,9 [238,3 – 257,3] / 253,6 [228,5 – 276,4] | 0,992 [0,936 – 1,019]† / 0,944 [0,925 – 1,029]† |
| Entier | 199,9 [187,4 – 202,6] / 194,7 [189,3 – 202,0] | 75,21 [72,29 – 81,08] / 75,58 [72,54 – 79,25] | 19,08 [18,71 – 20,29] / 19,21 [18,71 – 20,08] | 294,6 [279,8 – 304,4] / 287,2 [280,8 – 301,2] | 211,0 [203,5 – 217,3] / 220,9 [212,2 – 231,0] | 1,045 [1,003 – 1,10] / 1,033 [0,998 – 1,099]† |
| Physique f64 | 192,0 [187,2 – 196,6] / 194,0 [187,2 – 202,3] | 79,92 [77,58 – 84,67] / 81,17 [78,25 – 84,08] | 17,96 [17,62 – 18,83] / 17,92 [17,58 – 18,83] | 290,3 [283,2 – 298,6] / 295,6 [283,5 – 301,8] | 224,9 [209,2 – 240,6] / 218,6 [211,5 – 241,6] | 1,017 [0,970 – 1,066]† / 1,033 [0,993 – 1,066]† |
| Décisions | 195,0 [188,1 – 204,7] / 196,3 [185,3 – 204,9] | 76,79 [71,92 – 81,17] / 76,38 [71,88 – 81,46] | 7,08 [6,71 – 7,46] / 6,88 [6,67 – 7,33] | 278,2 [269,0 – 293,6] / 280,7 [263,0 – 290,5] | 1 267 [1 094 – 1 337] / 1 201 [1 057 – 1 258] | 0,956 [0,927 – 1,035]† / 0,949 [0,915 – 1,021]† |
| Un appel hôte | 192,3 [189,9 – 205,5] / 212,2 [202,6 – 220,4] | 56,04 [53,96 – 60,79] / 60,67 [56,21 – 67,54] | 9,04 [8,75 – 10,00] / 9,92 [9,04 – 11,08] | 259,4 [252,8 – 277,6] / 281,5 [273,2 – 296,5] | 240,3 [224,9 – 259,4] / 270,2 [238,5 – 277,0] | 0,953 [0,911 – 1,000]† / 1,003 [0,953 – 1,063]† |
| Neuf appels hôtes | 192,7 [188,6 – 201,9] / 194,4 [189,7 – 206,1] | 70,46 [69,21 – 76,33] / 69,75 [68,08 – 76,96] | 13,17 [12,88 – 13,83] / 13,08 [12,96 – 14,04] | 275,7 [271,0 – 290,7] / 281,2 [271,6 – 295,5] | 240,4 [224,8 – 261,8] / 241,2 [238,0 – 264,4] | 0,988 [0,942 – 1,026]† / 0,974 [0,928 – 1,006]† |
| Télémétrie 32 chargée | 199,8 [193,2 – 203,9] / 194,0 [186,8 – 200,3] | 92,67 [87,17 – 94,96] / 90,12 [86,67 – 94,88] | 16,46 [15,71 – 17,25] / 16,38 [15,62 – 17,79] | 309,4 [295,8 – 318,9] / 300,7 [290,4 – 313,9] | 255,1 [244,9 – 279,7] / 244,6 [240,4 – 266,4] | 1,053 [1,026 – 1,13] / 1,005 [0,927 – 1,041]† |
| Télémétrie 256 chargée | 192,1 [190,5 – 194,6] / 194,5 [188,8 – 204,5] | 110,2 [109,3 – 112,7] / 111,2 [109,6 – 121,6] | 45,62 [45,25 – 47,29] / 45,71 [45,42 – 47,58] | 348,4 [346,9 – 354,0] / 350,0 [343,5 – 373,8] | 163,0 [142,9 – 170,7] / 171,4 [159,7 – 184,1] | 1,13 [1,078 – 1,16] / 1,12 [1,039 – 1,16] |
| Télémétrie 32 transférée | 198,5 [187,0 – 204,0] / 195,2 [190,1 – 206,1] | 78,88 [76,17 – 86,50] / 77,21 [76,33 – 86,04] | 16,12 [15,88 – 16,71] / 16,17 [15,88 – 18,00] | 293,6 [280,3 – 307,0] / 286,8 [282,5 – 307,5] | 145,5 [134,6 – 156,0] / 143,4 [132,7 – 149,1] | 1,039 [1,002 – 1,088] / 1,012 [0,990 – 1,089]† |
| Télémétrie 256 transférée | 190,2 [184,0 – 196,9] / 198,1 [187,9 – 202,5] | 76,92 [76,12 – 77,75] / 82,62 [77,71 – 86,42] | 46,00 [45,38 – 47,17] / 47,00 [45,58 – 48,00] | 315,3 [308,2 – 319,0] / 329,2 [310,5 – 335,8] | 248,2 [237,0 – 258,9] / 254,1 [248,2 – 269,1] | 1,12 [1,092 – 1,15] / 1,15 [1,096 – 1,17] |
| HVAC par tick | 194,3 [189,4 – 198,8] / 189,9 [187,4 – 203,0] | 172,8 [171,2 – 177,6] / 172,7 [171,0 – 181,5] | 15,96 [15,67 – 17,00] / 16,25 [15,83 – 16,96] | 384,1 [377,7 – 393,1] / 379,2 [374,7 – 407,7] | 942,6 [836,8 – 1 034] / 1 169 [900,7 – 1 252] | 1,17 [1,077 – 1,22] / 1,18 [1,14 – 1,22] |
| HVAC, parcours complet | 194,1 [187,3 – 201,5] / 196,4 [187,3 – 209,2] | 171,4 [170,5 – 173,9] / 175,4 [169,5 – 182,9] | 2,92 [2,83 – 3,04] / 3,08 [2,83 – 3,50] | 369,9 [362,8 – 378,2] / 375,3 [360,6 – 390,5] | 2 238 [2 194 – 3 025] / 4 287 [2 318 – 4 528] | 1,19 [1,16 – 1,24] / 1,16 [1,13 – 1,23] |
| Succès [20, 22] | 195,1 [188,9 – 202,7] / 200,6 [190,4 – 208,8] | 118,6 [116,8 – 124,8] / 118,8 [116,3 – 127,0] | 15,42 [14,79 – 16,42] / 16,17 [15,12 – 17,12] | 330,1 [322,2 – 343,2] / 339,6 [321,9 – 354,1] | 305,9 [288,3 – 311,9] / 298,8 [280,0 – 312,5] | 1,13 [1,11 – 1,16] / 1,091 [1,078 – 1,19] |
| Absence [0] | 190,1 [188,4 – 198,8] / 202,6 [188,6 – 215,2] | 116,4 [115,8 – 121,2] / 125,7 [119,2 – 132,4] | 13,33 [13,00 – 13,67] / 14,33 [13,67 – 15,00] | 319,6 [318,3 – 329,8] / 341,1 [324,0 – 354,9] | 293,2 [280,9 – 307,4] / 305,8 [291,3 – 325,3] | 1,087 [1,051 – 1,11] / 1,13 [1,082 – 1,15] |
| Premier zéro [0, 0] | 189,5 [188,5 – 199,3] / 201,8 [191,6 – 209,5] | 116,3 [116,1 – 121,2] / 122,6 [116,2 – 129,1] | 14,75 [14,38 – 15,79] / 14,67 [14,33 – 16,38] | 322,7 [318,2 – 334,8] / 339,4 [322,7 – 354,0] | 308,8 [281,9 – 336,6] / 307,8 [292,6 – 317,0] | 1,067 [1,014 – 1,094] / 1,13 [1,078 – 1,15] |
| Second zéro [7, 0] | 196,0 [190,6 – 205,9] / 194,0 [188,8 – 209,0] | 120,2 [117,4 – 125,8] / 118,6 [116,2 – 129,8] | 15,25 [14,75 – 16,17] / 15,42 [14,38 – 17,79] | 332,2 [323,2 – 350,2] / 328,8 [321,4 – 356,0] | 306,0 [290,1 – 332,2] / 297,0 [268,2 – 308,8] | 1,13 [1,10 – 1,15] / 1,059 [1,004 – 1,077] |
| Succès variable | 193,2 [189,9 – 200,6] / 196,0 [189,6 – 203,1] | 120,8 [116,3 – 124,1] / 117,2 [116,0 – 125,9] | 15,92 [15,50 – 16,42] / 15,92 [14,71 – 17,17] | 331,0 [323,1 – 340,3] / 329,2 [321,5 – 346,0] | 302,0 [294,7 – 313,8] / 297,5 [281,4 – 321,9] | 1,093 [1,041 – 1,17] / 1,14 [1,068 – 1,14] |
| Premier zéro, autre valeur variable | 191,8 [189,6 – 196,5] / 193,2 [189,0 – 202,7] | 116,9 [116,1 – 118,8] / 117,8 [115,4 – 124,7] | 14,79 [14,08 – 15,50] / 14,71 [14,21 – 15,92] | 323,6 [319,9 – 331,8] / 328,6 [321,2 – 340,3] | 296,8 [288,7 – 321,5] / 292,0 [282,6 – 306,6] | 1,11 [1,083 – 1,12] / 1,089 [0,984 – 1,12]† |
| Second zéro, autre valeur variable | 197,5 [191,2 – 204,3] / 195,5 [189,3 – 202,6] | 120,0 [117,4 – 125,7] / 119,5 [116,3 – 125,8] | 15,67 [15,21 – 16,67] / 15,92 [14,62 – 17,04] | 334,7 [325,3 – 342,7] / 329,0 [319,1 – 344,5] | 308,1 [288,9 – 336,7] / 316,0 [283,5 – 330,7] | 1,11 [1,063 – 1,15] / 1,11 [1,060 – 1,13] |
| Lot entier | 193,6 [190,8 – 202,2] / 191,2 [188,6 – 201,5] | 84,42 [82,83 – 89,42] / 83,08 [81,79 – 88,92] | 2 612 [2 600 – 2 628] / 2 588 [2 573 – 2 597] | 2 892 [2 871 – 2 927] / 2 862 [2 844 – 2 901] | 39,21 [39,01 – 39,41] / 38,94 [38,65 – 39,43] | 2,65 [2,62 – 2,69] / 2,68 [2,57 – 2,73] |
| Lot physique | 191,8 [188,7 – 197,0] / 198,7 [193,7 – 202,1] | 90,33 [89,04 – 92,12] / 93,83 [90,12 – 97,00] | 2 118 [2 108 – 2 125] / 2 112 [2 105 – 2 119] | 2 405 [2 398 – 2 414] / 2 407 [2 394 – 2 417] | 94,26 [93,40 – 94,63] / 94,04 [92,56 – 94,52] | 2,48 [2,43 – 2,51] / 2,49 [2,41 – 2,54] |
| Lot de décisions | 192,0 [187,4 – 200,1] / 192,4 [188,0 – 204,9] | 90,46 [89,17 – 91,92] / 91,21 [90,08 – 98,79] | 106,1 [105,4 – 107,4] / 107,6 [106,2 – 110,5] | 388,2 [383,4 – 397,2] / 394,6 [385,8 – 410,2] | 323,4 [307,7 – 340,4] / 330,4 [319,7 – 340,3] | 1,17 [1,15 – 1,19] / 1,17 [1,13 – 1,22] |

## Mémoire sur les ticks HVAC

[Relevés Darwin](../benchmarks/competitive/results/memory.json), médianes de sept répétitions en **Kio**. Les trois colonnes courantes proviennent de ps, processus arrêté à chaque point de mesure par le pilote. Le maximum provient de /usr/bin/time -l sur un processus distinct, sans synchronisation, en octets divisés par 1 024. Les deux processus suivent les mêmes entrées et les mêmes appels. Le pic d’un autre processus ne borne pas chaque colonne courante. L’initialisation séparée est sans objet pour le natif et indisponible pour Mimas. Chaque processus inclut son pilote et les vecteurs en mémoire.

| Moteur | Instances | Après init | Prêt | Après chauffe | Pic |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 1 | n.d. | 2 176 | 2 176 | 2 208 |
| Rustic AST | 1 | 2 240 | 6 944 | 6 960 | 6 992 |
| Rustic VM | 1 | 2 240 | 6 672 | 6 672 | 6 688 |
| Rhai AST | 1 | 3 712 | 4 464 | 4 688 | 4 688 |
| Rune | 1 | 7 456 | 9 168 | 9 312 | 9 184 |
| Mimas | 1 | n.d. | 7 024 | 7 104 | 7 104 |
| Lua | 1 | 2 576 | 2 624 | 2 640 | 2 672 |

### Contrôles de résidence et partage

| Moteur | Instances | Après init | Prêt | Après chauffe | Pic |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pilote | 1 | n.d. | 2 160 | 2 160 | 2 176 |
| Rhai Grain | 1 | 3 712 | 4 704 | 4 880 | 4 912 |
| Rustic VM gardée | 1 | 2 240 | 6 656 | 6 704 | 6 736 |
| Rustic AST | 4 | 2 240 | 7 472 | 7 488 | 7 520 |
| Rustic VM | 4 | 2 240 | 6 672 | 6 672 | 6 688 |
| Rhai AST | 4 | 3 712 | 4 464 | 4 704 | 4 704 |
| Rhai Grain | 4 | 3 712 | 4 704 | 4 896 | 4 912 |
| Rune | 4 | 7 456 | 9 168 | 9 328 | 9 328 |

La VM avec restitution occupe 6 672 Kio après chauffe, contre 6 704 Kio avec les tables gardées. Les pics médians sont 6 688 et 6 736 Kio. Les écarts de résidence observés sont petits devant la taille logique des tables. Le même maximum médian avec quatre instances ne signifie pas que leurs piles sont gratuites. La réutilisation de pages est une hypothèse à vérifier séparément.

Le pilote témoin lit les mêmes ticks et retourne un entier. La VM gardée maintient les deux tables en vie jusqu’après les appels. La VM normale les restitue avant la création des piles. Le cumul des états et le nombre d’effets sont identiques dans les deux processus. Les quatre instances Rustic alternent leurs appels sur les mêmes tables AST ou le même Program. Rhai AST partage son Engine et son AST entre quatre Scope, Grain maintient quatre VM et Scope sur un même Program. Rune partage le RuntimeContext et l’Unit, avec quatre VM et leurs fonctions résolues. Les appels de Function ont leurs cadres propres. Ce contrôle n’est pas une charge simultanée. Lua lie ses fonctions à un état et Mimas à la VM d’origine. Ces configurations ne partagent pas un programme préparé entre quatre états indépendants par l’API utilisée. Le natif n’a pas d’instance de script.

### Comptabilité des structures Rustic

Les unités suivantes sont des **octets**, indépendamment des pages résidentes. Les sous-postes du tampon commun ne sont pas ajoutés une seconde fois à son total.

| Poste HVAC | Utilisé ou occupé | Réservé | Périmètre |
| --- | ---: | ---: | ---: |
| Instructions exécutables | 6 816 | commun | Tampon VM |
| Entrées | 216 | commun | Tampon VM |
| Descripteurs | 960 | commun | Tampon VM |
| Données internes | 0 | commun | Tampon VM |
| Total du tampon | 7 992 | 9 528 | Partagé |
| En-tête Program | 64 | 64 | Partagé |
| Chaînes de l’hôte | 250 | 250 | Entrées et octets du dictionnaire |
| Objet Host | 96 | 96 | En-têtes et identifiants |
| VM + Stacks | n.d. | 149 632 | Par instance |
| Instance AST | n.d. | 163 904 | Par instance |
| Mem | 19 068 | 1 704 296 | Temporaire VM, conservé AST |
| Chk | 3 236 | 431 480 | Temporaire VM, conservé AST |

Les colonnes d’activité de Mem et Chk additionnent les tranches occupées des tableaux publics, y compris types et résolutions du préfixe de nœuds. Elles excluent champs privés, alignement, compteurs et espaces de travail transitoires. Les moteurs n’exposent pas le maximum d’occupation des piles ni une décomposition comparable par octets pour chaque concurrent. Leurs tailles internes manquantes restent indéterminées. Le texte présent pour les diagnostics, les vecteurs du pilote, les indices de fonctions et les métadonnées d’allocateur restent hors de ce tableau.

Le [relevé M5](m5/performance.md) passait de 2 294 488 à 159 618 octets conservés, soit 2 134 870 octets de moins (93,04 %). Le total historique final additionne la réserve du tampon, l’en-tête du programme, l’instance, 250 octets de chaînes et 144 octets de noms. Le compilateur du banc libère aussi 2 135 776 octets de tables. L’adaptateur conserve les indices et sa propre structure Host au lieu du vecteur de noms du CLI. Le pic historique de 6 272 Kio concernait tout le processus. Restituer les tables peut laisser des pages chez l’allocateur et ne change pas le besoin maximal de compilation.

## Coût d’intégration

Fichiers Mach-O de release avec symboles retirés. Les versions distinctes d’un paquet sont comptées séparément. La colonne « Avec build » reprend les transitives en ajoutant les arêtes de compilation. Les bibliothèques macOS sont des dépendances dynamiques directes observées avec otool. Les [arbres Cargo](../benchmarks/competitive/results/trees/) et [l’inventaire par exécutable](../benchmarks/competitive/results/integration.json) contiennent versions, fonctionnalités et liaison C.

| Adaptateur | Octets | Δ pilote | Directes normales | Transitives | Avec build | Bibliothèques dynamiques |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 477 328 | 99 456 | aucune | 0 | 0 | libSystem.B.dylib |
| Rustic AST | 3 006 352 | 2 628 480 | rustic-script v0.1.1 | 0 | 0 | libSystem.B.dylib |
| Rustic VM | 3 006 352 | 2 628 480 | rustic-script v0.1.1 | 0 | 0 | libSystem.B.dylib |
| Rhai AST | 3 461 904 | 3 084 032 | rhai v1.28.0 | 22 | 24 | libSystem.B.dylib, libiconv.2.dylib |
| Rune | 5 865 312 | 5 487 440 | rune v0.14.2 | 46 | 48 | libSystem.B.dylib |
| Mimas | 5 515 536 | 5 137 664 | mimas v0.4.0 | 109 | 109 | libiconv.2.dylib, libSystem.B.dylib |
| Lua | 857 120 | 479 248 | mlua v0.12.3 | 14 | 22 | libiconv.2.dylib, libSystem.B.dylib |

### Témoins et contrôle Grain

| Adaptateur | Octets | Δ pilote | Directes normales | Transitives | Avec build | Bibliothèques dynamiques |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pilote | 377 872 | 0 | aucune | 0 | 0 | libSystem.B.dylib |
| Rustic sans VM | 2 939 696 | 2 561 824 | rustic-script v0.1.1 | 0 | 0 | libSystem.B.dylib |
| Rhai Grain | 3 880 624 | 3 502 752 | rhai v1.28.0 | 22 | 24 | libSystem.B.dylib, libiconv.2.dylib |

Activer le bytecode ajoute 66 656 octets à cet exécutable. Les deux lignes Rustic du tableau principal utilisent exactement ce même binaire. Les écarts au pilote englobent aussi les adaptateurs et la génération de code des pilotes spécialisés. Le cœur Rustic conserve zéro dépendance. Le verrou du banc contient les unions nécessaires aux différents builds, sans activation de Grain dans le témoin Rhai AST.

## Vérification de la livraison

Le [journal de contrôle](../benchmarks/competitive/results/history/checks.log) compte 224 tests réussis en AST et 260 avec bytecode, zéro échec et deux ignorés dans chaque configuration, en debug puis en release. Le test Point vérifie 42. Les tests différentiels de la livraison imposent 1 590 entrées HVAC et 340 cas arithmétiques sur 128 bits. Les sept résultats de examples/errors.rs et les limites sont vérifiés en natif et avec les deux moteurs. Le bootstrap QEMU et la CI distante sont hors de cette campagne locale.

Le [rejeu du CLI](../benchmarks/competitive/results/history/cli.csv) conserve les 100 appels de chauffe, les itérations par scénario et les assertions des pilotes historiques. Les huit premiers cas conservent leurs propres entrées et peuvent réaliser plusieurs opérations par appel. Les trois derniers ont 50 000 appels par observation. Médianes et quartiles sur 16 paires. Ces lignes ne participent à aucun classement concurrentiel.

| Pilote historique | AST ns/appel | VM ns/appel | AST/VM apparié |
| --- | ---: | ---: | ---: |
| compute | 10 108 [9 994 – 10 352] | 2 780 [2 741 – 2 880] | 3,67 [3,57 – 3,78] |
| decisions | 617,6 [613,7 – 621,5] | 196,6 [195,2 – 199,9] | 3,14 [3,02 – 3,16] |
| host | 404,5 [399,2 – 406,8] | 120,8 [119,9 – 122,4] | 3,33 [3,29 – 3,37] |
| hvac | 826,6 [818,5 – 838,8] | 342,8 [340,3 – 348,4] | 2,40 [2,35 – 2,46] |
| tuples | 325,2 [319,6 – 333,6] | 124,5 [121,1 – 128,4] | 2,63 [2,56 – 2,75] |
| slices | 851,0 [841,9 – 856,2] | 289,4 [283,8 – 294,6] | 2,90 [2,88 – 2,98] |
| wide | 284,4 [281,7 – 289,8] | 102,7 [100,0 – 106,9] | 2,76 [2,67 – 2,84] |
| telemetry | 1 904 [1 889 – 1 931] | 662,9 [649,8 – 675,3] | 2,91 [2,86 – 2,93] |
| success | 842,6 [829,6 – 853,0] | 378,4 [373,9 – 386,1] | 2,24 [2,20 – 2,28] |
| absence | 512,5 [508,7 – 517,7] | 227,0 [223,7 – 232,7] | 2,24 [2,22 – 2,29] |
| error | 823,1 [809,1 – 830,3] | 368,6 [362,0 – 377,9] | 2,21 [2,17 – 2,26] |

Les colonnes de variation utilisent les [médianes M5 arrondies](m5/performance.md). Ici les deux quotients historiques comparent les niveaux publiés et rejoués, séparément des ratios appariés ci-dessus. Les deux dernières colonnes montrent le nouveau périmètre large sans assertions, en ns/appel.

| Cas | M5 AST / VM | Δ AST | Δ VM | Quotient M5 | Quotient rejoué | Banc AST A / B | Banc VM A / B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| success | 763 / 348 | 10,43 % | 8,74 % | 2,19 | 2,23 | 683,2 / 680,1 | 321,5 / 322,7 |
| absence | 466 / 209 | 9,99 % | 8,63 % | 2,23 | 2,26 | 391,4 / 391,9 | 191,1 / 190,6 |
| error | 744 / 341 | 10,63 % | 8,10 % | 2,18 | 2,23 | 656,8 / 655,1 | 317,7 / 316,5 |

La machine, la chaîne 1.100.0 et le build release du CLI sont équivalents à ceux du relevé M5. Les deux moteurs ont ralenti en valeur absolue dans ce rejeu. Le quotient reste proche car les deux durées ont bougé dans le même sens. Cette variation ne permet pas de diagnostiquer une régression du code livré, identique au code mesuré. La charge du système et la fréquence du processeur sont des explications possibles non instrumentées. Entre M4 et M5, l’AST avait lui-même gagné 11,9 à 15,9 % sur les quatre cas historiques. Un changement du rapport interne ne suffit donc pas à établir une variation de la VM.

Le nouveau profil est celui du workspace isolé. Le CLI historique recherche l’entrée main, construit ses tableaux dans le script et vérifie les assertions. Le banc résout d’avance les indices Rustic, passe les tableaux depuis Rust, matérialise la tranche et contrôle les valeurs à l’extérieur du chrono. Ces différences de frontière, de conversions, de chauffe et d’édition de liens empêchent d’assimiler les durées des deux séries.

## Annexe de capacités sur 128 bits

Les cinq fonctions de examples/errors.rs sont inchangées. Le pilote fournit un tableau opaque de deux mots et la longueur logique à une enveloppe qui forme la tranche. L’appel mesuré contient report, sans les assertions de main. Au contrôle, les six résultats communs sont [20,22] → (0,42), [] → (1,0), [7] → (1,0), [0] → (1,0), [0,0] → (2,0), [7,0] → (2,1). Le septième est [u64::MAX,1] → (0,18 446 744 073 709 551 616). Le premier zéro coupe la seconde validation après vérification de la présence des deux valeurs. Les autres moteurs n’exécutent pas cette source M5 avec un u128 natif dans les configurations retenues. Aucun élargissement flottant ni calcul délégué à Rust. Le banc commun mesure un contrat complet avec des représentations différentes, sans isoler le coût de ? ou du u128.

Les sept séries de temps ci-dessous conservent les entrées historiques ou leurs variantes bornées. L’addition large et les 340 cas arithmétiques sont des contrôles de capacité hors chronomètre.

### M5 · Succès [20, 22] · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,808 [0,806 – 0,810] | 0,807 [0,805 – 0,810] | 1 238 035 563 / 1 239 035 339 | 1 | 1 | 0,003 [0,002 – 0,003] | 0,003 [0,002 – 0,003] |
| Rustic AST | 683,2 [677,5 – 686,8] | 680,1 [676,9 – 686,6] | 1 463 764 / 1 470 382 | 840,9 [837,3 – 850,0] | 841,6 [834,3 – 842,9] | 2,12 [2,09 – 2,13] | 2,11 [2,10 – 2,14] |
| Rustic VM | 321,5 [318,7 – 325,9] | 322,7 [318,7 – 325,5] | 3 110 122 / 3 098 463 | 396,7 [395,4 – 401,8] | 399,7 [394,8 – 402,8] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### M5 · Absence [0] · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,689 [0,688 – 0,692] | 0,687 [0,686 – 0,689] | 1 450 371 277 / 1 456 473 847 | 1 | 1 | 0,004 [0,004 – 0,004] | 0,004 [0,004 – 0,004] |
| Rustic AST | 391,4 [388,6 – 394,2] | 391,9 [388,8 – 392,7] | 2 555 083 / 2 551 592 | 567,7 [564,1 – 569,8] | 568,8 [564,9 – 571,7] | 2,06 [2,05 – 2,07] | 2,05 [2,04 – 2,07] |
| Rustic VM | 191,1 [189,2 – 192,7] | 190,6 [190,0 – 191,4] | 5 232 618 / 5 246 670 | 275,3 [274,1 – 278,1] | 277,7 [276,4 – 278,3] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### M5 · Premier zéro [0, 0] · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,725 [0,724 – 0,727] | 0,727 [0,724 – 0,730] | 1 378 456 672 / 1 375 883 308 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 555,4 [549,7 – 557,3] | 552,1 [550,1 – 557,4] | 1 800 442 / 1 811 111 | 764,3 [758,9 – 768,1] | 760,4 [755,0 – 764,4] | 2,00 [1,98 – 2,01] | 1,98 [1,98 – 2,00] |
| Rustic VM | 277,9 [277,3 – 278,7] | 278,2 [276,2 – 280,3] | 3 598 646 / 3 594 348 | 383,7 [382,1 – 384,8] | 382,3 [378,9 – 384,6] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### M5 · Second zéro [7, 0] · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,811 [0,808 – 0,814] | 0,810 [0,806 – 0,816] | 1 232 531 052 / 1 235 024 689 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 656,8 [653,7 – 660,5] | 655,1 [649,9 – 657,9] | 1 522 580 / 1 526 514 | 809,6 [806,3 – 813,1] | 808,1 [801,0 – 814,3] | 2,07 [2,06 – 2,10] | 2,07 [2,06 – 2,08] |
| Rustic VM | 317,7 [313,4 – 319,0] | 316,5 [315,3 – 317,8] | 3 147 163 / 3 159 582 | 389,8 [386,1 – 394,3] | 389,9 [387,7 – 392,3] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### M5 · Succès variable · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,814 [0,811 – 0,815] | 0,818 [0,811 – 0,836] | 1 228 681 313 / 1 222 608 353 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 680,4 [674,1 – 685,8] | 678,1 [674,5 – 681,0] | 1 469 622 / 1 474 673 | 833,4 [828,9 – 842,7] | 826,3 [814,1 – 838,0] | 2,12 [2,10 – 2,14] | 2,10 [2,09 – 2,12] |
| Rustic VM | 319,3 [318,0 – 324,1] | 323,2 [317,3 – 325,5] | 3 132 083 / 3 094 254 | 393,1 [390,7 – 399,4] | 395,9 [389,3 – 398,8] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### M5 · Premier zéro, autre valeur variable · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,726 [0,723 – 0,732] | 0,726 [0,724 – 0,729] | 1 378 281 129 / 1 376 902 265 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 549,9 [547,2 – 555,5] | 551,1 [548,3 – 556,6] | 1 818 537 / 1 814 708 | 756,6 [753,5 – 767,4] | 758,2 [752,8 – 764,8] | 1,98 [1,97 – 2,00] | 2,00 [1,99 – 2,01] |
| Rustic VM | 279,0 [276,6 – 280,0] | 277,3 [275,3 – 279,4] | 3 583 913 / 3 606 638 | 382,0 [378,4 – 386,2] | 382,1 [376,3 – 384,9] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### M5 · Second zéro, autre valeur variable · ns/appel

| Moteur | Temps A | Temps B | Opérations/s A / B | × natif A | × natif B | × VM A | × VM B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust natif | 0,810 [0,807 – 0,814] | 0,809 [0,807 – 0,816] | 1 234 967 518 / 1 236 347 361 | 1 | 1 | 0,003 [0,003 – 0,003] | 0,003 [0,003 – 0,003] |
| Rustic AST | 660,8 [657,3 – 669,1] | 655,7 [652,9 – 662,0] | 1 513 339 / 1 525 099 | 814,9 [808,0 – 819,5] | 808,0 [805,5 – 810,7] | 2,10 [2,10 – 2,11] | 2,09 [2,07 – 2,10] |
| Rustic VM | 314,8 [312,5 – 317,5] | 314,4 [312,3 – 318,6] | 3 176 361 / 3 180 441 | 388,6 [385,5 – 391,8] | 388,4 [386,2 – 390,8] | 1 | 1 |
| Rhai AST | Non pris en charge | — | — | — | — | — | — |
| Rune | Non pris en charge | — | — | — | — | — | — |
| Mimas | Non pris en charge | — | — | — | — | — | — |
| Lua | Non pris en charge | — | — | — | — | — | — |

### Premier résultat large · µs, A / B

| Scénario | Moteur | Initialisation | Préparation | Appel seul | Total direct | Total × natif | Total × VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M5 · Succès [20, 22] | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,125 – 0,125] | 1,04 [1,00 – 1,08] / 1,00 [1,00 – 1,08] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,003 [0,003 – 0,004] |
| M5 · Succès [20, 22] | Rustic AST | 0,042 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 292,8 [279,8 – 303,4] / 286,7 [276,0 – 298,8] | 5,00 [4,42 – 5,29] / 4,71 [4,42 – 5,08] | 296,1 [284,8 – 308,9] / 292,0 [280,8 – 304,1] | 283,8 [270,9 – 293,3] / 292,1 [275,8 – 306,2] | 0,993 [0,966 – 1,010]† / 0,980 [0,950 – 1,018]† |
| M5 · Succès [20, 22] | Rustic VM | 0,041 [0,000 – 0,042] / 0,041 [0,041 – 0,042] | 295,4 [289,9 – 309,5] / 294,1 [281,9 – 304,7] | 2,46 [2,33 – 2,58] / 2,42 [2,21 – 2,54] | 297,7 [292,5 – 311,9] / 296,8 [284,5 – 307,4] | 283,5 [268,8 – 295,0] / 296,9 [271,0 – 307,4] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| M5 · Absence [0] | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,125 – 0,167] / 0,125 [0,084 – 0,166] | 1,12 [1,04 – 1,21] / 1,08 [1,04 – 1,17] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,004 – 0,004] |
| M5 · Absence [0] | Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 305,0 [292,0 – 319,5] / 297,4 [285,1 – 307,7] | 4,29 [3,96 – 4,62] / 4,38 [3,75 – 4,71] | 309,2 [296,0 – 324,1] / 301,9 [289,0 – 311,7] | 281,6 [264,6 – 296,0] / 282,8 [251,7 – 288,0] | 1,062 [1,039 – 1,080] / 1,044 [0,981 – 1,069]† |
| M5 · Absence [0] | Rustic VM | 0,042 [0,041 – 0,042] / 0,041 [0,000 – 0,042] | 286,5 [277,0 – 298,3] / 292,8 [274,5 – 304,1] | 1,83 [1,67 – 2,00] / 1,79 [1,62 – 1,92] | 288,4 [279,1 – 300,0] / 295,0 [276,1 – 305,7] | 264,0 [236,7 – 277,2] / 273,8 [255,0 – 284,3] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| M5 · Premier zéro [0, 0] | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,084 – 0,167] | 1,08 [1,04 – 1,17] / 1,21 [1,04 – 1,25] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,004 – 0,004] |
| M5 · Premier zéro [0, 0] | Rustic AST | 0,042 [0,041 – 0,042] / 0,041 [0,041 – 0,042] | 312,3 [296,1 – 322,3] / 299,3 [283,0 – 314,9] | 4,92 [4,67 – 5,08] / 4,83 [4,33 – 5,08] | 317,3 [300,6 – 327,3] / 303,5 [288,0 – 319,1] | 284,7 [272,0 – 308,3] / 264,7 [257,0 – 278,2] | 1,073 [1,043 – 1,11] / 1,017 [1,009 – 1,067] |
| M5 · Premier zéro [0, 0] | Rustic VM | 0,041 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 290,3 [277,2 – 304,3] / 290,0 [281,0 – 302,1] | 2,25 [2,17 – 2,42] / 2,17 [1,83 – 2,25] | 292,5 [279,5 – 306,6] / 291,8 [283,2 – 304,7] | 264,0 [253,0 – 276,7] / 253,2 [238,1 – 283,2] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| M5 · Second zéro [7, 0] | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,125 – 0,125] | 1,04 [1,00 – 1,12] / 1,12 [1,04 – 1,17] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| M5 · Second zéro [7, 0] | Rustic AST | 0,042 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 290,1 [283,5 – 301,6] / 294,0 [284,9 – 317,3] | 5,08 [4,67 – 5,29] / 5,21 [5,00 – 5,46] | 295,5 [288,5 – 306,0] / 299,1 [290,4 – 323,0] | 278,1 [259,2 – 293,0] / 272,5 [258,4 – 295,4] | 0,991 [0,956 – 1,034]† / 0,960 [0,952 – 1,010]† |
| M5 · Second zéro [7, 0] | Rustic VM | 0,042 [0,041 – 0,042] / 0,042 [0,000 – 0,042] | 294,1 [286,0 – 308,8] / 297,5 [288,2 – 321,8] | 2,46 [2,38 – 2,58] / 2,38 [2,25 – 2,54] | 296,5 [288,0 – 311,2] / 300,2 [290,3 – 324,1] | 281,8 [273,8 – 295,6] / 267,3 [258,3 – 301,0] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| M5 · Succès variable | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,084 – 0,125] / 0,125 [0,083 – 0,125] | 1,12 [1,04 – 1,17] / 1,08 [1,04 – 1,25] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| M5 · Succès variable | Rustic AST | 0,042 [0,041 – 0,042] / 0,041 [0,000 – 0,042] | 290,0 [280,9 – 305,8] / 295,5 [281,5 – 312,8] | 5,00 [4,75 – 5,17] / 5,29 [4,88 – 5,54] | 295,2 [286,0 – 309,5] / 301,1 [287,6 – 317,2] | 273,9 [263,3 – 290,7] / 273,8 [256,4 – 291,1] | 1,006 [0,978 – 1,054]† / 0,984 [0,921 – 1,039]† |
| M5 · Succès variable | Rustic VM | 0,041 [0,041 – 0,042] / 0,042 [0,041 – 0,042] | 290,4 [277,3 – 308,5] / 301,1 [279,7 – 331,8] | 2,50 [2,21 – 2,79] / 2,33 [2,17 – 2,58] | 293,2 [280,0 – 311,6] / 303,0 [282,0 – 334,3] | 265,8 [252,0 – 295,1] / 275,0 [258,7 – 292,7] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| M5 · Premier zéro, autre valeur variable | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,084 – 0,125] / 0,125 [0,083 – 0,167] | 1,08 [1,04 – 1,17] / 1,12 [1,00 – 1,21] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,003 – 0,004] / 0,004 [0,003 – 0,004] |
| M5 · Premier zéro, autre valeur variable | Rustic AST | 0,041 [0,000 – 0,042] / 0,042 [0,041 – 0,042] | 289,0 [279,8 – 297,2] / 297,7 [291,7 – 308,7] | 4,88 [4,33 – 5,12] / 5,00 [4,54 – 5,50] | 293,0 [285,1 – 301,5] / 302,8 [296,1 – 313,3] | 274,8 [263,2 – 278,1] / 269,1 [253,1 – 298,7] | 1,028 [0,938 – 1,058]† / 1,024 [0,987 – 1,052]† |
| M5 · Premier zéro, autre valeur variable | Rustic VM | 0,042 [0,041 – 0,042] / 0,041 [0,041 – 0,042] | 286,6 [280,5 – 305,8] / 288,8 [279,2 – 317,2] | 2,25 [2,17 – 2,38] / 2,12 [1,96 – 2,42] | 288,8 [282,9 – 308,0] / 291,5 [281,3 – 319,1] | 270,6 [258,3 – 285,7] / 270,0 [257,4 – 293,3] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
| M5 · Second zéro, autre valeur variable | Rust natif | s.o. / s.o. | s.o. / s.o. | 0,125 [0,083 – 0,125] / 0,125 [0,083 – 0,125] | 1,08 [1,04 – 1,12] / 1,08 [1,00 – 1,12] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] | 0,004 [0,004 – 0,004] / 0,004 [0,003 – 0,004] |
| M5 · Second zéro, autre valeur variable | Rustic AST | 0,042 [0,000 – 0,042] / 0,041 [0,000 – 0,042] | 295,8 [284,2 – 310,8] / 301,0 [292,2 – 308,2] | 5,12 [4,54 – 5,50] / 5,25 [4,75 – 5,46] | 301,2 [288,6 – 315,3] / 305,5 [297,6 – 313,2] | 281,4 [267,7 – 302,7] / 292,2 [267,4 – 301,7] | 1,023 [0,983 – 1,064]† / 1,071 [1,024 – 1,085] |
| M5 · Second zéro, autre valeur variable | Rustic VM | 0,041 [0,000 – 0,042] / 0,042 [0,000 – 0,042] | 292,6 [274,5 – 306,2] / 287,5 [279,7 – 311,0] | 2,38 [2,21 – 2,58] / 2,29 [2,21 – 2,54] | 294,8 [276,8 – 308,7] / 289,6 [282,0 – 313,6] | 273,4 [257,6 – 283,2] / 276,5 [253,3 – 299,5] | 1,000 [1,000 – 1,000] / 1,000 [1,000 – 1,000] |
