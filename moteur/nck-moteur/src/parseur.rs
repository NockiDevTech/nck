//! Parseur : jetons → arbre syntaxique (AST). — **Paquet P1, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/parseur.py` (classe `Parseur` + fonction `parser`).
//! Ce fichier est une placeholder : seul l’agent responsable du paquet P1 le
//! remplit ; personne d’autre n’y touche (règle R2 — propriété exclusive).
//!
//! - Fichiers possédés (P1) : `src/parseur.rs`, `src/bin/nck-arbre.rs`,
//!   `tests/port_parseur.rs`, `tests/cas_parseur/**`, `outils/parity_parseur.py`.
//! - Dépendances gelées (lecture seule) : `crate::erreurs`, `crate::lexeur`,
//!   `crate::arbre`.
//! - Contrat gelé : `pub fn parser(source: &str, fichier: &str) -> Result<Programme, ErreurNck>`
//!   (miroir de `parser(source, fichier="<entrée>") -> Programme` de Python ;
//!   les erreurs Python deviennent des `Err(ErreurNck)` d’espèce `Syntaxe`,
//!   messages et positions inchangés).
//! - Erreurs : `ErreurNck::syntaxe(...)` — jamais `Lexicale` (celle-ci reste
//!   au lexer).
