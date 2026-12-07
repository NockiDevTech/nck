//! Parité d'exécution du paquet **P3** : le moteur Rust contre les attendus
//! extraits du moteur Python de référence (``outils/fix_execution.py` (supprimé en P8)`).
//!
//! `tests/cas_execution/attendus.json` fige, pour chacun des 22 programmes du
//! corpus, ce que produit `python3 -m nck` : sortie standard, code de retour et
//! (le cas échéant) l'erreur levée — espèce, message, ligne, colonne. Ce fichier
//! les soumet au moteur Rust, de deux façons complémentaires :
//!
//! - **le binaire** `nck-exec` (sous-processus) pour la sortie texte et le code
//!   de retour, exactement comme la CLI Python ;
//! - **l'API de bibliothèque** [`nck_moteur::interpreteur::executer_source`] pour
//!   l'identité de l'erreur (espèce, message, position), que la CLI reformate.
//!
//! Les programmes non déterministes (`horloge`, `aleatoire`, fichiers, `lire`)
//! sont refusés à la generation du corpus par la double passe de
//! ``outils/fix_execution.py` (supprimé en P8)` : chaque cas est donc reproductible.

use std::io::Write;
use std::process::{Command, Stdio};

use nck_moteur::erreurs::EspeceErreur;
use nck_moteur::interpreteur;

/// Un cas du corpus, tel que écrit par ``outils/fix_execution.py` (supprimé en P8)`.
#[derive(Clone)]
struct Cas {
    nom: String,
    fichier: String,
    source: String,
    arguments: Vec<String>,
    entree: String,
    stdout: String,
    stderr: String,
    code: i32,
    /// `null` quand le programme se termine normalement.
    erreur: Option<ErreurAttendue>,
}

/// L'erreur attendue (espèce Python, message, position).
#[derive(Clone)]
struct ErreurAttendue {
    type_: String,
    message: String,
    ligne: u64,
    colonne: u64,
}

// ------------------------------------------------------------------ JSON
//
// Pas de crate de sérialisation (règle R3) : le même mini-lecteur que
// `src/bin/nck-verif.rs`, réduit aux seules formes du corpus.

#[derive(Clone)]
#[allow(dead_code)]
enum Json {
    Null,
    Bool(bool),
    Nombre(String),
    Texte(String),
    Liste(Vec<Json>),
    Objet(Vec<(String, Json)>),
}

struct Lecteur {
    caractères: Vec<char>,
    index: usize,
}

impl Lecteur {
    fn nouveau(source: &str) -> Lecteur {
        Lecteur {
            caractères: source.chars().collect(),
            index: 0,
        }
    }

    fn espaces(&mut self) {
        while self.caractères.get(self.index).is_some_and(|c| c.is_whitespace()) {
            self.index += 1;
        }
    }

    fn mot(&mut self, attendu: &str) -> Result<(), String> {
        for c in attendu.chars() {
            if self.caractères.get(self.index) != Some(&c) {
                return Err("JSON invalide".to_string());
            }
            self.index += 1;
        }
        Ok(())
    }

