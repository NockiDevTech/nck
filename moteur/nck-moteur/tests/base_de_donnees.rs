//! Base de données SQLite — natives `base_*`.
//!
//! Ces tests exercent le **chargement dynamique** de SQLite (`src/sqlite.rs`)
//! et les cinq natives. Ils tournent sur le binaire `nck` réel, comme le reste
//! de la suite : ce qui est vérifié est exactement ce que l'utilisateur
//! exécute.
//!
//! # Comportement selon la plateforme
//!
//! | Plateforme | Bibliothèque attendue | Si absente |
//! |---|---|---|
//! | Linux (runners CI) | `libsqlite3.so.0` | test **échoue** (régression) |
//! | macOS | `libsqlite3.dylib` | test **échoue** (régression) |
//! | Windows | `winsqlite3.dll` | disponibilité vérifiée, sinon test ignoré |
//!
//! Sur Windows, `winsqlite3.dll` est fournie par le système depuis Windows 10.
//! Si elle manque (image de runner atypique), la disponibilité est d'abord
//! **testée** : le test se termine proprement au lieu de faire échouer la CI
//! pour une raison extérieure au dépôt.

use std::process::{Command, Stdio};

/// Racine du dépôt, depuis `moteur/nck-moteur/`.
fn racine() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("racine du dépôt")
}

/// Exécute un programme NCK (écrit dans un dossier temporaire) : `(stdout, stderr, code)`.
fn executer(source: &str, dossier: &std::path::Path) -> (String, String, i32) {
    let fichier = dossier.join("programme.nck");
    std::fs::write(&fichier, source).expect("écriture du programme");
    let sortie = Command::new(env!("CARGO_BIN_EXE_nck"))
        .arg(&fichier)
        .current_dir(dossier)
        .stdin(Stdio::null())
        .output()
        .expect("lancement du binaire `nck`");
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.code().unwrap_or(-1),
    )
}

fn dossier_temporaire(nom: &str) -> std::path::PathBuf {
    let base = std::env::temp_dir().join(format!("nck-sqlite-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("dossier temporaire");
    base
}

/// Vrai si SQLite est chargeable sur cette machine, et message d'erreur
/// observé sinon (utile pour diagnostiquer une image de CI sans la DLL).
///
/// La sonde n'est lancée **qu'une fois** par processus : les tests tournent en
/// parallèle et partageraient sinon le même dossier temporaire, dont la
/// suppression par l'un ferait échouer le `current_dir` de l'autre.
fn sqlite_disponible() -> bool {
    diagnostic().0
}

fn diagnostic() -> &'static (bool, String) {
    use std::sync::OnceLock;
    static SONDE: OnceLock<(bool, String)> = OnceLock::new();
    SONDE.get_or_init(|| {
        let dossier = dossier_temporaire("dispo");
        let (stdout, stderr, code) = executer("ecrire(base_version())\n", &dossier);
        let _ = std::fs::remove_dir_all(&dossier);
        let disponible = code == 0 && !stdout.trim().is_empty();
        let message = if disponible {
            stdout.trim().to_string()
        } else {
            format!("code {code}, stdout « {} », stderr « {} »", stdout.trim(), stderr.trim())
        };
        (disponible, message)
    })
}

/// Sur les plateformes où SQLite est garanti, un échec de chargement est une
/// régression. Sur Windows, la présence de la DLL dépend de l'image.
fn exiger_sqlite() -> bool {
    let disponible = sqlite_disponible();
    if !disponible && cfg!(windows) {
        eprintln!("winsqlite3.dll absente de cette image Windows : test ignoré");
        return false;
    }
    assert!(
        disponible,
        "SQLite devrait être disponible sur cette plateforme : base_version() échoue — {}",
        diagnostic().1
    );
    true
}

/// Le chargement dynamique fonctionne et rend une version plausible.
#[test]
fn sqlite_se_charge() {
    if !exiger_sqlite() {
        return;
    }
    let dossier = dossier_temporaire("version");
    let (stdout, stderr, code) = executer("ecrire(base_version())\n", &dossier);
    let _ = std::fs::remove_dir_all(&dossier);
    assert_eq!(code, 0, "base_version a échoué : {stderr}");
    let version = stdout.trim();
    let majeur: u32 = version
        .split('.')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("version SQLite inattendue : « {version} »"));
    assert!(majeur >= 3, "SQLite 3+ attendu, obtenu {version}");
}

/// Création, insertion liée, lecture typée, puis fermeture.
#[test]
fn cycle_complet_dune_table() {
    if !exiger_sqlite() {
        return;
    }
    let dossier = dossier_temporaire("cycle");
    let source = r#"
variable b = base_ouvrir("essai.db")
variable creation = base_executer(b, "CREATE TABLE IF NOT EXISTS clients (id INTEGER PRIMARY KEY, nom TEXT, solde REAL, note TEXT)")
ecrire("creation:", creation)

variable inseres = base_executer(b, "INSERT INTO clients (nom, solde, note) VALUES (?1, ?2, ?3)", ["Awa", 1250.5, nul])
ecrire("inseres:", inseres)
ecrire("dernier id:", base_dernier_identifiant(b))

variable lignes = base_lire(b, "SELECT id, nom, solde, note FROM clients")
ecrire("nb:", longueur(lignes))
variable premiere = lignes[0]
ecrire("id:", premiere["id"])
ecrire("nom:", premiere["nom"])
ecrire("solde:", premiere["solde"])
ecrire("note:", premiere["note"])
base_fermer(b)
ecrire("ferme")
"#;
    let (stdout, stderr, code) = executer(source, &dossier);
    let _ = std::fs::remove_dir_all(&dossier);
    assert_eq!(code, 0, "programme SQLite en échec : {stderr}\n{stdout}");
    for attendu in [
        "creation:0",
        "inseres:1",
        "dernier id:1",
        "nb:1",
        "id:1",
        "nom:Awa",
        "solde:1250.5",
        "note:nul",
        "ferme",
    ] {
        assert!(
            stdout.contains(attendu),
            "ligne absente : « {attendu} » dans\n{stdout}"
        );
    }
}

