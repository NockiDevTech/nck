//! Exécuteur NCK : `nck-exec fichier.nck [argument…]`.
//!
//! Miroir de `python3 -m nck fichier args` (`nck/cli.py`) pour la seule partie
//! **exécution** : le fichier est lu, analysé, vérifié puis exécuté ; la sortie
//! texte, la sortie d'erreur et le code de sortie sont comparés octet à octet au
//! moteur Python de référence par ``outils/parity_execution.py` (supprimé en P8)`.
//!
//! Conventions reprises de `cli.py` :
//!
//! - extension autre que `.nck` → message sur la sortie d'erreur, **code 2** ;
//! - fichier introuvable → idem, **code 2** ;
//! - erreur NCK → `erreur.formater(source)` sur la sortie d'erreur, **code 1** ;
//! - `quitter(code)` fixe le code de sortie du programme ;
//! - toute autre anomalie (erreur interne) → **code 2**.

use std::io::{Read, Write};

/// Extension attendue (`cli.EXTENSION`).
const EXTENSION: &str = ".nck";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // Grande pile : la récursion NCK va jusqu'à `LIMITE_RECURSION` (`pile.rs`).
    let resultat = nck_moteur::pile::avec_grande_pile(move || executer(&arguments))
        .expect("fil du moteur");
    match resultat {
        Ok(code) => std::process::exit(code),
        Err(_) => std::process::exit(2),
    }
}

/// Lecture du fichier puis exécution ; `Ok(code)` est le code de sortie.
fn executer(arguments: &[String]) -> Result<i32, String> {
    let Some(fichier) = arguments.first() else {
        ecrire_erreur("Erreur : aucun fichier fourni");
        return Ok(2);
    };
    if !fichier.ends_with(EXTENSION) {
        ecrire_erreur(&format!(
            "Erreur : le fichier doit avoir l'extension {EXTENSION} (reçu : {fichier})"
        ));
        return Ok(2);
    }
    let mut source = String::new();
    match std::fs::File::open(fichier).and_then(|mut f| f.read_to_string(&mut source)) {
        Ok(_) => {}
        Err(_) => {
            ecrire_erreur(&format!("Erreur : fichier introuvable : {fichier}"));
            return Ok(2);
        }
    }
    let reste = &arguments[1..];
    match nck_moteur::interpreteur::executer_source_avec_arguments(&source, fichier, reste) {
        Ok(Some(code)) => Ok(code as i32),
        Ok(None) => Ok(0),
        Err(erreur) => {
            ecrire_erreur(&erreur.formater(Some(&source)));
            Ok(1)
        }
    }
}

/// Écriture sur la sortie d'erreur (`cli.afficher_erreur`).
fn ecrire_erreur(message: &str) {
    let mut sortie = std::io::stderr();
    let _ = writeln!(sortie, "{message}");
    let _ = sortie.flush();
}