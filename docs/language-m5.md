# Jalon 5 — variantes et propagation

**Le script commun donne les sept résultats attendus sur l’AST, la VM et Rust natif.** Le [candidat d’intégration de M4](integration-m4.md) reste utilisable indépendamment de ce travail. Il conserve son propre verdict et ses limites.

| Étape | Révision locale |
|---|---|
| Départ de `main` | `ebac16b2e1a425deb83916c0d27b7c9dc3e68a1f` |
| M4 livré et rejoué | `67d5d44d59670c8ddb63f18d6b8a077c93113e34` |
| Candidat `integration/bytecode-m4` | `c72b54999be831d6f4a6cc4be3ee4fdf2662fe10` |
| Libération des tables dans le CLI VM | `f4600ad` |
| Contrôle des deux moitiés des motifs entiers | `f100368` |
| Première campagne avant optimisation de l’AST | `aba9df2dba2576ebce230d9c20818d39675791d3` |
| Code et tests livrés sur `experiment/language-m5`, référence de la campagne | `db9a92c5907733d3d2cdad910764e37b5d4dadeb` |

Les commits de relevés et de documentation suivent la révision mesurée. Les commandes suivantes donnent les têtes complètes et contrôlent que les sources exécutées, la configuration et les entrées sont identiques à cette révision.

```sh
git rev-parse integration/bytecode-m4 experiment/language-m5
git diff --exit-code db9a92c experiment/language-m5 -- Cargo.toml Cargo.lock .cargo src tests self examples
```

## Essai direct

```sh
cargo build --release --locked --features bytecode
target/release/rustic-script run examples/errors.rs none --engine ast
target/release/rustic-script run examples/errors.rs none --engine bytecode
rustc --edition=2021 -C overflow-checks=yes examples/errors.rs -o target/errors-native
target/errors-native
rustc +1.74.0 --edition=2021 -C overflow-checks=yes examples/errors.rs -o target/errors-msrv
target/errors-msrv
```

Les deux commandes utilisant `+1.74.0` supposent la chaîne installée avec rustup. Sur le Mac de validation, elle est également disponible dans `target/toolchains`. Dans ce cas, préfixer les commandes `rustc +1.74.0` par `RUSTUP_HOME="$PWD/target/toolchains"`, comme le fait le script de validation pour Cargo.

Le [fichier commun](../examples/errors.rs) conserve `Fault`, `at`, `pair`, `checked`, `total` et `report` à l’identique. Seul le pilote `main` ajoute des tableaux typés, la déstructuration des résultats et les assertions. Les commandes réussissent sans sortie. Les tests emploient `rustc` comme référence indépendante. Rustic vérifie et exécute les scripts sans lancer de compilateur externe.

| Entrée | Valeur de `report` | Contrôle |
|---|---|---|
| `[]` | `(1, 0)` | Premier élément absent |
| `[7]` | `(1, 0)` | Second élément absent |
| `[0]` | `(1, 0)` | La paire est vérifiée avant les zéros |
| `[0, 0]` | `(2, 0)` | Première erreur conservée |
| `[7, 0]` | `(2, 1)` | Indice du second élément préservé |
| `[20, 22]` | `(0, 42)` | Somme nominale |
| `[u64::MAX, 1]` | `(0, 18446744073709551616)` | Report dans la moitié haute du `u128` |

## Compatibilité et limites

### Types et constructeurs

