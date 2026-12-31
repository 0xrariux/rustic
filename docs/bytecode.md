# Jalon 2 — moteur expérimental

La branche locale `experiment/bytecode` part de `main` au commit `43b219871278f2036d8f1a52b6b848fc14d429fa`. Le moteur AST reste sélectionné par défaut, même dans un binaire construit avec la fonctionnalité. La [comparaison des temps et de la mémoire](benchmarks.md) utilise les deux chemins de ce même binaire.

## Utilisation

```sh
cargo run --features bytecode -- run tests/data/host.rs test --engine ast
cargo run --features bytecode -- run tests/data/host.rs test --engine bytecode
cargo run --release --features bytecode -- bench tests/data/compute.rs none 20000 --engine bytecode
```

Le sélecteur s’applique à `run` et `bench`. Le CLI refuse une sélection inconnue ou dupliquée, ainsi que l’option en l’absence de la fonctionnalité. Un programme qui échoue à la compilation bytecode produit une erreur avec fichier, ligne, colonne et extrait, avant tout appel à `Platform`. Le CLI ne le relance jamais sur un autre moteur.

| Opération | Périmètre du prototype |
|---|---|
| Valeurs | Constantes scalaires, variables locales, entiers sur un emplacement, booléens, `f32`, `f64` et identifiants de chaînes |
| Calcul | Arithmétique contrôlée, bits, comparaisons, conversions, méthodes numériques, court-circuit de `&&` et `\|\|` |
| Contrôle | `if`, `while`, `loop`, plages `for` inclusives ou exclusives, `break`, `continue`, appels, récursion, `return`, `assert!` |
| Hôte | Arguments scalaires, retour vide ou scalaire, suspension, reprise et propagation d’un échec |

Les structures, énumérations, blocs `impl`, références, tableaux, tranches, tuples, entiers de 128 bits et `match` sortent du périmètre. Certaines formes de blocs divergents avec opérandes temporaires sont aussi refusées si la hauteur de pile ne concorde pas. Le compilateur parcourt toutes les fonctions, même celles qui ne sont jamais appelées. `examples/demo.rs` et `tests/data/hvac.rs` utilisent donc l’AST. Aucun résultat de performance VM n’est attribué à ces deux scripts.

## Chemin d’exécution

1. `check_source` construit `Mem` et `Chk`. L’[interpréteur AST](../src/machine.rs) parcourt les nœuds vérifiés avec des piles explicites. L’[émetteur historique](../src/emit.rs) écrit une image arborescente pour `sr1i`. La commande `emit` garde ce chemin et ses identifiants.
2. [`bytecode::compile`](../src/bytecode/compile.rs) reçoit les mêmes tables et signatures hôtes. Il traduit les fonctions vérifiées en instructions linéaires. Il n’a pas accès au texte. Les types, positions des variables dans les cadres, indices des constantes et fonctions viennent de `Chk`. Chaque instruction conserve l’indice du nœud d’origine pour retrouver l’intervalle source dans `Mem`.
3. La génération vérifie les types attendus, les signatures, les emplacements et l’effet de chaque opération sur la pile. Après résolution des branchements, le vérificateur contrôle les deux successeurs, la hauteur à chaque jonction et les bornes de la fonction. L’API suppose un couple `Mem` et `Chk` issu d’une vérification réussie avec le même `HostDef`. Les champs des instructions restent privés. Le programme emprunte son code immuable et les tables vérifiées. Il n’existe aucun chargeur d’images VM.
4. La [VM](../src/bytecode/vm.rs) réutilise les emplacements `u64`, `ce_bin`, `un_op`, `cast_bits`, les opérations saturantes et modulaires, `Diag` et `Platform`. `start` remet à zéro les piles logiques, les données du cadre, le résultat, le piège et le budget. Chaque appel initialise son cadre. `request` expose la fonction demandée, ses arguments et la largeur du retour. `resume` valide la réponse. `call` pilote ce cycle pour un hôte synchrone. Une erreur de l’hôte arrête l’exécution sans rejouer les effets déjà produits.

### Un programme et deux jeux d’entrées

Le code suivant place les grands tampons dans des `Box` du côté hôte. La bibliothèque reste `no_std`, sans allocation dynamique et sans `unsafe`. Chaque instance a besoin de ses propres piles. Les tables et le code peuvent être partagés.

