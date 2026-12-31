# Validation de Rustic

Les contrôles du [candidat M4](integration-m4.md) et du [langage M5](language-m5.md#validation) ont chacun leur verdict. Les [noms de tests et diagnostics Clippy](m5/audit.log) sont comparés entre les instantanés Git. Le [journal de la matrice M5](m5/validation.log) et les [journaux Linux AMD64](bootstrap.md#jalon-5) distinguent les contrôles natifs des contrôles sous émulation.

## Jalon 1

Dépôt local `/Users/vincent/Developer/repos/rustic`. Le jalon 1 correspond à `43b219871278f2036d8f1a52b6b848fc14d429fa`. Les échecs de configuration et l’absence de Linux décrits ici sont historiques. Le [suivi sur main](bootstrap.md) présente le correctif et la validation AMD64 du jalon 3. Base [Subrust aa6e7e48142e7f5c3e3bf30d65a0a89eb05b89d0](https://github.com/orbitalhigh/subrust/commit/aa6e7e48142e7f5c3e3bf30d65a0a89eb05b89d0), identique à la tête amont observée lors du clonage. Historique, licences et NOTICE conservés. Le distant `upstream` a son URL de push désactivée. Aucun dépôt distant de destination, aucune publication.

## Reproduction et parité

Les [tickets 2 à 8](https://github.com/orbitalhigh/subrust/issues) ont été relus et reproduits avec le binaire amont. Les tests de régression sont dans `tests/parity_tests.rs` et se lancent avec `cargo test --test parity_tests ticket`. Ils comparent le résultat standard et la présence d’un piège à la sortie et à l’échec du binaire Rust. Les négatifs exigent le code de diagnostic et un intervalle source dans Rustic, puis l’erreur attendue dans Rust. Les frontières lexicales sont testées séparément dans `tests/lex_tests.rs`, suivant la [grammaire Rust](https://doc.rust-lang.org/reference/tokens.html#floating-point-literals).

| Ticket | Statut du cœur natif | Avant → après et couverture | Commit |
|---|---|---|---|
| 3 | Corrigé et vérifié | Champs et paramètres doublés acceptés → S030D et S0301 sur la seconde déclaration, position de la première. `ticket3_fields`, `ticket3_parameters`, y compris méthodes, masquage et `_`. | a452ae3 |
| 7 | Corrigé et vérifié | `1.` provoquait S0201 → jeton flottant, y compris en fin de flux. `ticket7_trailing_dot`, `numbers`. Fractions, exposants, plages et accès par point déjà conformes. | 569e414 |
| 5 | Corrigé et vérifié | `Self` réservé S0206 → type de chaque bloc, hors contexte S032F. `ticket5_self_type`. | e78e439 |
| 6 | Corrigé et vérifié | Receveur obligatoire S0329 → constructeur de structure vide et `Point` donnent les résultats Rust. Corps sans valeur S0306, appel par point S0329. `ticket6_constructor`, `ticket6_resolution`. | 4d2667a |
| 2 | Corrigé et vérifié sur le périmètre des appels | Aliases mutables acceptés → S0330 avant exécution. `ticket2_places`, `ticket2_loan_end`, `ticket2_reference_provenance`. Les cas disjoints passaient déjà. Les retours existaient en amont. Les origines ambiguës et locales, même via un appel, sont refusées. Restrictions du contrôle dans le README. | 1b0efb6, 01ea7cb |
| 4 | Corrigé et vérifié | S0306 → 42 dans les trois combinaisons. `ticket4_forward`, `ticket4_rejections` couvrent aussi les opérateurs non commutatifs, bits, décalages et comparaisons. Les comparaisons mixtes valeur/référence restent invalides. | 4e8fe87 |
| 8 | Corrigé et vérifié en natif, bootstrap partiel | S0107 et S0309 → `f32` sur un emplacement. `ticket8_bits`, `ticket8_mixed_widths`, `ticket8_host_round_trip`, `f32_generated_bits` avec 128 calculs. Arrondis directs, zéros signés, sous-normaux, infinis et catégorie NaN vérifiés. | 67aa3ff, 01ea7cb |

## Exécutions

Les totaux portent sur les tests Cargo, sans recompter les sous-cas des corpus. L’oracle utilise `rustc --edition=2021 -C overflow-checks=yes` ou l’orthographe équivalente `on`. Le profil de parité autorise les pièges arithmétiques au lieu de les arrêter au lint de compilation.

| Révision et commande | Réussis | Échoués | Ignorés |
|---|---:|---:|---:|
| Amont, debug avec pile de 16 Mio et release, par profil | 192 | 0 | 2 |
| Renommage c3691c6 avec même pile, par profil | 192 | 0 | 2 |
| Jalon 1, `cargo test --workspace` | 207 | 0 | 2 |
| Jalon 1, `cargo test --workspace --release` | 207 | 0 | 2 |
| Jalon 1, `cargo +1.74.0 test --workspace` | 207 | 0 | 2 |
| Amont puis jalon 1, `cargo test fuzz_soak -- --ignored`, par révision | 2 | 0 | 0 |

Les suites couvrent notamment les 13 programmes de graine, 69 tests de parité, les trois tests d’auto-hébergement et les corpus générés. Les deux tests longs utilisent chacun 40 graines par défaut. Les cinq commandes `cargo check --lib`, `cargo build --release`, `cargo tree --edges normal,build,dev`, `git diff --check` et `sh self/regenerate.sh && git diff --exit-code -- self` passent. Cargo ne liste que le paquet lui-même.

- En amont, le premier essai debug s’arrêtait par débordement de pile sur `seed_corpus`. La relance avec `RUST_MIN_STACK=16777216` passe. Le dépôt fixe cette valeur par défaut dans `.cargo/config.toml` depuis 2a77f26. Le harnais amont utilisait aussi `LazyLock` dans les extraits compilés, indisponible en 1.74. Remplacement par `OnceLock` dans 685a677.
- `cargo check --lib --no-default-features` échoue avant et après le portage pour les imports `CAP_*` absents sans profil. Aucun contrôle CI ne dépend de cette configuration.
- `cargo run -- check examples/demo.rs`, `cargo run -- run examples/demo.rs` et la compilation/exécution native avec contrôles de débordement donnent le code 0. Le script à deux `&mut x` donne le code 1, S0330 sur le second argument.
- `sh scripts/check-host-bootstrap.sh` passe les comparaisons de 8 programmes de base, 21 programmes du dialecte, le vérificateur embarqué, 4 entrées du vérificateur sur flux, 13 images natives et 7 images produites à travers les deux interpréteurs. L’image de `tests/seed/recurse.rs` est identique à celle du binaire amont. Les anciens identifiants sont conservés.
- **Bloqué sur cette plateforme** — le lanceur de `sh subrust-boot/bootstrap-all.sh` est un ELF Linux AMD64. L’hôte macOS ARM64 ne dispose pas d’environnement Linux x86-64. La reconstruction depuis hex0, M2-Planet, P1pp et le backend assembleur f64 ne sont donc pas validés localement. Les essais précédents utilisent le compilateur C hôte.
- **Partiel pour la graine** — le générateur a été réparé dans 1d34033 et l’émetteur maintenu sous la limite de nœuds dans 7d0ddd0. La version miniature ne dispose pas de la pile d’emprunts ni des parseurs flottants de `core`. Le format de `sr1i` ne représente pas les opérations `f32`. Les refus sont distincts des erreurs de Rust.
