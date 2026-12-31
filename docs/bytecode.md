# Jalon 3 — VM à bytecode

Le travail se trouve sur `experiment/bytecode-m3`. La branche `experiment/bytecode` conserve le jalon 2 au commit `0d18be0ede315e902d15d58312ba9784fabddb45`. L’AST reste le moteur par défaut. La VM se construit avec `--features bytecode`, avec ou sans les fonctionnalités par défaut.

## Reproduire les deux exemples

```sh
cargo build --release --features bytecode
for engine in ast bytecode
do
    target/release/rustic-script run examples/demo.rs none --engine "$engine"
    target/release/rustic-script run tests/data/hvac.rs hvac --engine "$engine"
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

Les tranches de longueur dynamique, tuples, opérations sur entiers de 128 bits et variantes avec données restent hors du prototype. Les restrictions de vérification des emprunts du [dialecte commun](../README.md) s’appliquent en amont. L’hôte ne peut pas fabriquer une référence en passant un entier à une entrée qui attend un emprunt. Ces fonctions se font appeler depuis le script. Le corpus donne une couverture précise de la compatibilité avec Rust.

## Séparation des mémoires

Le [compilateur](../src/bytecode/compile.rs) transforme les nœuds déjà vérifiés. Il réutilise les résolutions de `Chk` pour les types, les indices des fonctions, les emplacements et les projections. Les signatures des appels et les effets sur la pile sont vérifiés avant l’exécution. Les cibles de saut restent dans la même fonction et ne peuvent pas atteindre les descripteurs de données.

| Durée de vie | Données et propriétaire |
|---|---|
| Compilation | Le texte, `Mem`, `Chk` et `HostDef` sont fournis par l’appelant. Résoudre les indices d’entrée avec `fn_find_name` avant de recycler ces tables. |
| Programme partagé | `Program` emprunte uniquement le tampon d’instructions immuable. Il conserve la table d’entrée et les tailles de cadres. Les enregistrements contiennent directement les constantes, intervalles source et types des emplacements externes. |
| Chaînes facultatives | `Strings::copy_from` copie uniquement les `chk.str_n` entrées et `chk.pool_n` octets utilisés dans deux tranches fournies par l’hôte. Conserver cette copie pour décoder les identifiants ou les messages d’assertion une fois `Chk` libéré. Garder le texte si l’affichage des lignes source est souhaité. |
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

- `code_capacity` réserve quatre enregistrements par nœud et un par fonction, puis ajoute la taille des paramètres composites, des retours hôtes composites et des copies de constantes composites. Le plafond du CLI est de 131 584 enregistrements. Une capacité insuffisante produit une erreur localisée. Les intégrateurs peuvent fournir un tampon plus petit.
- Un enregistrement occupe 24 octets sur la cible mesurée. `Program::len` compte les instructions exécutables. `code_bytes` inclut aussi les descripteurs. Les descripteurs transportent les types des entrées et des réponses hôtes et ne sont jamais exécutés.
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

[Les tests de la VM](../tests/bytecode.rs) couvrent les projections imbriquées, les arguments et retours composites, les entrées invalides, les pièges, la réinitialisation et les capacités. Le [harnais différentiel](../tests/support/differential.rs) vérifie la même requête sur les deux moteurs puis appelle une seule fois l’hôte. Pour les programmes hors périmètre, il exige un diagnostic explicite et maintient la comparaison AST contre Rust. Les scénarios admis sont énumérés dans ce harnais pour détecter les pertes de couverture.

## Matrice locale

```sh
cargo check --lib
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
git diff main --check
```

Résultats par commande de test sur Rust 1.100.0, sauf indication contraire.

| Configuration | Réussis | Échoués | Ignorés |
|---|---:|---:|---:|
| Défaut, debug puis release | 208 | 0 | 2 |
| `bytecode`, debug puis release | 233 | 0 | 2 |
| Sans fonctionnalités par défaut, debug en 1.100.0 et 1.74.0 | 208 | 0 | 2 |
| Même configuration avec `bytecode`, debug en 1.100.0 et 1.74.0 | 233 | 0 | 2 |
| Deux tests longs, par configuration | 2 | 0 | 0 |

Les contrôles de bibliothèque et de construction passent. Cargo liste uniquement le paquet lui-même. La régénération est stable. L’image de `tests/seed/recurse.rs` avec la fonctionnalité est identique à l’image amont. Voir les [mesures comparatives](benchmarks.md) pour le coût en temps et en mémoire et le [journal de validation Linux](bootstrap.md) pour le bootstrap de la branche principale.
