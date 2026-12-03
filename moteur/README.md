# Moteur NCK en Rust (`moteur/`)

Réécriture **progressive** du moteur NCK, de Python (`../nck/*.py`) vers Rust.
Le moteur Python reste la **référence de comportement** : chaque module porté en
Rust doit produire exactement les mêmes jetons, valeurs, positions et messages
d'erreur.

## Règle d'or : la parité

- `outils/parity_lexeur.py` compare **en live** les deux implémentations sur tous
  les fichiers `.nck` du dépôt (`exemples/` + `tests/cas/`) : jetons, valeurs,
  lignes, colonnes, messages d'erreur. `PARITÉ OK : 34/34` est l'état actuel.
- Chaque étape ajoute son script de parité (ex futur : `parity_parseur.py`).
- Les or sont extraits du Python puis verrouillés dans les tests Rust
  (`cargo test`).

## Plan par étapes

| Étape | Python d'origine | Rust | État |
|-------|------------------|------|------|
| 1 | `erreurs.py`, `lexeur.py` | `erreurs`, `lexeur` | ✅ terminé |
| 2 | `arbre.py`, `parseur.py` | `arbre`, `parseur` | ⏳ suivante |
| 3 | `types_nck.py`, `verificateur.py` | `types_nck`, `verificateur` | à venir |
| 4 | `interpreteur.py`, `natifs.py` | `interpreteur`, `natifs` | à venir |
| 5 | `cli.py` ( REPL, commandes) | binaire `nck` | à venir |
| 6 | `modules.py`, `paquets.py` | `modules`, `paquets` | à venir |
| 7 | `analyse.py`, `serveur.py` (LSP) | `analyse` | à venir |
| 8 | `gui.py` (Tkinter) | à décider (FFI ou autre toolkit) | à venir |

Ce que la roadmap appelle « réécriture du moteur en C (reportée) » se fait ici
en Rust : même intention (moteur natif rapide, exécutable autonome sans Python
embarqué), avec en plus la sécurité mémoire sans ramasse-miettes.

## Conventions

- **Noms français** pour les concepts du domaine (`Jeton`, `Genre`, `MotCle`…),
  comme le code Python ; conventions Rust par ailleurs (camelCase, `Result`,…).
- **Aucune dépendance externe** pour l'instant : uniquement la bibliothèque
  standard (le moteur Python n'a non plus aucune dépendance d'exécution ; et
  crates.io peut être inatteignable depuis l'environnement de développement).
- Positions (ligne, colonne) **toujours 1-based et en caractères** (comme les
  indices Python sur `str`, pas des octets UTF-8).
- Les entiers NCK sont illimités : à cette étape ils sont stockés en texte
  décimal normalisé (`"007"` → `"7"`). L'arithmétique arbitrairement grande
  (type `Entier` dédié) viendra à l'étape interpréteur.
- Messages d'erreur **octet pour octet** identiques au Python (accents compris).

## Construire et tester

```bash
cd moteur
cargo build
cargo test                                  # unitaires + fixtures
cd .. && python3 outils/parity_lexeur.py    # parité Python == Rust en live
```

Développé avec rustc 1.88.0 (édition 2021) ; toute version ≥ 1.70 convient.

### Environnement de développement restreint (sandbox Arena)

Quand `static.rust-lang.org`/`crates.io` sont inaccessibles mais que
`registry.npmjs.org` l'est, la toolchain officielle peut être récupérée via les
paquets npm qui redistribuent les composants Rust :

```bash
# pour chaque composant (rustc, cargo, rust-std) :
curl -sL -o X.tgz https://registry.npmjs.org/@rustbin/<composant>-<version>-<cible>/-/<...>.tgz
tar xzf X.tgz   # puis fusionner package/<composant>/ et package/<composant>-<cible>/ dans un même préfixe
```

Le préfixe obtenu contient `bin/rustc`, `bin/cargo`, `lib/rustlib/<cible>/…`.
Ajoutez `bin/` au PATH (ou des liens dans `/usr/local/bin`).
Dans un environnement normal : `rustup` simplement.

## Divergences connues (assumées)

- `\ud800`–`\udfff` (surrogats) dans un `\uXXXX` : le Python plante
  (`chr()` lève `ValueError`) ; le moteur Rust renvoie une erreur lexicale propre.
- `is_alphabetic()`/`is_alphanumeric()` (Rust) vs `isalpha()`/`isalnum()` (Python) :
  différences négligeables sur certains caractères Unicode exotiques ; identiques
  pour les identifiants réels (y compris les noms français accentués).
