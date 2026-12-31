# Jalon 3 sur main — configuration et bootstrap Linux AMD64

## Correctifs

La branche `main` a avancé directement jusqu’à `0a56cde` depuis la livraison du jalon 1. L’historique conserve donc le SHA du correctif. Le test `parity_inferred_assignment_overflow` confirme que `let mut n = 255; n += 1u8;` déclenche le débordement attendu.

Le commit `dccf3b6` rend les constantes `CAP_*` disponibles sans fonctionnalités par défaut. Les capacités et la compatibilité avec les utilisateurs de `profile-host` sont conservées. Les contrôles `cargo check --lib` et `cargo check --lib --no-default-features` passent. Sur la branche principale, les commandes de test en debug, en release et sans fonctionnalités par défaut donnent chacune 208 réussites, zéro échec et deux tests ignorés. Les deux tests longs passent séparément.

## Exécution du travail de CI

Le travail `bootstrap` du [workflow](../.github/workflows/ci.yml) cible Ubuntu 24.04 x86-64. Il appelle le [script de validation](../scripts/ci-bootstrap.sh) dans une copie propre. Pour le reproduire sur Linux AMD64, prévoir les outils GNU, `bc`, Python 3, Rust, Cargo et un compilateur C avec les outils de liaison.

```sh
sh scripts/ci-bootstrap.sh
```

Le script fabrique des exécutables dans `subrust-boot/vendor/stage0-posix/AMD64` et `subrust-boot/sr0i`. Il vérifie les empreintes des deux exécutables de départ, construit l’oracle Rust pour rendre la comparaison P1pp obligatoire, puis lance `sh subrust-boot/bootstrap-all.sh` avec toutes les phases. Il vérifie aussi les cinq étapes `sr1i`. Les codes de sortie des deux interpréteurs P1pp et C sont comparés directement, sans passer par le statut d’un filtre d’affichage.

Le script de CI a été exécuté localement sur l’arbre Git `db4a172e2edb7b10b510d5da3a070c43a0b310c9` du commit `edcbf7991203b91bec41a332e444721dfc0ac6f7`. L’hôte macOS ARM64 a exécuté un invité Debian Linux 6.12.117 AMD64 sous QEMU 11.2.0, sans réseau ni montage du répertoire hôte. L’invité utilisait Rust et Cargo 1.85.1 pour `x86_64-unknown-linux-gnu`. Le dépôt n’a pas de distant de publication. Aucun workflow hébergé sur GitHub Actions n’a été déclenché.

### Résultats

Le [journal Linux](bootstrap-linux-amd64.log) indique 11 phases réussies et le code final 0 pour le travail complet. Le fichier reproduit la sortie de l’invité sans les séquences de contrôle du terminal.

| Contrôle | Résultat observé |
|---|---|
| Graine et outils | Empreintes conformes pour `hex0-seed` et `kaem-optional-seed`, reconstruction de stage0, vérification des 19 entrées de `amd64.answers` |
| Interpréteur `sr0i` | Construction par M2-Planet depuis la graine, 12 programmes comparés entre Rust, C hôte et interpréteur issu de la graine |
| P1pp | 10 400 vecteurs arithmétiques et 26 631 vecteurs sur 128 bits, 39 opérations |
| `sr0i` en P1pp | 38 programmes et chaîne `sr1i` identiques au résultat de la version C |
| Backend flottant | Construction AMD64 par `hex2` et validation différentielle `f64` contre Rust |
| Oracle natif | Construction release, vérification de HVAC et exécution de l’image de `recurse.rs` à travers deux interpréteurs |
| `sr1i` | 8 programmes de base, 21 programmes du dialecte, contrôle du vérificateur et 4 entrées sur flux |
| Émission | 13 images comparées en natif et 7 images produites à travers les deux niveaux d’interprétation, identiques octet par octet |

La chaîne de graine atteint `sr0i` et l’interpréteur de second niveau `sr1i`. Le compilateur Rust construit encore le programme Rustic complet et l’oracle HVAC. Les outils de référence de boot2 emploient le compilateur C hôte. Le vérificateur miniature conserve ses restrictions sur les emprunts et les flottants. Ces résultats ne revendiquent pas la reconstruction du compilateur Rust depuis `hex0`.

L’horloge de l’invité a donné plusieurs durées négatives dans le tableau du script amont. Les contrôles d’empreintes, les codes de sortie et les comparaisons d’octets ne dépendent pas de ces durées. Elles sont exclues des mesures de performance, qui se font sur l’hôte.
