# Mesures locales

Le [jalon 3](#jalon-3) étend les scénarios à HVAC. Les sections consacrées aux jalons 1 et 2 conservent leurs mesures historiques.

## Jalon 1 — référence AST

Hôte macOS ARM64, Darwin 27.3.0, cible `aarch64-apple-darwin`. `rustc -Vv` donne 1.100.0 (0ef1bc386, 2026-11-09), LLVM 23.1.5. Cargo 1.100.0 (3acc79c0c, 2026-11-05). Profil release, sans dépendance. Chaque mesure du CLI exclut la lecture du fichier et le démarrage du processus. La préparation couvre lexer, parseur et vérificateur. Chaque série comprend un premier appel et 100 appels de chauffe avant les 20 000 appels chronométrés.

```sh
cargo run --release -- bench tests/data/compute.rs none 20000
cargo run --release -- bench tests/data/hvac.rs hvac 20000
```

| Révision et cas | Préparation en µs | Coût à chaud en µs/appel | Transitions/appel |
|---|---:|---:|---:|
| aa6e7e4 calcul, une série | 13,9 | 10,52 | 2 730 |
| aa6e7e4 HVAC, une série | 46,7 | 0,45 | 92 |
| 685a677 calcul | 104,5 [78,0–121,4] | 10,88 [10,61–10,95] | 2 730 |
| 685a677 HVAC | 171,3 [158,5–177,4] | 0,60 [0,57–0,62] | 92 |

Pour le jalon 1, médiane et intervalle min–max de cinq séries alternées. Avant le portage, le binaire `target/release/subrust` a exécuté le même calcul depuis une copie temporaire. La boucle vérifie une somme de 14 950 sur 100 tours. HVAC utilise `tick`, des entrées constantes et quatre appels hôtes par invocation. Le chargement du jalon 1 est plus coûteux dans ces relevés. Une seule série amont ne permet pas d’isoler l’effet des changements de vérification ou de la charge de la machine.

## Jalon 2 — comparaison des deux moteurs

Les commandes et limites de cette section correspondent à la branche `experiment/bytecode`. Le script du jalon 3 relit également les fichiers du jalon 2.

Révision `7955e1571b0ed4b8f77563188eb489952ad911e7` sur `experiment/bytecode`. Même hôte macOS ARM64 et même chaîne Rust 1.100.0 que ci-dessus. Les deux moteurs utilisent **le même exécutable release avec la fonctionnalité activée**. Les lignes du jalon 1 restent une référence indépendante. Les temps de préparation varient entre les deux campagnes, en particulier pour le calcul. Les seuils ci-dessous utilisent uniquement les paires du jalon 2.

### Reproduction

Le [script de mesure](../scripts/bench-bytecode.py) construit les deux variantes, mesure leur taille et lance 16 paires par scénario, en alternant l’ordre AST puis VM et VM puis AST. Chaque processus vérifie la source une fois, compile une fois pour la VM, exécute un premier appel et 100 appels de chauffe, puis mesure la série à chaud. Le script contrôle le nombre d’itérations et d’appels hôtes. Le CLI consomme les résultats et les arguments hôtes avec `std::hint::black_box` et vérifie le succès de chaque appel.

```sh
# Nouvelle campagne et fichier target/bytecode.csv
python3 scripts/bench-bytecode.py
# Recalcul des statistiques à partir des 96 mesures livrées
python3 scripts/bench-bytecode.py --read docs/bytecode.csv

# Une série par moteur et par cas
cargo build --release --features bytecode
for engine in ast bytecode
do
    target/release/rustic-script bench tests/data/compute.rs none 20000 --engine "$engine"
    target/release/rustic-script bench tests/data/decisions.rs none 200000 --engine "$engine"
    target/release/rustic-script bench tests/data/host.rs test 300000 --engine "$engine"
done
```

- [Calcul](../tests/data/compute.rs) vérifie une somme sur 100 tours de boucle.
- [Décisions](../tests/data/decisions.rs) parcourt quatre branches de régulation et vérifie la somme des corrections.
- [Hôte](../tests/data/host.rs) effectue neuf appels simulés par invocation, sans coût d’affichage. Le compteur atteint 2 700 909 pour chaque série avec la chauffe et le premier appel.
- HVAC utilise notamment `enum Mode`. Le compilateur VM le refuse à la ligne 30 avant tout effet. Seule la référence AST du jalon 1 est disponible.

Les [données brutes](bytecode.csv) contiennent les temps en nanosecondes et les tailles en octets. Chaque tableau donne la médiane des 16 séries, suivie de l’intervalle entre les premier et troisième quartiles calculés par interpolation inclusive. Les temps à chaud sont les moyennes par appel de chaque série. Les chiffres affichés sont arrondis après calcul.

### Temps d’exécution

| Cas | Moteur | Analyse et vérification, µs | Premier appel, µs | À chaud, ns/appel | Unités de budget/appel |
|---|---|---:|---:|---:|---:|
| Calcul | AST | 15,98 [14,50–18,05] | 15,73 [15,49–16,04] | 10 521,82 [10 430,86–10 576,91] | 2 730 |
| Calcul | VM | 16,83 [15,08–18,91] | 6,58 [6,33–6,77] | 2 649,99 [2 597,56–2 706,43] | 1 316 |
| Décisions | AST | 17,23 [15,86–18,09] | 3,25 [3,13–3,69] | 612,73 [609,76–616,35] | 146 |
| Décisions | VM | 19,96 [18,66–22,65] | 3,69 [3,48–3,85] | 175,69 [174,59–177,53] | 86 |
| Hôte | AST | 13,04 [12,67–13,47] | 2,17 [2,00–2,31] | 429,96 [426,15–432,35] | 101 |
| Hôte | VM | 15,27 [14,40–16,72] | 3,35 [3,11–3,56] | 110,74 [108,35–112,66] | 40 |

L’analyse inclut lexing, parsing et vérification. La génération inclut la validation des instructions. Les temps excluent le lancement du processus, la lecture du fichier et la mise en place des tampons d’instance. Les unités de budget comptent des transitions de contrôle pour l’AST et des instructions pour la VM. Elles ne sont pas directement comparables.

### Coût initial propre à la VM

| Cas | Allocation et initialisation du code, ns | Génération, ns | Somme par série, ns |
|---|---:|---:|---:|
| Calcul | 166 [125–167] | 1 667 [1 437–2 052] | 1 813 [1 552–2 209] |
| Décisions | 250 [250–303] | 2 188 [2 125–2 281] | 2 521 [2 375–2 594] |
| Hôte | 125 [125–167] | 1 459 [1 240–1 563] | 1 646 [1 323–1 708] |

Le coût initial `C` est la médiane des sommes allocation + génération. Le gain `G` est la différence entre les médianes des coûts moyens à chaud AST et VM, en ns par appel. Le travail de vérification est commun. Les variations mesurées de ce travail entre processus n’entrent donc pas dans `C`. Pour les trois scénarios, le premier quartile AST dépasse le troisième quartile VM à chaud.

### Seuil de rentabilité

Le seuil demandé est `C / G`, arrondi à l’entier supérieur. Pour un tampon d’instructions déjà disponible, le numérateur se réduit à la génération. Une deuxième estimation traite le tout premier appel séparément et utilise `1 + ceil(max(0, C + premier_VM − premier_AST) / G)`. Ce modèle suppose que les appels suivants coûtent la moyenne à chaud. Les quelques premières invocations peuvent s’en écarter.

| Cas | Gain G, ns/appel | Facteur à chaud | C / G | Seuil en appels | Tampon préalloué | Premier appel distinct |
|---|---:|---:|---:|---:|---:|---:|
| Calcul | 7 871,83 | 3,97× | 0,230 | 1 | 1 | 1 |
| Décisions | 437,03 | 3,49× | 5,767 | 6 | 6 | 8 |
| Hôte simulé | 319,22 | 3,88× | 5,156 | 6 | 5 | 10 |

### Mémoire et taille du binaire

Sur cette cible, `Mem` et `Chk` représentent ensemble 2 135 264 octets partagés, conservés dans les deux cas. Un `Program` de 2 080 octets et le tableau d’instructions s’ajoutent une seule fois par script VM. Chaque instruction occupe 16 octets. La réservation du CLI inclut les instructions utilisées.

| Cas | Instructions | Code utilisé, octets | Tampon réservé, octets | Surcoût partagé avec `Program`, octets | Écart net pour une instance, octets |
|---|---:|---:|---:|---:|---:|
| Calcul | 25 | 400 | 2 464 | 4 544 | −9 736 |
| Décisions | 56 | 896 | 4 384 | 6 464 | −7 816 |
| Hôte | 18 | 288 | 2 208 | 4 288 | −9 992 |

- L’instance AST occupe 163 904 octets. Les piles et l’état VM occupent 149 624 octets, soit 14 280 octets de moins par instance. L’écart net du tableau additionne cette différence et le surcoût partagé pour un script et une instance. Un tampon de code plus grand peut inverser le bilan.
- Les tailles proviennent de `size_of` et des longueurs de tampons sur cette cible. Elles excluent le texte, l’hôte, les données temporaires de compilation, la pile native et les métadonnées de l’allocateur. Elles ne donnent pas la mémoire résidente ni le pic du processus.
- Le binaire release par défaut pèse 3 070 240 octets. Avec `bytecode` il atteint 3 088 032 octets, soit +17 792 octets (+0,58 %).

### Décision

**Conserver le prototype sur sa branche et étendre les mesures aux scripts métier.** Le gain à chaud est net sur ces trois petits scripts scalaires. La prochaine extension utile serait la prise en charge ciblée des agrégats, énumérations et motifs nécessaires à HVAC, suivie d’une mesure avec hôte réaliste. Le coût d’entrées-sorties réelles pourrait dominer celui de la VM. Ces résultats ne justifient pas de changer le moteur par défaut ni de passer à une architecture à registres.

Voir le [fonctionnement et les limites](bytecode.md), le [compilateur](../src/bytecode/compile.rs), la [VM](../src/bytecode/vm.rs), les [tests de parité et de limites](../tests/bytecode.rs) et le [harnais de comparaison des appels](../tests/support/differential.rs).

## Jalon 3

Le moteur à bytecode exécute maintenant [HVAC](../tests/data/hvac.rs). Dans cette campagne, l’appel simulé à `tick` coûte **350,32 ns** à chaud contre **1 032,63 ns** sur l’AST. Le rapport est de **2,95×** et le coût de préparation propre à la VM s’amortit en **27 appels** selon le modèle à chaud.

### Protocole et reproduction

Mesures en release sur macOS ARM64, Rust et Cargo 1.100.0. Révision `c919ef0a6d1142aa2037c24a7441602f87db598b` du jalon 3 et révision `0d18be0ede315e902d15d58312ba9784fabddb45` du jalon 2. La machine virtuelle Linux de validation était arrêtée. Pour chaque révision, le même binaire avec `bytecode` exécute les deux moteurs. Le script alterne les moteurs au fil des 16 paires et inverse l’ordre des deux révisions toutes les deux paires. Chaque mesure se déroule dans un nouveau processus.

Les trois scripts d’origine et leurs comptes d’itérations restent inchangés. Chaque série comporte un premier appel, 100 appels de chauffe, puis 20 000 appels de calcul, 200 000 appels de décisions, 300 000 appels du cas hôte ou 100 000 appels HVAC. Le script vérifie les compteurs d’effets externes. Le CLI consomme les résultats et les arguments hôtes. Le [script de mesure](../scripts/bench-bytecode.py) compare les médianes à chaud et signale les intervalles interquartiles disjoints. Ce signal sert à orienter une investigation et ne remplace pas un test statistique.

Le benchmark HVAC transmet le résultat aplati de `init()`, soit `[3, 0, 0]`. Il exécute la régulation en mode automatique sur une lecture de 30,5 °C à 14 h, avec un capteur et trois appels de relais simulés. Cela donne 400 404 requêtes hôtes par série. L’ancien benchmark AST passait `[0, u64::MAX, u64::MAX]`. Ces deux booléens ne respectent pas la représentation 0 ou 1 et le mode Off suit un autre chemin. La comparaison HVAC porte uniquement sur les deux moteurs du jalon 3.

```sh
# Extraire la référence dans un dossier isolé sans changer de branche
mkdir -p target
ref=$(mktemp -d "$PWD/target/m2.XXXXXX")
git archive 0d18be0ede315e902d15d58312ba9784fabddb45 | tar -xf - -C "$ref"
cargo build --manifest-path "$ref/Cargo.toml" --target-dir "$ref/target" --release --features bytecode --locked
python3 scripts/bench-bytecode.py --reference "$ref/target/release/rustic-script" \
    --csv target/bytecode.csv --reference-csv target/reference.csv

# Recalculer les résultats livrés sans refaire la campagne
python3 scripts/bench-bytecode.py --read docs/bytecode-m3.csv --baseline docs/bytecode-m2-replay.csv

# Comparer une nouvelle campagne aux chiffres conservés du jalon 3
python3 scripts/bench-bytecode.py --baseline docs/bytecode-m3.csv
```

Le dépôt conserve les [128 mesures du jalon 3](bytecode-m3.csv), les [96 mesures du jalon 2 rejoué](bytecode-m2-replay.csv) et les [96 mesures historiques](bytecode.csv). Les chiffres suivants sont les médianes des 16 séries avec [Q1–Q3], quartiles inclusifs. Les calculs utilisent les valeurs avant arrondi.

### Analyse, premier appel et régime à chaud

| Script | Moteur | Analyse et vérification, µs | Premier appel, µs | À chaud, ns/appel | Unités de budget |
|---|---|---:|---:|---:|---:|
| Calcul | AST | 23,81 [23,12–25,19] | 17,42 [16,22–18,10] | 12 965,75 [12 208,27–13 223,55] | 2 730 |
| Calcul | VM | 24,54 [22,60–25,42] | 6,35 [6,08–6,79] | 2 954,62 [2 787,38–3 021,92] | 1 115 |
| Décisions | AST | 25,69 [24,30–27,11] | 4,98 [4,82–5,26] | 758,65 [707,30–786,72] | 146 |
| Décisions | VM | 25,96 [24,31–28,13] | 3,65 [3,50–3,78] | 194,74 [184,93–206,42] | 80 |
| Hôte | AST | 21,50 [20,34–22,50] | 3,81 [3,56–3,92] | 506,69 [491,29–534,21] | 101 |
| Hôte | VM | 20,25 [19,86–21,05] | 3,33 [3,23–3,56] | 122,62 [115,96–128,09] | 34 |
| HVAC | AST | 56,40 [52,47–59,98] | 6,92 [6,32–7,20] | 1 032,63 [985,42–1 078,66] | 186 |
| HVAC | VM | 55,06 [52,31–56,45] | 4,85 [4,59–5,34] | 350,32 [337,15–366,39] | 116 |

Les temps excluent le démarrage du processus, la lecture du fichier et l’initialisation des piles d’instance. Les unités de budget sont celles de chaque [moteur](bytecode.md). Les mesures du CLI conservent notamment la résolution du nom d’entrée à chaque appel.

### Coût propre à la VM et seuils

Le coût initial `C` est la médiane des sommes par série du dimensionnement et de l’allocation du tampon, puis de la génération vérifiée. Le gain `G` est la différence des médianes à chaud AST et VM en ns par appel. La vérification de la source est commune. Les fourchettes interquartiles des temps à chaud sont disjointes pour chaque paire de moteurs du jalon 3.

| Script | Tampon, ns | Génération, ns | C, ns |
|---|---:|---:|---:|
| Calcul | 459 [437–583] | 4 417 [4 104–4 458] | 4 875 [4 501–5 041] |
| Décisions | 479,5 [459–552] | 5 083 [4 750–5 188] | 5 603,5 [5 209–5 740] |
| Hôte | 375 [375–416] | 3 791,5 [3 656–3 885] | 4 166,5 [4 031–4 302] |
| HVAC | 4 541,5 [4 323–4 938] | 13 479,5 [13 093–14 042] | 18 271 [17 448–18 791] |

| Script | G, ns/appel | Facteur AST/VM | C / G | Seuil arrondi | Tampon préalloué | Premier appel distinct |
|---|---:|---:|---:|---:|---:|---:|
| Calcul | 10 011,13 | 4,39× | 0,487 | 1 | 1 | 1 |
| Décisions | 563,91 | 3,90× | 9,937 | 10 | 10 | 9 |
| Hôte | 384,07 | 4,13× | 10,848 | 11 | 10 | 11 |
| HVAC | 682,31 | 2,95× | 26,778 | 27 | 20 | 25 |

Les seuils sont des estimations. La colonne « Premier appel distinct » emploie `1 + ceil(max(0, C + premier_VM − premier_AST) / G)`. La colonne « Tampon préalloué » utilise seulement le temps de génération au numérateur. Les premiers appels suivant la compilation peuvent différer d’un appel déjà chaud.

### Recherche de régressions

| Script | AST J2 → J3, ns/appel | Écart | VM J2 → J3, ns/appel | Écart | Préparation VM J2 → J3, ns |
|---|---:|---:|---:|---:|---:|
| Calcul | 12 365,25 → 12 965,75 | +4,86 % | 3 078,61 → 2 954,62 | −4,03 % | 2 312,5 → 4 875 |
| Décisions | 721,73 → 758,65 | +5,12 % | 203,66 → 194,74 | −4,38 % | 2 875 → 5 603,5 |
| Hôte | 493,41 → 506,69 | +2,69 % | 125,24 → 122,62 | −2,09 % | 2 000 → 4 166,5 |

Une première campagne avant `c919ef0` avait signalé une dégradation de 11,78 % sur la boucle VM. L’encodage du littéral droit dans l’opération ramène le budget de 1 316 à 1 115 instructions par appel. Le nouveau test vérifie les 64 bits, le débordement, sa localisation et le budget.

Dans la campagne finale, les intervalles interquartiles J2 et J3 se recouvrent pour chacun des six coûts à chaud. Il n’y a donc pas de changement net à chaud selon cet indicateur. **La préparation VM est en revanche environ deux fois plus coûteuse** sur les trois scripts historiques. Les instructions embarquent les données nécessaires pour se passer du compilateur et la table d’entrée a grandi. Les mesures ne décomposent pas leur contribution respective. Le seuil passe de 6 à 10 appels pour les décisions et de 6 à 11 pour les appels hôtes.

### Mémoire

Les pools de compilation `Mem` et `Chk` représentent ensemble 2 135 264 octets sur cet hôte. La bibliothèque permet de les recycler après compilation. Le CLI les conserve notamment pour le rendu des diagnostics. `Program` occupe 4 136 octets et les enregistrements 24 octets chacun. Un état AST prend 163 904 octets. L’état VM et ses piles occupent 149 632 octets, soit 14 272 octets de moins par instance.

| Script | Instructions exécutables | Code et descripteurs utilisés, octets | Tampon réservé, octets | Copie facultative des chaînes, octets | Écart net en CLI, octets |
|---|---:|---:|---:|---:|---:|
| Calcul | 22 | 552 | 3 696 | 11 | −6 440 |
| Décisions | 53 | 1 320 | 6 576 | 14 | −3 560 |
| Hôte | 16 | 408 | 3 312 | 0 | −6 824 |
| HVAC | 284 | 7 776 | 37 392 | 250 | +27 256 |

L’écart net pour un programme et une instance du CLI vaut `tampon réservé + 4 136 − 14 272`. Le tampon inclut les enregistrements utilisés. Une copie de la table des chaînes demande `chk.str_n × size_of::<StrEntry>() + chk.pool_n` octets de données si l’hôte libère le vérificateur et souhaite encore décoder les identifiants. Le CLI n’effectue pas cette copie. Ces tailles structurelles excluent l’allocateur, le texte, l’hôte et les variables temporaires. Elles ne mesurent pas la mémoire résidente.

Le binaire release pèse 3 070 272 octets par défaut et 3 105 952 octets avec la fonctionnalité, soit +35 680 octets (+1,16 %).

### Décision

Conserver la VM en option pour les programmes réutilisés. La parité vérifiée sur HVAC et le gain à chaud justifient ce choix. Le coût initial accru favorise encore l’AST pour plusieurs usages ponctuels. Les mesures HVAC ne couvrent que le chemin automatique avec sonde disponible, sur un hôte simulé. Les autres chemins ont fait l’objet des [tests de parité](bytecode.md).
