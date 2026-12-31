# Rustic

Rustic interprète un sous-ensemble de Rust 2021 dans des scripts `.rs`. Ce dépôt local reprend [Subrust](https://github.com/orbitalhigh/subrust) avec son historique à partir de `aa6e7e48142e7f5c3e3bf30d65a0a89eb05b89d0`. Subrust a été développé en partie pour le premier numéro d’[Orbital High](https://orbitalhigh.com).

Le paquet et le binaire s’appellent `rustic-script`, la bibliothèque `rustic_script`. Le manifeste interdit la publication. Rustic apporte les contrôles de déclarations et d’emprunts, les littéraux terminés par un point, `Self`, les fonctions associées, les opérateurs sur références partagées et `f32`. Les [résultats du jalon 1](docs/validation.md) et les [mesures](docs/benchmarks.md) délimitent la compatibilité observée avec Rust.

## Installation locale

Depuis la racine, avec Rust 1.74 ou ultérieur, utiliser les commandes suivantes.

```sh
cargo build --release
cargo install --path .
rustic-script check examples/demo.rs
rustic-script run examples/demo.rs
rustc --edition=2021 -C overflow-checks=yes examples/demo.rs -o target/demo
target/demo
```

L’exemple vérifie que le déplacement de `Point` donne 42. Il se termine silencieusement avec le code 0. Une erreur de script donne le code 1, une erreur d’utilisation le code 2. Le binaire construit suffit sur la machine cible. La vérification et l’exécution n’appellent aucun compilateur.

| Commande depuis le dépôt | Effet |
| --- | --- |
| `cargo run -- lex fichier.rs` | Lister les jetons et leurs positions |
| `cargo run -- ast fichier.rs` | Afficher l’arbre syntaxique |
| `cargo run -- check fichier.rs [none\|test\|hvac\|boot]` | Vérifier les types et les emprunts, sans exécuter |
| `cargo run -- run fichier.rs` | Appeler `main()` avec les fonctions `print_*` |
| `cargo run --release -- bench tests/data/hvac.rs hvac 20000` | Appeler `tick` avec des capteurs simulés |
| `cargo run --release -- emit tests/seed/recurse.rs boot > target/recurse.img` | Produire une image pour `sr1i` |

## Branche expérimentale

Sur `experiment/bytecode`, la fonctionnalité Cargo `bytecode` ajoute une VM à pile pour les scripts scalaires. Le moteur AST reste le choix par défaut. Les deux commandes suivantes doivent produire les mêmes neuf lignes.

```sh
cargo run --features bytecode -- run tests/data/host.rs test --engine ast
cargo run --features bytecode -- run tests/data/host.rs test --engine bytecode
```

La VM rejette les fonctionnalités absentes avant les appels hôtes, y compris les structures de `Point` et les énumérations de HVAC. Le [guide du prototype](docs/bytecode.md) décrit les limites, la réutilisation d’un programme compilé et les essais avec ou sans la fonctionnalité. Les [mesures comparatives](docs/benchmarks.md) donnent les coûts de compilation, les seuils par scénario et les tailles en mémoire.

## Intégration

La bibliothèque conserve `#![no_std]`, `#![forbid(unsafe_code)]`, des tableaux de taille fixe et zéro dépendance. L’hôte fournit les espaces de travail. `Mem` contient les jetons, les nœuds et les diagnostics. `Chk` contient les types, les résolutions et les valeurs. L’hôte peut choisir de les placer sur le tas comme dans le CLI. Prévoir une pile suffisante pour leur initialisation en debug.

```rust
use rustic_script::{check_source, CHK_INIT, MEM_INIT, EMPTY_API};

let mut mem = Box::new(MEM_INIT);
let mut chk = Box::new(CHK_INIT);
assert!(check_source("fn main() {}", &mut mem, &mut chk, &EMPTY_API));
```

Après vérification, `call` pilote `machine::start` et `machine::resume`. L’exécution se suspend aux appels externes. Le trait `Platform` fournit les effets autorisés et `HostDef` leurs signatures. Un emplacement contient un `u64`. Un `f32` utilise ses 32 bits de poids faible, un `f64` les 64 bits, un entier de 128 bits deux emplacements. Les chaînes passent par un identifiant dans `Chk`. Les entrées de l’hôte doivent respecter cette convention et la signature vérifiée.

## Dialecte et limites

- Le corpus couvre les types entiers, booléens et flottants, les déclarations, constantes, fonctions, conditions, boucles, tableaux, tranches, tuples, structures, méthodes, énumérations sans données, `match` et `assert!`. Les structures avec champs et les énumérations doivent dériver `Clone` et `Copy`. Les structures vides peuvent omettre ces dérivations. Le moteur ne modélise pas les déplacements des valeurs non `Copy`.
- Les identifiants sont ASCII. L’inférence se fait en un passage avec résolution différée des littéraux numériques. Les contextes complexes peuvent nécessiter une annotation. Sans contrainte, les flottants utilisent `f64`. Le parseur accepte au plus 64 octets significatifs par littéral décimal, hors suffixe et séparateurs. Les dépassements entiers sont contrôlés, y compris en release.
- Le contrôle d’emprunts compare les emplacements résolus et leurs projections. Les arguments restent actifs pendant l’appel. Les emprunts locaux utilisent la dernière utilisation textuelle avec prolongation prudente dans une boucle. Les champs disjoints sont distingués. Une indexation emprunte le conteneur entier. Les réaffectations de références et certaines jonctions de branches sont refusées. Ce contrôle ne modélise ni tous les déplacements, ni les durées de vie générales de Rust. Les retours déjà gérés se limitent aux emprunts dont on peut retracer la provenance et à certaines tranches statiques. Les origines ambiguës sont rejetées.
- Les traits utilisateur, génériques, fermetures, allocations du script, `async` et `unsafe` restent hors dialecte. La comparaison avec `rustc` porte sur le corpus exécuté. Elle ne constitue pas une garantie pour toute source acceptée.
- Les limites de `src/lib.rs` comprennent 65 536 jetons, 32 768 nœuds, 1 024 emplacements par cadre et 64 appels imbriqués. Le contrôle des emprunts conserve au plus 512 prêts actifs ou locaux d’une portée. Le budget AST compte une unité par transition de la pile de contrôle. Les feuilles évaluées immédiatement n’ajoutent pas de transition.
- Les capacités restent identiques avec `--no-default-features`. Le nom de fonctionnalité `profile-host` reste disponible pour les intégrations existantes. La bibliothèque est `no_std` dans les deux configurations.

## Validation et auto-hébergement

```sh
cargo check --lib
cargo check --lib --no-default-features
cargo test --workspace
cargo test --workspace --release
cargo test fuzz_soak -- --ignored
cargo tree --edges normal,build,dev
sh self/regenerate.sh
git diff --exit-code -- self
sh scripts/check-host-bootstrap.sh
git diff --check
```

Les tests différentiels compilent les extraits avec Rust 2021 et les contrôles de débordement. Le script de vérification des images exige Python 3, un compilateur C LP64 et Rust. Il compile `sr0i` avec le compilateur C de l’hôte dans une arborescence privée sous `target/`. Les libellés historiques des scripts internes évoquent la graine même dans ce mode.

Pour reconstruire depuis la graine, utiliser `sh subrust-boot/bootstrap-all.sh` sur Linux x86-64 avec les outils GNU, `bc`, Python 3, Rust et un compilateur C. La chaîne AMD64 construit `sr0i`, qui peut exécuter `sr1i` sur une image. Le binaire complet reste construit par Rust. Voir [REPLAY.md](subrust-boot/REPLAY.md) pour les outils d’origine. Les programmes adaptés de `self/` emploient des capacités miniatures. Le vérificateur de graine refuse les programmes avec emprunts, les littéraux flottants et le type `f32`. Le format d’image ne fournit pas d’opérations `f32`.

## Licences

Le code est disponible au choix sous [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE). Les outils tiers conservés dans `subrust-boot/vendor/` gardent leurs propres licences et attributions. Voir [NOTICE](NOTICE).
