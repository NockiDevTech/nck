//! Interpréteur : compilation de l’AST en fermetures + exécution. — **Paquet P3, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/interpreteur.py` (AST → `fn(env)` en Python ;
//! approche équivalente en Rust : enum `Instruction` compilée ou closures).
//! Placeholder — seul l’agent du paquet P3 le remplit (règle R2).
//!
//! - Fichiers possédés (P3) : `src/interpreteur.rs`, `src/natifs.rs`,
//!   `src/bin/nck-exec.rs`, `tests/port_interpretation.rs`,
//!   `tests/cas_execution/**`, `outils/parity_execution.py`.
//! - Pièges majeurs (voir PLAN.md §5) : entiers illimités (BigInt maison),
//!   dictionnaires ordonnés (map ordonnée maison), flux de contrôle
//!   (`retourner`/`arreter`/`continuer` via enums dédiés), égalité hétérogène
//!   `egal_nck`.
//! - Contrat gelé : `pub fn executer_source(source: &str, fichier: &str) -> Result<(), ErreurNck>`
//!   + `pub fn compiler_source(source: &str, fichier: &str) -> Result<Programme, ErreurNck>`
//!   (miroirs de `nck/__init__.py`).
