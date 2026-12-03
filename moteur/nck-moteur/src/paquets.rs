//! Gestionnaire de paquets (`nck installer`, verrou SHA-256). — **Paquet P5, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/paquets.py`. Placeholder — seul l’agent du paquet
//! P5 le remplit (règle R2).
//!
//! - Pièges (sans crates) : SHA-256 à implémenter à la main (parité contre
//!   `hashlib`), lecture/écriture JSON à la main (parité contre `json`).
//! - Voir PLAN.md §3 P5 et §5.
