# Banc concurrentiel de Rustic M5

Le [rapport en français](../../docs/benchmark-concurrents-m5.md) compare une décision appelée par l’hôte, des calculs répétés dans le script et le régulateur HVAC. Le [protocole préalable](PROTOCOL.md) fixe le périmètre. Aucun moteur n’est modifié. Les dépendances de ce workspace et ses produits de compilation restent ici.

## Candidat v0.1.0

La campagne archivée appartient au commit `e86621cfbf0bf2bb03aff88d41fb7875992b6d5b`.
La version interne du paquet local était alors `0.1.1`. Le candidat aligne ce
champ sur `0.1.0` dans les deux verrous. Le moteur, les options, les scripts et
les entrées des mesures sont inchangés. Pour contrôler le verrou, le vérificateur
reconstitue en mémoire la seule ligne de version du paquet local avant de vérifier
l’empreinte historique complète. Le rapport et les relevés gardent leur provenance.
Pour reconstruire les adaptateurs du candidat puis comparer les résultats et les
traces sans relancer les chronos, utiliser
`python3 benchmarks/competitive/check_delivery.py --parity` depuis la racine.
Cette commande utilise Cargo et les outils de développement macOS.

Pour refaire **les chronométrages historiques**, utiliser une copie de travail
détachée au commit `e86621c` avec les commandes de mesure ci-dessous et un
répertoire de sortie neuf. Le contrôle strict de la campagne refuse un autre
manifeste. Le mode `report` fonctionne directement dans le candidat.

## Reproduire

Les résultats livrés proviennent de macOS ARM64, Python 3.15.2, Rust stable 1.100.0 et des outils de ligne de commande Apple 21. Le pilote utilise la bibliothèque standard de Python (3.10 ou plus récent), Git, Cargo, rustc, cc, file, otool, pmset, ps et /usr/bin/time. Il faut une cible native aarch64-apple-darwin, un compilateur C fonctionnel et l’accès à crates.io lors du premier chargement. Aucune dépendance Python externe. Le cœur Rustic conserve son manifeste sans dépendance et son minimum Rust 1.74. Ce minimum ne s’applique pas au workspace du banc.

Depuis la racine du dépôt, ces commandes régénèrent les statistiques, les SVG et le rapport à partir des mesures enregistrées, sans Cargo, sans connexion et sans lancer un moteur.

```sh
(cd benchmarks/competitive && python3 -m unittest -v test_analysis)
python3 benchmarks/competitive/run.py report --input benchmarks/competitive/results
python3 benchmarks/competitive/check_delivery.py
```

Voici la séquence de mesure sur une série vierge. Brancher le Mac, fermer les tâches lourdes et laisser les deux campagnes se terminer avant les mesures de mémoire. Les relevés matériels contiennent le modèle, la RAM en octets, le processeur et le drapeau Rosetta, dans cet ordre. Vérifier que le dernier vaut zéro. Les versions et empreintes des fichiers nécessaires sont dans [le manifeste](results/manifest.json).

```sh
mkdir -p benchmarks/competitive/target
cargo fetch --manifest-path benchmarks/competitive/Cargo.toml --locked --target aarch64-apple-darwin
sysctl -n hw.model hw.memsize machdep.cpu.brand_string sysctl.proc_translated > benchmarks/competitive/results/hardware.txt
python3 benchmarks/competitive/replay.py
python3 benchmarks/competitive/run.py verify
python3 benchmarks/competitive/run.py quick
python3 benchmarks/competitive/run.py full --seed 73105
python3 benchmarks/competitive/run.py memory
python3 benchmarks/competitive/run.py report --input benchmarks/competitive/results
```

Une série terminée est conservée à la reprise. Pour une **nouvelle mesure** sans toucher aux résultats livrés, utiliser une copie de travail distincte, y relever le matériel et ajouter l’option `--out benchmarks/competitive/target/nouvelle` à verify, quick, full et memory. Le répertoire donné à report via `--input` doit contenir aussi le sous-répertoire history de replay.py. Le rapport est écrit dans docs/benchmark-concurrents-m5.md. Le script historique reconstruit uniquement le CLI de la livraison et ses pilotes dans le dépôt parent. Pour reformater uniquement le pilote, employer `cargo fmt --manifest-path benchmarks/competitive/Cargo.toml --package competitive`.

