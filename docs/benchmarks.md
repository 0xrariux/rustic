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
