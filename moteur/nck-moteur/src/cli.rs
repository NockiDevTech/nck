//! Commande `nck` : exécution, vérification, REPL, info. — **Paquet P4**.
//!
//! Portage de `nck/cli.py` (`main(argv) -> int`, `commande_executer`,
//! `commande_verifier`, `repl`, `banniere`, `afficher_erreur`…). Le binaire natif
//! vit dans `src/bin/nck.rs` et n'a rien d'autre à faire que d'appeler
//! [`principal`] — toute la logique est ici, testable.
//!
//! # Parité
//!
//! ``outils/parity_cli.py` (supprimé en P8)` compare `python3 -m nck …` et `nck …` commande par
//! commande : sortie standard, sortie d'erreur et code de retour. Trois écarts
//! sont **structurels** et normalisés par le script :
//!
//! - la ligne « installé : … » de la bannière et les chemins de `info`
//!   dépendent de la machine (Python montre `__main__.py`, le natif son
//!   exécutable) ;
//! - `info` ne peut pas rendre de version de Python : le binaire natif n'en
//!   embarque pas ;
//! - l'aide d'`argparse` se replie à la largeur du terminal : le natif imprime
//!   le texte figé à 80 colonnes, la valeur par défaut quand la sortie n'est
//!   pas un terminal. Le script épingle `COLUMNS=80` des deux côtés.
//!
//! Les commandes `init`, `installer`, `desinstaller` et `paquets` vivent dans
//! `paquets.py` (**P5**) et `serveur` dans `serveur.py` (**P6**) : analyse
//! d'arguments et action sont portées, plus aucune commande n'est en attente.

use std::io::{Read, Write};
use std::path::PathBuf;

/// `nck/__init__.py` : `__version__`. Un test le recalle au Python.
pub const VERSION: &str = "0.13.0";

/// `cli.EXTENSION` : seul un fichier `.nck` est exécutable.
pub const EXTENSION: &str = ".nck";

/// Les sous-commandes connues (`cli.main`, variable locale `commandes`). Une
/// option inconnue en première position est donc traitée comme un **fichier**
/// (`nck README.md` → `nck executer README.md`).
const COMMANDES: &[&str] = &[
    "executer",
    "verifier",
    "repl",
    "serveur",
    "info",
    "init",
    "installer",
    "desinstaller",
    "paquets",
    "paquet-preparer",
    "-h",
    "--help",
    "--version",
];

// ============================================================= sortie, erreurs

/// Écrit `texte` sur la sortie standard, en UTF-8, sans ajout de saut de ligne.
pub fn ecrire(texte: &str) {
    let mut sortie = std::io::stdout();
    let _ = sortie.write_all(texte.as_bytes());
    let _ = sortie.flush();
}

/// Écrit `texte` suivi d'un saut de ligne sur la sortie standard.
pub fn ecrire_ligne(texte: &str) {
    ecrire(&format!("{texte}\n"));
}

/// Écrit `message` sur la sortie d'erreur, suivi d'un saut de ligne.
pub fn ecrire_erreur(message: &str) {
    let mut sortie = std::io::stderr();
    let _ = sortie.write_all(message.as_bytes());
    let _ = sortie.write_all(b"\n");
    let _ = sortie.flush();
}

/// `cli.lire_fichier` : extension obligée, puis lecture UTF-8. Les deux échecs
/// passent par la sortie d'erreur et donnent le **code 2**.
pub fn lire_fichier(chemin: &str) -> Result<String, i32> {
    if !chemin.ends_with(EXTENSION) {
        ecrire_erreur(&format!(
            "Erreur : le fichier doit avoir l'extension {EXTENSION} (reçu : {chemin})"
        ));
        return Err(2);
    }
    let mut source = String::new();
    match std::fs::File::open(chemin).and_then(|mut f| f.read_to_string(&mut source)) {
        Ok(_) => Ok(source),
        Err(_) => {
            ecrire_erreur(&format!("Erreur : fichier introuvable : {chemin}"));
            Err(2)
        }
    }
}

