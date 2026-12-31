# Engagement préalable du 31 décembre 2026

Base immuable ade375ab097947070e3488e316ec43e2092e0e27, contrôlée contre
db9a92c5907733d3d2cdad910764e37b5d4dadeb. Les 16 paires du CLI historique
restent à part. Aucun score global. Les résultats défavorables restent publiés.

* Ordre des références avant permutation : Rust natif, Rustic AST et VM
  (même exécutable avec bytecode), Rhai AST 1.28.0, Rune 0.14.2, Mimas
  0.4.0, PUC Lua 5.5.1 (mlua 0.12.3, lua-src 551.1.1 vendored). Contrôle
  distinct Rhai 1.28.0 Grain. Versions stables du registre crates.io, sources
  et empreintes dans Cargo.lock. Chaque binaire est construit séparément avec
  les options par défaut de sa dépendance et les seuls ajouts précités.
  Release du manifeste local, cible hôte ARM64, aucune option unchecked.
* Graine s = (7919j + 17) % 65521 pour j de 0 à 255. Passage s+1, récurrence
  (109x+89+i) % 65521 sur 100 tours depuis s, physique f64 sur 64 tours
  depuis x=s/65536 et v=0 avec v=0.875v+0.0625(0.5−x) puis x=x+0.125v,
  quatre branches de decisions.rs, un et neuf appels h(x)=(17x+23)%65521.
  Lots internes séparés de 256 entiers, physiques et décisions. Fenêtres
  32 et 256 avec zéros invalides, somme et effectif, préchargées et transférées.
  Les 1 584 ticks et le parcours de 1 590 entrées de tests/support/hvac.rs.
  Report borné 64 bits, succès [20,22], absence [0], [0,0], [7,0], plus
  succès et deux positions du zéro avec valeurs variables. Même série
  en annexe pour les cinq fonctions M5 originales sur natif et Rustic.
* Rust fait foi, avec contrôle indépendant pour les graines 0,1,42,65520,
  les quatre branches, le vide et les six rapports plus la somme 2^64 en
  annexe. Accord exact des entiers, états, nombre et ordre des validations,
  traces hôtes avec arguments et retours, f64 fini à 1e-12 absolu près.
  Vérification instrumentée avant admission, puis boîte noire et cumul commun
  contrôlé hors mesure. Échec de parité ou de cumul exclu, incompatibilité
  documentée, aucune substitution. Aucune exclusion statistique.
* Série sur un fil, processus neuf, source et données en mémoire. Instant
  monotone pour création et enregistrement, préparation complète jusqu'à la
  fonction, appel seul et cumul direct au premier retour. Phases indissociables
  regroupées. VM normale après restitution des tables. Trois cycles de chauffe
  au minimum puis lots de cycles complets calibrés une fois (cible 125 ms,
  environ 100 à 300 ms). Témoin vide isolé, sans soustraction. Pour décisions
  et ticks, chronos directs indépendants depuis un moteur neuf à 1, 10, 30,
  100 et 1 000 invocations, mêmes préfixes. RSS et tailles hors chronos.
* Vérification puis passe courte puis deux campagnes de 21 blocs par cas.
  Graine 73105, trois séries de sept rotations permutées par campagne, Grain
  intercalé aléatoirement sans compter sa place. Annexe large limitée aux
  trois références compatibles. Persistance par bloc, identité vérifiée à la
  reprise. Toute invalidation technique conserve les bruts et son motif,
  reprise du bloc entier sur la même révision. Si le code change, nouvelle série.
* Médiane, quartiles interpolés et effectifs séparés par campagne. Moyennes
  de lots par opération. Ratios par bloc moteur/natif et moteur/VM puis
  médiane, sans dénominateur nul, IC percentile à 95 % par 10 000 rééchantillonnages
  de blocs avec remise à graine fixe par campagne. Aucune extrapolation requise.