L’inspection optionnelle avec `python3 benchmarks/competitive/inspect_native.py` conserve des extraits de l’assembleur ARM64 hors mesure. Les motifs recherchés dépendent du compilateur utilisé. Le contrôle `check_delivery.py` relit les empreintes des fichiers publiés et vérifie que la régénération du rapport, des CSV et des SVG est identique octet par octet.

Le banc exige un harnais versionné et propre ainsi qu’une ascendance M5 vérifiée. `verify` reconstruit les sources dérivées et les exécutables, contrôle les versions et teste la parité. Il refuse de réutiliser une série dont les identités diffèrent. Si le binaire C est déjà en cache, la commande de compilation détaillée peut manquer. Une reconstruction du paquet mlua-sys dans ce workspace permet de la renouveler. Les commandes de build par adaptateur sont conservées dans [integration.json](results/integration.json).

## Provenance et intégration

La sélection des versions stables a été faite au lancement avec Cargo. Le [verrou](Cargo.lock) fixe toutes les révisions du registre et leurs sommes de contrôle. Les dépendances concurrentes sont optionnelles et le compilateur utilise une seule configuration par commande. Le profil de release local utilise opt-level 3, 16 unités de génération, LTO explicite désactivé, panic unwind, sans debug, symboles retirés. Les [arbres de fonctionnalités](results/trees/) sont produits par `cargo tree --locked -e features` pour chaque build. Le même binaire avec bytecode sert aux deux moteurs Rustic. Le binaire supplémentaire sans bytecode mesure seulement l’intégration.

