# Mesures locales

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