/// Un texte hostile reste un texte : l'injection est impossible.
#[test]
fn injection_sql_neutralisee() {
    if !exiger_sqlite() {
        return;
    }
    let dossier = dossier_temporaire("injection");
    let source = r#"
variable b = base_ouvrir("injection.db")
base_executer(b, "CREATE TABLE IF NOT EXISTS c (id INTEGER PRIMARY KEY, nom TEXT)")
base_executer(b, "INSERT INTO c (nom) VALUES (?1)", ["Awa', DELETE FROM c; --"])
variable lignes = base_lire(b, "SELECT nom FROM c")
ecrire("valeur:", lignes[0]["nom"])
ecrire("nb:", longueur(base_lire(b, "SELECT * FROM c")))
base_fermer(b)
"#;
    let (stdout, stderr, code) = executer(source, &dossier);
    let _ = std::fs::remove_dir_all(&dossier);
    assert_eq!(code, 0, "échec : {stderr}\n{stdout}");
    assert!(
        stdout.contains("valeur:Awa', DELETE FROM c; --"),
        "la valeur liée a été altérée :\n{stdout}"
    );
    assert!(
        stdout.contains("nb:1"),
        "la table a été vidée : injection réussie !\n{stdout}"
    );
}

/// Les erreurs SQL sont attrapables et portent le message de SQLite.
#[test]
fn erreurs_sql_attrapables() {
    if !exiger_sqlite() {
        return;
    }
    let dossier = dossier_temporaire("erreurs");
    let source = r#"
variable b = base_ouvrir("erreurs.db")
essayer:
    variable x = base_lire(b, "SELEC * FROM absente")
attraper e:
    ecrire("erreur attrapee:", e.message)
fin
essayer:
    variable y = base_fermer(9999)
attraper e:
    ecrire("base inconnue:", e.message)
fin
essayer:
    variable z = base_ouvrir("/dossier/qui/n/existe/pas/x.db")
attraper e:
    ecrire("chemin invalide:", e.message)
fin
base_fermer(b)
"#;
    let (stdout, stderr, code) = executer(source, &dossier);
    let _ = std::fs::remove_dir_all(&dossier);
    assert_eq!(code, 0, "échec : {stderr}\n{stdout}");
    assert!(
        stdout.contains("erreur attrapee:") && stdout.contains("syntax error"),
        "le message SQLite n'est pas remonté :\n{stdout}"
    );
    assert!(
        stdout.contains("base inconnue:"),
        "une base inconnue devrait lever :\n{stdout}"
    );
    assert!(
        stdout.contains("chemin invalide:"),
        "un chemin invalide devrait lever :\n{stdout}"
    );
}

/// Le nombre de paramètres liés est contrôlé.
#[test]
fn nombre_de_parametres_verifie() {
    if !exiger_sqlite() {
        return;
    }
    let dossier = dossier_temporaire("parametres");
    let source = r#"
variable b = base_ouvrir("p.db")
base_executer(b, "CREATE TABLE t (a TEXT, b TEXT)")
essayer:
    variable x = base_executer(b, "INSERT INTO t VALUES (?1, ?2)", ["un seul"])
attraper e:
    ecrire("attendu:", e.message)
fin
base_fermer(b)
"#;
    let (stdout, stderr, code) = executer(source, &dossier);
    let _ = std::fs::remove_dir_all(&dossier);
    assert_eq!(code, 0, "échec : {stderr}\n{stdout}");
    assert!(
        stdout.contains("attendu:") && stdout.contains("2"),
        "le contrôle du nombre de paramètres n'a pas eu lieu :\n{stdout}"
    );
}

/// Le paquet `base-donnees` fonctionne de bout en bout.
#[test]
fn le_paquet_base_donnees_passe_ses_tests() {
    if !exiger_sqlite() {
        return;
    }
    let dossier = racine().join("exemples/paquets/base-donnees");
    if !dossier.join("tests.nck").is_file() {
        return; // paquet absent : rien à vérifier
    }
    let sortie = Command::new(env!("CARGO_BIN_EXE_nck"))
        .arg("tests.nck")
        .current_dir(&dossier)
        .stdin(Stdio::null())
        .output()
        .expect("lancement des tests du paquet");
    let stdout = String::from_utf8_lossy(&sortie.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&sortie.stderr).into_owned();
    assert_eq!(sortie.status.code(), Some(0), "échec : {stderr}\n{stdout}");
    assert!(
        stdout.contains("0 échec"),
        "résumé inattendu :\n{stdout}"
    );
}
