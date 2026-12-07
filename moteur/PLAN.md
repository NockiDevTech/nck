# Plan de portage du moteur NCK en Rust — passation pour agent IA

> **Document de référence pour l'agent qui continue le portage.**
> Lis-le ENTIÈREMENT avant d'écrire la moindre ligne de code, puis exécute la
> « Démarrage rapide » (§1). Les règles (§2) ne sont pas négociables : elles
> garantissent que plusieurs agents peuvent travailler **en parallèle sans
> conflit au merge**, et que le moteur Rust restera **strictement conforme**
> au moteur Python de référence.

---

## 0. Contexte et état actuel

**NCK** est un langage de programmation simple, typé statiquement, aux mots-clés
français (fichiers `.nck`). Le projet : dépôt `NockiDevTech/nck` (ou
`NockiProgramTECH/nck` selon le remote), moteur de référence en Python dans
`nck/`, documentation dans `docs/`, exemples dans `exemples/`, tests Python dans
`tests/`, extension VS Code dans `editeurs/vscode/`.

**Objectif du portage** : réécrire le moteur en Rust (natif, rapide, exécutable
autonome sans Python embarqué — la roadmap appelait ça « moteur C reporté »).

**État à ce jour — paquet P0 (socle) TERMINÉ** :

| Livrable | Contenu |
|---|---|
| `moteur/` | workspace Cargo, crate `nck-moteur`, **zéro dépendance**, rustc 1.88.0 / édition 2021 |
| `src/erreurs.rs` | portage de `nck/erreurs.py` : `EspeceErreur`, `ErreurNck` (message, ligne, colonne, fichier), `formater(source)` avec extrait de code, `splitlines` équivalent Python |
| `src/lexeur.rs` | portage de `nck/lexeur.py` : 34 mots-clés (énum `MotCle`), opérateurs gloutons, nombres (tirets bas, exposants, entiers illimités en texte normalisé), chaînes + échappements `\uXXXX`, textes multi-lignes déindentés, textes formatés `f"…"` (parties avec positions), commentaires `#` `//` `/* */` |
| `src/arbre.rs` | portage de `nck/arbre.py` — **contrat partagé GELÉ** : structs miroir des dataclasses, énums exhaustifs `Expr` (14 variants) et `Instr` (19 variants), `ValeurLitteral`, `PartieAst`, `BrancheSinon`, trait `Positionne` |
| `src/bin/nck-jetons.rs` | dump JSON des jetons (outil de parité/debug) |
| Stubs (12 fichiers) | `parseur`, `types_nck`, `verificateur`, `interpreteur`, `natifs`, `cli`, `modules`, `paquets`, `analyse`, `serveur`, `gui`, `documentation` — chacun documente son paquet possesseur |
| Tests | **45** au total (27 unitaires + 16 d'intégration sur fixtures + 2 bin) — tous verts, 0 warning |
| `outils/parity_lexeur.py` | parité Python == Rust en live : **34/34 fichiers identiques** |
| `moteur/nck-moteur/tests/cas/` | fixtures valides + invalides (ors extraits du Python) |

Vitesse mesurée (fichier 16,5 Ko) : lexer Python ≈ 6,5 ms/passage ; lexer Rust
≈ quelques centaines de µs (le binaire complet, démarrage de processus inclus,
affiche 3,2 ms).

---

## 1. Démarrage rapide (à faire en premier)

```bash
# 1. Vérifier l'état du dépôt
git log --oneline -5
git checkout main && git pull

# 2. Toolchain (voir §3 si rustc/cargo manquant)
rustc --version && cargo --version

# 3. état de référence doit être vert
cd moteur && cargo test            # attendre « 45 passed » (ou plus)
cd .. && python3 outils/parity_lexeur.py   # attendre « PARITÉ OK »

# 4. Choisir ton paquet (§4), créer ta branche depuis main, travailler, PR (§5)
```

---

## 2. Règles non négociables

- **R1 — La parité prime.** Le moteur Python (`nck/*.py`) est la **référence de
  comportement gelée** : mêmes jetons, mêmes valeurs, mêmes positions (ligne,
  colonne), mêmes messages d'erreur (octet pour octet, accents compris), mêmes
  codes de sortie. Chaque paquet livre son script de parité **en live**
  (Python vs Rust sur le même corpus).
- **R2 — Propriété exclusive des fichiers.** Tu ne modifies QUE les fichiers
  listés « possédés » par ton paquet (§4). Tout le reste est interdit — y compris
  `moteur/Cargo.toml`, `moteur/nck-moteur/Cargo.toml`, `src/lib.rs` (gelés : tous
  les modules sont déjà déclarés), `src/erreurs.rs`, `src/lexeur.rs`,
  `src/arbre.rs` (contrats gelés, voir R4), `outils/parity_lexeur.py`,
  `tests/cas/**` (fixtures P0), `nck/*.py` (référence), `editeurs/`,
  `installateur/`, `docs/`, `README.md`, `CHANGELOG.md`, `tests/` (Python).
  Besoin d'un ajout dans un fichier gelé ? → le **signaler dans la PR et demander
  à l'utilisateur**, ne jamais le faire soi-même.
- **R3 — Zéro dépendance externe.** `crates.io` est inaccessible dans
  l'environnement de développement, et les dépendances git échouent aussi (leurs
  dépendances transitives passent par crates.io). **Bibliothèque standard
  uniquement.** Si une dépendance est vraiment indispensable (ex. gros BigInt),
  **demander à l'utilisateur** avant tout.
- **R4 — L'AST est gelée.** `src/arbre.rs` est le contrat entre P1 (producteur),
  P2 et P3 (consommateurs). Évolution additive uniquement, avec accord
  utilisateur. Si un type manque, commence par vérifier que le stub/contrat du
  paquet (§4) ne le couvre déjà pas.
- **R5 — Positions en caractères, jamais en octets.** Les colonnes Python sont
  des indices de `str` (caractères). Travaille sur `Vec<char>` pour tout source
  non purement ASCII. Colonnes **1-based**, lignes **1-based**, `0` = non renseigné.