La [référence sur les énumérations](https://doc.rust-lang.org/reference/items/enumerations.html) distingue les variantes unitaires, positionnelles et à champs nommés. Rustic retient les deux premières. Un type utilisateur doit dériver `Copy` et `Clone`. Les champs positionnels sont possédés et copiables. Ils peuvent notamment contenir des structures, tableaux, tuples et variantes imbriquées. Le vérificateur rejette les références, les tranches et les chaînes comme charges utiles, les champs nommés et les cycles de taille infinie. Deux types portant les mêmes noms de variantes restent distincts.

`Option<T>` et `Result<T,E>` sont intégrés. Le vérificateur réutilise une instance si la famille et les paramètres correspondent. Le type peut provenir d’une annotation, d’une signature de paramètre ou du retour attendu. Avec une valeur concrète, `Some(1u64)` se suffit à lui-même. Écrire par exemple `let x: Option<u64> = None` ou `Err::<u64, Fault>(Fault::Missing)` si le contexte ne donne pas les paramètres. L’inférence reste locale et peut fixer un entier non contraint à `i32` avant un usage ultérieur. Il n’y a ni types génériques utilisateur, ni traits, ni bibliothèque de méthodes pour ces familles.

Les tests couvrent les noms courts, `Option::Some`, `Option::None`, `Result::Ok`, `Result::Err`, les arguments explicites du constructeur et `Option::<u128>::Some`. Les fermetures de types dans `Option<Option<u64>>=...` sont séparées dans leur contexte. Les opérateurs de décalage `>>` et `>>=` restent disponibles.

### Motifs

Comme dans la [référence sur match](https://doc.rust-lang.org/reference/expressions/match-expr.html), le sujet est évalué une fois. Le premier bras compatible gagne. Chaque liaison est locale à son bras. Le test différentiel `parity_positional_payloads_and_order` observe la trace du sujet puis celle du seul bras retenu, y compris après copie d’une variante réunissant une structure, un tableau, un entier non signé et un entier signé sur 128 bits.

Une liaison ou un joker couvre tout le champ. Un littéral seul ne le couvre pas. Pour une variante à un champ, le vérificateur regroupe les motifs par discriminant et examine récursivement la couverture des types imbriqués et des booléens. Cela permet par exemple de couvrir `Err` par `Err(Fault::Missing)` et `Err(Fault::ZeroAt(i))`. Pour plusieurs champs, prévoir un bras couvrant la variante entière ou un joker global. Les alternatives sans liaison sont admises. Les alternatives avec liaisons, les gardes et les plages ne sont pas prises en charge. La preuve utilise un masque de 64 discriminants par niveau et un budget de travail borné. Au-delà du masque, prévoir un motif global.

La livraison M4 rejette les deux littéraux de l’exemple suivant avec S0311. Un joker seul sur le même sujet passe alors sur l’AST et échoue à la génération VM. M5 exécute les deux formes. Les deux valeurs comparées ont les mêmes 64 bits faibles. Le [test signé et non signé](../tests/parity_tests.rs) couvre aussi les extrêmes, dont `i128::MIN` écrit en littéral négatif.

```rust
fn decode(x: u128) -> u64 {
    match x { 7 => 1, 18446744073709551623 => 2, _ => 0 }
}
```

Un motif littéral compare les deux mots, y compris à l’intérieur d’une variante. Transporter un `u128` dans `Some` ou `Ok` n’impose aucune comparaison. Les chemins associés tels que `u128::MAX` restent utilisables comme expressions, mais leur emploi comme motif est refusé avec S0311. Les constantes 128 bits du langage de compilation restent hors périmètre.

### Propagation et hôte

La [référence sur la propagation](https://doc.rust-lang.org/reference/expressions/operator-expr.html#the-try-propagation-expression) guide le traitement postfixé de `?`. Le succès extrait la charge utile. L’absence et l’erreur font retourner la fonction courante, même dans une boucle ou un argument de fonction. Le résultat de succès de l’appelant peut avoir une autre taille. Pour `Result`, Rustic exige le même type d’erreur. Ainsi, convertir implicitement une erreur `u8` en `u64` via `From` est valide en Rust et refusé ici. Les deux familles ne se mélangent pas directement.

Le [test de suspension](../tests/language_m5.rs) reprend les signatures hôtes `sample(u64) -> u64` et `event(u64, bool)`. L’opérande de `?` est au milieu des arguments de `add`, dans une boucle. La comparaison native enregistre les mêmes événements.

| Réponse à `sample(9)` | Ordre exact des effets, tous les événements portent `true` | Valeur finale de l’appelant |
|---|---|---:|
| 39 | `event(10)`, `sample(9)`, `event(20)`, `event(25)`, `event(30)` | 42 |
| 0 | `event(10)`, `sample(9)`, `event(30)` | 101 |

La seconde réponse produit `Err(Fault::ZeroAt(1))`. L’appelant reçoit cette valeur et continue. La fin est `RAN_DONE`. Les violations de bornes, de budget, de pile, de protocole hôte et les erreurs internes gardent le canal `RAN_TRAP`. Les tests provoquent en particulier S0402 et S0403 puis réutilisent l’instance pour un succès. L’AST compte des transitions, la VM des instructions. Les budgets ne sont pas interchangeables.

## Représentation bornée

Un premier `u64` indique le discriminant. Les variantes utilisateur sont numérotées à partir de zéro par ordre de déclaration. Le reste réserve la largeur maximale des champs concaténés. Un entier de 128 bits utilise le mot bas puis le mot haut. Le remplissage inactif est mis à zéro, même après une variante plus longue et pendant la propagation. Ce format appartient à Rustic et ne prétend pas reproduire l’ABI mémoire de Rust.

| Type | Valeur | Emplacements |
|---|---|---|
| `Option<u64>` | `None` | `[0, 0]` |
| `Option<u64>` | `Some(0)` | `[1, 0]` |
| `Result<u64,u64>` | `Ok(0)` | `[0, 0]` |
| `Result<u64,u64>` | `Err(0)` | `[1, 0]` |
| `Result<u128,Fault>` | `Ok(1u128 << 64)` | `[0, 0, 1]` |
| `Result<u128,Fault>` | `Err(Fault::ZeroAt(1))` | `[1, 1, 1]` |

Les paramètres externes utilisent des descripteurs non exécutables dans `Program`. Le nombre de mots d’arguments est distinct de la longueur des descripteurs. Une somme de plusieurs mots décrit chaque alternative par sa largeur active et ses sous-descripteurs. La VM vérifie le tag avant les champs, les scalaires actifs et le remplissage. Les décalages et largeurs des opérations internes sont déjà compilés. Le protocole d’appel des fonctions hôtes reste inchangé.

La capacité est de 64 types d’énumérations, instances intégrées comprises, 1 024 mots par cadre, 2 048 sur la pile de valeurs et 64 niveaux d’appels. La profondeur syntaxique est bornée à 64. La compilation échoue avant les effets si le tampon fourni est trop petit. Les tests couvrent la bonne taille à un enregistrement près, l’épuisement des types, le champ de 1 024 mots qui dépasse le cadre une fois le tag ajouté, les discriminants ou booléens invalides, les résidus non nuls et 16 séries de passages de variantes longues à courtes sur les mêmes piles.

Le [programme de contrôle des limites](m5/limits.rs) complète les tests automatisés. Un paramètre `Option<[u64; 1023]>` remplit exactement les 1 024 emplacements du cadre. Il vérifie aussi la propagation de `Option<()>` et 512 séries de trois résultats dans un tableau de structures. Les 1 536 résultats sont contrôlés par les mêmes assertions sous Rust 1.74, sur l’AST et sur la VM.

```sh
rustc +1.74.0 --edition=2021 -C overflow-checks=yes docs/m5/limits.rs -o target/limits
target/limits
target/release/rustic-script run docs/m5/limits.rs none --engine ast
target/release/rustic-script run docs/m5/limits.rs none --engine bytecode
```

Depuis `f4600ad`, le CLI VM copie les chaînes actives et conserve les noms pointant dans la source. Il libère les deux tables avant de créer les piles. Le test `detached_cli_prints_strings_and_locates_traps` vérifie la chaîne imprimée, le message d’assertion et la position **3:5** après libération. Le [bilan mémoire](m5/performance.md#mémoire-hvac) distingue réservation, occupation, structures vivantes et RSS. La génération d’images de [bootstrap](bootstrap.md#jalon-5) conserve le sous-ensemble historique.

## Validation

Le [journal local](m5/validation.log) et l’[audit par nom](m5/audit.log) portent sur macOS ARM64. Les totaux excluent les deux tests longs, exécutés séparément. Les deux premières colonnes de résultats concernent le candidat, les deux suivantes le code de M5.

| Contrôle | M4 AST | M4 avec VM | M5 AST | M5 avec VM |
|---|---:|---:|---:|---:|
| Debug et release, par configuration | 214 | 249 | 224 | 260 |
| Sans fonctionnalités par défaut, debug | 214 | 249 | 224 | 260 |
| Rust 1.74.0 sans fonctionnalités par défaut | 214 | 249 | 224 | 260 |
| Tests longs `fuzz_soak` et `seed_fuzz_soak` | 2 | 2 | 2 | 2 |
| Avertissements Clippy existants | 45 | 46 | 45 | 46 |
| Nouveaux avertissements Clippy | 0 | 0 | 0 | 0 |

M5 passe aussi en release sans fonctionnalités par défaut dans les deux configurations. L’audit suit les noms avec multiplicité, tests ignorés compris. Les 212 et 247 cas de M4 restent présents. Deux attentes du langage changent pour autoriser `?` et les variantes positionnelles. Le test de refus VM utilise désormais un dépassement de capacité à la place du joker sur 128 bits. Les tests couvrent toujours Point à 42, [1 590 cas HVAC](../tests/support/hvac.rs) et [340 cas arithmétiques sur 128 bits](../tests/support/wide.rs). Les 45 avertissements AST sont hérités de `main`. Le 46ᵉ, `large_const_arrays` pour `STACKS_INIT`, est déjà présent sur la livraison M4. Le graphe Cargo ne comporte que le paquet local. Le cœur reste `no_std`, sans allocation dynamique et avec `forbid(unsafe_code)`.

Les 19 [rejets indépendants](../tests/language_m5.rs) placent `print_u64(42)` au début de `main`. La vérification contrôle le premier diagnostic, la position source, l’échec du CLI et la sortie vide sur chaque moteur disponible. Les cas communs sont aussi soumis séparément à Rust. Dix exemples supplémentaires sont acceptés par Rust et explicitement refusés par le dialecte. Les limites de capacité propres au dialecte ont leurs propres tests.

| Cause | Rustic | Rust |
|---|---|---|
| Bras manquant, motif littéral insuffisant, variante imbriquée oubliée | S0310 | E0004 |
| Mauvaise arité d’un constructeur ou d’un motif | S0305 | E0061 ou E0023 |
| `let x = None` ou succès inconnu de `Err` | S0332 | E0282 |
| `?` hors fonction compatible, sur un entier ou entre familles | S0333 | E0277 |
| Types d’erreur distincts sans conversion | S0334 | E0277 |
| Emprunt mutable alors que l’emprunt partagé reste vivant | S0330 | E0502 |
| Type nominal de motif ou valeur incompatible | S0311 ou S0306 | E0308 |
| Liaison hors portée ou répétée | S0302 ou S0301 | E0425 ou E0416 |
| Cycle direct ou indirect de taille infinie | S031E | E0072 |
| Champs nommés, conversion d’erreur via `From`, couverture complexe | S032C, S0334 ou S0335 | Accepté |

### Reproduction

```sh
sh scripts/check-m4.sh
cargo test --release --no-default-features --workspace
cargo test --release --no-default-features --workspace --features bytecode
cargo test --features bytecode --test language_m5 --test parity_tests
python3 scripts/audit-m5.py --revision db9a92c
rustfmt --edition 2021 --check src/check/variants.rs src/parse/variants.rs src/machine/variants.rs tests/language_m5.rs tests/engine_selection.rs
git diff --check integration/bytecode-m4 experiment/language-m5
```

Les [mesures natives et leurs séries brutes](m5/performance.md) distinguent les campagnes avant et après l’optimisation de l’AST. Le [bootstrap Linux AMD64](bootstrap.md#jalon-5) est exécuté localement sous QEMU. Les durées de l’invité sont exclues des mesures. Aucune CI distante, publication ni modification des branches de départ. Le verdict fonctionnel est favorable dans ce périmètre. L’AST reste le choix par défaut et la VM exige une sélection explicite.