    fn chaine(&mut self) -> Result<String, String> {
        self.index += 1;
        let mut sortie = String::new();
        while let Some(c) = self.caractères.get(self.index).copied() {
            self.index += 1;
            match c {
                '"' => return Ok(sortie),
                '\\' => {
                    let e = *self
                        .caractères
                        .get(self.index)
                        .ok_or("échappement JSON incomplet")?;
                    self.index += 1;
                    match e {
                        '"' => sortie.push('"'),
                        '\\' => sortie.push('\\'),
                        '/' => sortie.push('/'),
                        'b' => sortie.push('\u{8}'),
                        'f' => sortie.push('\u{c}'),
                        'n' => sortie.push('\n'),
                        'r' => sortie.push('\r'),
                        't' => sortie.push('\t'),
                        'u' => {
                            let fin = self.index + 4;
                            let hex: String = self
                                .caractères
                                .get(self.index..fin)
                                .ok_or("échappement unicode invalide")?
                                .iter()
                                .collect();
                            let valeur = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "échappement unicode invalide")?;
                            self.index = fin;
                            sortie.push(char::from_u32(valeur).ok_or("caractère invalide")?);
                        }
                        _ => return Err("échappement JSON invalide".to_string()),
                    }
                }
                c => sortie.push(c),
            }
        }
        Err("chaîne JSON non terminée".to_string())
    }

    fn prendre(&mut self) -> Result<Json, String> {
        self.espaces();
        match self.caractères.get(self.index).copied() {
            Some('n') => {
                self.mot("null")?;
                Ok(Json::Null)
            }
            Some('t') => {
                self.mot("true")?;
                Ok(Json::Bool(true))
            }
            Some('f') => {
                self.mot("false")?;
                Ok(Json::Bool(false))
            }
            Some('"') => Ok(Json::Texte(self.chaine()?)),
            Some('[') => {
                self.index += 1;
                let mut valeurs = Vec::new();
                self.espaces();
                if self.caractères.get(self.index) == Some(&']') {
                    self.index += 1;
                    return Ok(Json::Liste(valeurs));
                }
                loop {
                    valeurs.push(self.prendre()?);
                    self.espaces();
                    match self.caractères.get(self.index) {
                        Some(',') => self.index += 1,
                        Some(']') => {
                            self.index += 1;
                            break;
                        }
                        _ => return Err("tableau JSON invalide".to_string()),
                    }
                }
                Ok(Json::Liste(valeurs))
            }
            Some('{') => {
                self.index += 1;
                let mut champs = Vec::new();
                self.espaces();
                if self.caractères.get(self.index) == Some(&'}') {
                    self.index += 1;
                    return Ok(Json::Objet(champs));
                }
                loop {
                    self.espaces();
                    if self.caractères.get(self.index) != Some(&'"') {
                        return Err("clé JSON invalide".to_string());
                    }
                    let cle = self.chaine()?;
                    self.espaces();
                    if self.caractères.get(self.index) != Some(&':') {
                        return Err("objet JSON invalide".to_string());
                    }
                    self.index += 1;
                    champs.push((cle, self.prendre()?));
                    self.espaces();
                    match self.caractères.get(self.index) {
                        Some(',') => self.index += 1,
                        Some('}') => {
                            self.index += 1;
                            break;
                        }
                        _ => return Err("objet JSON invalide".to_string()),
                    }
                }
                Ok(Json::Objet(champs))
            }
            Some('-' | '0'..='9') => {
                let debut = self.index;
                while self
                    .caractères
                    .get(self.index)
                    .is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E'))
                {
                    self.index += 1;
                }
                Ok(Json::Nombre(self.caractères[debut..self.index].iter().collect()))
            }
            _ => Err(format!("JSON invalide près de la position {}", self.index)),
        }
    }
}

fn champ<'a>(json: &'a Json, cle: &str) -> Result<&'a Json, String> {
    match json {
        Json::Objet(champs) => champs
            .iter()
            .find(|(k, _)| k == cle)
            .map(|(_, v)| v)
            .ok_or_else(|| format!("champ manquant : {cle}")),
        _ => Err("objet JSON attendu".to_string()),
    }
}

fn optionnel<'a>(json: &'a Json, cle: &str) -> Option<&'a Json> {
    champ(json, cle).ok().filter(|v| !matches!(v, Json::Null))
}

fn texte(json: &Json) -> Result<String, String> {
    match json {
        Json::Texte(t) => Ok(t.clone()),
        _ => Err("texte JSON attendu".to_string()),
    }
}

fn nombre(json: &Json) -> u64 {
    match json {
        Json::Nombre(n) => n.parse().unwrap_or(0),
        _ => 0,
    }
}

fn liste(json: &Json) -> Result<&[Json], String> {
    match json {
        Json::Liste(valeurs) => Ok(valeurs),
        _ => Err("tableau JSON attendu".to_string()),
    }
}

fn erreur_attendue(json: Option<&Json>) -> Result<Option<ErreurAttendue>, String> {
    let Some(json) = json else { return Ok(None) };
    Ok(Some(ErreurAttendue {
        type_: texte(champ(json, "type")?)?,
        message: texte(champ(json, "message")?)?,
        ligne: nombre(champ(json, "ligne")?),
        colonne: nombre(champ(json, "colonne")?),
    }))
}

/// Le corpus complet, depuis `tests/cas_execution/attendus.json`.
fn corpus() -> Vec<Cas> {
    corpus_de("attendus.json")
}