- **R6 — Messages d'erreur identiques au Python.** Réutiliser
  `ErreurNck::formater` (déjà paritaire) ; les messages bruts se copient du
  Python à la virgule et d'espace près.
- **R7 — Noms français pour le domaine** (`Jeton`, `Genre`, `Programme`…),
  conventions Rust partout ailleurs (`Result`, `?`, pas d'`unwrap` hors tests,
  pas de `panic!` hors bugs impossibles prouvés).
- **R8 — Un paquet = une branche = une PR.** Branche créée **depuis `main`**,
  nom `rust/px-<sujet>` (ex. `rust/p1-parseur`). La PR description contient :
  ce qui a été fait, les **preuves** (sortie complète `cargo test`, sortie du
  script de parité), les divergences assumées, les TODO.
- **R9 — Jamais de « fix » du Python.** Si tu trouves un bug dans `nck/*.py`,
  tu le **rapportes** (description de PR + utilisateur) ; tu ne modifies jamais
  la référence, même d'un caractère.

---

## 3. Environnement

- **Rust** : dans le sandbox Arena, `rustc`/`cargo` 1.88.0 sont installés
  (préfixe `/home/user/rust-toolchain`, liens dans `/usr/local/bin`). S'ils
  manquent (sandbox recréée) : les paquets npm `@rustbin/rustc-*`,
  `@rustbin/cargo-*`, `@rustbin/rust-std-*` (version `1.88.0`, cible
  `x86_64-unknown-linux-gnu`) redistribuent les composants officiels —
  procédure complète dans `moteur/README.md`. Ailleurs : `rustup` normal.
- **Recette vérifiée dans le sandbox Arena** (la toolchain vit dans `/tmp` et
  disparaît à chaque recréation ; ~10 s à réinstaller) :

  ```bash
  python3 -m pip install --target /tmp/rusttc rustc-bin
  mkdir -p /tmp/cargo-home
  printf '[build]\nrustflags = ["-Clink-self-contained=no", "-Clink-arg=-fuse-ld=bfd"]\n' \
      > /tmp/cargo-home/config.toml
  export PATH=/tmp/rusttc/rust/bin:$PATH CARGO_HOME=/tmp/cargo-home
  cargo --version          # rustc 1.100.1
  ```

  Sans le `config.toml`, l'édition de liens échoue. `target/` est à la racine
  `moteur/` (pas dans `nck-moteur/`). Les scripts de parité appellent `cargo` :
  leur lancer avec le même `PATH`.
- **Python ≥ 3.10** : pour le moteur de référence et les scripts de parité.
- **Commandes** : `cd moteur && cargo build | cargo test | cargo build --release` ;
  `python3 outils/parity_lexeur.py`.
- **Jamais** committer `target/` (déjà dans `.gitignore`).
- **Zéro warning** : `cargo build` doit être silencieux (les warnings sont des
  erreurs de process ici).

---

## 4. Paquets de travail

### Tableau de propriété (résumé — fait force de loi)

| Paquet | Fichiers POSSÉDÉS (exclusifs) | Dépendances gelées (lecture seule) |
|---|---|---|
| **P0** ✅ | `src/{erreurs,lexeur,arbre}.rs`, `src/bin/nck-jetons.rs`, `tests/port_lexeur.rs`, `tests/cas/**`, `outils/parity_lexeur.py`, `moteur/README.md`, `moteur/PLAN.md` | `nck/*.py` (référence) |
| **P1** | `src/parseur.rs`, `src/bin/nck-arbre.rs`, `tests/port_parseur.rs`, `tests/cas_parseur/**`, `outils/parity_parseur.py` | `erreurs`, `lexeur`, `arbre` |
| **P2** ✅ | `src/types_nck.rs`, `src/verificateur.rs`, `src/bin/nck-verif.rs`, `tests/port_verificateur.rs`, `tests/cas_verificateur/**`, `outils/parity_verificateur.py` | `erreurs`, `arbre` (+ `parseur` après merge P1) |
| **P3** | `src/interpreteur.rs`, `src/natifs.rs`, `src/bin/nck-exec.rs`, `tests/port_interpretation.rs`, `tests/cas_execution/**`, `outils/parity_execution.py` | tout P0-P2 mergé |
| **P4** | `src/cli.rs`, `src/bin/nck.rs`, `tests/port_cli.rs`, `tests/cas_cli/**`, `outils/parity_cli.py` | P0-P3 mergé |
| **P5** | `src/modules.rs`, `src/paquets.rs`, `tests/port_modules_paquets.rs`, `tests/cas_modules/**`, `tests/cas_paquets/**`, `outils/parity_paquets.py` | P0-P4 mergé |
| **P6** | `src/analyse.rs`, `src/serveur.rs`, `src/bin/nck-analyse.rs`, `tests/port_analyse.rs`, `outils/parity_analyse.py` | P0-P3 mergé |
| **P7** | `src/gui.rs` (après dégel utilisateur), `src/documentation.rs`, `tests/port_documentation.rs`, `outils/parity_doc.py` | P0-P4 mergé |

Chaque paquet **possède aussi ses fixtures** (ses propres dossiers
`tests/cas_<paquet>/`) : ne jamais modifier les fixtures des autres paquets.

### P1 — Parseur (`nck/parseur.py`, ~38,5 Ko)

- **But** : jetons → AST. Classe Python `Parseur` (méthodes `expression`,
  `corps`, `avancer`, `courant`, `est`, `erreur`, `sauter_nl`,
  `attendre_motcle`, `fonction_anonyme`, `_branche_sinon`, `profondeur`…) +
  fonction module `parser(source, fichier)`.
- **Contrat gelé** :
  `pub fn parser(source: &str, fichier: &str) -> Result<Programme, ErreurNck>`
  (miroir de `parser(source, fichier="<entrée>") -> Programme`). Le lexer est
  appelé en interne (comme le Python). Les erreurs Python (`self.erreur(...)` →
  `ErreurSyntaxe`) deviennent des `Err(ErreurNck)` d'espèce **`Syntaxe`**,
  messages/positions inchangés.
