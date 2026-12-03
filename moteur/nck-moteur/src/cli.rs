//! Commande `nck` : exécution, vérification, REPL, info, paquets. — **Paquet P4, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/cli.py` (`main(argv) -> int`, `commande_executer`,
//! `commande_verifier`, `repl`, `banniere`, `afficher_erreur`…). Le binaire
//! natif vit dans `src/bin/nck.rs` (même paquet).
//! Placeholder — seul l’agent du paquet P4 le remplit (règle R2).
//!
//! - Fichiers possédés (P4) : `src/cli.rs`, `src/bin/nck.rs`,
//!   `tests/port_cli.rs`, `tests/cas_cli/**`, `outils/parity_cli.py`.
//! - Contrat : sorties stdout/stderr et codes de retour identiques à
//!   `python -m nck …` (parité fin-à-fin via `outils/parity_cli.py`).
//! - Ne pas toucher `installateur/` (PyInstaller) : il reste la méthode de
//!   distribution tant que l’utilisateur ne bascule pas sur le binaire natif.