/// Un corpus du dossier `tests/cas_execution/` — `attendus.json` pour les
/// programmes d'exemple (P3), `test_nck.json` pour la suite de comportement
/// `tests/test_nck.py`, figée par `outils/figer_tests_nck.py` (P8).
fn corpus_de(nom: &str) -> Vec<Cas> {
    let chemin = format!("{}/tests/cas_execution/{nom}", env!("CARGO_MANIFEST_DIR"));
    let brut = std::fs::read_to_string(&chemin)
        .unwrap_or_else(|e| panic!("lecture de {chemin} : {e}"));
    let json = Lecteur::nouveau(&brut)
        .prendre()
        .expect("attendus.json est un JSON valide");
    let cas = champ(&json, "cas").expect("la racine porte la clé « cas »");
    liste(cas)
        .expect("« cas » est une liste")
        .iter()
        .map(|un| {
            let erreur = optionnel(un, "erreur");
            let brut = |cle: &str| champ(un, cle).expect("champ présent").clone();
            Cas {
                nom: texte(&brut("nom")).expect("nom"),
                fichier: texte(&brut("fichier")).expect("fichier"),
                source: texte(&brut("source")).expect("source"),
                arguments: match optionnel(un, "arguments") {
                    Some(valeurs) => liste(valeurs)
                        .expect("arguments est une liste")
                        .iter()
                        .map(|v| texte(v).expect("argument"))
                        .collect(),
                    None => Vec::new(),
                },
                entree: optionnel(un, "entree")
                    .map(texte)
                    .transpose()
                    .ok()
                    .flatten()
                    .unwrap_or_default(),
                stdout: texte(&brut("stdout")).expect("stdout"),
                stderr: texte(&brut("stderr")).expect("stderr"),
                code: nombre(&brut("code")) as i32,
                erreur: erreur_attendue(erreur).expect("erreur attendue lisible"),
            }
        })
        .collect()
}

// ------------------------------------------------------------- exécution