- **Points spécifiques relevés dans le Python** (à confirmer en lisant
  `parseur.py` en entier) :
  - textes formatés : le code entre `{}` est **re-lexé** avec décalage de
    positions (`jt.ligne = lc ; jt.colonne += cc - 1`), puis parsé par un
    sous-`Parseur` (`profondeur = 1`) ; parties = `str` ou `Expr` →
    `PartieAst::{Texte, Code}` ;
  - mot-clé `parent` → `Identifiant("parent")` ; mot-clé `fonction` →
    forme anonyme ; `vrai/faux/nul` → `Litteral(ValeurLitteral::*)` ;
  - `Si.sinon` : `None`, `BrancheSinon::Bloc` ou `BrancheSinon::Si` (chaîne
    `elif`) — voir `_branche_sinon` ;
  - nombres : `Litteral.valeur` vient du jeton → convertir
    `Genre::Entier(s)` → `ValeurLitteral::Entier(s)`, `Genre::Reel(f)` →
    `ValeurLitteral::Reel(f)`.
- **Livrables** :
  - `src/bin/nck-arbre.rs` : dump JSON de l'AST (format stable, clés en
    français ; le dumper Python du parity script produit le même format) ;
  - `outils/parity_parseur.py` : compare AST Python vs Rust sur tous les
    `.nck` lexicalement valides (`exemples/**/*.nck` hors `gui/`, fixtures
    valides P0, + fixtures P1). Erreurs de syntaxe : comparer
    message + position + espèce sur les `.nck` invalides adaptés.
- **Acceptation** : `cargo test` vert (0 warning) ; `parity_parseur.py` →
  « PARITÉ OK n/n » ; `parity_lexeur.py` toujours OK.
- **Taille estimée** : ~2000-2800 lignes de Rust. C'est le plus gros maillon
  après P2.
- **État — porté** (branche `arena/307e5d0a-nck`, en même temps que P3 : sans
  parseur, `nck-exec` et les tests d'exécution bout-en-bout sont impossibles —
  dérogation à R2 acceptée par l'utilisateur). Preuves : `cargo test` vert,
  0 warning (132 tests dont 9 de `port_parseur`) ; `parity_parseur.py` →
  « PARITÉ OK : 237/237 » ; `parity_lexeur.py` → 34/34 ;
  `parity_verificateur.py` → 1498 cas.
  - `nck-arbre.rs` dump l'AST en JSON (format du dumper Python de
    `parity_parseur.py`) ; `fix_parseur.py` génère `tests/cas_parseur/attendus.rs`
    (AST et erreurs **extraites du Python**) que `port_parseur.rs` soumet au
    parseur Rust.
  - **Divergence assumée** : `position_nom`, `position_nom2` et `ligne_fin`
    (attributs dynamiques posés par `parseur.py`) n'existent pas dans l'AST
    gelé (R4) ; aucune position de message n'en dépend (déjà documenté en P2).
  - **Bizarrerie du Python relevée, non corrigée (R9)** : dans `selon`, un
    `sinon:` **sur la même ligne** que son bloc (`sinon: ecrire(2)`) est une
    forme courte — le `cas` qui suit n'est pas détecté et le programme est
    accepté, alors que la forme multi-lignes refuse (« 'sinon' doit être le
    dernier cas du 'selon' »). Les deux comportements sont reproduits à
    l'identique ; le corpus a un cas par forme
    (`cas_parseur/valides/selon_complet.nck` et
    `cas_parseur/invalides/selon_sinon_pas_dernier.nck`).

### P2 — Types + vérificateur (`nck/types_nck.py` ~8,6 Ko + `nck/verificateur.py` ~75,5 Ko)

- **But** : système de types (compatibilité, inférence) + vérification statique.
  `verificateur.py` est la **plus grosse pièce du moteur**.
- **Contrats gelés** :
  - `pub fn verifier(prog: &Programme, fichier: &str) -> Result<(), ErreurNck>`
    (miroir de `verifier(prog, fichier="<entrée>") -> None` qui lève
    `ErreurType` ; messages, positions, **suggestions** inchangés) ;
  - `types_nck.rs` : énumérateur `Type` miroir de `nck/types_nck.py` (lire le
    fichier en premier : Entier, Reel, Texte, Booleen, Liste<params>,
    Dico<K,V>, Fonction<...>, Quelconque, classe, optionnel `texte?`…).
- **Pièges connus** :
  - `isinstance(True, int)` est **vrai** en Python → le code teste `booleen`
    avant `entier` ; reproduire exactement ces ordres ;
  - positions : utiliser le trait `Positionne` / champs `ligne`/`colonne` des
    nœuds ;
  - les traces d'erreur passent par `ErreurNck::formater` (déjà paritaire).
- **Parallélisme** : P2 peut être **développé en parallèle de P1** (l'AST est
  gelée) : tests unitaires sur AST construits à la main. Le script de parité
  n'est exécutable qu'après merge de P1 (rebasis-toi sur `main`).
- **Acceptation** : idem P1, avec `parity_verificateur.py` (corpus : tous les
  `.nck` valides + cas d'erreurs de type extraits de `tests/test_nck.py`
  Python).
- **Taille estimée** : ~4000-5500 lignes de Rust.

### P3 — Runtime + interpréteur (`nck/natifs.py` ~39 Ko + `nck/interpreteur.py` ~56 Ko)

