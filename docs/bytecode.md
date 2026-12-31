# VM à bytecode

Sur le [candidat d’intégration](integration-m4.md), la VM est facultative et le démarrage sans sélection reste sur l’AST. Sur la branche M5, le [guide du langage](language-m5.md) complète la matrice ci-dessous pour les sommes, les motifs sur 128 bits et la propagation. Le CLI VM restitue désormais les tables de compilation avant de créer son instance. Les [mesures de mémoire](m5/performance.md#mémoire-hvac) portent sur les deux versions.

## Jalon 4

La branche locale `experiment/bytecode-m4` part de `experiment/bytecode-m3` à la révision `e2818d1a7179aa304dab7e16db86e498b40f8840`. L’AST reste le moteur par défaut. La VM se construit avec `--features bytecode`, avec ou sans les fonctionnalités par défaut.

## Exécuter les exemples

```sh
cargo build --release --features bytecode
for engine in ast bytecode
do
    target/release/rustic-script run examples/demo.rs none --engine "$engine"
    target/release/rustic-script run tests/data/hvac.rs hvac --engine "$engine"
    for script in tuples slices wide telemetry
    do
        target/release/rustic-script run "tests/data/$script.rs" none --engine "$engine"
    done
done
cargo test --features bytecode --test bytecode
```

- [Point](../examples/demo.rs) construit une origine, applique un déplacement et vérifie que `demo()` vaut 42. Le succès est silencieux, avec un code de sortie 0.
- [HVAC](../tests/data/hvac.rs) ne définit pas de `main`. Avec l’API `hvac`, `run` appelle alors `init` puis `tick` avec un hôte simulé. La sonde renvoie 30,5 °C avec un âge de 5 secondes à 14 h. Les deux moteurs affichent `tick returned [3, 0, 1], host calls 4`. L’état correspond au mode automatique, chauffage éteint et refroidissement allumé. Le capteur et les trois relais sont simulés en mémoire.
- Le CLI refuse une sélection ambiguë, une fonctionnalité indisponible ou un programme hors périmètre. La génération porte sur toutes les fonctions, même celles qui ne sont jamais appelées. Elle s’achève avant le premier effet hôte. Aucun repli sur l’AST ni rejeu des effets.

## Périmètre vérifié

| Domaine | Comportement |
|---|---|
| Structures | Champs ordonnés selon la déclaration, expressions évaluées dans l’ordre du script, raccourcis de champs, structures vides, méthodes et fonctions associées |
| Tableaux | Taille fixe, constantes, initialisation par liste ou répétition, `len`, copie, indexation et écriture contrôlées |
| Références | Adresses internes de cadres, `&` et `&mut`, déréférencement, réemprunt partagé, projection sur un champ ou un élément, receveurs de méthodes |
| Énumérations et `match` | Variantes sans données, motifs entiers, booléens, octets, chaînes, constantes, alternatives et motif générique. Exhaustivité contrôlée par le vérificateur commun |
| Valeurs scalaires | Entiers sur un emplacement, booléens, `f32`, `f64`, identifiants de chaînes, comparaisons, conversions et opérations numériques contrôlées |
| Contrôle | Branchements, court-circuit, boucles, plages, appels, récursion, retours précoces, assertions et pièges localisés |
| Hôte | Arguments et retours aplatis en emplacements `u64`, ordre des champs contrôlé, pause et reprise, contrôle des longueurs, booléens, identifiants et discriminants |

### Matrice de départ et couverture livrée

Avant le portage, les sondes ont été exécutées sur le binaire M3 avec les deux moteurs. Le [relevé de 15 programmes](coverage-m4.csv) permet de reproduire chaque cas avec `run fichier.rs none --engine ast` puis `--engine bytecode` sur M3 `e2818d1` et M4 `674fe81`. Dans le tableau, « refus » signifie que le vérificateur commun ou le parseur arrête les deux chemins. « Hors VM » signifie que le programme passe la vérification commune puis que la compilation VM échoue avant tout effet.

| Construction | AST M3 | VM M3 | M4 |
|---|---|---|---|
| Expression tuple, copie, déstructuration, `_`, imbrication | Oui | Hors VM | Oui |
| Signature `fn f(x: (u8, bool)) -> (u8, bool)`, champs `.0`, `.1`, écriture | Refus S0201 ou S020F | Même refus | Syntaxe commune étendue, offsets vérifiés dans les deux moteurs |
| Tuple à un élément ou à plus de six éléments, structure tuple | Refus | Même refus | Refus S020F |
| Champ numérique hors limites ou suffixé | Refus syntaxique | Même refus | Champ inconnu lors de la vérification |
| Tranches de tableaux, `&[]` typé, sous-tranche `&s[lo..hi]` ou `&s[lo..]`, retour emprunté, mutation | Oui | Hors VM | Oui |
| Tranche sans emprunt, accès mutable sur emprunt partagé, emprunts incompatibles, fuite d’une variable locale | Refus | Même refus | Refus avant compilation |
| Littéraux d’octets, `str.len()`, `str.as_bytes()` | Oui | Hors VM | Oui, données détachables |
| `i128`, `u128`, littéraux, `MIN`, `MAX`, opérations, conversions, méthodes, paramètres et retours | Oui | Hors VM | Oui |
| Affectation composée et plage sur 128 bits | Résultat parfois erroné | Hors VM | Corrigé dans l’AST et vérifié dans la VM |
| Déclaration `const X: u128 = 1;` | Refus S0316 | Même refus | Évaluation constante toujours limitée |
| `match` sur un sujet de 128 bits | S0307 pour le motif numérique testé | Même refus, joker seul hors VM | Motifs numériques refusés explicitement (S0311), joker seul encore hors VM |

Les [tuples](../tests/data/tuples.rs) utilisent les offsets de `TInfo`. Une valeur imbriquée peut donc contenir des tableaux ou un entier sur deux emplacements. La construction évalue les champs de gauche à droite. La déstructuration dépile les champs entiers en sens inverse. Les tuples qui cacheraient une référence ou une tranche sont écartés car le contrôle de durée de vie suit les places empruntées individuellement. Les variantes d’énumérations avec données restent exclues.

Une [tranche](../tests/data/slices.rs) occupe deux emplacements, l’adresse interne et le nombre d’éléments. L’adresse avance de la largeur de chaque élément. Le moteur vérifie `lo ≤ hi ≤ len` avant tout déplacement et `index < len` avant toute lecture ou écriture. Une fenêtre vide à la fin exacte est valide. S0402 désigne l’indexation ou la plage en faute. Les entrées externes ne peuvent pas fabriquer d’adresse ou de tranche en passant des entiers. Un point d’entrée qui reçoit un tableau par valeur peut en emprunter une partie et appeler une fonction interne.

Les [entiers larges](../tests/data/wide.rs) utilisent la moitié basse puis la moitié haute. Les deux moteurs partagent les opérations contrôlées et la conversion des bits. Un décalage hors largeur déclenche un piège, même si les 64 bits bas du compteur sont nuls. Les méthodes `wrapping_*`, de rotation et de saturation gardent leurs propres règles. Le correctif AST porte aussi sur l’élargissement tardif d’une variable initialisée par un entier sans suffixe. Les emplacements d’une variable déclarée entre l’initialisation et la résolution du type doivent rester intacts.

### Télémétrie

[Le script](../tests/data/telemetry.rs) traite zéro comme une mesure invalide. `summarize(&[u64]) -> (u128, usize)` additionne les autres valeurs. Le test utilise six fenêtres du tableau `[0, u64::MAX, 8, 0, 4]`. La fenêtre complète donne **18 446 744 073 709 551 627 et 3**, soit les emplacements `[11, 1, 3]`. Une fenêtre vide et une fenêtre ne contenant que zéro donnent `[0, 0, 0]`.

Le test `detached_telemetry_after_compiling_second_program` compare l’AST à Rust natif puis réutilise les mêmes `Mem` et `Chk` pour compiler Point dans un second tampon de code. Il libère les tables, alterne Point et la télémétrie sur une pile et réexécute les six fenêtres sur une autre instance partageant le premier programme. Le test `resize_and_reuse_after_failed_lowering` réemploie le tampon de code lui-même après épuisement, changement de signature et erreur de typage.

## Séparation des mémoires

Le [compilateur](../src/bytecode/compile.rs) transforme les nœuds déjà vérifiés. Il réutilise les résolutions de `Chk` pour les types, les indices des fonctions, les emplacements et les projections. Les signatures des appels et les effets sur la pile sont vérifiés avant l’exécution. Les cibles de saut restent dans la même fonction et ne peuvent pas atteindre les descripteurs de données.

| Durée de vie | Données et propriétaire |
|---|---|
| Compilation | Le texte, `Mem`, `Chk` et `HostDef` sont fournis par l’appelant. Résoudre les indices d’entrée avec `fn_find_name` avant de recycler ces tables. |
| Programme partagé | `Program` emprunte uniquement le tampon d’instructions immuable. Une entrée par fonction précède la partie exécutable. Chaque entrée donne le compteur de programme, la taille du cadre et le nombre d’emplacements d’arguments. Les enregistrements contiennent directement les constantes, intervalles source et types des emplacements externes. |
| Chaînes facultatives | `Strings::copy_from` copie uniquement les `chk.str_n` entrées et `chk.pool_n` octets utilisés dans deux tranches fournies par l’hôte. Conserver cette copie pour décoder les identifiants ou les messages d’assertion une fois `Chk` libéré. La lecture des octets par le script entraîne en plus une copie interne du pool actif et de ses offsets dans un suffixe non exécutable. Garder le texte si l’affichage des lignes source est souhaité. |
| Instance | Chaque `Vm` utilise ses propres `Stacks`. `start` remet à zéro le budget, les hauteurs, le résultat et les pièges. Les cadres locaux sont réinitialisés à chaque appel. |

Exemple de libération des tables avant deux appels du code compilé. Les `Box` appartiennent au programme hôte. La bibliothèque reste `no_std`, sans allocation dynamique et sans `unsafe`.

```rust
use rustic_script::{bytecode::*, check::fn_find_name, *};

fn main() {
    let mut code = [EMPTY; 32];
    let (program, entry) = {
        let source = "fn double(n: u64) -> u64 { n * 2 }";
        let mut mem = Box::new(MEM_INIT);
        let mut chk = Box::new(CHK_INIT);
        assert!(check_source(source, &mut mem, &mut chk, &EMPTY_API));
        let entry = fn_find_name(source, &mem, &chk, "double");
        let p = compile(&mem, &chk, &EMPTY_API, &mut code).unwrap();
        (p, entry)
    };
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    for n in [7, 21] {
        assert_eq!(vm.start(entry, &[n], 100), RAN_DONE);
        assert_eq!(vm.result(), &[2 * n]);
    }
}
```

Le CLI conserve encore les tables pendant l’exécution pour la recherche de noms et le rendu des diagnostics. Les tests `point_and_recycled_compiler_storage` et `detached_strings_and_trap_spans` réutilisent ou libèrent réellement les tables avant d’appeler la VM.

### Limites d’exécution

- Le CLI commence par `initial_capacity`, soit un enregistrement par nœud et deux par fonction. En cas de `CompileError::out_of_space()`, il agrandit le tampon avec `code_capacity` et relance la compilation complète une fois. Ce calcul prend en compte les branches, les copies de constantes, les descripteurs, les valeurs larges et les données de chaînes éventuelles. Le plafond de 131 584 enregistrements subsiste. En bibliothèque, l’appelant choisit la taille du tampon. Une capacité insuffisante produit une erreur localisée.
- Un enregistrement occupe 24 octets sur la cible mesurée. `Program::len` compte les instructions exécutables. `code_bytes` comprend aussi les entrées, les descripteurs d’arguments et de réponses hôtes et les données internes. `Program::storage` détaille ces postes. Les octets de constantes immédiates et de positions source sont compris dans les enregistrements.
- Les limites restent de 64 appels imbriqués après l’entrée, 1 024 emplacements par cadre, 16 384 pour tous les cadres réunis, 2 048 pour la pile de valeurs et 64 pour un retour hôte. Les accès indirects et les indexations vérifient leurs bornes. Le dépassement d’un indice déclenche S0402 sur la projection.
- Le budget AST compte les transitions de sa pile de contrôle. La [VM](../src/bytecode/vm.rs) débite une unité par instruction, y compris les sauts arrière, les appels et les retours. Une reprise ne débite pas une deuxième fois l’appel hôte. Une instruction de copie peut déplacer plusieurs emplacements. Une opération avec un littéral scalaire à droite peut encoder ses bits directement dans l’instruction. Elle reste soumise aux contrôles de débordement et conserve l’intervalle de l’expression. Le travail de l’hôte reste hors budget.
- `emit` conserve l’[image arborescente de bootstrap](../src/emit.rs). Le bytecode VM reste interne au processus et ne se charge pas depuis un fichier.

## Comparaisons avec Rust

[Le harnais HVAC](../tests/support/hvac.rs) compile le script inchangé, accompagné des types et fonctions hôtes, en Rust 2021 avec contrôle des débordements. Les trois exécutions partagent les mêmes paramètres. Le test compare les états et la séquence des lectures, commandes de relais et journaux. L’AST et la VM comparent aussi les identifiants de fonctions et leurs arguments bruts.

| Axe de test de `tick` | Valeurs |
|---|---|
| Mode | Off, Heat, Cool, Auto |
| État précédent | Repos, chauffage, refroidissement |
| Heure | 5 h, 6 h, 21 h, 22 h |
| Température en °C | 18,49 · 18,50 · 18,99 · 19,00 · 20,49 · 20,50 · 20,99 · 21,00 · 21,01 · 21,50 · 21,51 |
| Qualité | Mesure connue de 120 s, connue de 121 s, inconnue |

Le produit donne 1 584 appels à `tick`. Le test ajoute `init` et cinq appels à `command`, dont une commande inconnue. Les 1 590 résultats concordent. Un contrôle séparé vérifie qu’un discriminant ou un booléen invalide ne déclenche aucune lecture de capteur.

[Les tests de la VM](../tests/bytecode.rs) couvrent les projections imbriquées, les arguments et retours composites, les entrées invalides, les pièges, la réinitialisation et les capacités. Le [harnais différentiel](../tests/support/differential.rs) vérifie la même requête sur les deux moteurs puis appelle une seule fois l’hôte. Avec la fonctionnalité activée, tout échec de compilation VM de ce corpus fait échouer le test. Le test CLI `unsupported_before_any_effect` vérifie séparément le rejet localisé d’une fonction inutilisée hors périmètre.

Le [harnais arithmétique](../tests/support/wide.rs) injecte les opérandes dans des paramètres de fonctions Rust compilées avec `-C overflow-checks=yes`. Ses 340 cas signés et non signés couvrent notamment les retenues, les extrêmes, les décalages de 63, 64, 127, 128 et 2⁶⁴ bits, les divisions par zéro, `MIN / -1`, le reste et la négation de `MIN`. Il vérifie la séquence des effets, les deux moitiés des résultats et les paniques natives. Les deux interpréteurs doivent aussi rendre le même code de piège et le même intervalle source. Une réponse hôte tronquée est refusée. Le test suivant repart avec un budget exact.

## Matrice locale

Exécuter `sh scripts/check-m4.sh` à la racine avec les deux chaînes installées. Le [compte rendu](validation-m4.log) donne les versions, les statuts et l’empreinte de l’image. Pour Rust 1.74, le script isole les artefacts dans `target/msrv` et utilise `RUSTUP_HOME="$PWD/target/toolchains"` si cette installation locale existe. Les configurations se succèdent pour éviter que Cargo ne remplace le binaire pendant un test du CLI.

```sh
cargo check --lib
cargo check --lib --features bytecode
cargo check --lib --no-default-features
cargo check --lib --no-default-features --features bytecode
cargo test --workspace
cargo test --workspace --release
cargo test --workspace --features bytecode
cargo test --workspace --release --features bytecode
cargo test --workspace --no-default-features
cargo test --workspace --no-default-features --features bytecode
cargo +1.74.0 test --workspace --no-default-features
cargo +1.74.0 test --workspace --no-default-features --features bytecode
cargo test fuzz_soak -- --ignored
cargo test --features bytecode fuzz_soak -- --ignored
cargo build --release
cargo build --release --features bytecode
cargo tree --edges normal,build,dev
cargo tree --edges normal,build,dev --features bytecode
sh self/regenerate.sh
git diff --exit-code -- self
sh scripts/check-host-bootstrap.sh
git diff --check
git diff experiment/bytecode-m3 --check
git diff main --check
```

Résultats par commande de test sur Rust 1.100.0, sauf indication contraire.

| Configuration | Réussis | Échoués | Ignorés |
|---|---:|---:|---:|
| Défaut, debug puis release | 212 | 0 | 2 |
| `bytecode`, debug puis release | 247 | 0 | 2 |
| Sans fonctionnalités par défaut, debug en 1.100.0 et 1.74.0 | 212 | 0 | 2 |
| Même configuration avec `bytecode`, debug en 1.100.0 et 1.74.0 | 247 | 0 | 2 |
| Deux tests longs, par configuration | 2 | 0 | 0 |

Les contrôles de bibliothèque, de construction et de formatage ciblé passent. Clippy passe avec des avertissements. Cargo liste uniquement le paquet lui-même. La régénération est stable. L’image de `tests/seed/recurse.rs` avec la fonctionnalité est identique à l’image amont. Le test des grands sauts franchit 65 535 enregistrements, vérifie les deux branches avec `u128::MAX` et réemploie le tampon après épuisement du plafond de 131 584 enregistrements. Un autre test force le redimensionnement avec 16 constructions de structure en raccourci. Voir les [mesures comparatives](benchmarks.md#jalon-4) et la [validation locale sous Linux AMD64](bootstrap.md#jalon-4).
