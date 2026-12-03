# Moteur NCK en Rust (`moteur/`)

Réécriture **progressive** du moteur NCK, de Python (`../nck/*.py`) vers Rust :
moteur natif rapide, exécutable autonome sans Python embarqué (la roadmap
appelait ça « moteur C reporté », repris ici en Rust avec sécurité mémoire).

> ## 📘 Pour l'agent IA qui continue : lire [`PLAN.md`](PLAN.md)
> C'est le document de passation : règles non négociables, paquets de travail
> avec **propriété exclusive des fichiers** (zéro conflit au merge), contrats
> gelés, critères d'acceptation, ordre de merge. Le présent README ne donne que
> l'essentiel.

## État — paquet P0 (socle) terminé

- `src/erreurs.rs` ← `nck/erreurs.py` (espèces d'erreurs, `formater` avec
  extrait de source, `splitlines` équivalent Python)
- `src/lexeur.rs` ← `nck/lexeur.py` (34 mots-clés, opérateurs gloutons,
  nombres/chaînes/échappements/multi-lignes déindentés/textes formatés `f"…"`,
  commentaires) — messages et positions identiques au Python
- `src/arbre.rs` ← `nck/arbre.py` — **contrat AST partagé, gelé** (structs
  miroir, énums exhaustifs `Expr`/`Instr`, `ValeurLitteral`, trait `Positionne`)
- 12 stubs documentés (parseur, types_nck, verificateur, interpreteur, natifs,
  cli, modules, paquets, analyse, serveur, gui, documentation) : chaque stub
  indique son paquet possesseur
- Binaire de debug `nck-jetons` (dump JSON des jetons)
- **45 tests** verts (unitaires + intégration sur fixtures `tests/cas/`)
- Parité en live : `outils/parity_lexeur.py` → **34/34 fichiers identiques**

Paquets suivants : P1 parseur → P2 types+vérificateur → P3 interpréteur+natifs
→ P4 CLI → P5 modules+paquets → P6 serveur d'analyse → P7 GUI+doc.
Détail complet, contrats et pièges : [`PLAN.md`](PLAN.md).

## Règle d'or : la parité

Le moteur Python est la **référence gelée** : mêmes jetons, valeurs, positions
(en caractères, 1-based), messages d'erreur octet pour octet. Chaque paquet
livre son script de parité Python/Rust en live (`outils/parity_*.py`) et ses
tests ; les or sont extraits du Python puis verrouillés côté Rust.

## Construire et tester

```bash
cd moteur
cargo build          # 0 erreur, 0 warning exigés
cargo test           # 45 tests à l'état P0 (plus au fil des paquets)
cd .. && python3 outils/parity_lexeur.py
```

Développé avec rustc 1.88.0 (édition 2021) ; toute version ≥ 1.70 convient.
**Zéro dépendance externe** (contrainte d'environnement : crates.io
inaccessible — voir PLAN.md R3).

### Toolchain en environnement restreint (sandbox Arena)

Quand `static.rust-lang.org`/`crates.io` sont inaccessibles mais que
`registry.npmjs.org` l'est, les composants officiels Rust sont redistribués par
les paquets npm `@rustbin/rustc-1.88.0-x86_64-unknown-linux-gnu`,
`@rustbin/cargo-1.88.0-x86_64-unknown-linux-gnu` et
`@rustbin/rust-std-1.88.0-x86_64-unknown-linux-gnu` : télécharger les
`.tgz`, dépaqueter `package/rustc/`, `package/cargo/` et
`package/rust-std-x86_64-unknown-linux-gnu/` dans un même préfixe
(`bin/`, `lib/`, `share/`), puis mettre `bin/` sur le PATH.
Dans un environnement normal : `rustup` simplement.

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
