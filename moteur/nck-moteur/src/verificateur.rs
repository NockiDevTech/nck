//! Vérification statique des types. — **Paquet P2, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/verificateur.py` (la plus grosse pièce : ~75 Ko).
//! Placeholder — seul l’agent du paquet P2 le remplit (règle R2).
//!
//! - Contrat gelé : `pub fn verifier(prog: &Programme, fichier: &str) -> Result<(), ErreurNck>`
//!   (miroir de `verifier(prog, fichier="<entrée>") -> None` qui lève une
//!   `ErreurType` ; messages, positions et suggestion inchangés).
//! - Les formats de trace (`` --> fichier:ligne:colonne `` + extrait + `^`)
//!   passent par [`crate::erreurs::ErreurNck::formater`] — déjà paritaire.
//! - Dépendances gelées : `crate::{erreurs, arbre}` + (après merge P1)
//!   `crate::parseur` pour la parité en live.