```rust
use rustic_script::{bytecode::*, check::fn_find_name, *};

fn main() {
    let source = "fn double(n: u64) -> u64 { n * 2 }";
    let mut mem = Box::new(MEM_INIT);
    let mut chk = Box::new(CHK_INIT);
    assert!(check_source(source, &mut mem, &mut chk, &EMPTY_API));
    let entry = fn_find_name(source, &mem, &chk, "double");
    let mut code = [EMPTY; 16];
    let program = compile(&mem, &chk, &EMPTY_API, &mut code).unwrap();
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    for n in [7, 21] {
        assert_eq!(vm.start(entry, &[n], 100), RAN_DONE);
        assert_eq!(vm.result(), &[2 * n]);
    }
}
```

### Limites

Le budget AST débite les transitions de sa pile de contrôle. La VM débite une unité par instruction, y compris les sauts arrière, les appels et les retours. Une suspension débite l’instruction hôte une seule fois. La reprise conserve le budget restant. Les deux unités mesurent des travaux différents. Aucune ne plafonne le temps passé dans l’hôte.

Les deux moteurs acceptent 64 appels imbriqués après l’entrée, 1 024 emplacements par cadre, 16 384 pour l’ensemble des cadres et 2 048 pour les valeurs. L’AST dispose de 1 024 emplacements de contrôle. La VM remplace cette pile par un compteur d’instruction et une pile de cadres d’appel. Elle contrôle aussi les capacités dynamiques lors des appels, des empilements et des reprises. Le tampon d’instructions appartient à l’appelant. Le CLI réserve `4 × node_n + fn_n` instructions. Un dépassement de code est une erreur de compilation localisée.

## Vérification

```sh
cargo check --lib
cargo check --lib --features bytecode
cargo test --workspace
cargo test --workspace --release
cargo test --workspace --features bytecode
cargo test --workspace --release --features bytecode
cargo +1.74.0 test --workspace --features bytecode
cargo test fuzz_soak -- --ignored
cargo test --features bytecode fuzz_soak -- --ignored
cargo build --release
cargo build --release --features bytecode
cargo tree --edges normal,build,dev
cargo tree --edges normal,build,dev --features bytecode
sh self/regenerate.sh
git diff --exit-code -- self
sh scripts/check-host-bootstrap.sh
git diff main --check
```

| Configuration sur la branche expérimentale | Réussis | Échoués | Ignorés |
|---|---:|---:|---:|
| Défaut, debug puis release, par profil | 208 | 0 | 2 |
| `bytecode`, debug puis release, par profil | 222 | 0 | 2 |
| `bytecode`, Rust 1.74.0, debug | 222 | 0 | 2 |
| Fuzzing long, par configuration | 2 | 0 | 0 |

- [Les tests ciblés](../tests/bytecode.rs) couvrent les valeurs de retour, l’ordre des appels et leurs arguments, les pièges localisés, les reprises et les exécutions successives. Les limites de travail, profondeur, code, valeurs et cadres sont vérifiées séparément. Un test interne injecte des cibles de saut et des hauteurs incohérentes.
- [Le harnais différentiel](../tests/support/differential.rs) compare les requêtes des deux moteurs avant de solliciter une seule fois l’hôte de test. L’ordre, les identifiants, les arguments bruts et la largeur des réponses doivent concorder. Il réutilise l’oracle `rustc` du dépôt sur la sortie et les paniques. Ce contrôle couvre les 13 programmes de graine, les lots de graine générés, 128 calculs `f32`, le retour hôte `f32` et les scénarios scalaires du corpus de parité. Pour les sources hors périmètre, le harnais exige un refus explicite et conserve le test AST contre Rust.
- L’essai des boucles imbriquées a révélé une largeur perdue pour `let mut n = 255; n += 1u8;`. Sur le jalon 1, l’AST obtenait 256. Depuis `0a56cde` sur cette branche, le vérificateur propage la largeur à la cible de l’affectation. Les deux moteurs signalent S0401 à l’opération et le binaire Rust panique avec les contrôles activés. `parity_inferred_assignment_overflow` explique le test supplémentaire sans fonctionnalité.
- La régénération est stable. Les cinq vérifications avec le compilateur C de l’hôte repassent. L’image `emit tests/seed/recurse.rs boot` produite avec la fonctionnalité est identique octet par octet à celle de l’amont. Les [limitations de plateforme et de profil](validation.md) demeurent. `cargo check --lib --no-default-features` échoue pour les capacités absentes, avec ou sans `bytecode`. Les deux arbres Cargo se limitent à `rustic-script`.
