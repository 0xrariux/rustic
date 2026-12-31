# Candidat M4 avec VM optionnelle

La branche locale `integration/bytecode-m4` part de `main` à `ebac16b2e1a425deb83916c0d27b7c9dc3e68a1f`. Ce commit était déjà ancêtre de la livraison M4 `67d5d44d59670c8ddb63f18d6b8a077c93113e34`. Une avance rapide préserve les deux historiques. Le candidat testé `45786c13460b4db427beba0fbd859a30f5b91eae` ajoute uniquement les [contrôles de sélection](../tests/engine_selection.rs). La référence de performance pour le jalon suivant est la livraison complète de M4.

## Audit

Les préfixes des deux révisions M4 désignent chacun un seul objet. Le delta depuis la [campagne](benchmarks.md#jalon-4) ajoute des documents, des relevés, deux outils de mesure de mémoire et remplace le tampon fixe de 4 096 enregistrements d’un test par `code_capacity`. Le code exécuté, les profils, les entrées et les scripts de chronométrage sont identiques. Les CSV historiques restent inchangés.

```sh
git merge-base --is-ancestor 674fe81 67d5d44
git diff --stat 674fe81..67d5d44
git diff 674fe81..67d5d44
git diff --exit-code 674fe81 67d5d44 -- src tests/data .cargo Cargo.lock Cargo.toml scripts/bench-bytecode.py scripts/bench-m4.py scripts/profile-prep.py scripts/profile-prep.rs
git merge-base --is-ancestor ebac16b integration/bytecode-m4
git merge-base --is-ancestor 67d5d44 integration/bytecode-m4
sh scripts/check-m4.sh
cargo clippy --all-targets
cargo clippy --all-targets --features bytecode
```

## Validation et décision

Le [journal local](validation-integration-m4.log) couvre les configurations de M4 et Rust 1.74. La comparaison des noms avec `cargo test --workspace -- --list` sur la livraison, répétée avec `--features bytecode`, retrouve toutes les épreuves. Les deux tests supplémentaires portent sur l’API publique et sur le CLI. Chaque configuration obtient 214 réussites sans VM ou 249 avec VM. Les deux tests longs passent séparément dans chaque configuration. Point vaut 42. Les comparaisons de 1 590 cas HVAC et 340 cas arithmétiques vérifient les résultats et les traces. Les essais de budget, reprise hôte, grandes branches et recyclage des tables passent.

Sur Rust 1.100.0, les diagnostics Clippy dédoublonnés par emplacement, code et message sont les mêmes que dans la livraison M4. Les 45 avertissements de la configuration de base étaient déjà sur `main`. Avec la VM il y en a 46. L’avertissement supplémentaire de M4, `large_const_arrays`, concerne `STACKS_INIT`. Sa valeur appartient à chaque instance et reste une constante publique. Aucun nouvel avertissement du candidat. La régénération et les cinq contrôles de la chaîne avec interpréteur C hôte passent. Les sources utilisées par le [bootstrap Linux de M4](bootstrap.md#jalon-4) sont inchangées.

**Avis favorable à une intégration facultative.** Sans la fonctionnalité, `--engine bytecode` échoue avant le premier effet. Avec elle, le chemin par défaut garde les transitions AST, et la génération VM exige une sélection explicite. La bibliothèque expose toujours `call` pour l’AST et conditionne le module VM à la fonctionnalité. Les corrections de typage et d’exécution sur 128 bits fonctionnent dans les deux configurations. Les limites de M4 documentées dans le [guide](bytecode.md) restent applicables.