/// `cli.afficher_erreur` : l'erreur est formattée avec la source du fichier
/// qu'elle **réellement** désigne — un fichier importé peut porter l'erreur.
pub fn afficher_erreur(erreur: &crate::erreurs::ErreurNck, source: &str, chemin: Option<&str>) {
    let mut texte = source.to_string();
    if let Some(chemin) = chemin {
        if erreur.fichier != chemin && std::path::Path::new(&erreur.fichier).exists() {
            if let Ok(contenu) = std::fs::read_to_string(&erreur.fichier) {
                texte = contenu;
            }
        }
    }
    ecrire_erreur(&erreur.formater(Some(&texte)));
}

/// `cli.erreur_interne` : une anomalie inattendue du moteur devient un message
/// NCK propre — jamais de trace technique. Le portage Rust n'a pas d'équivalent
/// direct aux classes d'exceptions du Python (`OverflowError`, `RecursionError`…) :
/// une **panique** est le seul cas possible, et `src/bin/nck.rs` la rend par ici.
pub fn erreur_interne(detail: &str) -> i32 {
    ecrire_erreur(&format!("Erreur : erreur interne de NCK ({detail})"));
    ecrire_erreur(
        "  Ceci est un bogue de NCK, pas de votre programme. Relancez avec NCK_DEBUG=1 pour la trace complète.",
    );
    2
}

// ==================================================================== bannière

/// `cli.BANNIERE` — le logo, avec la version et l'emplacement de l'installation.
pub fn banniere() -> String {
    format!(
        concat!(
            "  _   _  ____ _  __\n",
            " | \\ | |/ ___| |/ /   NCK {VERSION} — langage de programmation simple, typé et en français\n",
            " |  \\| | |   | ' /    installé : {ou}\n",
            " | |\\  | |___| . \\    nck fichier.nck        exécuter un programme\n",
            " |_| \\_|\\____|_|\\_\\   nck verifier f.nck     vérifier sans exécuter\n",
            "                      nck repl               mode interactif    |  nck --help : toutes les commandes\n",
        ),
        VERSION = VERSION,
        ou = emplacement_installation()
    )
}

/// `shutil.which("nck") or sys.argv[0]` : le `nck` du PATH, sinon l'exécutable
/// courant.
pub fn emplacement_installation() -> String {
    if let Some(trouve) = dans_path("nck") {
        return trouve;
    }
    std::env::args()
        .next()
        .unwrap_or_else(|| "nck".to_string())
}

/// `shutil.which` : premier exécutable du PATH portant ce nom.
fn dans_path(nom: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dossier in std::env::split_paths(&path) {
        let candidat = dossier.join(nom);
        if candidat.is_file() {
            return Some(candidat.to_string_lossy().into_owned());
        }
    }
    None
}

// ======================================================================= aide
//
// Textes d'`argparse` reproduits **tels quels** (Python 3.11, repli à 80
// colonnes — la valeur par défaut quand la sortie n'est pas un terminal). Ils
// viennent de `COLUMNS=80 python3 -m nck … --help` : ``outils/parity_cli.py` (supprimé en P8)`
// les compare octet à octet.


/// `nck --help / nck -h`.
pub const AIDE: &str = r#"usage: nck [-h] [--version]
           {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
           ...

NCK — langage de programmation simple, typé et en français.

positional arguments:
  {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}
    executer            exécute un fichier .nck (commande par défaut)
    verifier            vérifie la syntaxe et les types sans exécuter
    repl                mode interactif
    serveur             serveur d'analyse pour les éditeurs (autocomplétion,
                        survol, erreurs)
    info                affiche la version et l'emplacement de NCK
    init                crée un projet NCK (paquet.json)
    installer           installe un paquet ou les dépendances du projet
    desinstaller        retire une dépendance directe et les paquets
                        inutilisés
    paquets             liste les dépendances installées

options:
  -h, --help            show this help message and exit
  --version             show program's version number and exit
"#;


/// `nck executer -h`.
pub const AIDE_EXECUTER: &str = r#"usage: nck executer [-h] fichier ...

positional arguments:
  fichier
  arguments   arguments passés au programme (arguments())

options:
  -h, --help  show this help message and exit
"#;


/// `nck verifier -h`.
pub const AIDE_VERIFIER: &str = r#"usage: nck verifier [-h] fichier

positional arguments:
  fichier

options:
  -h, --help  show this help message and exit
"#;


/// `nck repl -h`.
pub const AIDE_REPL: &str = r#"usage: nck repl [-h]

options:
  -h, --help  show this help message and exit
"#;


/// `nck serveur -h`.
pub const AIDE_SERVEUR: &str = r#"usage: nck serveur [-h]

