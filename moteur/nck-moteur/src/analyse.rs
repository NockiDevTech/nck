//! Analyse pour éditeurs : autocomplétion, survol, erreurs en direct. — **Paquet P6, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/analyse.py`. Placeholder — seul l’agent du paquet
//! P6 le remplit (règle R2).
//!
//! - Contrat : même protocole stdio (messages JSON) que le serveur Python,
//!   pour que `editeurs/vscode/` fonctionne sans modification.
//! - Fichiers possédés (P6) : `src/analyse.rs`, `src/serveur.rs`,
//!   `src/bin/nck-analyse.rs`, `tests/port_analyse.rs`,
//!   `outils/parity_analyse.py`.