- **But** : modèle d'exécution (objets, classes, énums, modules natifs —
  `natifs.py` définit `ClasseNck`, `ObjetNck`, `FonctionNck`, `ValeurEnum`,
  `ModuleNck`, `egal_nck`, `vers_texte`, la table `NATIFS`…) + compilation
  AST → exécutable + exécution (`interpreteur.py` compile chaque nœud en
  fermeture `fn(env)` — approche équivalente en Rust : énums compilés ou
  closures, au choix de l'agent).
- **Contrats gelés** (miroirs de `nck/__init__.py`) :
  - `pub fn compiler_source(source: &str, fichier: &str) -> Result<Programme, ErreurNck>`
  - `pub fn executer_source(source: &str, fichier: &str) -> Result<(), ErreurNck>`
  - + API d'exécution avec arguments (utilisée par la CLI P4 et le REPL).
- **Pièges MAJEURS (résoudre ici, sans crates — R3)** :
  1. **Entiers illimités** : `int` Python est arbitrairement grand (le projet
     lève même `set_int_max_str_digits(0)`). → implémenter un **BigInt minimal**
     (addition, soustraction, multiplication, division Euclidienne, modulo,
     négation, comparaisons, affichage décimal) + **tests de parité contre
     Python** (valeurs aléatoires, y compris > 2^64). Attention : `/` et `%`
     suivent la sémantique Python (division euclidienne, modulo au signe du
     diviseur) — vérifier dans `interpreteur.py`/`natifs.py`.
  2. **Dictionnaires ordonnés** : `dict` Python conserve l'ordre d'insertion
     (itération `pour cle dans dico`, `dico["x"]`, égalité…). → `OrdMap`
     maison (Vec de paires + index HashMap) ou équivalent.
  3. **Flux de contrôle** : Python utilise des exceptions internes
     (`_Retour`, `_Arret`, `_Continue`, `Levee`) → en Rust : enums de signal
     (`Signal::Retourner(valeur)`…) ou `Result` dédié — décision à documenter
     dans la PR.
  4. **Égalité et affichage** : `egal_nck` (égalité hétérogène) et `vers_texte`
     (repr des objets : `Personne(nom="Awa", age=20)`) → parité octet pour
     octet (tests sur `exemples/` et `tests/test_nck.py`).
  5. **Bibliothèque standard** : fichiers, JSON (`ecrire`/`lire` JSON natifs),
     date/heure, arguments — chaque natif a son équivalent std ; parité testée
     natif par natif contre le Python.
- **Livrables** : `src/bin/nck-exec.rs` (exécute un fichier + args, sortie
  texte) + `outils/parity_execution.py` : **parité fin-à-fin** — pour chaque
  `.nck` exécutable de `exemples/` (hors `gui/`, `paquets/`) :
  `python3 -m nck fichier args` vs `nck-exec fichier args` → stdout, stderr et
  code de sortie **identiques**.
- **Acceptation** : `parity_execution.py` → « PARITÉ OK n/n » sur le corpus ;
  tests unitaires de tous les natifs ; `cargo test` vert.
- **Taille estimée** : ~4000-6000 lignes de Rust.
- **État — porté** (branché sur `arena/ca02259e-nck`, avec P1 porté en même
  temps). Fait :
  - `src/natifs.rs` : le modèle d'exécution (BigInt, `OrdMap`, `Valeur`,
    `ClasseNck`, `Corps`, …) et **les 80 natives** ;
  - `outils/parity_execution.py --natifs` : « PARITÉ NATIFS OK 222/222 » ;
  - `src/types_nck.rs` : `type_runtime` + `valeur_compatible` (ors extraits du
    Python, figés en tests unitaires) ;
  - `src/parseur.rs` : le paquet P1 complet (voir sa section) ;
  - `outils/fix_execution.py` + `tests/cas_execution/` : **corpus d'exécution
    de 22 cas** (11 exemples + 11 programmes dédiés) avec leurs ors extraits du
    moteur Python — sortie standard, code de retour, ou erreur (espèce, message,
    ligne, colonne). Chaque programme est joué **deux fois** : un programme non
    déterministe est refusé plutôt que d'avoir des ors faux (`benchmark`,
    `stdlib` sont écartés explicitement ; `devine` reste, car sa sortie ne
    dépend pas du nombre tiré au sort).
  - `src/interpreteur.rs` (**3 412 lignes**) : le modèle d'exécution complet.
    **Décision sur le point 3 (flux de contrôle)** : le Python lève des
    exceptions internes (`_Retour`, `_Arret`, `_Continue`, `Levee`,
    `SystemExit`) ; le port les rend par un enum de signaux, `Signal`
    (`Retour(Valeur)`, `Arret`, `Continuer`, `Lever(objet, ligne, colonne)`,
    `Quitter(code)`), que porte `Echec::Signal` dans le `Result` retourné par
    chaque nœud. Aucun `panic!`, aucun type d'erreur boîtier : les boucles
    interceptent `Arret`/`Continuer`, les appels `Retour`, l'`attraper`
    `Lever`, et `executer_source_avec_arguments` rend `Some(code)` pour
    `Quitter` — le code de sortie suit donc le même chemin que le Python ;
  - `src/interpreteur.rs` évalue les nœuds en un seul passage (le Python
    compile chaque nœud en fermeture `fn(env)` ; l'équivalent Rust direct est
    plus simple et donne les mêmes messages, position comprise) ;
  - `src/bin/nck-exec.rs` reprend les conventions de `nck/cli.py` : sortie
    UTF-8, erreur formattée par `ErreurNck::formater`, codes 0 / 1 / 2 / 130,
    `Ctrl-C` en 130 ;
  - `outils/parity_execution.py` (mode par défaut) : **PARITÉ OK 23/23** —
    `exemples/*.nck` et les 22 programmes du corpus, en comparant stdout,
    stderr **et** code de sortie entre `python3 -m nck` et `nck-exec`.
    `benchmark` (durée mesurée) et `gui` (paquet P7) sont écartés avec leur
    motif ; `--natifs` reste à 222/222 ;
  - `tests/port_interpretation.rs` : les 22 cas de `cas_execution/attendus.json`
    passés au binaire (sortie, code) **et** à l'API de bibliothèque (espèce,
    message, ligne, colonne), plus une épreuve d'entrée transmise au programme
    et cinq cas écrits à la main (divisions, comparaisons d'objets, paramètres
    par défaut, `parent`, `quitter`) ;
  - `outils/comparer_exemples.py` : banc de développement Python/Rust sur
    `exemples/` (plus rapide que le banc complet, utile pendant le portage).

  Pièges réglés en route, tous confirmés par la parité :
  - `a > b` interroge l'objet de **droite** (`inferieur`), `a < b` celui de
    gauche ;
  - les paramètres par défaut sont les **derniers** paramètres
    (`defauts[len(args) - min:]` côté Python) ;
  - `parent.methode()` passe par un corps `Heritee` (méthode du parent
    captivée avec son objet) — la voie `Liee` rappelait la méthode elle-même et
    débordait la pile ;
  - `e_appel` teste `methode_native **avant** `natif` (les deux annotations sont
    posées ensemble par le vérificateur) ;
  - `Champs` d'un objet sont partagés par référence (`Rc<RefCell<OrdMap>>`) :
    un objet est une référence mutable ;
  - la recherche d'un module déjà chargé ne peut pas rester dans un `if let` :
    le temporaire `Ref` survivait au `else` et faisait paniquer le
    `borrow_mut()` qui suit.

  Verdict : `cargo test` vert sans avertissement (142 tests dont 8 d'inter-
  prétation), `parity_execution.py` 23/23, `parity_verificateur.py` 1498 cas
  (P2 non régressé), `parity_lexeur.py` 34/34, `parity_parseur.py` 237/237.

### P4 — CLI + REPL (`nck/cli.py` ~9,6 Ko)

- **But** : la commande `nck` native : exécution, `verifier`, `info`, mode
  interactif (REPL), bannière, formatage des erreurs (`afficher_erreur` utilise
  `ErreurNck.formater` — déjà portée).
- **Contrats gelés** : `pub fn principal(argv: &[String]) -> i32` (miroir de
  `main(argv) -> int`) ; binaire `src/bin/nck.rs` (découverte automatique par
  Cargo).
- **Livrables** : `outils/parity_cli.py` — pour chaque commande :
  `python3 -m nck …` vs `nck …` → stdout/stderr/code identiques (hors chemins
  machine-dépendants ; les normaliser dans le script).
- **Acceptation** : parité CLI complète ; le binaire `nck` devient utilisable
  en remplacement de l'exécutable PyInstaller (bascule = décision utilisateur,
  ne pas toucher `installateur/`).
- **État — porté** (même branche que P3). Fait :
  - `src/cli.rs` : `principal(argv) -> i32` (contrat gelé), `commande_executer`,
    `commande_verifier`, `repl`, `banniere`, `afficher_erreur`, `lire_fichier`,
    `erreur_interne`, et l'analyse d'arguments — qui reproduit `argparse` **et
    ses messages** (option inconnue en première position traitée comme fichier,
    `executer` en REMAINDER, arguments en trop signalés par le parser principal,
    option sans valeur, aides de chaque sous-commande au bit près) ;
  - `src/bin/nck.rs` : passe les arguments et rend le code ; une panique y
    devient le message d'erreur interne du Python, la trace restant sous
    `NCK_DEBUG=1` (comme `erreur_interne` côté Python) ;
  - le REPL conserve la structure du Python : un vérificateur (mode REPL) et un
    interpréteur créés **une fois pour la session**, vérification ligne à ligne,
    valeur d'une expression seule affichée, `quitter(code)`, bloc incomplet qui
    attend la suite ;
  - `outils/parity_cli.py` : **PARITÉ CLI OK 75/75** — stdout, stderr et code
    comparés séparément (mélangés, l'ordre dépend du tamponnage de chaque
    langage), `COLUMNS=80` épinglé pour l'aide d'`argparse` ;
  - `tests/port_cli.rs` + `tests/cas_cli/attendus.rs` : les 75 cas rejoués par
    la suite Rust, **sans Python** (ors figés par `--generer`).

  Décisions consignées :
  - **flux de contrôle du REPL** : rien de neuf — `Signal` (P3) traverse la même
    voie, `quitter(code)` rendant son code depuis `executer_ligne` ;
  - **Ctrl-C** : `input()` du Python lève `KeyboardInterrupt` et la session
    continue ; en Rust, SIGINT tue le processus (130 rendu par le shell). Un
    gestionnaire de signal demande `sigaction`, donc une dépendance (R3) — écart
    assumé et documenté dans `cli.rs` ;
  - **`info`** : un binaire natif n'embarque pas de Python ; la ligne « Python : »
    le dit, « Paquet : » devient le dossier de l'exécutable et « Autonome » est
    toujours `oui`. Le script normalise ces trois lignes ;
  - **aide** : `argparse` se replie à la largeur du terminal. Le natif imprime un
    texte figé à 80 colonnes (la valeur par défaut quand la sortie n'est pas un
    terminal) — le script épingle `COLUMNS=80` des deux côtés ;
  - **commandes portées** (P5/P6) : `init`, `installer`, `desinstaller`,
    `paquets` et `serveur` ont leur analyse d'arguments comparée, leur action
    rend un message dédié ; le script les écarte avec leur motif.

  Quatre entrées publiques **additives** ont dû joins `src/interpreteur.rs`
  (dérogation R3 assumée, sans changement de comportement) : sans elles le REPL
  ne peut ni recréer les crochets du moteur ni revoir l'AST annoté ligne à
  ligne — `etat_avec_crochets`, `Interpreteur::mettre_annotations`,
  `Interpreteur::code_sortie`, `Interpreteur::evaluer_expression`.

  Bug P3 corrigé au passage : une native lève ses erreurs **sans** nœud et
  `e_appel` ne les repositionnait pas — `verifier(faux, "non")` affichait
  `--> fichier:0:0` au lieu de la position de l'appel (le `enrichir` du Python).

  Verdict : `cargo test` vert sans avertissement (143 tests dont 1 de parité
  CLI couvrant 75 cas), `parity_cli.py` 75/75, `parity_execution.py` 23/23,
  `parity_verificateur.py` 1498 cas, `parity_parseur.py` 237/237,
  `parity_lexeur.py` 34/34.

### P5 — Modules + paquets (`nck/modules.py` ~3,9 Ko + `nck/paquets.py` ~17 Ko)

- **But** : `Chargeur` (imports `importer "x.nck" comme m`,
  `depuis … importer`), gestionnaire de paquets (`nck init`, `nck installer`,
  résolution de versions, archives, **SHA-256**, `paquet.verrou.json`).
- **Pièges (sans crates — R3)** :
  - **SHA-256 à implémenter à la main** → tests de parité contre `hashlib`
    (vecteurs Known + fichiers aléatoires) ;
  - **JSON à lire/écrire à la main** (sous-ensemble : objets, tableaux,
    chaînes, nombres, booléens, null) → parité contre `json` de Python,
    **ordre des clés et indentation stables** pour `paquet.verrou.json`.
- **Corpus** : scénario `exemples/paquets/` + exemple de `docs/PAQUETS.md`.
- **Décision utilisateur (2026-12-03) — téléchargements** : le moteur natif
  n'embarque **pas de TLS** (impossible sans crates, R3). `nck installer` et
  `nck desinstaller` acceptent donc un **index local** (chemin ou `file://`) et
  des archives locales ; une adresse `https://` rend un message clair et un code
  d'erreur dédié, au lieu d'une panne obscure. Le registre public
  `NockiProgramTECH/nck-paquets` n'existe pas encore (`docs/PAQUETS.md` le dit),
  et le flux documenté passe par `--index` : aucune régression utile. Si le
  HTTPS redevient nécessaire, deux voies — déléguer à `curl`, ou attendre une
  dépendance : à décider au moment de basculer la distribution sur le binaire.