/// Compteur des fichiers temporaires : les tests courent en parallèle et un
/// nom dérivé du seul cas laisserait une course entre deux exécutions.
static COMPTEUR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Exécute `nck-exec fichier args` et rend `(stdout, stderr, code)`.
fn executer_binaires(cas: &Cas) -> (String, String, i32) {
    let dossier = std::env::temp_dir().join("nck-parity");
    std::fs::create_dir_all(&dossier).expect("dossier de travail disponible");
    let tour = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let chemin = dossier.join(format!(
        "{}-{}-{tour}.nck",
        cas.nom,
        std::process::id()
    ));
    std::fs::write(&chemin, &cas.source).expect("écriture du programme");

    let executable = env!("CARGO_BIN_EXE_nck-exec");
    let mut processus = Command::new(executable)
        .arg(&chemin)
        .args(&cas.arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("démarrage de nck-exec");
    if let Some(mut entree) = processus.stdin.take() {
        let _ = entree.write_all(cas.entree.as_bytes());
    }
    let avec = processus.wait_with_output().expect("nck-exec se termine");
    let _ = std::fs::remove_file(&chemin);
    (
        String::from_utf8_lossy(&avec.stdout).into_owned(),
        String::from_utf8_lossy(&avec.stderr).into_owned(),
        avec.status.code().unwrap_or(-1),
    )
}

/// L'espèce Python d'une [`nck_moteur::erreurs::ErreurNck`].
fn espece_python(espece: EspeceErreur) -> String {
    espece.nom_classe_python().to_string()
}

/// Un cas, rapporté sous forme de lignes comparables (`Ok(())` si concordance).
fn verifier(cas: &Cas) -> Result<(), String> {
    let (stdout, stderr, code) = executer_binaires(cas);
    let mut ecarts = Vec::new();
    if stdout != cas.stdout {
        ecarts.push(format!("sortie attendue  :{:?}", cas.stdout));
        ecarts.push(format!("sortie obtenue   :{:?}", stdout));
    }
    // Le corpus a été généré **en bibliothèque** (l'erreur y est levée, pas
    // imprimée) : la CLI, elle, l'affiche. Attendu donc : vide sans erreur,
    // une erreur formatée sinon.
    if cas.erreur.is_none() {
        if !stderr.is_empty() && cas.stderr.is_empty() {
            ecarts.push(format!("sortie d'erreur inattendue : {:?}", stderr));
        }
    } else if stderr.is_empty() {
        ecarts.push("l'erreur n'apparaît pas sur la sortie d'erreur".to_string());
    }
    if code != cas.code {
        ecarts.push(format!("code attendu : {}", cas.code));
        ecarts.push(format!("code obtenu  : {code}"));
    }
    // L'identité de l'erreur passe par l'API de bibliothèque : la CLI ne rend
    // qu'un message formaté.
    let resultat = interpreteur::executer_source_avec_arguments(
        &cas.source,
        &cas.fichier,
        &cas.arguments,
    );
    match (&cas.erreur, &resultat) {
        (None, Ok(_)) => {}
        (None, Err(erreur)) => ecarts.push(format!(
            "erreur inattendue : {} : {} (ligne {}, colonne {})",
            espece_python(erreur.espece),
            erreur.message,
            erreur.ligne,
            erreur.colonne
        )),
        (Some(attendue), Err(erreur)) => {
            if espece_python(erreur.espece) != attendue.type_ {
                ecarts.push(format!(
                    "espèce attendue : {}, obtenue : {}",
                    attendue.type_,
                    espece_python(erreur.espece)
                ));
            }
            if erreur.message != attendue.message {
                ecarts.push(format!(
                    "message attendu  : {:?}",
                    attendue.message
                ));
                ecarts.push(format!("message obtenu   : {:?}", erreur.message));
            }
            if (erreur.ligne as u64, erreur.colonne as u64) != (attendue.ligne, attendue.colonne) {
                ecarts.push(format!(
                    "position attendue : {}:{}, obtenue : {}:{}",
                    attendue.ligne, attendue.colonne, erreur.ligne, erreur.colonne
                ));
            }
        }
        (Some(attendue), Ok(_)) => ecarts.push(format!(
            "erreur attendue mais programme réussi : {} : {}",
            attendue.type_, attendue.message
        )),
    }
    if ecarts.is_empty() {
        Ok(())
    } else {
        Err(ecarts.join("\n"))
    }
}

/// Chaque cas du corpus, un test séparé (le nom du cas apparaît alors dans la
/// sortie de `cargo test`).
#[test]
fn corpus_execution() {
    let cas = corpus();
    assert!(!cas.is_empty(), "le corpus d'exécution est vide");
    let echoues = passer(&cas);
    assert!(
        echoues.is_empty(),
        "{} cas en écart :\n\n{}",
        echoues.len(),
        echoues.join("\n\n")
    );
}

/// La suite de comportement `tests/test_nck.py` (125 cas figés).
///
/// C'est elle qui protège le langage après P8 : chaque programme y est un
/// fragment de la documentation vivante — types, contrôle, fonctions,
/// classes, erreurs, bornes numériques. L'or vient de
/// `outils/figer_tests_nck.py`, qui lit la source des tests Python.
#[test]
fn suite_de_comportement_test_nck() {
    let cas = corpus_de("test_nck.json");
    assert!(
        cas.len() >= 120,
        "corpus test_nck trop petit : {} cas",
        cas.len()
    );
    let avec_erreur = cas.iter().filter(|c| c.erreur.is_some()).count();
    assert!(
        avec_erreur >= 30,
        "seulement {avec_erreur} cas d'erreur : la suite perd sa couverture négative"
    );
    let echoues = passer(&cas);
    assert!(
        echoues.is_empty(),
        "{} cas en écart :\n\n{}",
        echoues.len(),
        echoues.join("\n\n")
    );
}

/// Joue tous les cas ; rend les écarts (un texte par cas fautif).
fn passer(cas: &[Cas]) -> Vec<String> {
    // Même condition que le binaire : grande pile, sinon une récursion
    // profonde (cas `test_recursion_trop_profonde`) déborde au lieu de lever.
    // Chaque cas trie ses écarts **dans l'ordre du corpus** : le fil rend un
    // vecteur indexé, pas des résultats dans l'ordre d'achèvement.
    let resultats: Vec<Result<(), String>> = nck_moteur::pile::avec_grande_pile({
        let copies: Vec<Cas> = cas.to_vec();
        move || copies.iter().map(verifier).collect()
    })
    .expect("fil du moteur");
    let mut echoues = Vec::new();
    for (un, resultat) in cas.iter().zip(resultats) {
        if let Err(ecart) = resultat {
            echoues.push(format!("### {}\n{ecart}", un.nom));
        }
    }
    echoues
}

/// Le corpus couvre bien les deux faces : programmes qui réussissent et
/// programmes qui lèvent une erreur.
#[test]
fn corpus_complet_et_mixte() {
    let cas = corpus();
    let avec_erreur = cas.iter().filter(|c| c.erreur.is_some()).count();
    assert!(cas.len() >= 20, "corpus trop petit : {} cas", cas.len());
    assert!(avec_erreur >= 4, "seuls {avec_erreur} cas lèvent une erreur");
    // Tous les programmes du corpus sont déterministes (double passe à la
    // génération) : deux exécutions du binaire doivent concordance.
    for un in cas.iter().take(3) {
        let premier = executer_binaires(un);
        let second = executer_binaires(un);
        assert_eq!(premier, second, "le cas {} n'est pas déterministe", un.nom);
    }
}

/// `entree` est transmise à `lire()` : un programme qui lit sort comme le
/// Python (ici, la chaîne vide = fin de fichier).
#[test]
fn entree_transmise_au_programme() {
    let dossier = std::env::temp_dir().join("nck-parity");
    std::fs::create_dir_all(&dossier).expect("dossier de travail disponible");
    let chemin = dossier.join(format!("entree-{}.nck", std::process::id()));
    std::fs::write(
        &chemin,
        "variable saisie = lire()\necrire(\"lu :\", saisie)\n",
    )
    .expect("écriture");
    let executable = env!("CARGO_BIN_EXE_nck-exec");
    let mut processus = Command::new(executable)
        .arg(&chemin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("démarrage");
    processus
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"Awa\n")
        .expect("écriture de l'entrée");
    let sortie = processus.wait_with_output().expect("fin du programme");
    let _ = std::fs::remove_file(&chemin);
    let texte = String::from_utf8_lossy(&sortie.stdout).into_owned();
    // `lire()` rend la ligne sans son saut de ligne final (comme Python).
    assert_eq!(texte, "lu : Awa\n", "sortie : {texte:?}");
    // Et le corpus ne contient aucun cas avec une entrée non vide : la
    // reproductibilité du corpus ne dépend pas de cette épreuve.
    assert!(corpus().iter().all(|c| c.entree.is_empty()));
}
// --------------------------------------------------------------------------
// Des cas écrits à la main, en plus du corpus généré : ils gardent les pièges
// que le moteur Python a mis du temps à régler.
// --------------------------------------------------------------------------

#[test]
fn divisions_et_signes_au_fil_de_leau() {
    // `/` est **réelle** (le réel est le résultat le plus précis),
    // `division_entiere` est euclidienne et `%` suit le **diviseur** — c'est
    // le Python qui fait foi. (`//` n'existe pas : c'est un commentaire.)
    let (stdout, _, code) = executer(
        "\
ecrire(7 / 2)
ecrire(division_entiere(7, 2))
ecrire(division_entiere(-7, 2))
ecrire(7 % 3)
ecrire(-7 % 3)
ecrire(7 % -3)
ecrire(puissance(10, 20))
ecrire(1 / 3)
",
    );
    assert_eq!(code, 0, "sortie : {stdout}");
    assert_eq!(
        stdout,
        "3.5\n3\n-3\n1\n2\n-2\n100000000000000000000\n0.3333333333333333\n",
        "sortie obtenue : {stdout}"
    );
}

#[test]
fn comparaison_par_operateur_des_objets() {
    // `a > b` interroge l'objet de **droite** : c'est l'ordre du Python, et
    // `confort.nck` en dépend.
    let (stdout, _, code) = executer(
        "\
classe Point:
    x: entier
    y: entier

    fonction inferieur(autre: Point) -> booleen:
        retourner (autre.x > soi.x) ou (autre.x == soi.x et autre.y > soi.y)
    fin
fin

variable a = Point(x = 4, y = 6)
variable b = Point(x = 0, y = 0)
ecrire(a > b)
ecrire(a >= b)
ecrire(b < a)
",
    );
    assert_eq!(code, 0, "sortie d'erreur : {stdout}");
    assert_eq!(stdout, "vrai\nvrai\nvrai\n", "sortie obtenue : {stdout}");
}

#[test]
fn arguments_par_defaut_appliques_aux_derniers_parametres() {
    // Le Python découpe `defauts[len(args) - min:]` : les défauts sont les
    // **derniers** paramètres.
    let (stdout, _, code) = executer(
        r#"fonction saluer(nom: texte, salutation: texte = "Bonjour") -> texte:
    retourner salutation + " " + nom
fin

ecrire(saluer("Ali"))
ecrire(saluer("Ali", "Salut"))
"#,
    );
    assert_eq!(code, 0, "sortie d'erreur : {stdout}");
    assert_eq!(
        stdout,
        "Bonjour Ali\nSalut Ali\n",
        "sortie obtenue : {stdout}"
    );
}

#[test]
fn heritage_et_methode_du_parent() {
    // `parent.methode()` ne doit pas se rappeler indéfiniment : le Rust
    // empilait l'objet deux fois, d'où un débordement de pile.
    let (stdout, _, code) = executer(
        r#"classe Forme:
    nom: texte

    fonction decrire() -> texte:
        retourner "forme " + soi.nom
    fin
fin

classe Carree herite Forme:
    fonction decrire() -> texte:
        retourner "carré de " + parent.decrire()
    fin
fin

ecrire(Carree("A").decrire())
"#,
    );
    assert_eq!(code, 0, "sortie d'erreur : {stdout}");
    assert_eq!(stdout, "carré de forme A\n", "sortie obtenue : {stdout}");
}

#[test]
fn quitter_definit_le_code_de_sortie() {
    assert_eq!(
        interpreteur::executer_source_avec_arguments(
            "ecrire(\"avant\")\nquitter(3)\necrire(\"jamais\")\n",
            "<test>",
            &[]
        )
        .expect("quitter est un signal"),
        Some(3)
    );
}

/// Exécute [`source`] dans un fichier temporaire et rend
/// `(sortie standard, sortie d'erreur, code de sortie)` — le chemin complet,
/// celui de la CLI.
fn executer(source: &str) -> (String, String, i64) {
    let fichier = std::env::temp_dir().join(format!(
        "port-interpretation-{:x}.nck",
        {
            let mut h = 0xcbf29ce484222325u64;
            for octet in source.as_bytes() {
                h = (h ^ u64::from(*octet)).wrapping_mul(0x100000001b3);
            }
            h
        }
    ));
    std::fs::write(&fichier, source).expect("écriture du fichier temporaire");
    let sortie = std::process::Command::new(env!("CARGO_BIN_EXE_nck-exec"))
        .arg(&fichier)
        .output()
        .expect("exécution du binaire");
    let _ = std::fs::remove_file(&fichier);
    (
        String::from_utf8_lossy(&sortie.stdout).to_string(),
        String::from_utf8_lossy(&sortie.stderr).to_string(),
        sortie.status.code().unwrap_or(-1) as i64,
    )
}

/// **Régression P8** — un corps de fonction déclaré dans un **module** doit être
/// exécuté avec les annotations de ce module, pas avec celles du principal.
///
/// Les annotations sont indexées par `(ligne, colonne)` : quand un module et le
/// principal ont tous deux un appel à la même position, la table du principal
/// répondait à la place de celle du module. Le programme du tutoriel
/// (`docs/tutoriel/tutoriel.md`, section 9) échouait donc :
/// `'inconnu' n'est pas une fonction (c'est un classe)`, alors que le moteur
/// Python affichait `pain`.
#[test]
fn fonction_de_module_lue_avec_les_annotations_du_module() {
    let dossier = std::env::temp_dir().join(format!("nck-regression-module-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    std::fs::create_dir_all(&dossier).expect("dossier de test");
    std::fs::write(
        dossier.join("taches.nck"),
        "classe Tache:\n    titre: texte\n    priorite: entier = 1\nfin\n\n\
         fonction creer(titre: texte) -> Tache: retourner Tache(titre)\n",
    )
    .expect("module");
    std::fs::write(
        dossier.join("principal.nck"),
        "depuis \"taches.nck\" importer Tache, creer\nvariable t = creer(\"pain\")\necrire(t.titre)\n",
    )
    .expect("principal");
    let sortie = std::process::Command::new(env!("CARGO_BIN_EXE_nck-exec"))
        .arg(dossier.join("principal.nck"))
        .output()
        .expect("exécution du binaire");
    let _ = std::fs::remove_dir_all(&dossier);
    assert_eq!(
        String::from_utf8_lossy(&sortie.stdout),
        "pain\n",
        "stderr : {}",
        String::from_utf8_lossy(&sortie.stderr)
    );
    assert_eq!(sortie.status.code(), Some(0));
}