options:
  -h, --help  show this help message and exit
"#;


/// `nck info -h`.
pub const AIDE_INFO: &str = r#"usage: nck info [-h]

options:
  -h, --help  show this help message and exit
"#;


/// `nck init -h`.
pub const AIDE_INIT: &str = r#"usage: nck init [-h] [--nom NOM]

options:
  -h, --help  show this help message and exit
  --nom NOM   nom du projet (exemple : maths-plus)
"#;


/// `nck installer -h`.
pub const AIDE_INSTALLER: &str = r#"usage: nck installer [-h] [--index INDEX] [paquet]

positional arguments:
  paquet         nom ou nom@version (exemple : maths-plus@^1.2)

options:
  -h, --help     show this help message and exit
  --index INDEX  URL HTTPS ou chemin d'un index JSON local
"#;


/// `nck desinstaller -h`.
pub const AIDE_DESINSTALLER: &str = r#"usage: nck desinstaller [-h] [--index INDEX] paquet

positional arguments:
  paquet

options:
  -h, --help     show this help message and exit
  --index INDEX  URL HTTPS ou chemin d'un index JSON local
"#;


/// `nck paquets -h`.
pub const AIDE_PAQUET_PREPARER: &str = r#"usage: nck paquet-preparer <dossier> [--sortie D] [--url-base U]

Prépare une bibliothèque : archive reproductible et index à jour.
Aucun fichier n'est publié en ligne.

positional arguments:
  dossier        racine du paquet (contenant paquet.json)

options:
  --sortie D     dossier du ZIP et de index.json (défaut : registre-local)
  --url-base U   URL HTTPS du futur emplacement des ZIP
  -h, --help     affiche cette aide
"#;

pub const AIDE_PAQUETS: &str = r#"usage: nck paquets [-h]

options:
  -h, --help  show this help message and exit
"#;

// ======================================================= analyse des arguments
//
// Le portage reproduit le `ArgumentParser` de `cli.main` **et** ses messages
// d'erreur. Les règles relevées en exécutant le Python :
//
// - une option inconnue en première position n'est pas une commande : elle
//   devient un fichier (`nck -x` → `nck executer -x`) ;
// - `executer` take le reste en **REMAINDER** : `nck executer f.nck --x` passe
//   `--x` au programme ;
// - les arguments en trop des autres commandes remontent au parser **principal**
//   (donc son usage, et non celui de la sous-commande) ;
// - une option qui attend une valeur et ne l'a pas donne un message propre,
//   avec l'usage de la sous-commande.

/// Usage du parser principal (`argparse` le rejoue dans chaque erreur).
const USAGE: &str = "usage: nck [-h] [--version]\n\
                     \x20          {executer,verifier,repl,serveur,info,init,installer,desinstaller,paquets}\n\
                     \x20          ...\n";