- **État — P5 terminé** (même branche que P3/P4), en huit tranches :
  - **A** : le `Chargeur` quitte l'interpréteur pour `src/modules.rs` —
    déplacement pur, parité d'exécution inchangée ;
  - **B** : `nom_valide`, `version_valid`, `accepte` — **180 couples**
    (version × contrainte) confrontés au Python en trois états (vrai / faux /
    **erreur**). Trois bugs **latents depuis P3** corrigés : `nom_valide`
    refusait les morceaux d'une lettre (`a-b`), les zéros initiaux passaient
    (`01.2.3`), et `~1` mesurait la longueur de la contrainte **après**
    l'avoir complétée (`1.2.3` refusée) ;
  - **C** : JSON — lecture (messages d'erreur au format `json` de Python) et
    écriture fidèle à `json.dumps(ensure_ascii=False, indent=2)`, ordre des
    clés d'insertion compris ;
  - **D** : `lire_json`, `chemin_sur` (51 chemins), `valider_manifeste`
    (12 manifestes), `projet`, `initialiser`, `entree_paquet`, `lister` — et
    `repr_py` corrigé : il n'échappait pas les caractères non imprimables ;
  - **E** : le résolveur de modules branche `entree_paquet` (`importer
    "maths-plus"` charge `nck_modules/maths-plus`, module nommé
    `maths_plus`) ; `init` et `paquets` sortent du « pas encore porté » ;
  - **F** : SHA-256 (vecteurs FIPS + `hashlib`), CRC-32, et lecture ZIP avec
    **DEFLATE complet** (blocs stockés, Huffman fixe et dynamique) ;
  - **G** : `extraire` — chemins, doublons, liens, extensions, limites, puis
    manifeste et point d'entrée. Deux bugs trouvés par les archives piégées :
    `external_attr` lu sans son décalage de 16 bits (**les symlinks
    passaient**) et messages d'`OSError` sans la forme Python ;
  - **H** : `_adresse`/`urljoin`, `Registre`, `_resoudre` (retour sur trace,
    verrou d'abord, **index consulté paresseusement**), `_enregistrer`
    (installation atomique), `installer`/`desinstaller` dans la CLI.
- **Preuves P5** : `cargo test` **165 tests**, zéro avertissement ;
  `outils/parity_paquets.py` **36/36** (deux projets identiques installent le
  même verrou au bit près, résolution transitive et élagage compris) ;
  `parity_cli.py` **82/82** (plus aucune commande écartée sauf `serveur`) ;
  exécution **24/24**.

### P6 — Serveur d'analyse / LSP (`nck/analyse.py` ~18,9 Ko + `nck/serveur.py` ~3,2 Ko)

- **But** : autocomplétion, survol, signature, aller-définition, diagnostics
  temps réel pour l'extension VS Code.
- **Contrat** : **même protocole stdio** (messages JSON ligne à ligne) que le
  serveur Python → `editeurs/vscode/` doit fonctionner **sans modification**.
- **Livrables** : `outils/parity_analyse.py` : mêmes requêtes
  (initialisation, diagnostics, complétion, survol) envoyées aux deux serveurs
  → réponses identiques sur fixtures. Validation manuelle de l'extension par
  l'utilisateur en fin de paquet.
- **Extension additive de l'AST (accord utilisateur, 2026-12-06)** : la parité
  des **positions d'éditeur** ne pouvait pas être obtenue sans `position_nom`
  et `position_nom2`, attributs dynamiques de `parseur.py`. Ils sont devenus
  des champs `Option<(usize, usize)>` sur `DeclVariable`, `DeclMultiple`,
  `Pour` (`position_nom2` comprise), `DeclEnum`, `DeclClasse`, `Attraper` et
  `DeclFonction`. `Verificateur::declarer_a` sépare la position du **nœud**
  (celle que pointe l'erreur « déjà déclaré ») de celle du **nom** (symbole et
  enregistrement) — c'est cette distinction qui a corrigé six cas du banc
  vérificateur (`e06`, `e30`, `e53`, `e91`, `e92`, `e93`).
- **Preuve** : `outils/parity_analyse.py` génère le corpus (6 scènes,
  31 requêtes, **58 enregistrements**) puis lance `cargo test --lib
  tests_analyse`. Les trois tests comparent les réponses JSON **et** chaque
  enregistrement champ par champ : c'est la vérification de *toutes* les
  positions, pas seulement des requêtes du corpus.
- **`serveur.rs` (protocole)** : `outils/parity_serveur.py` envoie **le même
  flux** (16 requêtes : cycle complet, cache, texte modifié, frappe en cours,
  fichier jamais vu, `fermer`, méthode inconnue, requête sans méthode, JSON
  invalide, ligne vide) aux deux serveurs et compare les réponses champ par
  champ. Seul `trace` est exclu : pile CPython côté Python, pile symbolique
  côté Rust (même rôle, textes différents). Une réponse tient **sur une
  ligne** — d'où `paquets::ecrire_json_compact`, équivalent de
  `json.dumps(valeur)` sans `indent`.

### P7 — GUI + documentation (`nck/gui.py` ~20 Ko + `nck/documentation.py` ~15,3 Ko)

- **GUI — DÉCISION UTILISATEUR REQUISE avant de commencer** : sans crates
  (R3), un portage Tkinter impose du FFI Tcl/Tk manuel (lourd et fragile).
  Options : (a) reporter la GUI jusqu'à stabilisation du moteur (recommandé),
  (b) autoriser explicitement une dépendance (délie R3), (c) FFI Tk. Ne rien
  coder tant que l'utilisateur n'a pas tranché.
- **Documentation** : portage de `documentation.py` (`###` commentaires →
  Markdown ; `nck doc`). Parité contre la sortie Python.

---

## 5. Ordre de merge et parallélisation

```
P0 (fait) ──► P1 (parseur) ──► P2 (types+vérif) ──► P3 (interpreteur) ──► P4 (CLI)
                  │                    │                                          │
                  └── développement    └── parité P2 nécessite P1 mergé           ▼
                      parallèle ✔                                          P5 (modules)
                                                                             ▼
                                                                    P6 (LSP) ──► P7 (GUI/doc)
```

- **Développement parallèle possible** : P1 ∥ P2 (AST gelée) ; P4 peut préparer
  l'ossature mais sa parité exige P3.
- **Merge en séquence** (chaque code dépend des précédents) : P1 → P2 → P3 →
  P4 → P5 → P6 → P7.
- **À chaque merge** : rejouer sur `main` TOUS les scripts de parité des paquets
  déjà mergés + `cargo test` (non-régression) :

```bash
cd moteur && cargo test && cd ..
python3 outils/parity_lexeur.py
python3 outils/parity_parseur.py        # dès que P1 est mergé
python3 outils/parity_verificateur.py   # dès que P2 est mergé
python3 outils/parity_execution.py      # dès que P3 est mergé
python3 outils/parity_cli.py            # dès que P4 est mergé
```

---

## 6. Pièges transversaux (retours d'expérience P0)

1. **Caractères, pas octets** : colonnes = indices de `str` Python →
   `Vec<char>` ; UTF-8 multioctet (`é` = 2 octets, `—` = 3).
2. **Tuples Python → listes JSON** : les dumps doivent repasser par
   `json.loads(json.dumps(…))` avant comparaison (sinon `("a",1) != ["a",1]`).
3. **`isinstance(True, int)`** : tester `booleen` avant `entier` partout
   (P2 types, P3 natifs).
4. **`repr()` Python** : quotes, barre oblique, contrôles — helper dédié déjà
   écrit : `repr_caractere` dans `lexeur.rs` (à réutiliser/modéliser).
5. **`splitlines`/`strip`** : sémantique Python ≠ `lines()`/`trim()` Rust
   (`splitlines` gère `\r`, `\v`, `\f`, `\x85`, `\u2028/9`) — helper déjà écrit :
   `splitlines` dans `erreurs.rs`.
6. **Réels** : `f64` = `float` Python ✔, mais l'affichage diffère
   (`1050.0` vs `1050`) → normaliser dans les dumps (toujours `.0` ; inf/nan en
   chaînes) — voir `nck-jetons.rs`.
7. **`isalpha`/`isalnum`** vs `is_alphabetic`/`is_alphanumeric` : divergences
   négligeables documentées dans `lexeur.rs`.
8. **Exceptions Python → `Result`** ; flux de contrôle → enums dédiés (P3).
9. **Sans crates (R3)** : BigInt, OrdMap, SHA-256, JSON — tout est à écrire à
   la main, avec des tests de parité contre le Python (`hashlib`, `json`,
   `dict`, `int`).
10. **Échappements `\ud800`–`\udfff`** : divergence assumée déjà documentée
    (Python plante, Rust renvoie une erreur propre) — ne pas « réparer » le Python.

---

## 6bis. Paquet P8 — suppression du moteur Python (décision de l'utilisateur)

**Décision prise le 2026-12-03** : le moteur Python n'est pas supprimé au fil de
l'avancement des paquets. Il reste la **référence gelée** jusqu'à la fin du
portage, puis sa suppression devient un paquet à part entière, **après P7**.

Pourquoi pas avant :

- les six bancs `outils/parity_*.py` comparent le Rust au Python **en live** —
  c'est le mécanisme d'acceptation de chaque paquet, et c'est lui qui a trouvé
  les neuf bugs de parité de la session P3/P4 ;
- `modules.py`/`paquets.py` (P5), `analyse.py`/`serveur.py` (P6) et
  `gui.py`/`documentation.py` (P7) sont la **spécification** des paquets restants ;
- `tests/test_*.py` (2 018 lignes) est la suite de comportement du langage : la
  supprimer avant d'avoir un équivalent Rust ferait perdre de la couverture.

Ce que le paquet P8 devra faire, dans cet ordre :

1. **figer les ors** — chaque banc de parité doit pouvoir tourner sans Python.
   C'est déjà amorcé : `tests/cas_parseur/attendus.rs`, `tests/cas_execution/`,
   `tests/cas_cli/attendus.rs`. Il manque le mode « ors figés » de
   `parity_lexeur.py`, `parity_verificateur.py` et `parity_execution.py` ;
2. **porter la suite de tests** — `tests/test_nck.py` et ses cousins en tests
   Rust (ou les remplacer par les corpus de parité élargis) ;
3. **mettre à jour la CI** — `.github/workflows/tests.yml` lance `pytest` ;
4. **décider de `installateur/`** — PyInstaller embarque `nck/`. Basculer sur le
   binaire natif est une décision utilisateur (règle du paquet P4 : ne pas
   toucher `installateur/` sans elle) ;
5. **supprimer** `nck/`, `tests/test_*.py`, les scripts `fix_*.py` et
   `arbre_vers_json.py` (ils ne servent qu'à extraire des ors du Python), et
   récrire les bancs en mode « ors figés ».

Tant que P8 n'est pas fait, le Python doit rester **modifiable à l'identique**
de `main` : c'est la référence, pas un artefact du portage.

---

### État de P8 (au fil de l'eau)

- **Étape 1 — faite** : les cinq corpus de parité sont figés dans
  `moteur/nck-moteur/tests/ors/` (23 fichiers, 347 Kio, versionnés) par
  `outils/figer_ors.py`. `cargo test` les lit sans Python et sans corpus
  préexistant — vérifié en vidant `moteur/target/corpus-*`.
- **Étape 2 — faite** : `tests/test_nck.py` (103 tests) est figé en 125 cas
  d'exécution (`tests/cas_execution/test_nck.json`) par
  `outils/figer_tests_nck.py`, qui **lit la source des tests** (analyse
  statique) et vérifie que l'attendu du test concorde avec ce que produit le
  moteur avant de le figer. `port_interpretation.rs` les rejoue ; 21 tests
  sont écartés avec leur raison (fichiers, `argv`, stdin — couverts par les
  bancs CLI/paquets).

  Cette étape a **trouvé deux défauts** que le corpus P3 ne voyait pas :

  1. **Fermetures en boucle (E2)** — `expr_contient_fonction` renvoyait faux
     pour une `FonctionAnonyme` dont le corps ne contenait pas de fonction :
     `pour i dans 1..4: ajouter(fs, fonction(): i)` donnait `3, 3, 3` au lieu
     de `1, 2, 3`. Python teste la **présence** d'une fonction, pas son
     contenu. Corrigé.
  2. **Récursion profonde** — chaque appel NCK traverse une dizaine de
     fonctions Rust (~20 Kio de pile en `debug`) ; la pile principale de
     8 Mio ne tenait pas `LIMITE_RECURSION` (2000), donc le programme
     débordait **avant** de lever l'erreur attrapable. `src/pile.rs` exécute
     le moteur dans un fil de 64 Mio ; `nck`, `nck-exec` et les tests
     passent par lui. C'est un détail du portage, invisible côté programme.

- **Étape 3 — faite** : la CI ne passe plus par le paquet Python. `tests.yml`
  installe `dtolnay/rust-toolchain@stable`, lance `cargo test` puis construit le
  binaire (nécessaire à `outils/verifier_doc.py`, qui l'exécute) ; `release.yml`
  construit le binaire et lit la version par `nck --version` ; `docs.yml`
  n'installe plus le paquet et construit `nck` avant la vérification de la doc.
  Les trois workflows sont validés par `yaml.safe_load`.

- **Étape 4 — faite** (`installateur/`) : décision utilisateur — **binaire
  natif**, plus de PyInstaller. `installateur/construire.py` lit la version dans
  `src/cli.rs`, lance `cargo build --release --bin nck --bin nck-exec`, copie
  les binaires, `exemples/`, `docs/`, `editeurs/vscode/`, la licence et le
  README, puis fabrique l'archive. `nck.spec` et `lanceur.py` sont supprimés.
  Build réel : `dist/nck/` = 5,0 Mio, `nck-0.13.0-linux-x64.tar.gz` = 2,0 Mio
  (contre ~9 Mio pour PyInstaller). Le binaire tourne **sans Python** (`env -u
  PYTHONPATH`, aucun interpréteur dans le `PATH`) et `verifier_autonome.py`
  passe sur lui : « Validation réussie : exécution, dépendances transitives,
  verrou, SHA-256 et désinstallation. » L'extension VS Code ne retombe plus sur
  `python -m nck` : elle cherche le binaire (`nck.commande`, sinon `nck` du
  `PATH`, sinon le dossier `nck.dossierNck` ajouté au `PATH`) et affiche un
  message d'installation s'il manque. Le réglage `nck.python` disparaît.

- **Étape 5 — faite** : `nck/`, `tests/`, `pyproject.toml` et les derniers
  outils Python qui importaient le moteur sont supprimés. `outils/preparer_paquet.py`
  est **porté**, pas perdu : `nck paquet-preparer <dossier> [--sortie D]
  [--url-base U]` (`paquets::preparer_paquet`) produit une archive
  **identique octet pour octet** à celle du Python — vérifié par `cmp` sur
  `exemples/paquets/maths-plus` — et les `sha256` déjà publiés restent donc
  valides. Six tests unitaires le couvrent (`tests_preparation`).
  `outils/figer_ors.py` et `outils/figer_tests_nck.py` disparaissent aussi : leur
  produit est versionné et suffit ; l'origine des corpus est rappelée dans
  `moteur/nck-moteur/tests/ors/README.md`. Il reste `outils/verifier_doc.py`
  (outil de doc) et `outils/pygments_nck/` (coloration du site).

## 7. Définition de « fini » (global, pour l'utilisateur)

- `cargo build --release` : 0 erreur, **0 warning**.
- `cargo test` : toute la suite verte (unitaires + intégrations).
- Tous les scripts `outils/parity_*.py` : « PARITÉ OK » sur le corpus complet.
- Fin-à-fin : `nck-exec` produit des sorties identiques au Python sur tous les
  `exemples/` (hors GUI).
- Le moteur Python et l'extension VS Code continuent de fonctionner **sans
  modification** (la référence est intacte) — jusqu'au paquet **P8**, seul
  autorisé à la supprimer (§ 6bis).
- Chaque PR contient ses preuves (sorties terminal complètes).

*Bon courage — et parité avant tout. 🦀*
