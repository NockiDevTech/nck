//! Système de types NCK : compatibilité, inférence. — **Paquet P2, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/types_nck.py`. Placeholder — seul l’agent du paquet
//! P2 le remplit (règle R2 — propriété exclusive).
//!
//! - Fichiers possédés (P2) : `src/types_nck.rs`, `src/verificateur.rs`,
//!   `src/bin/nck-verif.rs`, `tests/port_verificateur.rs`,
//!   `tests/cas_verificateur/**`, `outils/parity_verificateur.py`.
//! - Dépendances gelées (lecture seule) : `crate::erreurs`, `crate::arbre`.
//! - Piège known : en Python `isinstance(True, int)` est vrai — le code Python
//!   teste `booleen` avant `entier` ; reproduire exactement ces ordres.
