//! Validation du paquet **`decimal`** (`exemples/paquets/decimal/`).
//!
//! Le paquet est du NCK pur : sa correction se prouve en l'**exécutant** avec
//! le binaire `nck` que cette suite compile déjà, puis en relisant sa sortie.
//! Ce test est donc la garantie de non-régression du module face aux évolutions
//! du langage : si un futur changement du moteur casse l'arithmétique décimale,
//! la CI échoue ici.
//!
//! Trois choses sont vérifiées :
//!
//! 1. `nck verifier` ne signale aucune erreur de type dans `module.nck`,
//!    `tests.nck` et `demo.nck` ;
//! 2. `nck tests.nck` affiche « N tests, 0 échec(s) » et sort avec le code 0 ;
//! 3. `nck demo.nck` produit la facture exacte attendue (le total, la TVA
//!    réversible et la répartition sans perte), et le manifeste est valide.
//!
//! Le tout s'exécute **sans Python**, comme le reste de la suite depuis P8.

use std::process::{Command, Stdio};

use nck_moteur::paquets::{lire_json, valider_manifeste};

/// Racine du dépôt, depuis `moteur/nck-moteur/`.
fn racine() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("racine du dépôt")
}

fn dossier_paquet() -> std::path::PathBuf {
    racine().join("exemples/paquets/decimal")
}

/// Lance `nck <arguments>` dans le dossier du paquet : `(stdout, stderr, code)`.
fn nck(arguments: &[&str]) -> (String, String, i32) {
    let dossier = dossier_paquet();
    assert!(
        dossier.join("module.nck").is_file(),
        "paquet decimal introuvable : {}",
        dossier.display()
    );
    let sortie = Command::new(env!("CARGO_BIN_EXE_nck"))
        .args(arguments)
        .current_dir(&dossier)
        .stdin(Stdio::null())
        .output()
        .expect("lancement du binaire `nck`");
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.code().unwrap_or(-1),
    )
}

/// `nck verifier` : aucun fichier du paquet ne doit contenir d'erreur de type.
#[test]
fn le_paquet_decimal_est_bien_type() {
    for fichier in ["module.nck", "tests.nck", "demo.nck"] {
        let (stdout, stderr, code) = nck(&["verifier", fichier]);
        assert_eq!(
            code, 0,
            "`nck verifier {fichier}` a échoué (code {code})\nstdout : {stdout}\nstderr : {stderr}"
        );
        assert!(
            stderr.is_empty(),
            "`nck verifier {fichier}` a écrit sur stderr : {stderr}"
        );
    }
}

/// `nck tests.nck` : la suite du module, dont le résumé est la source de vérité.
#[test]
fn les_tests_du_paquet_decimal_passent() {
    let (stdout, stderr, code) = nck(&["tests.nck"]);
    assert_eq!(
        code, 0,
        "les tests du paquet decimal ont échoué (code {code})\nstderr : {stderr}\n{stdout}"
    );
    // Les échecs sont nommés dans la sortie : on les remonte tels quels.
    let echecs: Vec<&str> = stdout.lines().filter(|l| l.contains("ÉCHEC")).collect();
    assert!(
        echecs.is_empty(),
        "{} échec(s) dans les tests du module :\n{}",
        echecs.len(),
        echecs.join("\n")
    );
    let resume = stdout
        .lines()
        .rev()
        .find(|l| l.contains("tests,"))
        .unwrap_or("(aucun résumé)");
    assert!(
        resume.contains("0 échec"),
        "résumé inattendu des tests decimal : {resume}\n{stdout}"
    );
    // Garde-fou : la suite ne doit pas se vider silencieusement.
    let nombre: i64 = resume
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    assert!(
        nombre >= 100,
        "seulement {nombre} tests exécutés : la suite du module a rétréci"
    );
}

/// `nck demo.nck` : la facture de démonstration, ligne par ligne.
#[test]
fn la_demo_du_paquet_decimal_est_exacte() {
    let (stdout, stderr, code) = nck(&["demo.nck"]);
    assert_eq!(code, 0, "demo.nck a échoué : {stderr}\n{stdout}");
    for attendu in [
        "  3 × Banque de données.....   37 500,00 FCFA",
        "  Remise 5 %................   -1 875,00 FCFA",
        "  Net HT....................   35 625,00 FCFA",
        "  TVA 18 %..................    6 412,50 FCFA",
        "  TOTAL TTC.................   42 037,50 FCFA",
        "Vérifié : TVA réversible exactement, total = 42 037,50 FCFA",
        "Vérifié : la somme des parts égale le total",
        "  0.1 + 0.2 = 0.30000000000000004   (et non 0.3)",
        "  avec Decimal : 0,3   — l'égalité à 0,3 tient : vrai",
    ] {
        assert!(
            stdout.contains(attendu),
            "ligne attendue absente de la démo :\n  {attendu}\n--- sortie obtenue ---\n{stdout}"
        );
    }
}

/// Le manifeste respecte les règles de `docs/PAQUETS.md`, et c'est **le
/// validateur du gestionnaire de paquets** qui le dit — pas une copie du
/// contrôle, qui pourrait diverger.
#[test]
fn le_manifeste_du_paquet_decimal_est_valide() {
    let chemin = dossier_paquet().join("paquet.json");
    let brut = lire_json(&chemin).expect("paquet.json : JSON valide");
    let manifeste = valider_manifeste(&brut).expect("manifeste accepté par le gestionnaire");
    assert_eq!(manifeste.texte("nom"), Some("decimal"));
    assert_eq!(manifeste.texte("version"), Some("1.0.0"));
    assert_eq!(manifeste.texte("point_entree"), Some("module.nck"));
    assert!(manifeste.obtenir("dependances").is_some(), "« dependances » absente");
    assert!(
        dossier_paquet().join("module.nck").is_file(),
        "point_entree introuvable"
    );
}
