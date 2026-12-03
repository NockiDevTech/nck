//! # Moteur NCK en Rust
//!
//! Portage **progressif** du moteur Python (`nck/*.py`) vers Rust.
//! Voir `moteur/README.md` pour le plan des étapes, les conventions et la
//! procédure de parité avec l'implémentation Python de référence.
//!
//! ## État du portage
//!
//! | Étape | Module Python d'origine | Module Rust | État |
//! |-------|-------------------------|-------------|------|
//! | 1 | `erreurs.py` | [`erreurs`] | ✅ porté |
//! | 1 | `lexeur.py` | [`lexeur`] | ✅ porté |
//! | 2 | `arbre.py`, `parseur.py` | `arbre`, `parseur` | à venir |
//! | 3 | `types_nck.py`, `verificateur.py` | `types_nck`, `verificateur` | à venir |
//! | 4 | `interpreteur.py`, `natifs.py` | `interpreteur`, `natifs` | à venir |
//! | 5 | `cli.py` (REPL, commandes) | binaire `nck` | à venir |
//! | 6 | `modules.py`, `paquets.py` | `modules`, `paquets` | à venir |
//! | 7 | `gui.py` (Tkinter), `analyse.py` | à définir | à venir |
//!
//! Règle d'or : **la parité avec le Python prime** — mêmes jetons, mêmes
//! valeurs, mêmes positions, mêmes messages d'erreur (vérifiée par
//! `outils/parity_lexeur.py` et les tests `tests/port_lexeur.rs`).

pub mod erreurs;
pub mod lexeur;

pub use erreurs::{EspeceErreur, ErreurNck, FICHIER_DEFAUT};
pub use lexeur::{lexer, lexer_dans, Genre, Jeton, MotCle, PartieFTexte};
