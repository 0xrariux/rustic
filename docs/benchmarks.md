# Mesures locales

Le [relevé M5](m5/performance.md) compare la livraison M4 à M5 sur les mêmes entrées. Il sépare le succès, l’absence et l’erreur métier du nouveau scénario. Les CSV des premières campagnes sont conservés.

Le [jalon 4](#jalon-4) compare le coût de préparation, les appels et la mémoire à un nouveau relevé du [jalon 3](#jalon-3). Les sections des trois premiers jalons conservent leurs chiffres historiques.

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

## Jalon 4

La référence est `experiment/bytecode-m3` à `e2818d1a7179aa304dab7e16db86e498b40f8840`. La révision mesurée de `experiment/bytecode-m4` est `674fe8181db275e9ec0b4929d25529b83637ff27`. Les changements ultérieurs concernent les contrôles, les relevés et la documentation.

Sur la première campagne de 16 paires, **la préparation VM baisse de 11,9 à 16,7 %** selon le scénario. La VM M4 exécute les quatre scripts historiques de 2,83 à 4,24 fois plus vite que l’AST M4 à chaud. Une régression de 2,1 % apparaît sur les décisions face à la VM M3. Les résultats d’une [seconde campagne](#seconde-campagne) sont présentés séparément.

### Reproduire les mesures

Les trois fichiers de mesures, [M3 rejoué](bytecode-m3-replay.csv), [M4](bytecode-m4.csv) et [nouveaux scénarios M4](bytecode-m4-extra.csv), contiennent chacun 128 lignes avec SHA Git, machine, versions de Rust et Cargo, empreinte SHA-256 de l’entrée et numéro de paire. Les fichiers des jalons précédents sont inchangés.

Hôte natif Apple M5, Mac17,4, Darwin 27.3.0 arm64. Cible `aarch64-apple-darwin`, rustc 1.100.0 (`0ef1bc386`), LLVM 23.1.5 et Cargo 1.100.0 (`3acc79c0c`). Les temps proviennent exclusivement du Mac, après arrêt de l’invité Linux pour la campagne finale. Les relevés de mémoire résidente forment une campagne indépendante.

```sh
# Recalcul des quartiles et des écarts sans compilation
python3 scripts/bench-m4.py --read docs

# Nouvelle campagne dans un dossier distinct
m3=e2818d1a7179aa304dab7e16db86e498b40f8840
m4=674fe8181db275e9ec0b4929d25529b83637ff27
machine='Mac17,4 M5 Darwin 27.3.0 arm64'  # adapter au poste de mesure
out=target/m4-bench
python3 scripts/bench-m4.py --revision "$m4" --machine "$machine" --out "$out"
python3 scripts/profile-prep.py "$m4" "$out/prep-m4.csv" --machine "$machine"
python3 scripts/profile-prep.py "$m3" "$out/prep-m3-replay.csv" --machine "$machine"
sh scripts/layout-m4.sh "$m4"

# Sur macOS, dans une copie avec les mêmes sources que la révision mesurée
cargo build --release --locked --features bytecode
python3 scripts/rss-m4.py "$m4" "$out/rss-m4.csv" --machine "$machine"
```

Le [script de campagne](../scripts/bench-m4.py) extrait les arbres Git dans deux dossiers temporaires. Il construit les deux profils de fonctionnalités avec `cargo build --release --locked`. Les temps AST et VM d’une révision utilisent le même exécutable avec `bytecode`. Pour chacune des 16 paires, le premier moteur alterne à chaque tour et la première révision toutes les deux paires. Chaque combinaison passe donc quatre fois en tête. Le script vérifie que les entrées sont identiques aux versions archivées et contrôle le nombre d’appels hôtes.

Chaque processus fait un premier appel, 100 appels de chauffe, puis 20 000 appels pour le calcul, 200 000 pour les décisions, 300 000 pour l’hôte et 100 000 pour HVAC. Le scénario hôte simulé produit 2 700 909 requêtes par série. Pour HVAC, le scénario appelle `tick` avec l’état `[3, 0, 0]` à 14 h, une température de 30,5 °C et un relevé de 5 s. Cela produit 400 404 requêtes, sonde et trois relais compris. Les autres chemins relèvent des [1 590 comparaisons fonctionnelles](bytecode.md#comparaisons-avec-rust).

Les tableaux de temps donnent les médianes et, entre crochets, les quartiles inclusifs [Q1–Q3]. Chaque différence appariée est calculée avant agrégation sur la même paire et le même scénario. La variation relative compare les deux médianes non arrondies. Une différence médiane peut donc différer de la soustraction des deux médianes. Ces quartiles décrivent la dispersion observée, sans constituer des intervalles de confiance.

### Préparation propre à la VM

| Script | C M3, ns | C M4, ns | M4 − M3 apparié, ns | Variation | Baisses sur 16 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul | 4 020,5 [3 906,5–4 259,8] | 3 417,0 [3 322,8–3 594,2] | −625,0 [−812,0–−457,8] | −15,0 % | 15 |
| Décisions | 4 875,0 [4 791,8–5 010,2] | 4 062,5 [3 999,8–4 228,8] | −770,0 [−958,2–−667,0] | −16,7 % | 16 |
| Hôte | 3 667,0 [3 614,0–3 854,0] | 3 229,0 [3 124,8–3 344,2] | −500,0 [−593,5–−333,8] | −11,9 % | 16 |
| HVAC | 16 125,5 [15 656,5–16 374,5] | 13 625,0 [12 521,5–14 218,5] | −2 416,5 [−3 823,5–−1 531,5] | −15,5 % | 16 |

| Script | Tampon M3, ns | Tampon M4, ns | Génération validée M3, ns | Génération validée M4, ns |
| --- | ---: | ---: | ---: | ---: |
| Calcul | 375,0 [333,0–417,0] | 167,0 [166,0–208,0] | 3 646,0 [3 542,0–3 885,2] | 3 187,5 [3 125,0–3 417,0] |
| Décisions | 458,5 [416,8–500,0] | 167,0 [166,0–208,0] | 4 417,0 [4 375,0–4 510,2] | 3 854,5 [3 792,0–4 062,8] |
| Hôte | 354,5 [322,5–375,0] | 166,5 [125,0–167,0] | 3 312,5 [3 281,5–3 479,8] | 3 083,0 [2 989,5–3 177,5] |
| HVAC | 4 020,5 [3 771,0–4 312,0] | 1 770,5 [1 041,5–2 625,0] | 11 854,5 [11 781,5–12 135,2] | 11 666,5 [11 458,8–11 677,2] |

Dans le [CLI](../src/main.rs), `load_ns` mesure `check_source`, commun aux deux moteurs, de l’analyse lexicale au contrôle des emprunts. La lecture du fichier, la création de `Mem` et de `Chk` et l’initialisation de l’instance restent à l’extérieur. Dans [le choix du moteur](../src/engine.rs), `alloc_ns` inclut le dimensionnement et la création du tampon rempli de `EMPTY`. `generation_ns` comprend l’émission des instructions, des entrées et des descripteurs, leur validation et, si nécessaire, la seconde tentative après redimensionnement. Le calcul détaillé des tailles intervient après les chronomètres.

La préparation VM `C` garde la définition M3, médiane des **sommes par série** `alloc_ns + generation_ns`. `first_ns` mesure un seul premier appel après création de l’instance. `hot_ns` couvre la série entière après chauffe. Sa division par `iterations` donne le coût par appel, avec la résolution du nom d’entrée et les éventuels effets de l’hôte.

La préparation diminue dans 63 des 64 paires. Pour le calcul, les décisions et l’hôte, le gain associe un tampon plus petit à une génération validée moins chère. Pour HVAC, la plus grande différence vient du tampon, de 4 020,5 à 1 770,5 ns. La génération médiane de HVAC change peu. Sur les trois premiers scénarios, la préparation reste supérieure aux chiffres historiques du jalon 2. La comparaison directe du présent bilan porte uniquement sur M3 et M4 rejoués ensemble.

### Diagnostic et optimisations

Le [profil initial](prep-m3.csv) a précédé les changements du compilateur (`9367237`). Les [relevés détaillés M3](prep-m3-replay.csv) et [M4](prep-m4.csv) reprennent les quatre scripts avec le même [harnais](../scripts/profile-prep.rs), compilé par [le pilote](../scripts/profile-prep.py) avec `rustc --edition=2021 -O`. Le harnais sépare la lecture en cache, la création des tables et les étapes communes. La vérification comprend typage, contrôle des emprunts et réinitialisation des métadonnées. Chaque mesure est la moyenne d’un lot après dix échauffements. Il y a 16 lots par cas. Les lots font 100 lectures ou allocations des tables, 500 analyses ou créations d’instance, 5 000 calculs de capacité, 2 000 initialisations de tampon ou 1 000 compilations dans un tampon réutilisé.

Pour estimer la validation sans chronomètre dans la boucle interne, une construction temporaire exécute `verify` 17 fois par fonction, en alternant l’ordre des deux exécutables. La différence avec la compilation normale divisée par 16 estime une validation. L’émission est le résidu de la compilation normale, avec les descripteurs, les vérifications pendant l’émission et les métadonnées. Ces deux estimations dépendent des effets de cache et du placement du code. Toutes les constructions valident intégralement le programme. On ne peut pas additionner ces micro-mesures en lots pour retrouver un premier chargement en processus neuf.

### Coût des étapes en lots

| Script | Lecture, µs | Mem + Chk, µs | Lexique, ns | Syntaxe, ns | Vérification, ns | Instance AST, ns | Piles VM, ns |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Calcul M3 | 7,40 | 25,33 | 317 | 161 | 1 942 | 2 002 | 1 197 |
| Calcul M4 | 7,36 | 24,90 | 317 | 162 | 922 | 2 012 | 1 185 |
| Décisions M3 | 7,46 | 25,61 | 633 | 318 | 2 256 | 2 088 | 1 229 |
| Décisions M4 | 7,42 | 25,14 | 618 | 319 | 1 213 | 2 039 | 1 196 |
| Hôte M3 | 7,63 | 25,46 | 253 | 152 | 1 903 | 2 083 | 1 228 |
| Hôte M4 | 7,30 | 24,81 | 245 | 149 | 877 | 2 020 | 1 175 |
| HVAC M3 | 7,57 | 26,06 | 5 186 | 1 737 | 6 061 | 2 037 | 1 145 |
| HVAC M4 | 7,50 | 25,37 | 5 146 | 1 719 | 5 059 | 1 975 | 1 153 |

| Script | Capacité, ns | Initialisation, ns | Émission estimée, ns | Validation estimée, ns | Compilation mesurée, ns |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul M3 initial | 0,9 | 61,8 | 342,2 | 57,2 | 400,0 [387,8–412,4] |
| Calcul M3 | 0,9 | 63,2 | 342,5 | 58,6 | 402,6 [398,6–413,0] |
| Calcul M4 | 0,3 | 31,1 | 229,1 | 45,7 | 274,2 [271,2–277,7] |
| Décisions M3 initial | 0,9 | 105,8 | 640,0 | 147,0 | 793,4 [775,4–829,3] |
| Décisions M3 | 0,9 | 105,0 | 690,8 | 149,8 | 837,2 [800,8–869,0] |
| Décisions M4 | 0,3 | 36,2 | 532,3 | 111,8 | 643,7 [636,4–662,4] |
| Hôte M3 initial | 0,9 | 60,9 | 296,6 | 40,8 | 336,1 [329,0–368,9] |
| Hôte M3 | 0,9 | 59,2 | 301,8 | 42,4 | 343,3 [338,7–358,3] |
| Hôte M4 | 0,3 | 29,6 | 201,8 | 33,8 | 236,4 [232,5–237,7] |
| HVAC M3 initial | 247,9 | 560,6 | 3 156,9 | 829,6 | 4 031,9 [3 895,5–4 123,9] |
| HVAC M3 | 188,2 | 575,5 | 3 242,8 | 827,1 | 4 060,4 [4 021,1–4 236,6] |
| HVAC M4 | 0,3 | 136,9 | 3 185,5 | 633,8 | 3 811,8 [3 776,6–3 866,6] |

Les deux opérations communes les plus coûteuses avec de nouvelles tables sont leur création puis la lecture, sur les quatre cas initiaux. Pour la préparation **spécifique** à la VM, l’émission domine les quatre cas. Le second poste du premier profil M3 est la préparation du tampon sur calcul et hôte (environ 63 et 62 ns). Sur décisions, c’est la validation (147 ns). Pour HVAC, la validation (830 ns) et le dimensionnement avec initialisation (environ 809 ns) sont trop proches pour les départager solidement.

- `437d0eb` limite la remise à zéro de `Chk.ty` et `Chk.res` aux nœuds analysés. M3 parcourait les 32 768 entrées des deux tables à chaque contrôle. Les nœuds synthétiques initialisent explicitement les deux colonnes. La remise à zéro publique complète reste disponible.
- La structure `Program` de M3 initialisait 512 entrées quelle que soit la source. Une entrée par fonction vit désormais dans le préfixe du tampon, avec son compteur de programme, la taille du cadre et la largeur des arguments. Chaque compilation écrit toutes les entrées utiles. Les cibles des sauts restent vérifiées dans chaque fonction, hors préfixe et hors données.
- Une première variante comptait les besoins par un parcours de tous les nœuds à chaque chargement. Sur 24 paires exploratoires de 2 500 appels, `C` médian passait de 3 478,5 à 3 542 ns sur calcul, de 3 917,5 à 4 166,5 ns sur décisions et de 2 749,5 à 2 938 ns sur hôte. Seul HVAC gagnait, de 13 916 à 12 854,5 ns. Cette variante a été écartée. La réservation initiale utilise deux compteurs déjà disponibles. Le parcours détaillé ne sert au CLI qu’en cas d’épuisement, avant toute exécution. Le correctif `674fe81` compte aussi les chargements implicites des champs en raccourci.
- Avec les trois familles supplémentaires, spécialiser uniquement le calcul de largeur ne donnait pas de gain stable. `24c7adb` sépare les expressions composites et évite de dupliquer plusieurs fonctions auxiliaires dans le chemin récursif. Deux essais courts de 32 séries ont retrouvé une baisse du coût de premier chargement sur les petits scripts. Les essais exploratoires guident le choix. Les comparaisons finales utilisent uniquement les paires release des deux révisions indiquées.

Le vérificateur commun gagne environ une microseconde par passage sur chacun des quatre scripts en lots. La compilation avec tampon réutilisé baisse d’environ 32 % sur calcul, 23 % sur décisions, 31 % sur hôte et 6 % sur HVAC. Le calcul de capacité M4 se réduit à une addition et une multiplication par deux. Les fractions de nanoseconde observées en boucle ne constituent pas une mesure fiable d’un appel isolé.

### Chargement commun et premier appel

| Script | Moteur | Analyse M3, µs | Analyse M4, µs | Premier M3, µs | Premier M4, µs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul | AST | 20,35 [19,92–20,88] | 19,19 [18,27–20,07] | 17,31 [17,05–17,51] | 17,46 [16,75–17,81] |
| Calcul | VM | 19,83 [19,69–20,74] | 19,44 [18,61–20,07] | 6,88 [6,66–7,14] | 7,10 [6,53–7,34] |
| Décisions | AST | 21,88 [21,09–22,11] | 21,50 [20,75–21,81] | 4,90 [4,72–5,00] | 5,73 [5,63–5,92] |
| Décisions | VM | 22,10 [21,69–22,55] | 22,00 [21,34–22,22] | 3,90 [3,79–4,00] | 4,08 [3,94–4,29] |
| Hôte | AST | 18,08 [17,08–18,31] | 17,67 [16,55–18,21] | 3,77 [3,66–3,87] | 4,44 [4,36–4,58] |
| Hôte | VM | 17,79 [17,40–18,59] | 17,81 [17,41–18,33] | 3,46 [3,32–3,60] | 3,60 [3,49–3,71] |
| HVAC | AST | 47,58 [46,16–48,92] | 46,96 [46,41–47,81] | 7,04 [6,85–7,34] | 7,79 [7,68–7,84] |
| HVAC | VM | 48,58 [47,68–49,53] | 47,25 [47,00–48,40] | 5,04 [4,82–5,42] | 5,10 [4,99–5,35] |

Le premier appel AST est plus lent sur décisions (+17,0 %), hôte (+17,7 %) et HVAC (+10,7 %). Pour le premier appel VM, les médianes augmentent de 1,2 à 4,8 %, mais les quartiles des différences appariées encadrent zéro sur les quatre cas. La première mesure AST de calcul (247,83 µs pour l’analyse) illustre la variabilité au démarrage. Toutes les valeurs sont conservées.

### Appels à chaud

| Script | VM M3, ns | VM M4, ns | M4 − M3 apparié, ns | Variation | Baisses sur 16 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul | 2 525,16 [2 490,09–2 558,08] | 2 527,81 [2 492,73–2 585,02] | −0,71 [−62,40–95,66] | +0,1 % | 8 |
| Décisions | 169,81 [169,36–170,13] | 173,45 [173,26–175,04] | 3,72 [3,28–4,78] | +2,1 % | 2 |
| Hôte | 108,46 [107,06–110,01] | 110,26 [109,56–110,52] | 1,65 [−0,09–2,73] | +1,7 % | 4 |
| HVAC | 311,04 [309,07–311,91] | 310,50 [308,65–311,49] | −0,93 [−2,87–1,59] | −0,2 % | 10 |

| Script | AST M3, ns | AST M4, ns | M4 − M3 apparié, ns | Variation | AST − VM M4 apparié, ns | AST/VM M4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Calcul | 10 920,21 [10 853,40–10 990,56] | 10 716,97 [10 646,81–10 824,65] | −188,17 [−301,81–27,83] | −1,9 % | 8 157,35 [8 101,42–8 351,07] | 4,24× |
| Décisions | 652,69 [649,22–656,07] | 636,57 [631,36–640,71] | −16,49 [−20,15–−8,65] | −2,5 % | 460,48 [453,18–466,67] | 3,67× |
| Hôte | 446,81 [444,43–448,55] | 418,77 [416,74–424,33] | −25,27 [−30,22–−20,09] | −6,3 % | 309,50 [306,21–314,68] | 3,80× |
| HVAC | 917,20 [913,33–925,01] | 879,35 [875,58–885,97] | −36,65 [−44,14–−28,09] | −4,1 % | 570,19 [563,72–575,43] | 2,83× |

La VM exécute le même nombre d’instructions par appel que M3, soit 1 115, 80, 34 et 116 respectivement. Pour les décisions, 14 paires sur 16 montrent une VM plus lente, avec un surcoût médian apparié de 3,72 ns. Pour le calcul, l’hôte et HVAC, l’intervalle interquartile des différences traverse zéro. Le gain de M4 sur son propre AST est net dans les quatre cas.

### Seconde campagne

Une seconde campagne indépendante a reconstruit les deux révisions et répété les 16 paires. Les [séries M3](m4-repeat/bytecode-m3-replay.csv), [M4](m4-repeat/bytecode-m4.csv) et [M4 supplémentaires](m4-repeat/bytecode-m4-extra.csv) se relisent avec `python3 scripts/bench-m4.py --read docs/m4-repeat`. La procédure de mesure est identique avec un autre répertoire de sortie. Les campagnes restent séparées pour montrer la variabilité.

| Script | C M3, ns | C M4, ns | M4 − M3 apparié, ns | Variation | Baisses sur 16 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul | 4 105,0 [3 906,2–4 322,5] | 3 750,0 [3 437,2–3 926,5] | −438,0 [−667,2–−229,8] | −8,6 % | 13 |
| Décisions | 5 124,5 [4 916,0–5 333,0] | 4 125,0 [4 052,0–4 270,8] | −937,5 [−1 062,8–−791,8] | −19,5 % | 16 |
| Hôte | 3 959,0 [3 875,0–4 218,5] | 3 354,0 [3 250,0–3 427,5] | −666,0 [−791,2–−500,8] | −15,3 % | 16 |
| HVAC | 16 000,0 [15 709,0–17 051,5] | 14 916,0 [12 917,0–16 635,5] | −2 229,0 [−3 177,5–−844,0] | −6,8 % | 12 |

| Script | VM M3, ns/appel | VM M4, ns/appel | M4 − M3 apparié, ns | Variation | AST − VM M4 apparié, ns | AST/VM M4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Calcul | 2 547,16 [2 521,48–2 589,41] | 2 588,45 [2 503,72–2 623,57] | 43,03 [−22,37–68,50] | +1,6 % | 8 371,70 [8 194,24–8 927,92] | 4,21× |
| Décisions | 172,61 [169,17–182,29] | 174,70 [173,78–187,29] | 4,51 [2,76–5,82] | +1,2 % | 473,24 [459,80–496,42] | 3,76× |
| Hôte | 114,30 [108,87–117,81] | 114,61 [111,11–118,44] | 1,95 [−1,22–3,25] | +0,3 % | 318,85 [310,66–338,99] | 3,80× |
| HVAC | 311,16 [309,70–317,22] | 311,38 [309,94–331,93] | −0,55 [−2,97–2,68] | +0,1 % | 574,07 [564,35–604,94] | 2,84× |

Dans les deux campagnes, la préparation diminue sur chaque scénario. Les gains sont moins stables pour HVAC (−15,5 puis −6,8 %) et le calcul (−15,0 puis −8,6 %). Sur les décisions, le surcoût à chaud se répète. La médiane des différences appariées vaut +3,72 ns puis +4,51 ns. Les deux autres petits surcoûts observés sur calcul et hôte restent incertains, tout comme la variation sur HVAC. Les seuils de la seconde campagne sont de 1, 9, 11 et 27 appels. Dans les deux campagnes, les quatre nouveaux scénarios présentent un rapport AST/VM compris entre 2,94 et 3,33.

### Seuils projetés

| Script | G, ns/appel | C / G | Seuil M3 | Seuil M4 | Préalloué M4 | Premier distinct M4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Calcul | 8 189,16 | 0,417 | 1 | 1 | 1 | 1 |
| Décisions | 463,12 | 8,772 | 11 | 9 | 9 | 7 |
| Hôte | 308,51 | 10,466 | 11 | 11 | 10 | 9 |
| HVAC | 568,85 | 23,952 | 27 | 24 | 21 | 21 |

Le gain `G` est la différence des médianes à chaud AST et VM, en ns par appel. Le seuil M3 est `ceil(C / G)` si le gain est positif et les intervalles interquartiles des moteurs disjoints. Un tampon déjà disponible remplace `C` par la génération validée médiane. Le seuil avec premier appel distinct vaut `1 + ceil(max(0, C + premier_VM − premier_AST) / G)`. Ces seuils modélisent la préparation propre à la VM. Ils excluent l’initialisation de l’instance et le chargement commun.

### Coût total mesuré en fonction du nombre d’appels

| Script et moteur | 1 | 10 | 30 | 100 | 1 000 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Calcul M3 AST | 15,21 | 110,30 | 316,12 | 1 063,67 | 10 578,10 |
| Calcul M3 VM | 6,93 | 28,87 | 77,54 | 255,28 | 2 494,46 |
| Calcul M4 AST | 14,59 | 113,51 | 322,33 | 1 068,31 | 10 507,69 |
| Calcul M4 VM | 5,52 | 27,49 | 75,14 | 242,82 | 2 411,26 |
| Décisions M3 AST | 6,15 | 12,00 | 24,77 | 69,25 | 644,62 |
| Décisions M3 VM | 5,87 | 7,33 | 10,67 | 22,05 | 173,82 |
| Décisions M4 AST | 4,98 | 10,80 | 24,12 | 69,58 | 622,10 |
| Décisions M4 VM | 4,35 | 5,96 | 9,48 | 21,31 | 172,22 |
| Hôte M3 AST | 4,97 | 9,10 | 17,76 | 49,63 | 434,66 |
| Hôte M3 VM | 4,28 | 5,38 | 7,47 | 15,24 | 113,65 |
| Hôte M4 AST | 3,82 | 7,78 | 16,58 | 45,81 | 419,94 |
| Hôte M4 VM | 2,90 | 3,92 | 6,20 | 13,80 | 109,40 |
| HVAC M3 AST | 16,82 | 24,21 | 42,26 | 104,90 | 901,12 |
| HVAC M3 VM | 19,92 | 22,66 | 28,89 | 50,15 | 324,71 |
| HVAC M4 AST | 14,96 | 23,25 | 40,89 | 102,17 | 898,58 |
| HVAC M4 VM | 17,76 | 20,59 | 26,83 | 48,55 | 322,76 |

Les colonnes indiquent des **durées totales mesurées en µs**. Chaque opération repart du texte déjà lu et de `Mem` et `Chk` réutilisables. Elle refait l’analyse et les contrôles, prépare le programme une seule fois pour la VM, construit une instance, résout l’entrée pour chaque appel, exécute les N appels et libère les tampons propres à l’opération. Le binaire de profilage normal mesure le tout d’un seul bloc, sans chronométrage intermédiaire. Chaque ligne donne la médiane de 16 lots de `max(3, 100 div N)` opérations après dix échauffements. Les colonnes `full_*_ns` des CSV donnent les résultats en ns. Aucun coût de démarrage du processus, d’ouverture du fichier ou de création initiale des deux tables n’est ajouté.

Avec des tables déjà disponibles, HVAC à un appel favorise l’AST (14,96 contre 17,76 µs). À dix appels, la VM prend l’avantage (20,59 contre 23,25 µs). Le seuil projeté de 24 appels part de processus neufs. Ces lots bénéficient de caches chauds et du coût inférieur d’initialisation des piles VM. Pour les trois autres scripts, la VM est déjà devant à un appel dans ces lots. Ces temps ne prédisent pas la durée de lancement d’un processus neuf.

### Séries M4 sur les nouvelles constructions

| Script | AST, ns/appel | VM, ns/appel | AST − VM apparié, ns | AST/VM | C, ns | Seuil |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Tuples | 338,84 [334,64–342,10] | 112,49 [108,68–114,11] | 225,11 [223,14–229,80] | 3,01× | 4 667,0 [4 343,8–4 958,2] | 21 |
| Tranches | 874,94 [864,25–883,93] | 264,77 [261,68–271,06] | 614,37 [595,64–621,64] | 3,30× | 4 812,5 [4 646,2–5 031,2] | 8 |
| 128 bits | 290,69 [285,78–295,57] | 97,21 [94,06–98,39] | 193,74 [190,34–199,83] | 2,99× | 3 438,0 [3 322,5–3 677,2] | 18 |
| Télémétrie | 1 983,60 [1 959,16–2 005,68] | 598,07 [595,22–599,80] | 1 384,05 [1 357,95–1 415,03] | 3,32× | 6 313,0 [5 896,2–6 823,2] | 5 |

| Script | Premier AST, µs | Premier VM, µs | Tampon, ns | Génération, ns | Unités AST / VM |
| --- | ---: | ---: | ---: | ---: | ---: |
| Tuples | 4,92 [4,53–5,26] | 3,67 [3,53–3,72] | 167,0 [125,0–177,2] | 4 521,0 [4 188,0–4 760,2] | 82 / 43 |
| Tranches | 5,88 [5,78–6,17] | 4,08 [3,95–4,33] | 167,0 [155,8–209,0] | 4 646,0 [4 479,2–4 832,8] | 213 / 116 |
| 128 bits | 4,25 [4,16–4,52] | 3,50 [3,25–3,56] | 125,0 [125,0–125,0] | 3 313,0 [3 197,8–3 552,2] | 63 / 41 |
| Télémétrie | 8,50 [8,32–8,80] | 5,19 [5,02–5,44] | 167,0 [166,8–250,0] | 6 063,0 [5 708,5–6 646,0] | 457 / 240 |

Ces mesures indépendantes exécutent 50 000 appels à chaud par série, avec 16 paires AST/VM, la même chauffe et aucun effet hôte. Elles incluent les assertions des scripts [tuples](../tests/data/tuples.rs), [tranches](../tests/data/slices.rs), [entiers larges](../tests/data/wide.rs) et [télémétrie](../tests/data/telemetry.rs). M3 ne les exécute pas en bytecode. Aucun temps M3 ne leur est attribué.

### Mémoire structurelle

| Script | Instructions | Octets exécutables | Entrées | Descripteurs | Données | Utilisés | Réservés | Dont immédiats | Dont positions | Chaînes hôte |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Calcul | 22 | 528 | 48 | 24 | 0 | 600 | 1 008 | 56 | 184 | 11 |
| Décisions | 53 | 1 272 | 48 | 48 | 0 | 1 368 | 1 728 | 128 | 440 | 14 |
| Hôte | 16 | 384 | 48 | 24 | 0 | 456 | 912 | 40 | 136 | 0 |
| HVAC | 284 | 6 816 | 216 | 960 | 0 | 7 992 | 9 528 | 448 | 2 592 | 250 |
| Tuples | 43 | 1 032 | 48 | 96 | 0 | 1 176 | 1 680 | 56 | 376 | 12 |
| Tranches | 59 | 1 416 | 72 | 120 | 0 | 1 608 | 2 040 | 152 | 512 | 13 |
| 128 bits | 41 | 984 | 48 | 72 | 0 | 1 104 | 1 176 | 96 | 352 | 12 |
| Télémétrie | 99 | 2 376 | 72 | 216 | 0 | 2 664 | 3 288 | 232 | 864 | 41 |

Le [relevé de tailles](layout-m4.log) utilise `size_of` dans une copie temporaire. Une instruction occupe 24 octets. Les colonnes d’octets « Utilisés » et « Réservés » concernent le tampon d’instructions. Les positions occupent 8 octets par instruction et par descripteur. Un immédiat occupe 8 octets dans `Small` ou `BinaryImmediate`. Un littéral de 128 bits utilise deux moitiés. Ces deux colonnes « Dont » sont incluses. Il n’y a pas de table de constantes numériques supplémentaire. L’éventuel suffixe de données internes, réservé aux scripts lisant des octets de chaîne, est vide ici. La copie de chaînes pour l’hôte est facultative et extérieure au tampon.

Un `Program` partagé occupe 64 octets contre 4 136 en M3. Sa table d’entrées fait désormais partie du tampon. Une instance VM reste à 149 632 octets (149 504 de `Stacks` et 128 de `Vm`). Une instance AST utilise 163 904 octets. La mémoire des programmes ci-dessous compte la capacité réservée entière, même si une partie reste libre.

| Situation | Postes | Octets |
|---|---|---:|
| Préparation de HVAC, pendant l’émission | `Mem` de 1 704 296, `Chk` de 430 968, tampon de 9 528, `Compiler` de 2 136 | 2 146 928 |
| HVAC après recyclage des tables, une instance | 9 528 + 64 + 149 632 | 159 224 |
| HVAC partagé entre huit instances | 9 528 + 64 + 8 × 149 632 | 1 206 648 |
| Quatre scripts historiques en mémoire, une pile réutilisée | 13 432 + 149 632 | 163 064 |
| Quatre scripts historiques, une instance chacun | 13 432 + 4 × 149 632 | 611 960 |
| HVAC pendant `run` avec la VM du CLI | 159 224 + 2 135 264 | 2 294 488 |
| HVAC avec l’AST du CLI | 163 904 + 2 135 264 | 2 299 168 |

Le pic de préparation est une estimation structurelle des objets simultanément présents pendant l’émission. Le texte, les structures hôtes, l’allocateur, la pile récursive native et ses temporaires restent hors calcul. La bibliothèque peut recycler les deux tables avant de créer les piles. Les [tests de télémétrie et de chaînes](../tests/bytecode.rs) les libèrent effectivement avant exécution. Le CLI les conserve pour la résolution des noms et les diagnostics. Le champ `retained_bytes` relit leur taille après le dernier appel. Les programmes détachés de l’exemple utilisent les indices déjà résolus.

Pour [16 paires HVAC](rss-m4.csv) de `run` sur macOS, `/usr/bin/time -l` donne un maximum résident médian par processus de 6 701 056 [6 701 056–6 701 056] octets en AST et 6 438 912 [6 422 528–6 438 912] en VM. Ces pics incluent les pages du binaire et l’environnement d’exécution. Ils ne mesurent ni le seul tampon ni une libération de tables par le CLI.

Le binaire release M3 occupe 3 070 272 octets par défaut et 3 105 952 avec la VM. En M4 il occupe 3 070 416 octets par défaut et 3 123 280 avec la VM, soit un surcoût optionnel de 52 864 octets (+1,72 %).

### Format des instructions

Le format reste fixe et la VM reste à pile. Sur HVAC, les 7 776 octets utilisés en M3 deviennent 7 992 avec les neuf entrées de 24 octets dans le code. En revanche le tampon réservé passe de 37 392 à 9 528 octets. Même une réduction de moitié des 7 992 octets économiserait 3 996 octets, soit 2,53 % du total utilisé avec un `Program` et une instance. Pour huit instances, ce serait 0,33 %. Un catalogue de nombreux scripts avec une seule pile donne plus de poids au code, mais les mesures ne permettent pas d’attribuer un gain de vitesse à un autre format. Aucun encodage compact n’a donc été introduit. Les tests conservent les grands sauts, les constantes larges, l’interdiction des sauts vers les descripteurs et les diagnostics localisés.

### Décision d’intégration

**Intégration à `main` en option recommandée.** La comparaison avec Rust natif, la restitution effective des tables, la baisse de la préparation et les gains sur les exécutions répétées justifient un moteur sélectionné explicitement. Les changements communs du parseur et du vérificateur, en particulier la syntaxe des tuples et les corrections AST sur 128 bits, font partie de la revue même sans activer `bytecode`.

**Maintien de l’AST par défaut.** Un appel HVAC isolé reste plus rapide en AST dans les lots. Le premier appel et les petits écarts à chaud dépendent aussi de la cible et de la charge. La VM ne traite pas tous les sujets de `match` et exige des arguments externes sans adresse interne. Les mesures couvrent un Mac ARM64, un seul chemin HVAC et un hôte simulé. Le bootstrap Linux valide le fonctionnement de la chaîne de graine, sans renseigner les performances de la VM sur AMD64.
