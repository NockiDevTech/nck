# Moteur NCK en Rust (`moteur/`)

Réécriture **progressive** du moteur NCK, de Python (`../nck/*.py`) vers Rust :
moteur natif rapide, exécutable autonome sans Python embarqué (la roadmap
appelait ça « moteur C reporté », repris ici en Rust avec sécurité mémoire).

> ## 📘 Pour l'agent IA qui continue : lire [`PLAN.md`](PLAN.md)
> C'est le document de passation : règles non négociables, paquets de travail
> avec **propriété exclusive des fichiers** (zéro conflit au merge), contrats
> gelés, critères d'acceptation, ordre de merge. Le présent README ne donne que
> l'essentiel.

## État — paquets P0 à P5 portés

| Paquet | Contenu | Bancs de parité |
|--------|---------|-----------------|
| P0 | `erreurs.rs`, `lexeur.rs`, `arbre.rs` (AST gelé) | `parity_lexeur.py` → 34/34 |
| P1 | `parseur.rs` (+ binaire `nck-arbre`) | `parity_parseur.py` → 237/237 |
| P2 | `types_nck.rs`, `verificateur.rs` (+ `nck-verif`) | `parity_verificateur.py` → 1498 cas |
| P3 | `natifs.rs` (80 natives, BigInt, `OrdMap`), `interpreteur.rs`, `bin/nck-exec.rs` | `parity_execution.py` → 24/24, `--natifs` → 222/222 |
| P4 | `cli.rs`, `bin/nck.rs` (exécution, `verifier`, REPL, `info`) | `parity_cli.py` → 82/82 |
| P5 | `modules.rs` (`Chargeur`), `paquets.rs` (JSON, SHA-256, ZIP/DEFLATE, résolution de versions) | `parity_paquets.py` → 36/36, `parity_cli.py` → 82/82 |
| P6 | `analyse.rs`, `serveur.rs` (protocole JSON ligne à ligne), `documentation.rs` | `parity_serveur.py` → 16/16, `parity_analyse.py` (31 requêtes, 58 enregistrements), `parity_doc.py` |

`cargo test` : **171 tests**, zéro avertissement. Reste P7 (`gui.py`,
`documentation.py`) : `gui` (module intégré) attend P7. `nck serveur` **marche**
(protocole identique au Python, une réponse JSON par ligne).

`nck init`, `nck installer`, `nck desinstaller` et `nck paquets` **marchent**.
Sans dépendance externe, le moteur natif n'embarque pas de TLS : les index et
les archives passent par un chemin local ou `file:` ; une adresse `https://`
rend un message explicite. `./exemples/paquets/demo.sh` montre le cycle complet
(le même script accepte `--python` pour comparer).

### Essayer le moteur

```bash
cd moteur && cargo build --bin nck          # puis, depuis la racine du dépôt :
./moteur/target/debug/nck exemples/essai.nck     # exécute un programme
./moteur/target/debug/nck verifier exemples/essai.nck
./moteur/target/debug/nck                        # bannière puis mode interactif
```

`exemples/essai.nck` est un petit programme d'essai (variables, fonction
récursive, entiers au-delà de 64 bits, listes, dictionnaires, classe avec
héritage, `essayer`/`attraper`) : il fait partie du corpus de parité, sa sortie
est donc comparée au moteur Python à chaque passage des bancs.

## Règle d'or : la parité

Le moteur Python est la **référence gelée** : mêmes jetons, valeurs, positions
(en caractères, 1-based), messages d'erreur octet pour octet. Chaque paquet
livre son script de parité Python/Rust en live (`outils/parity_*.py`) et ses
tests ; les or sont extraits du Python puis verrouillés côté Rust.

## Construire et tester

```bash
cd moteur
cargo build          # 0 erreur, 0 warning exigés
cargo test           # 143 tests (plus au fil des paquets)
cd ..
python3 outils/parity_cli.py           # CLI + REPL contre `python3 -m nck`
python3 outils/parity_execution.py     # programmes : stdout, stderr, code
python3 outils/parity_verificateur.py  # 1498 cas (espèce, message, position)
python3 outils/parity_parseur.py       # AST et erreurs de syntaxe
python3 outils/parity_lexeur.py        # jetons
```

Les scripts comparent le Rust au moteur Python **en live** : ils exigent
`python3` et, dans la sandbox Arena, la toolchain du paragraphe suivant sur le
`PATH` (ils l'appellent autrement).

Développé avec rustc 1.88.0 (édition 2021) ; toute version ≥ 1.70 convient.
**Zéro dépendance externe** (contrainte d'environnement : crates.io
inaccessible — voir PLAN.md R3).

### Toolchain en environnement restreint (sandbox Arena)

`static.rust-lang.org` et `crates.io` sont inaccessibles ; le paquet PyPI
`rustc-bin` redistribue les composants officiels. La toolchain vit dans `/tmp`
et **disparaît à chaque recréation de la sandbox** (~10 s à réinstaller) :

```bash
python3 -m pip install --target /tmp/rusttc rustc-bin
mkdir -p /tmp/cargo-home
printf '[build]\nrustflags = ["-Clink-self-contained=no", "-Clink-arg=-fuse-ld=bfd"]\n' \
    > /tmp/cargo-home/config.toml
export PATH=/tmp/rusttc/rust/bin:$PATH CARGO_HOME=/tmp/cargo-home
cargo --version          # rustc 1.100.1
```

Sans le `config.toml`, l'édition de liens échoue. `target/` est à la racine
`moteur/` (espace de travail Cargo commun). Dans un environnement normal :
`rustup` simplement, et aucun de ces réglages.

## Conventions

- **Noms français** pour les concepts du domaine (`Jeton`, `Genre`, `MotCle`…),
  comme le code Python ; conventions Rust par ailleurs.
- Positions (ligne, colonne) **toujours 1-based et en caractères** (jamais en
  octets UTF-8 — travailler sur `Vec<char>`).
- Les entiers NCK sont illimités : stockés en texte décimal normalisé
  (`"007"` → `"7"`) jusqu'au BigInt de l'étape P3.
- Les fichiers gelés (`Cargo.toml`, `src/lib.rs`, `src/erreurs.rs`,
  `src/lexeur.rs`, `src/arbre.rs`, `outils/parity_lexeur.py`) ne se modifient
  pas depuis un autre paquet — voir PLAN.md R2/R4.

## Divergences connues (assumées)

- `\ud800`–`\udfff` (surrogats) : le Python plante (`chr()` lève `ValueError`) ;
  le moteur Rust renvoie une erreur lexicale propre.
- `is_alphabetic()`/`is_alphanumeric()` vs `isalpha()`/`isalnum()` :
  différences négligeables sur certains caractères exotiques ; identiques pour
  les identifiants réels (y compris les noms français accentués).