/// Ce que la ligne de commande demande.
#[derive(Debug, PartialEq, Eq)]
pub enum Demande {
    Executer {
        fichier: String,
        arguments: Vec<String>,
    },
    Verifier {
        fichier: String,
    },
    Repl,
    Serveur,
    Info,
    Init {
        nom: Option<String>,
    },
    Installer {
        paquet: Option<String>,
        index: Option<String>,
    },
    Desinstaller {
        paquet: String,
        index: Option<String>,
    },
    Paquets,
    /// `paquet-preparer <dossier> [--sortie D] [--url-base U]` — l'ancien
    /// `outils/preparer_paquet.py`, porté en P8 (donne accès à la CLI).
    PaquetPreparer {
        dossier: String,
        sortie: String,
        url_base: Option<String>,
    },
    /// `--help` / `-h` : le texte d'aide à imprimer (global ou local).
    Aide(&'static str),
    /// `--version`.
    Version,
}

/// `ap.parse_args(args)`. `Err` porte le message d'`argparse` (usage compris) à
/// envoyer sur la sortie d'erreur avec le **code 2**.
pub fn analyser(args: &[String]) -> Result<Demande, String> {
    let mut args: Vec<String> = args.to_vec();
    // `nck fichier.nck` ≡ `nck executer fichier.nck`.
    if !COMMANDES.contains(&args[0].as_str()) {
        args.insert(0, "executer".to_string());
    }
    let commande = args[0].clone();
    let reste = &args[1..];
    match commande.as_str() {
        "--version" => Ok(Demande::Version),
        "-h" | "--help" => Ok(Demande::Aide(AIDE)),
        "executer" => executer(reste),
        "verifier" => verifier(reste),
        "repl" => sans_positionnel(reste, AIDE_REPL, Demande::Repl),
        "serveur" => sans_positionnel(reste, AIDE_SERVEUR, Demande::Serveur),
        "info" => sans_positionnel(reste, AIDE_INFO, Demande::Info),
        "paquets" => sans_positionnel(reste, AIDE_PAQUETS, Demande::Paquets),
        "paquet-preparer" => paquet_preparer(reste),
        "init" => init(reste),
        "installer" => installer(reste),
        "desinstaller" => desinstaller(reste),
        _ => Err(inconu(reste)),
    }
}

/// `paquet-preparer` : un dossier, `--sortie`, `--url-base`.
///
/// C'est le seul outil de développement conservé après P8 : `docs/PAQUETS.md`
/// le documente comme la voie de publication d'une bibliothèque, et le
/// préparateur Python a disparu avec le moteur.
fn paquet_preparer(reste: &[String]) -> Result<Demande, String> {
    let mut dossier: Option<String> = None;
    let mut sortie = "registre-local".to_string();
    let mut url_base: Option<String> = None;
    let mut i = 0;
    while i < reste.len() {
        let argument = &reste[i];
        if argument == "-h" || argument == "--help" {
            return Ok(Demande::Aide(AIDE_PAQUET_PREPARER));
        }
        if argument == "--sortie" || argument == "--url-base" {
            let Some(valeur) = reste.get(i + 1) else {
                return Err(format!(
                    "argument {argument} : une valeur attendue\n{}",
                    AIDE_PAQUET_PREPARER
                ));
            };
            if argument == "--sortie" {
                sortie = valeur.clone();
            } else {
                url_base = Some(valeur.clone());
            }
            i += 2;
            continue;
        }
        if argument.starts_with("--") {
            return Err(inconu(reste));
        }
        if dossier.is_some() {
            return Err(inconu(reste));
        }
        dossier = Some(argument.clone());
        i += 1;
    }
    let Some(dossier) = dossier else {
        return Err(format!(
            "paquet-preparer : dossier du paquet attendu\n{}",
            AIDE_PAQUET_PREPARER
        ));
    };
    Ok(Demande::PaquetPreparer {
        dossier,
        sortie,
        url_base,
    })
}

/// Erreur « arguments en trop » : c'est le parser **principal** qui la rend.
fn inconu(reste: &[String]) -> String {
    format!("{USAGE}nck: error: unrecognized arguments: {}", reste.join(" "))
}

/// Erreur d'une sous-commande : son propre usage, puis la ligne d'erreur.
fn erreur_sous_commande(commande: &str, usage: &str, message: &str) -> String {
    format!("usage: nck {commande} {usage}\nnck {commande}: error: {message}\n")
}

/// Options vues **avant** le premier argument positionnel (REMAINDER compris,
/// elles appartiennent alors au programme).
fn options_avant_positionnel(reste: &[String]) -> (Vec<String>, Vec<String>) {
    let mut avant = Vec::new();
    let mut apres = Vec::new();
    for argument in reste {
        if argument.starts_with('-') && apres.is_empty() {
            avant.push(argument.clone());
        } else {
            apres.push(argument.clone());
        }
    }
    (avant, apres)
}

/// `-h` / `--help` présent avant le premier positionnel.
fn demande_aide(avant: &[String]) -> bool {
    avant.iter().any(|x| x == "-h" || x == "--help")
}

/// Valeur d'une option (`--nom maths`) ou `None` si elle manque — le message
/// « expected one argument » d'`argparse`.
fn valeur_option(reste: &[String], nom: &str) -> (Option<String>, Option<String>) {
    let mut index = 0;
    while index < reste.len() {
        if reste[index] == nom {
            return match reste.get(index + 1) {
                Some(valeur) => (Some(valeur.clone()), None),
                None => (
                    None,
                    Some(format!("argument {nom}: expected one argument")),
                ),
            };
        }
        index += 1;
    }
    (None, None)
}

/// Retire les options et leurs valeurs de la liste, pour ne garder que les
/// positionnels.
fn sans_options(reste: &[String], options: &[&str]) -> Vec<String> {
    let mut positionnels = Vec::new();
    let mut index = 0;
    while index < reste.len() {
        let argument = &reste[index];
        if options.contains(&argument.as_str()) {
            index += 2; // l'option et sa valeur
            continue;
        }
        positionnels.push(argument.clone());
        index += 1;
    }
    positionnels
}

/// `nck executer fichier [arguments…]` — le reste est transmis tel quel au
/// programme (`argparse.REMAINDER`).
fn executer(reste: &[String]) -> Result<Demande, String> {
    let (avant, apres) = options_avant_positionnel(reste);
    if demande_aide(&avant) {
        return Ok(Demande::Aide(AIDE_EXECUTER));
    }
    let erreur = || {
        erreur_sous_commande(
            "executer",
            "[-h] fichier ...",
            "the following arguments are required: fichier, arguments",
        )
    };
    let Some(fichier) = apres.first() else {
        return Err(erreur());
    };
    if fichier.starts_with('-') {
        return Err(erreur());
    }
    Ok(Demande::Executer {
        fichier: fichier.clone(),
        arguments: apres[1..].to_vec(),
    })
}

/// `nck verifier fichier`.
fn verifier(reste: &[String]) -> Result<Demande, String> {
    let (avant, apres) = options_avant_positionnel(reste);
    if demande_aide(&avant) {
        return Ok(Demande::Aide(AIDE_VERIFIER));
    }
    let Some(fichier) = apres.first() else {
        return Err(erreur_sous_commande(
            "verifier",
            "[-h] fichier",
            "the following arguments are required: fichier",
        ));
    };
    if fichier.starts_with('-') {
        return Err(erreur_sous_commande(
            "verifier",
            "[-h] fichier",
            "the following arguments are required: fichier",
        ));
    }
    if apres.len() > 1 {
        return Err(inconu(&apres[1..]));
    }
    Ok(Demande::Verifier {
        fichier: fichier.clone(),
    })
}

/// Commandes sans argument positionnel (`repl`, `serveur`, `info`, `paquets`).
fn sans_positionnel(
    reste: &[String],
    aide: &'static str,
    demande: Demande,
) -> Result<Demande, String> {
    let (avant, apres) = options_avant_positionnel(reste);
    if demande_aide(&avant) {
        return Ok(Demande::Aide(aide));
    }
    if !avant.is_empty() || !apres.is_empty() {
        return Err(inconu(reste));
    }
    Ok(demande)
}

/// `nck init [--nom NOM]` — action portée au paquet P5.
fn init(reste: &[String]) -> Result<Demande, String> {
    let (avant, _) = options_avant_positionnel(reste);
    if demande_aide(&avant) {
        return Ok(Demande::Aide(AIDE_INIT));
    }
    let (_, manque) = valeur_option(reste, "--nom");
    if let Some(message) = manque {
        return Err(erreur_sous_commande("init", "[-h] [--nom NOM]", &message));
    }
    let positionnels = sans_options(reste, &["--nom"]);
    if !positionnels.is_empty() {
        return Err(inconu(&positionnels));
    }
    Ok(Demande::Init {
        nom: valeur_option(reste, "--nom").0,
    })
}

/// `nck installer [paquet] [--index URL]` — action portée au paquet P5.
fn installer(reste: &[String]) -> Result<Demande, String> {
    let (avant, _) = options_avant_positionnel(reste);
    if demande_aide(&avant) {
        return Ok(Demande::Aide(AIDE_INSTALLER));
    }
    let (_, manque) = valeur_option(reste, "--index");
    if let Some(message) = manque {
        return Err(erreur_sous_commande(
            "installer",
            "[-h] [--index INDEX] [paquet]",
            &message,
        ));
    }
    let positionnels = sans_options(reste, &["--index"]);
    if positionnels.len() > 1 {
        return Err(inconu(&positionnels[1..]));
    }
    Ok(Demande::Installer {
        paquet: positionnels.first().cloned(),
        index: valeur_option(reste, "--index").0,
    })
}

/// `nck desinstaller paquet [--index URL]` — action portée au paquet P5.
fn desinstaller(reste: &[String]) -> Result<Demande, String> {
    let (avant, _) = options_avant_positionnel(reste);
    if demande_aide(&avant) {
        return Ok(Demande::Aide(AIDE_DESINSTALLER));
    }
    let (_, manque) = valeur_option(reste, "--index");
    if let Some(message) = manque {
        return Err(erreur_sous_commande(
            "desinstaller",
            "[-h] [--index INDEX] paquet",
            &message,
        ));
    }
    let positionnels = sans_options(reste, &["--index"]);
    let Some(paquet) = positionnels.first() else {
        return Err(erreur_sous_commande(
            "desinstaller",
            "[-h] [--index INDEX] paquet",
            "the following arguments are required: paquet",
        ));
    };
    if positionnels.len() > 1 {
        return Err(inconu(&positionnels[1..]));
    }
    Ok(Demande::Desinstaller {
        paquet: paquet.clone(),
        index: valeur_option(reste, "--index").0,
    })
}

// ================================================================== commandes

/// `cli.commande_executer` : lire, exécuter, rendre le code de sortie.
pub fn commande_executer(fichier: &str, arguments: &[String]) -> i32 {
    let source = match lire_fichier(fichier) {
        Ok(source) => source,
        Err(code) => return code,
    };
    match crate::interpreteur::executer_source_avec_arguments(&source, fichier, arguments) {
        Ok(Some(code)) => code as i32,
        Ok(None) => 0,
        Err(erreur) => {
            afficher_erreur(&erreur, &source, Some(fichier));
            1
        }
    }
}

/// `cli.commande_verifier` : analyse et vérification des types, sans exécuter.
pub fn commande_verifier(fichier: &str) -> i32 {
    let source = match lire_fichier(fichier) {
        Ok(source) => source,
        Err(code) => return code,
    };
    match crate::interpreteur::compiler_source(&source, fichier) {
        Ok(_) => {
            ecrire_ligne(&format!("✓ {fichier} : aucune erreur"));
            0
        }
        Err(erreur) => {
            afficher_erreur(&erreur, &source, Some(fichier));
            1
        }
    }
}

/// `cli.main` : le point d'entrée du binaire (contrat gelé du paquet P4,
/// miroir de `main(argv) -> int`).
pub fn principal(args: &[String]) -> i32 {
    // `nck` tout seul : bannière puis mode interactif.
    if args.is_empty() {
        ecrire(&format!("{}\n", banniere()));
        return repl();
    }
    let demande = match analyser(args) {
        Ok(demande) => demande,
        Err(message) => {
            ecrire_erreur(message.trim_end());
            return 2;
        }
    };
    match demande {
        Demande::Aide(aide) => {
            ecrire(aide);
            0
        }
        Demande::Version => {
            ecrire_ligne(&format!("nck {VERSION}"));
            0
        }
        Demande::Executer {
            fichier,
            arguments,
        } => commande_executer(&fichier, &arguments),
        Demande::Verifier { fichier } => commande_verifier(&fichier),
        Demande::Info => commande_info(),
        Demande::Repl => repl(),
        Demande::Serveur => crate::serveur::main(),
        Demande::PaquetPreparer {
            dossier,
            sortie,
            url_base,
        } => commande_paquet_preparer(&dossier, &sortie, url_base.as_deref()),
        Demande::Init { nom } => commande_init(nom.as_deref()),
        Demande::Paquets => commande_paquets(),
        Demande::Installer { paquet, index } => {
            commande_installer(paquet.as_deref(), index.as_deref(), None)
        }
        Demande::Desinstaller { paquet, index } => {
            commande_installer(None, index.as_deref(), Some(paquet.as_str()))
        }
    }
}

/// `cli.main`, branche `paquet-preparer` : archive reproductible + index.
fn commande_paquet_preparer(dossier: &str, sortie: &str, url_base: Option<&str>) -> i32 {
    let dossier = std::path::Path::new(dossier);
    let sortie = std::path::Path::new(sortie);
    match crate::paquets::preparer_paquet(dossier, sortie, url_base) {
        Ok(resultat) => {
            ecrire_ligne(&format!("Archive : {}", resultat.archive.display()));
            ecrire_ligne(&format!("Index : {}", resultat.index.display()));
            ecrire_ligne("Aucun fichier publié en ligne.");
            0
        }
        Err(erreur) => {
            ecrire_erreur(&format!("Erreur : {}", erreur.message));
            1
        }
    }
}

/// `cli.main`, branche `init` : crée `paquet.json` et `module.nck`.
fn commande_init(nom: Option<&str>) -> i32 {
    match crate::paquets::initialiser(nom) {
        Ok(chemin) => {
            ecrire_ligne(&format!("Projet créé : {}", chemin.display()));
            0
        }
        Err(erreur) => {
            // Python attrape `(ErreurPaquet, OSError)` ici.
            ecrire_erreur(&format!("Erreur : {erreur}"));
            1
        }
    }
}

/// `cli.main`, branches `installer` et `desinstaller` : résout le graphe,
/// télécharge et vérifie les archives, puis met les modules en place.
fn commande_installer(paquet: Option<&str>, index: Option<&str>, retirer: Option<&str>) -> i32 {
    match crate::paquets::installer(paquet, index, retirer) {
        Ok(versions) => {
            let liste = if versions.is_empty() {
                "aucune".to_string()
            } else {
                versions
                    .iter()
                    .map(|(nom, version)| format!("{nom}@{version}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            ecrire_ligne(&format!("Dépendances installées : {liste}"));
            0
        }
        Err(erreur) => {
            ecrire_erreur(&format!("Erreur : {erreur}"));
            1
        }
    }
}

/// `cli.main`, branche `paquets` : dépendances directes et transitives.
fn commande_paquets() -> i32 {
    match crate::paquets::lister() {
        Ok(lignes) => {
            if lignes.is_empty() {
                ecrire_ligne("Aucun paquet installé.");
            } else {
                for ligne in lignes {
                    ecrire_ligne(&ligne);
                }
            }
            0
        }
        Err(erreur) => {
            ecrire_erreur(&format!("Erreur : {erreur}"));
            1
        }
    }
}

/// Message des commandes dont le module d'origine reste à porter.

/// `cli.main`, branche `info` : version et emplacement.
///
/// Seule la première ligne diffère du Python : un binaire natif n'embarque pas
/// d'interpréteur, et il **est** autonome.
pub fn commande_info() -> i32 {
    ecrire(&format!("{}\n", banniere()));
    ecrire_ligne("Python : aucun (binaire natif Rust)");
    ecrire_ligne(&format!("Paquet : {}", dossier_executable()));
    ecrire_ligne("Autonome (sans Python installé) : oui");
    0
}

/// Le dossier de l'exécutable — l'équivalent du dossier du *package* Python.
fn dossier_executable() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .to_string_lossy()
        .into_owned()
}

// ======================================================================== REPL
//
// `cli.repl` : le mode interactif. Le Python compile chaque ligne en fermeture
// et conserve **un seul** vérificateur et **un seul** interpréteur pour toute
// la session — les variables, fonctions et classes définies à la ligne 1 sont
// visibles à la ligne 10. Le port garde exactement cette structure : un
// `Verificateur` (mode REPL) et un `Interpreteur` créés une fois, puis
// rejoués ligne à ligne.
//
// Deux écarts assumés avec le Python, tous deux hors portée de la std sans
// crates :
//
// - **Ctrl-C** : `input()` du Python lève `KeyboardInterrupt`, la ligne en cours
//   est oubliée et la session continue. En Rust, SIGINT tue le processus (code
//   130 rendu par le shell) : installer un gestionnaire de signal demande un
//   appel `sigaction`, soit une dépendance.
// - **édition de ligne** : ni flèches ni complétion, des deux côtés — le Python
//   n'en offre pas non plus sans `readline`.

/// Fichier attribué aux lignes du REPL (`Verificateur("<repl>")`).
const FICHIER_REPL: &str = "<repl>";

/// Messages qui signalent un bloc **incomplet** : la ligne n'est pas une erreur,
/// elle attend la suite (`cli.repl`).
fn bloc_incomplet(erreur: &crate::erreurs::ErreurNck) -> bool {
    erreur.message.contains("'fin' attendu") || erreur.message.contains("la fin du fichier")
}

/// `cli.repl` : lit `stdin` ligne à ligne jusqu'à la fin des entrées ou à
/// `quitter()` ; rend le code de sortie.
pub fn repl() -> i32 {
    ecrire_ligne(&format!(
        "NCK {VERSION} — mode interactif. Tapez 'quitter()' ou Ctrl-D pour sortir."
    ));
    let etat = crate::interpreteur::etat_avec_crochets();
    let mut verif = crate::verificateur::Verificateur::avec(FICHIER_REPL, true, etat.clone());
    let mut interpreteur = crate::interpreteur::Interpreteur::nouveau(
        FICHIER_REPL,
        Vec::new(),
        etat,
        Default::default(),
    );
    let entree = std::io::stdin();
    let mut tampon: Vec<String> = Vec::new();

    loop {
        // Le prompt va sur la sortie standard, sans saut de ligne — comme
        // `input()` du Python, qui le vide avant de lire.
        ecrire(if tampon.is_empty() { "nck> " } else { "... " });
        let mut ligne = String::new();
        match entree.read_line(&mut ligne) {
            Ok(0) => {
                // Fin des entrées (Ctrl-D) : le `print()` du Python.
                ecrire_ligne("");
                return 0;
            }
            Ok(_) => {}
            Err(_) => {
                ecrire_ligne("");
                return 0;
            }
        }
        // `read_line` conserve le `\n` : le retirer, comme `input()`.
        while ligne.ends_with('\n') || ligne.ends_with('\r') {
            ligne.pop();
        }
        tampon.push(ligne);

        let source = tampon.join("\n");
        if source.trim().is_empty() {
            tampon.clear();
            continue;
        }

        let prog = match crate::parseur::parser(&source, FICHIER_REPL) {
            Ok(prog) => prog,
            Err(erreur) => {
                // Bloc **incomplet** : ce n'est pas une erreur, la ligne attend
                // la suite — le tampon reste en place.
                if bloc_incomplet(&erreur) {
                    continue;
                }
                tampon.clear();
                afficher_erreur(&erreur, &source, None);
                continue;
            }
        };
        tampon.clear();

        // Vérification ligne à ligne : `pre_declarer_fonctions` puis chaque
        // instruction (le Python ne passe **pas** par `verifier_programme`).
        match verifier_ligne(&mut verif, &prog) {
            Ok(()) => {}
            Err(erreur) => {
                afficher_erreur(&erreur, &source, None);
                continue;
            }
        }
        interpreteur.mettre_annotations(verif.annotations().clone());

        match executer_ligne(&mut interpreteur, &prog) {
            Ok(None) => {}
            Ok(Some(code)) => return code as i32,
            Err(erreur) => afficher_erreur(&erreur, &source, None),
        }
    }
}

/// `verif.pre_declarer_fonctions(prog.instructions)` puis `verif.instruction`
/// pour chacune — avec les annotations du vérificateur, remises à l'interpréteur.
fn verifier_ligne(
    verif: &mut crate::verificateur::Verificateur,
    prog: &crate::arbre::Programme,
) -> Result<(), crate::erreurs::ErreurNck> {
    verif.pre_declarer_fonctions(&prog.instructions)?;
    for instruction in &prog.instructions {
        verif.instruction(instruction)?;
    }
    Ok(())
}

/// Exécution d'une ligne.
///
/// Une **expression seule** affiche sa valeur — sauf un appel qui ne rend rien
/// (`ecrire("a")` affiche déjà lui-même). Le Python compare à `None` : côté
/// Rust, [`Valeur::Nul`](crate::natifs::Valeur::Nul). `quitter(code)` rend son
/// code.
fn executer_ligne(
    interpreteur: &mut crate::interpreteur::Interpreteur,
    prog: &crate::arbre::Programme,
) -> Result<Option<i64>, crate::erreurs::ErreurNck> {
    if let [crate::arbre::Instr::ExprInstr(e)] = prog.instructions.as_slice() {
        let valeur = interpreteur.evaluer_expression(&e.expr, &interpreteur.global_env)?;
        // `quitter()` est un appel : sa sortie passe par ici.
        if let Some(code) = interpreteur.code_sortie() {
            return Ok(Some(code));
        }
        // Une expression affiche sa valeur ; un appel qui ne rend rien
        // (`ecrire("a")`) l'affiche déjà lui-même.
        let est_appel = matches!(e.expr.as_ref(), crate::arbre::Expr::Appel(_));
        if !est_appel || !matches!(valeur, crate::natifs::Valeur::Nul) {
            let texte = crate::natifs::vers_texte(&valeur, &*interpreteur)?;
            ecrire_ligne(&texte);
        }
        return Ok(None);
    }
    let programme = crate::arbre::Programme {
        instructions: prog.instructions.clone(),
        ligne: prog.ligne,
        colonne: prog.colonne,
    };
    interpreteur.executer(&programme)
}
