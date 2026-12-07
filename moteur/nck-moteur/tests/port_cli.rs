//! Parité de la ligne de commande — **paquet P4**.
//!
//! `tests/cas_cli/attendus.rs` contient, pour chaque cas de
//! ``outils/parity_cli.py` (supprimé en P8)`, ce que le **moteur Python de référence** produit
//! (stdout, stderr, code de retour), figé par
//! `python3 `outils/parity_cli.py` (supprimé en P8) --generer`. Ce fichier les soumet au binaire
//! `nck` et compare.
//!
//! La suite tourne donc **sans Python** ; ``outils/parity_cli.py` (supprimé en P8)` refait la même
//! comparaison en live, contre le moteur de référence — c'est lui qu'il faut
//! relancer après une modification de `nck/cli.py`.

use std::io::Write;
use std::process::{Command, Stdio};

#[path = "cas_cli/attendus.rs"]
mod attendus;
use attendus::{Cas, CAS};

/// Les valeurs qui dépendent de la machine, remplacées par un gabarit — même
/// règle que [``outils/parity_cli.py` (supprimé en P8)`] (fonction `normaliser`).
const REMPLACEMENTS: &[(&str, &str)] = &[
    ("installé : ", "installé : <exe>"),
    ("Python : ", "Python : <python>"),
    ("Paquet : ", "Paquet : <dossier>"),
    (
        "Autonome (sans Python installé) : ",
        "Autonome (sans Python installé) : <oui|non>",
    ),
];

/// Remplace, ligne par ligne, la fin des lignes portant un gabarit.
fn normaliser(texte: &str) -> String {
    texte
        .lines()
        .map(|ligne| {
            for (debut, gabarit) in REMPLACEMENTS {
                if let Some(index) = ligne.find(debut) {
                    return format!("{}{gabarit}", &ligne[..index]);
                }
            }
            ligne.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Joue un cas dans le binaire `nck` : `(stdout, stderr, code)`.
fn jouer(cas: &Cas, dossier: &std::path::Path) -> (String, String, i64) {
    // Diagnostic : le dossier de travail réel et l'existence des fichiers
    // cités, présents dans le message d'échec.
    if cas.nom == "aide-generale" {
        eprintln!(
            "DIAG manifest_dir = {} | racine = {} | exemples = {:?} | git_dir = {:?}",
            env!("CARGO_MANIFEST_DIR"),
            dossier.display(),
            std::fs::read_dir(dossier.join("exemples")).map(|d| {
                let mut noms: Vec<String> = d
                    .filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect();
                noms.sort();
                noms
            }),
            std::fs::read_to_string(dossier.join(".git")).ok()
        );
    }
    let mut processus = Command::new(env!("CARGO_BIN_EXE_nck"));
    processus
        .args(cas.argv)
        .current_dir(dossier)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut enfant = processus.spawn().expect("lancement du binaire `nck`");
    enfant
        .stdin
        .as_mut()
        .expect("stdin du binaire")
        .write_all(cas.entree.as_bytes())
        .expect("écriture du stdin");
    let sortie = enfant.wait_with_output().expect("attente du binaire `nck`");
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.code().unwrap_or(-1) as i64,
    )
}

/// Les 75 cas du corpus d'un coup : l'assertion nomme chaque cas fautif, avec
/// les sorties attendues et obtenues — un cas raté se lit dans le rapport seul.
#[test]
fn parite_cli() {
    // Les cas citent des chemins relatifs au **dépôt** (`exemples/…`) : le
    // dossier de travail doit donc être la **racine** du dépôt (deux niveaux
    // au-dessus de `moteur/nck-moteur/`). L'assertion ci-dessous le vérifie :
    // sans elle, un écart de niveau se traduit par des dizaines d'échecs de
    // chemin, difficiles à lire.
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("racine du dépôt");
    assert!(
        dossier.join("exemples").is_dir(),
        "racine du dépôt inattendue : {}",
        dossier.display()
    );
    let mut ecarte = Vec::new();
    for cas in CAS.iter() {
        let (stdout, stderr, code) = jouer(cas, &dossier);
        if normaliser(&stdout) != normaliser(cas.stdout) {
            ecarte.push(format!(
                "{} : stdout\n  attendu {:#?}\n  obtenu  {:#?}",
                cas.nom,
                normaliser(cas.stdout),
                stdout
            ));
        }
        if normaliser(&stderr) != normaliser(cas.stderr) {
            ecarte.push(format!(
                "{} : stderr\n  attendu {:#?}\n  obtenu  {:#?}",
                cas.nom,
                normaliser(cas.stderr),
                stderr
            ));
        }
        if code != cas.code {
            ecarte.push(format!(
                "{} : code attendu {}, obtenu {}",
                cas.nom, cas.code, code
            ));
        }
    }
    assert!(
        ecarte.is_empty(),
        "{} écart(s) sur {} cas :\n{}",
        ecarte.len(),
        CAS.len(),
        // Les écarts sont **tous** listés (et non le premier) : en CI, un seul
        // run montre tout ce que la plateforme change.
        ecarte.join("\n")
    );
    eprintln!("PARITÉ CLI OK {}/{}", CAS.len(), CAS.len());
}
