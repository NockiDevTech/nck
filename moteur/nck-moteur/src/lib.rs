//! # Moteur NCK en Rust
//!
//! Portage **progressif** du moteur Python (`nck/*.py`) vers Rust.
//! **Plan de passation et règles pour les agents suivants : [`moteur/PLAN.md`].**
//! Résumé : le moteur Python est la référence de comportement gelée ; chaque
//! paquet de travail possède des fichiers exclusifs (zéro conflit au merge) et
//! livre ses tests + son script de parité Python/Rust.
//!
//! ## État des paquets
//!
//! | Paquet | Modules Python d'origine | Modules Rust | État |
//! |--------|--------------------------|--------------|------|
//! | P0 (socle) | `erreurs.py`, `lexeur.py`, `arbre.py` | [`erreurs`], [`lexeur`], [`arbre`] | ✅ portés |
//! | P1 | `parseur.py` | [`parseur`] | ⏳ à venir |
//! | P2 | `types_nck.py`, `verificateur.py` | [`types_nck`], [`verificateur`] | à venir |
//! | P3 | `natifs.py`, `interpreteur.py` | [`natifs`], [`interpreteur`] | à venir |
//! | P4 | `cli.py` | [`cli`] + binaire `nck` | à venir |
//! | P5 | `modules.py`, `paquets.py` | [`modules`], [`paquets`] | à venir |
//! | P6 | `analyse.py`, `serveur.py` | [`analyse`], [`serveur`] | à venir |
//! | P7 | `gui.py`, `documentation.py` | [`gui`], [`documentation`] | décision utilisateur |
//!
//! Ce fichier (`lib.rs`) et `Cargo.toml` sont **gelés** : tous les modules sont
//! déjà déclarés ci-dessous, aucun paquet n'a besoin de les modifier (règle R2
//! de `moteur/PLAN.md`).
//!
//! ## Règle d'or : la parité
//!
//! Mêmes jetons, mêmes valeurs, mêmes positions (en caractères, 1-based),
//! mêmes messages d'erreur que le Python — vérifiée en live par
//! ``outils/parity_lexeur.py` (supprimé en P8)` (et, par paquet, `parity_parseur.py`,
//! `parity_verificateur.py`, `parity_execution.py`, …).

pub mod analyse;
pub mod arbre;
pub mod cli;
pub mod documentation;
pub mod erreurs;
pub mod gui;
pub mod interpreteur;
pub mod lexeur;
pub mod modules;
pub mod natifs;
pub mod natifs_sqlite;
pub mod paquets;
pub mod parseur;
pub mod pile;
pub mod serveur;
pub mod sqlite;
pub mod types_nck;
pub mod verificateur;

pub use arbre::{
    BrancheSinon, Expr, Instr, PartieAst, Positionne, Programme, ValeurLitteral,
};
pub use erreurs::{EspeceErreur, ErreurNck, FICHIER_DEFAUT};
pub use lexeur::{lexer, lexer_dans, Genre, Jeton, MotCle, PartieFTexte};