| Référence | Chemin suivi lors des appels répétés |
|---|---|
| Rust natif | Fonctions des [sources .rs](scripts/rust/) incluses à la compilation. Les seules variantes instrumentées ajoutent les marques de branche et de validation. Les données restent opaques à rustc. |
| Rustic AST | `check_source`, indices résolus une fois, Mem et Chk partagés, Instance persistante, pompe start/resume. |
| Rustic VM | Même vérification, `initial_capacity` puis repli sur `code_capacity` si nécessaire, compilation et validation, copie des chaînes vivantes et des identifiants de commande, restitution des deux tables, pile et Vm persistantes. Appel par indice. |
| Rhai AST | [Rhai 1.28.0](https://docs.rs/crate/rhai/1.28.0/source/src/api/call_fn.rs) standard. Engine et AST persistants, initialisation du Scope une fois. `call_fn_with_options` cherche le nom à chaque appel, `eval_ast(false)` évite de réexécuter le module. La constante DATA est accessible dans le Scope. |
| Rune | [Rune 0.14.2](https://docs.rs/crate/rune/0.14.2/source/src/runtime/function.rs), modules par défaut. RuntimeContext et Unit partagés par Arc, `lookup_function` une fois par entrée et appels synchrones de Function. L’API de la fonction gère le cadre d’exécution. |
| Mimas | [Mimas 0.4.0](https://docs.rs/crate/mimas-vm/0.4.0/source/src/vm.rs) avec bibliothèque standard. `Vm::compile` regroupe création, enregistrement et compilation. `run` initialise le module. Fonction clonée, signature vérifiée une fois, `call_function` avec conversions typées. Le dossier target/bin/deps inhibe l’écriture automatique du manifeste de développement par l’API standard. |
| Lua | [mlua 0.12.3](https://docs.rs/mlua/0.12.3/mlua/) avec lua55 et vendored. [lua-src 551.1.1](https://docs.rs/crate/lua-src/551.1.1/source/) embarque [PUC Lua 5.5](https://www.lua.org/manual/5.5/manual.html) en version C 5.5.1. État `Lua::new`, chargement du chunk, fonctions locales retournées et conservées, appels typés. Ni JIT ni Luau. |

Le contrôle distinct [Grain](https://docs.rs/crate/rhai/1.28.0/source/src/grain/vm/mod.rs) compile le même AST 1.28.0 en Program, initialise une Vm et un Scope et garde le même réglage d’appel par nom. `residual_count` figure dans [la parité](results/parity.json). Aucun choix du meilleur moteur Rhai après observation.

### Ressources

Rustic garde les vérifications de types, d’emprunts et de bornes. Le budget est de 100 millions d’unités par appel, identique au CLI. Le profil a 64 niveaux d’appel et 1 024 emplacements par cadre au plus. Les tables et piles sont bornées et allouées par l’hôte. Pas de GC dans le cœur. Le texte reste dans le pilote pour les diagnostics. Il n’est pas requis pour exécuter le programme VM après la résolution des indices et la copie des chaînes. La mémoire des programmes et piles est mesurée séparément de la résidence du processus.

Les réglages par défaut sont maintenus. Rhai emploie les vérifications standard de release, profondeur d’appel 64, profondeurs d’expression 64 et 32 dans les fonctions, sans plafond d’opérations activé. Ses valeurs utilisent notamment le comptage de références. Rune utilise ses valeurs partagées et le budget d’instructions par défaut désactivé. Mimas n’impose pas de limite de carburant par défaut, sa VM rembourse la dette du GC d’arène après les appels. Lua garde sa gestion automatique de mémoire, sans forcer une collecte, fixer un plafond ou modifier son mode. Aucun passage en mode unchecked. Ces essais ne mesurent pas la sécurité de scripts non fiables.

## Corpus et équivalence

[corpus.py](corpus.py) produit les [vecteurs](inputs/) et les sources Rust partagées. [ports.py](ports.py) décline les fichiers Mimas et Lua pour les tailles, les lots et les sondes et produit les équivalents [Rune](scripts/rn/) et [Rhai](scripts/rhai/). Les fichiers sont lisibles et exécutés directement. Les sources sur disque précèdent le chronomètre. Dans chaque ligne d’entrée, les quatre premiers entiers sont l’action HVAC, les bits f64 du capteur, son âge et sa disponibilité. Les suivants sont les arguments aplatis. Les fichiers .test ajoutent les contrôles hors mesure. Les sorties communes occupent trois mots de 64 bits. Un entier signé est étendu avec son signe, une valeur flottante conserve ses bits et le mot haut du u128 suit le mot bas.

- Cycle de 256 graines `s = (7919*j + 17) % 65521`. Passage simple séparé. Pour l’entier, la valeur avant réduction est au plus 7 141 868. Pour h, au plus 1 113 863. Les calculs communs, la somme d’une fenêtre et les lots tiennent dans 64 bits et sont exacts. La physique utilise des doubles, vérifiés finis à 1e-12 absolu près. L’entrée physique est calculée par l’hôte. Les quatre vecteurs unitaires et leur oracle figurent dans corpus.py.
- Ajustement M5 avec température `2 + s % 32` et occupation `floor(s/32) % 2 == 0`. Les marques 0 à 3 suivent l’ordre des branches de decisions.rs. Les neuf appels de h dépendent chacun du précédent. Même fonction Rust non intégrable pour tous les moteurs.
- Pour chaque lot interne de 256 calculs, un seul appel transfère un tableau et renvoie la somme. Les décisions utilisent les paires température et occupation encodée par 0 ou 1. Le coût inclut le transfert, les lectures et la somme. Les lots ne sont pas assimilés à 256 passages hôte/script.
- Télémétrie M4 bornée. Le zéro est ignoré, le script renvoie somme et compteur. Le cache utilise la fenêtre j=0 déjà chargée comme constante ou variable capturée. Certaines sémantiques de valeur imposent sa copie interne. Le transfert fournit la fenêtre j décalée, à chaque appel. À l’indice i, zéro si `(i+j) % 5 == 0`, sinon `s[(i+j) % 256]`. La longueur logique nulle est testée à part. La somme large d’origine reste dans les contrôles M5.
- La [source HVAC](../../tests/data/hvac.rs) est incluse en Rust et utilisée par les deux moteurs Rustic. Chaque tick reçoit l’état prescrit par [le test](../../tests/support/hvac.rs), indépendamment du précédent. Le capteur simulé et les effets hôtes sont communs. Les portages transmettent les seuls champs consultés, avec mode entier et deux booléens. L’environnement Rustic conserve ses huit champs. Le parcours ajoute init puis les cinq commandes du test, dont la dernière inconnue. Les temps par tick et par parcours ont des mesures indépendantes.
- La variante commune de report garde la recherche des deux valeurs avant les validations. Rust et Rustic gardent Option, Result et `?` avec somme en u64. Les autres moteurs utilisent un couple code/valeur ou des retours multiples. Lua utilise nil pour l’absence, des tables d’entrée et des retours multiples. Rhai matérialise des tableaux, Rune et Mimas des vecteurs et tuples. L’ABI Rustic et le natif reçoivent deux valeurs et une longueur logique pour former la tranche sans allocation par appel. Les cinq fonctions originales et le u128 restent en annexe. Le cas `[0]` doit produire l’absence, `[0,0]` s’arrête au premier zéro. Les valeurs variables sont `1+s[j]%65520` et `1+s[(j+37)%256]%65520`. Le contrôle instrumenté constate l’ordre de chaque validation.
- [parity.py](parity.py) compare toutes les sorties ordinaires et instrumentées avec le natif et les oracles. La trace contient nom, arguments et retour de chaque capteur, relais, journal et h, et les sondes de validation. Le SHA-256 de la transcription est publié par cas. La passe chronométrée utilise uniquement les compteurs d’effets, `black_box` sur entrées et sorties et trois additions avec débordement modulaire. Le premier résultat et le cumul sont vérifiés dans Python après chaque processus. Les huit contrôles historiques et les trois rapports du CLI gardent leurs propres mesures.

## Mesure et fichiers

Chaque entrée dans les [bruts](results/full/blocks.jsonl) décrit un bloc de processus neufs en série sur un seul fil. L’ordre réel inclut Grain. Retirer celui-ci pour retrouver les sept positions. Les rotations sont permutées avec Random(73105 + 100003 × campagne). Les sept parcours u128 ne concernent que trois références, avec six à neuf passages par position. La passe courte utilise la campagne 0. Après le premier appel et trois cycles de chauffe, elle double le nombre de cycles jusqu’à 16 ms au moins puis arrondit le nombre de cycles pour viser 125 ms. Les [tailles](results/quick/calibration.json) sont gelées sur toute la série. Les deux campagnes A et B ont 21 blocs chacune par scénario et une minute de pause entre elles. Le pilote vide utilise le retour direct d’un entier opaque. Aucune soustraction du plancher.

Les temps bruts sont en nanosecondes de `std::time::Instant`. Les champs init, prep, first et direct désignent création, préparation, premier appel et durée directement observée depuis la création. Pour Mimas, prep couvre aussi init. Le natif n’a pas de phase de chargement du script. Les horizons ont uniquement une durée directe exploitable, depuis un moteur neuf sans chauffe. Ils prennent les mêmes préfixes, en rebouclant sur les 256 décisions si nécessaire. Pour les lots chauds, ns couvre cycles × n entrées. Le parcours compte cycles opérations complètes et le lot interne cycles × 256 calculs utiles. Les mots a,b,c et x,y,z représentent le premier résultat ou préfixe et le cumul chaud. first_calls et calls comptent les effets hôtes associés.

Une interruption conserve les blocs intégraux. Relancer la même commande. Graine, paramètres, SHAs, empreintes des sources, données, versions, exécutables et ordre sont contrôlés. Les écritures partielles et erreurs techniques sont consignées dans invalid.jsonl, puis le bloc entier est rejoué. Les valeurs extrêmes restent dans les séries. Toute modification du harnais exige une nouvelle révision et un autre dossier.

[analysis.py](analysis.py) contrôle la série et calcule [les statistiques](results/statistics.csv) et [les rapports appariés](results/ratios.csv). Les quartiles utilisent l’interpolation sur (n−1)p. Les rapports reposent sur les mêmes blocs, après exclusion des durées non résolues. Pour chaque comparaison, tri des blocs selon leur rapport, puis 10 000 tirages de n rangs avec remise, graines 731051 et 731052. La médiane de chaque tirage correspond au rang central ou à la demi-somme des deux rangs centraux. On réutilise la distribution des rangs pour une même taille et une même campagne. Les bornes sont les percentiles 2,5 et 97,5 des médianes. Ces intervalles marginaux ne corrigent pas les comparaisons multiples. Les quartiles des moyennes de lots ne sont pas des latences individuelles.

[memory.py](memory.py) utilise sept répétitions séparées par configuration. Sur le même corpus de ticks, ps -o rss= interroge un processus en pause en Kio, et /usr/bin/time -l observe le pic d’un autre processus en octets. Les deux exécutent le premier appel, trois cycles de chauffe et deux cycles contrôlés. Les variantes à quatre instances alternent les appels sur un même programme. Les sondes, le pilote, les entrées, les bibliothèques, les pages résidentes et l’allocateur influencent ces mesures. Aucun accès interne aux moteurs concurrents n’est nécessaire.
