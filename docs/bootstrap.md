# Bootstrap Linux AMD64

## Jalon 5

Le [candidat](m5/linux-candidate.log) est testé à `45786c13460b4db427beba0fbd859a30f5b91eae`. Sa livraison `c72b54999be831d6f4a6cc4be3ee4fdf2662fe10` ajoute uniquement le bilan et le journal. Le [journal M5](m5/linux-m5.log) porte sur le code `db9a92c5907733d3d2cdad910764e37b5d4dadeb`.

Le [premier bootstrap de la campagne M5](m5/before-inline/linux-m5.log) correspond à `aba9df2dba2576ebce230d9c20818d39675791d3`. Le bootstrap complet a été répété après l’optimisation de la boucle AST.

La commande `sh scripts/ci-bootstrap.sh` s’exécute dans chaque archive Git propre sur Linux x86_64, avec Debian 13, noyau 6.12.117, Rust 1.85.1 et Cargo 1.85.1. L’hôte macOS ARM64 utilise QEMU en mode TCG, deux processeurs virtuels, 4 Gio de mémoire, une image locale en RAM et aucun réseau invité. C’est une exécution locale du script de CI. Aucune CI distante n’a été déclenchée. L’horloge de l’invité a parfois reculé. Seuls les résultats fonctionnels sont retenus.

Les vérifications portent sur les empreintes des deux graines, les 11 phases, les 10 400 et 26 631 comparaisons arithmétiques sur 64 et 128 bits, la chaîne P1pp, les corpus `sr1i`, le vérificateur auto-hébergé et son entrée standard. La comparaison des images couvre 13 programmes avec la référence et 7 depuis la graine. Les journaux se terminent par `BOOTSTRAP_STATUS=0`.

### Sous-ensemble de la graine

Le format d’image reste inchangé. Le [générateur](../self/seed_source.py) adapte les sources courantes pour le dialecte de la graine et garde les énumérations sans champ. La commande `emit` du CLI refuse les types à charge utile, les liaisons associées, `?` et les sujets de `match` de 128 bits. Ces scripts s’exécutent par l’AST et la VM natifs. L’auto-hébergement valide le sous-ensemble historique. Il ne valide pas la compilation de M5 par la graine.

Pour rejouer dans un environnement Linux AMD64 équipé des prérequis du dépôt, partir de la racine d’une copie Git.

```sh
for rev in 45786c13460b4db427beba0fbd859a30f5b91eae db9a92c5907733d3d2cdad910764e37b5d4dadeb
do
    tree=$(mktemp -d)
    git archive "$rev" | tar -xf - -C "$tree"
    (cd "$tree" && sh scripts/ci-bootstrap.sh)
done
```

Le [relevé du jalon 4](#jalon-4) complète celui de la branche principale.

## Jalon 3 sur main

### Correctifs

La branche `main` a avancé directement jusqu’à `0a56cde` depuis la livraison du jalon 1. L’historique conserve donc le SHA du correctif. Le test `parity_inferred_assignment_overflow` confirme que `let mut n = 255; n += 1u8;` déclenche le débordement attendu.

Le commit `dccf3b6` rend les constantes `CAP_*` disponibles sans fonctionnalités par défaut. Les capacités et la compatibilité avec les utilisateurs de `profile-host` sont conservées. Les contrôles `cargo check --lib` et `cargo check --lib --no-default-features` passent. Sur la branche principale, les commandes de test en debug, en release et sans fonctionnalités par défaut donnent chacune 208 réussites, zéro échec et deux tests ignorés. Les deux tests longs passent séparément.

### Exécution du travail de CI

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

## Jalon 4

Le [journal Linux AMD64 de M4](bootstrap-linux-amd64-m4.log) correspond au commit `ed7fb11260709eeefbfd348f4e15a095e425d030` (arbre `21888ffd74e0f4671ab2d5e450e21e9650864ef6`). La source de l’invité est une archive Git de ce commit. Les changements de code postérieurs jusqu’à la révision mesurée `674fe81` se limitent à la VM facultative et à son instrumentation, désactivées dans le bootstrap. Le compilateur commun, les sources auto-hébergées et la chaîne de graine sont identiques.

Le générateur `self/generate_check.py` omet dans le vérificateur de la graine le traitement des structures de l’hôte. Ni son API vide ni l’API de flux de `emit_self` ne déclarent de telles structures. Les fonctions hôtes de flux sont conservées. La régénération tient ainsi dans les limites de M3 sans les augmenter. Ce changement est limité aux copies générées, le vérificateur complet accepte toujours les structures de l’API HVAC.

Le Mac a exécuté localement le script de CI dans un invité Debian 13, Linux 6.12.117 x86-64, sous QEMU 11.2.0 avec TCG, deux processeurs virtuels, 4 Gio, sans réseau ni montage du Mac. Rust et Cargo 1.85.1 ciblent `x86_64-unknown-linux-gnu`. Sur Linux AMD64 avec les prérequis ci-dessus, ces commandes créent une copie propre et rejouent le contrôle depuis la racine du dépôt.

```sh
work=$(mktemp -d)
git archive ed7fb11260709eeefbfd348f4e15a095e425d030 | tar -xf - -C "$work"
(cd "$work" && CARGO_NET_OFFLINE=true sh scripts/ci-bootstrap.sh)
```

Les onze phases passent en local, ainsi que les cinq contrôles de `sr1i`. Les empreintes de départ concordent. Les comparaisons portent sur 12 programmes à trois interprètes, 10 400 vecteurs arithmétiques, 26 631 vecteurs sur 128 bits, 38 programmes P1pp et la chaîne `sr1i`. Les 8 programmes de base, les 21 du dialecte, le vérificateur, ses 4 entrées sur flux et les 13 + 7 images attendues passent. Le journal se termine par `BOOTSTRAP_STATUS=0`. L’horloge de l’invité a de nouveau produit des durées négatives. Aucune durée sous émulation ne figure dans les [mesures de performance](benchmarks.md#jalon-4).

Sur macOS, `sh scripts/check-host-bootstrap.sh` a également réussi avec la version C hôte de `sr0i`. Aucun contrôle distant ni workflow GitHub Actions n’a été déclenché. Une exécution sur un hôte Linux AMD64 physique ou sur la CI hébergée reste distincte de ces deux validations locales.
