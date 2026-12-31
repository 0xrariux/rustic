# Jalon 5 — mesures natives

L’AST optimisé réduit le temps médian de **11,9 à 15,9 %** sur les quatre scénarios historiques par rapport à M4 livré. Sur les trois parcours du nouveau script, la VM prend **209 à 348 ns** par appel à chaud et l’AST **466 à 763 ns**. Le détachement des tables de compilation a un coût initial, à prendre en compte pour un script exécuté une seule fois.

## Révisions et méthode

| Campagne | Code mesuré | Livraison |
|---|---|---|
| Comparaison M3 → M4 [d’origine](../benchmarks.md#jalon-4) et [répétition](../benchmarks.md#seconde-campagne) | M3 `e2818d1a7179aa304dab7e16db86e498b40f8840`, M4 `674fe8181db275e9ec0b4929d25529b83637ff27` | M3 identique, M4 `67d5d44d59670c8ddb63f18d6b8a077c93113e34` |
| [M4 rejoué](bytecode-m4-replay.csv) | `67d5d44d59670c8ddb63f18d6b8a077c93113e34` | Même révision M4, candidat local `c72b54999be831d6f4a6cc4be3ee4fdf2662fe10` |
| [Première campagne M5](before-inline/bytecode-m5.csv) | `aba9df2dba2576ebce230d9c20818d39675791d3` | Ralentissement AST corrigé dans `db9a92c5907733d3d2cdad910764e37b5d4dadeb` |
| [M5](bytecode-m5.csv), [erreurs](errors-m5.csv) et [mémoire](rss.csv) | `db9a92c5907733d3d2cdad910764e37b5d4dadeb` | Même code sur `experiment/language-m5`, complété par les outils et relevés |

L’[audit de livraison](../integration-m4.md) détaille les différences entre le SHA de la campagne M4 et celui de sa livraison. La nouvelle comparaison démarre au second. `git rev-parse experiment/language-m5` donne le SHA de la livraison avec relevés. `git diff --exit-code db9a92c experiment/language-m5 -- .cargo Cargo.toml Cargo.lock src tests examples self` vérifie la correspondance.

Le [pilote](../../scripts/bench-m5.py) reconstruit deux archives Git avec `cargo build --release --locked` sur le même Mac17,4 M5, Darwin 27.3.0 ARM64, Rust et Cargo 1.100.0. Pour chaque version, les deux moteurs s’exécutent dans le même binaire avec `bytecode`. Les temps viennent du CLI natif. Aucune durée du bootstrap ou de QEMU n’entre dans les séries.

Le protocole conserve les entrées, les contrôles d’effets et le chronomètre M4. Chaque processus effectue un premier appel puis 100 appels de chauffe. On mesure ensuite 20 000 appels de calcul, 200 000 de décisions, 300 000 du scénario hôte, 100 000 de HVAC et 50 000 par autre scénario. Le pilote alterne le premier moteur à chaque paire et la première révision toutes les deux paires. Pour chaque cas commun, les 16 paires par moteur utilisent les mêmes empreintes SHA-256, versions et itérations. Les journaux CSV conservent les coûts absolus et les compteurs. Les contrôles imposent notamment 2 700 909 effets hôtes et 400 404 effets HVAC par processus. La lecture des sources et le démarrage du processus restent hors chronomètre.

Les tableaux donnent les médianes. Les crochets contiennent les quartiles inclusifs. Les différences appariées sont calculées paire par paire avant de prendre la médiane. Le pourcentage compare les médianes des deux séries. L’intervalle interquartile décrit la dispersion observée et ne constitue pas un intervalle de confiance.

## Optimisation de la boucle AST

La première campagne de 16 paires montre un ralentissement AST sur chacun des quatre scripts d’origine. Les relevés [M4](before-inline/bytecode-m4-replay.csv), [M5](before-inline/bytecode-m5.csv), [erreurs](before-inline/errors-m5.csv) et [mémoire](before-inline/rss.csv) restent séparés de la campagne finale.

| Première campagne, ns par appel AST | M4 livré | M5 avant optimisation | Variation |
|---|---:|---:|---:|
| Calcul | 10 715,06 | 11 534,50 | +7,6 % |
| Décisions | 640,40 | 685,16 | +7,0 % |
| Hôte | 418,58 | 456,04 | +8,9 % |
| HVAC | 878,65 | 920,96 | +4,8 % |

Six essais exploratoires par scénario, à un cinquième des itérations, ont comparé une reconstruction inchangée, l’isolation des fonctions relatives aux variantes, un raccourci de lecture des scalaires et l’intégration de `step` dans son unique appelant `run`. Cette dernière modification a amélioré les quatre scénarios. Elle seule a été retenue. L’attribut `#[inline(always)]` évite un appel natif par transition sur la cible mesurée. Il ne modifie ni les données ni le budget. La comparaison finale reconstruit les deux versions et reprend le nombre complet d’itérations. Les différences entre campagnes distinctes ne sont pas appariées.

## Coûts à chaud

| Cas | Moteur | M4, ns/appel | M5, ns/appel | M5 − M4 apparié, ns/appel | Variation |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul | AST | 10 673,05 | 9 187,34 | −1 476,59 [−1 591,31 à −1 245,15] | −13,9 % |
| Calcul | VM | 2 548,74 | 2 500,39 | −40,16 [−54,31 à 51,05] | −1,9 % |
| Décisions | AST | 635,70 | 559,76 | −75,51 [−84,30 à −71,03] | −11,9 % |
| Décisions | VM | 174,04 | 176,05 | +2,01 [0,34 à 3,03] | +1,2 % |
| Hôte | AST | 420,16 | 360,27 | −60,03 [−66,71 à −56,50] | −14,3 % |
| Hôte | VM | 110,11 | 108,76 | −1,91 [−2,84 à 0,09] | −1,2 % |
| HVAC | AST | 880,65 | 740,21 | −141,23 [−146,21 à −123,57] | −15,9 % |
| HVAC | VM | 310,34 | 312,45 | +2,41 [1,26 à 3,92] | +0,7 % |
| Tuples | AST | 337,97 | 296,33 | −43,16 [−46,80 à −36,36] | −12,3 % |
| Tuples | VM | 109,77 | 112,56 | +3,04 [1,17 à 5,43] | +2,5 % |
| Tranches | AST | 868,90 | 765,62 | −104,56 [−117,42 à −96,47] | −11,9 % |
| Tranches | VM | 264,13 | 265,06 | −0,89 [−3,84 à 3,13] | +0,4 % |
| 128 bits | AST | 291,38 | 259,19 | −30,44 [−40,80 à −27,58] | −11,0 % |
| 128 bits | VM | 95,91 | 94,47 | −1,30 [−3,13 à 0,07] | −1,5 % |
| Télémétrie | AST | 1 967,19 | 1 726,79 | −238,36 [−264,02 à −222,52] | −12,2 % |
| Télémétrie | VM | 599,76 | 606,14 | +4,83 [−1,59 à 12,87] | +1,1 % |

**Décisions entre M3 et M4.** La première campagne historique est passée de 169,81 à 173,45 ns par appel VM, soit +2,1 % et +3,72 ns en médiane appariée. La seconde a donné 172,61 puis 174,70 ns, soit +1,2 % et +4,51 ns appariées. Ces deux écarts précèdent M5. La ligne « Décisions » de la nouvelle comparaison utilise uniquement le rejeu de la livraison M4 comme base.

**Décisions entre M4 et M5.** Dans la campagne finale, la VM passe de 174,04 à 176,05 ns, soit un écart supplémentaire de +2,01 ns (+1,2 %). Pour HVAC, la médiane passe de 310,34 à 312,45 ns (+0,7 %). Les différences appariées ont des quartiles positifs dans ces deux cas et sur les tuples (+2,5 %). Sur le calcul et le scénario hôte, les médianes VM diminuent, mais les différences appariées ont des quartiles de signes opposés. Les compteurs de transitions et d’instructions restent identiques par moteur et par scénario entre M4 et M5.

## Préparation et premier appel

`load_ns` mesure l’analyse commune. Le coût C historique additionne `alloc_ns` et `generation_ns`. Pour M5, `detach_ns` ajoute la conservation des noms et chaînes utiles puis la restitution de `Mem` et `Chk`. Le coût de création des piles reste hors de ces trois chronomètres. La première exécution est isolée. Les éventuels redimensionnements et reprises de compilation restent dans la génération.

| Cas | C M4, ns | C M5, ns | Détachement, ns | C + détachement M5, ns | Premier VM M4, ns | Premier VM M5, ns |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Calcul | 3 458,5 | 3 604,0 | 3 749,5 | 7 708,0 | 7 229,5 | 4 875,0 |
| Décisions | 4 083,5 | 4 167,0 | 3 062,5 | 7 271,0 | 4 083,0 | 2 145,5 |
| Hôte | 3 250,5 | 4 000,0 | 2 729,5 | 6 688,0 | 3 562,5 | 1 583,5 |
| HVAC | 13 917,0 | 14 479,0 | 3 312,5 | 18 563,0 | 5 312,5 | 3 291,0 |
| Tuples | 5 250,0 | 5 250,0 | 2 875,0 | 8 146,0 | 4 020,5 | 2 166,0 |
| Tranches | 5 541,5 | 5 708,0 | 2 791,5 | 8 478,5 | 4 187,5 | 2 541,5 |
| 128 bits | 4 188,5 | 4 271,0 | 2 708,0 | 6 958,5 | 3 708,5 | 1 896,0 |
| Télémétrie | 7 042,5 | 7 292,0 | 2 792,0 | 10 083,5 | 5 583,5 | 3 771,0 |

Les colonnes sont des médianes de séries distinctes. La médiane de la somme est calculée sur les totaux de chaque paire. Sur les scénarios historiques, le détachement coûte entre 2,73 et 3,75 µs. Le coût C du scénario hôte augmente de 3 250,5 à 4 000 ns. En rapportant le coût C avec détachement à l’économie médiane par appel à chaud, on obtient des ordres de grandeur de 2 appels pour le calcul, 19 pour les décisions, 27 pour les appels hôtes et 44 pour HVAC. Ce calcul exclut les différences de premier appel et de chargement. La relecture des CSV fournit également les quartiles de `load_ns`, du premier appel et des coûts de préparation.

La taille du binaire release par défaut passe de 3 070 416 à 3 105 488 octets. Avec `bytecode`, elle passe de 3 123 280 à 3 159 856 octets. Le surcoût de la fonctionnalité en M5 est donc de 54 368 octets.

## Succès, absence et erreur

Le pilote extrait les cinq fonctions de [l’exemple](../../examples/errors.rs) et génère un `main` par cas. Chacun appelle `report` et vérifie le couple attendu. Rust natif valide chaque pilote avec les contrôles de dépassement activés. Les deux moteurs de M4 échouent à la vérification des nouveaux scripts. La campagne produit donc des mesures sur M5 uniquement.

| Cas et résultat | AST, ns/appel | VM, ns/appel | AST/VM | C + détachement, ns | Transitions AST | Instructions VM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Succès `[20, 22]` → `(0, 42)` | 763,31 | 347,98 | 2,19× | 11 813,0 | 196 | 123 |
| Absence `[0]` → `(1, 0)` | 466,40 | 209,47 | 2,23× | 12 125,0 | 121 | 86 |
| Erreur `[7, 0]` → `(2, 1)` | 744,25 | 341,45 | 2,18× | 11 291,0 | 188 | 132 |

Avec la même convention de calcul, la préparation VM représente environ 29 appels réussis, 48 appels avec absence ou 29 appels avec erreur. Le scénario d’absence s’arrête pendant `pair`. Le scénario d’erreur passe les deux lectures, valide le premier élément puis propage l’erreur du second.

## Mémoire HVAC

Les [tailles M4](layout-m4.log) et [tailles M5](layout-m5.log) sont relevées sur la cible native. La capacité réservée était de **37 392 octets en M3**, puis de **9 528 en M4**. Le format reste de 24 octets par enregistrement, y compris les emplacements de position source et d’opérande immédiat.

| Poste, en octets | M4 livré | M5 |
|---|---:|---:|
| Tampon réservé pour 397 enregistrements | 9 528 | 9 528 |
| Dont 284 instructions exécutables | 6 816 | 6 816 |
| Dont 40 descripteurs | 960 | 960 |
| Dont 9 entrées de fonction | 216 | 216 |
| Données de suffixe | 0 | 0 |
| **Total occupé dans ce tampon** | **7 992** | **7 992** |
| Marge du tampon | 1 536 | 1 536 |
| `Program` partagé | 64 | 64 |
| Chaînes copiées par le CLI et références aux noms | 0 | 250 + 144 |
| Tables de compilation `Mem` et `Chk` | 1 704 296 + 430 968 | 1 704 296 + 431 480 |
| Tables encore détenues par le CLI pendant l’exécution VM | 2 135 264 | 0 |
| `Compiler` temporaire | 2 136 | 2 136 |
| Piles et état par instance VM | 149 504 + 128 | 149 504 + 128 |
| **Structures vivantes du CLI VM avec une instance** | **2 294 488** | **159 618** |

Le dernier total additionne une fois la réservation, `Program`, les données conservées et 149 632 octets d’instance. Les 7 992 octets occupés sont déjà dans la réservation. Les 448 octets d’immédiats et les 2 592 octets de positions sont des champs des enregistrements. Les 250 octets de chaînes indiqués par le CLI M4 correspondent au coût éventuel de la copie. Le CLI M4 conservait les tables. Le CLI M5 effectue la copie puis libère les tables avant d’allouer les piles. L’AST continue d’utiliser les deux tables et une instance de 163 904 octets.

Pendant la génération, le sous-total `Mem + Chk + tampon + Compiler` atteint 2 146 928 octets sur M4 et 2 147 440 sur M5. Ces chiffres décrivent des structures simultanément utiles. Ils excluent le texte source, les en-têtes de conteneurs, l’allocateur, la pile native, les autres temporaires et l’hôte. Le champ `common_bytes` reste la taille des tables communes à la compilation. Le champ `retained_bytes` de la VM indique leur rétention après génération.

### Résidence du processus

Le [pilote Darwin](../../scripts/memory-m5.py) mesure 16 paires alternées par version. Le pic complet provient de `/usr/bin/time -l` sur le binaire release intact. Deux points d’arrêt sont ajoutés uniquement aux copies temporaires d’une seconde construction. Une exécution arrêtée juste après génération donne un pic de compilation, qui inclut le démarrage du processus. Une autre suspend le même enfant après génération puis avant son premier appel VM et lit son RSS avec `ps`. Les deux mesures instantanées incluent le coût de la sonde. Ce protocole ne modifie aucun binaire chronométré.

| RSS médian [Q1–Q3], Kio | M4 | M5 |
|---|---:|---:|
| Pic du processus AST | 6 544 [6 544–6 544] | 6 544 [6 544–6 544] |
| Pic du processus VM | 6 272 [6 272–6 288] | 6 272 [6 272–6 272] |
| Pic jusqu’à la fin de génération VM | 6 208 [6 208–6 208] | 6 256 [6 256–6 256] |
| Instantané juste après génération | 6 192 [6 192–6 196] | 6 240 [6 240–6 240] |
| Instantané VM prête | 6 208 [6 192–6 208] | 6 288 [6 272–6 288] |

La restitution retire 2 134 870 octets de structures vivantes par programme HVAC pour le CLI VM. Le pic RSS médian du processus VM reste à 6 272 Kio sur les deux versions de cette campagne. Les instantanés proviennent de la copie instrumentée et peuvent dépasser le pic du binaire intact. Les tables ont déjà existé au chargement et le système peut garder des pages libérées. Le relevé n’établit aucun gain de RSS sur ce processus court.

## Reproduction

Depuis la racine du dépôt, sur le Mac de mesure, conserver un répertoire de sortie neuf. Les lectures des CSV archivés sont possibles sans relancer les mesures.

```sh
python3 scripts/bench-m5.py --read docs/m5/before-inline
python3 scripts/memory-m5.py --read docs/m5/before-inline/rss.csv
python3 scripts/bench-m5.py --read docs/m5
python3 scripts/memory-m5.py --read docs/m5/rss.csv
machine='Mac17,4 M5 Darwin 27.3.0 arm64'
out=$(mktemp -d)
python3 scripts/bench-m5.py --revision db9a92c --machine "$machine" --out "$out"
python3 scripts/memory-m5.py --revision db9a92c --machine "$machine" --out "$out/rss.csv"
sh scripts/layout-m4.sh 67d5d44
sh scripts/layout-m4.sh db9a92c
```
