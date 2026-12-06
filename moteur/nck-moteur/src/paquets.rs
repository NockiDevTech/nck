//! Gestion de paquets NCK — **paquet P5**, portage de `nck/paquets.py`.
//!
//! « Les archives ne sont jamais exécutées. Les installations sont préparées
//! dans un répertoire temporaire avant de remplacer `nck_modules` et les
//! métadonnées. » — c'est la promesse du module Python, reprise ici à
//! l'identique, contrôles de sécurité compris.
//!
//! # Ce qui est porté, et ce qui ne l'est pas encore
//!
//! - ✅ [`nom_valide`], [`version_valid`], [`accepte`] ;
//! - ✅ [`lire_json`], [`ecrire_json`], [`valider_manifeste`], [`chemin_sur`] ;
//! - ✅ [`projet`], [`initialiser`] (`nck init`), [`entree_paquet`], [`lister`] ;
//! - ✅ [`sha256`], implémenté à la main (tests contre `hashlib`) ;
//! - ⏳ `installer` / `desinstaller` : téléchargement, archive ZIP, verrou —
//!    tranche suivante.
//!
//! # Sans dépendance (R3)
//!
//! Trois pièces que Python tient de sa bibliothèque std sont réécrites ici :
//! **SHA-256** (tests contre `hashlib`), le **JSON** (lecture **et** écriture —
//! l'écriture reproduit `json.dumps(obj, indent=2, ensure_ascii=False)`, ordre
//! des clés **et** indentation stables, car `paquet.verrou.json` est versionné)
//! et le **ZIP** (annuaire central + décompression DEFLATE).
//!
//! Le **HTTPS** reste la seule pièce impossible sans dépendance : TLS ne
//! s'écrit pas à la main. Voir la note de `PLAN.md` (§ P5) et la décision
//! d'`outils/parity_paquets.py`.

use crate::modules::absolutiser;
use crate::verificateur::repr_py;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// `paquets.MANIFESTE`.
pub const MANIFESTE: &str = "paquet.json";
/// `paquets.VERROU`.
pub const VERROU: &str = "paquet.verrou.json";
/// `paquets.INDEX` — l'index officiel.
pub const INDEX: &str =
    "https://github.com/NockiProgramTECH/nck-paquets/raw/refs/heads/main/index.json";
/// `paquets.MAX_ARCHIVE` (20 Mio) et `MAX_EXTRAIT` (50 Mio).
pub const MAX_ARCHIVE: usize = 20 * 1024 * 1024;
pub const MAX_EXTRAIT: usize = 50 * 1024 * 1024;
/// Limite de l'index téléchargé (`Registre.versions`).
pub const MAX_INDEX: usize = 5 * 1024 * 1024;

/// `paquets.ErreurPaquet` : erreur utilisateur, présentée sans trace par la CLI.
#[derive(Debug)]
pub struct ErreurPaquet {
    pub message: String,
}

impl ErreurPaquet {
    pub fn nouveau(message: impl Into<String>) -> ErreurPaquet {
        ErreurPaquet {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ErreurPaquet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ErreurPaquet {}

// ==================================================================== noms

/// `paquets.nom_valide` : `[a-z][a-z0-9]*(-[a-z0-9]+)*`, correspondance **totale**
/// (`fullmatch`). Le même motif sert aux noms de paquets et aux segments de
/// `nck_modules/`.
pub fn nom_valide(nom: &str) -> bool {
    let mut morceaux = nom.split('-');
    let Some(premier) = morceaux.next() else {
        return false;
    };
    let mut caracteres = premier.chars();
    let Some(initiale) = caracteres.next() else {
        return false;
    };
    if !initiale.is_ascii_lowercase() {
        return false;
    }
    if !caracteres_valides(&mut caracteres) {
        return false;
    }
    // Chaque morceau après le premier vaut `[a-z0-9]+` : **une lettre seule
    // suffit** (`a-b` est valide) — le premier caractère est minuscule, les
    // suivants minuscules ou chiffres.
    morceaux.all(|morceau| {
        let mut caracteres = morceau.chars();
        match caracteres.next() {
            Some(c) => c.is_ascii_lowercase() && caracteres_valides(&mut caracteres),
            None => false,
        }
    })
}

fn caracteres_valides(caracteres: &mut std::str::Chars<'_>) -> bool {
    caracteres.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

// ================================================================= versions

/// Une version : `majeur.mineur.correctif`.
pub type Version = (u64, u64, u64);

/// `paquets.version(v)` : `(majeur, mineur, correctif)`, ou l'erreur du module.
pub fn version_valid(v: &str) -> Result<Version, ErreurPaquet> {
    let morceaux: Vec<&str> = v.split('.').collect();
    if morceaux.len() != 3 || !morceaux.iter().all(|m| est_entier_canonique(m)) {
        return Err(ErreurPaquet::nouveau(format!(
            "version invalide : {} (attendu : majeur.mineur.correctif)",
            repr_py(v)
        )));
    }
    Ok((
        morceaux[0].parse().unwrap_or(0),
        morceaux[1].parse().unwrap_or(0),
        morceaux[2].parse().unwrap_or(0),
    ))
}

/// `VERSION.fullmatch` : des entiers **sans zéro initial** (`0` ou `[1-9][0-9]*`).
fn est_entier_canonique(morceau: &str) -> bool {
    let mut caracteres = morceau.chars();
    match caracteres.next() {
        // `0` seul, ou `[1-9][0-9]*` : **pas de zéro initial** (`01.2.3` est refusé).
        Some('0') => caracteres.as_str().is_empty(),
        Some(c) if ('1'..='9').contains(&c) => caracteres.all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// `paquets.accepte(v, contrainte)` : `*`, `^x.y.z` (compatible), `~x.y.z`
/// (approximatif) ou une version exacte.
pub fn accepte(v: &str, contrainte: &str) -> Result<bool, ErreurPaquet> {
    let courant = version_valid(v)?;
    if contrainte == "*" {
        return Ok(true);
    }
    let prefixe = contrainte.chars().next();
    let (prefixe, valeur) = match prefixe {
        Some('^') | Some('~') => (Some(prefixe.unwrap()), &contrainte[1..]),
        _ => (None, contrainte),
    };
    let mut morceaux: Vec<&str> = valeur.split('.').collect();
    // Le Python mesure la longueur **avant** de compléter : `~1` garde
    // `len(morceaux) == 1` plus loin, et son maximum devient `2.0.0` (et non
    // `1.1.0`). Le compléter avant de mesurer changerait le résultat.
    let longueur_originale = morceaux.len();
    if matches!(prefixe, Some('^') | Some('~'))
        && (longueur_originale == 1 || longueur_originale == 2)
    {
        while morceaux.len() < 3 {
            morceaux.push("0");
        }
    }
    let minimum = version_valid(&morceaux.join("."))?;
    let maximum = match prefixe {
        Some('^') => {
            let (a, b, c) = minimum;
            if a != 0 {
                (a + 1, 0, 0)
            } else if b != 0 {
                (0, b + 1, 0)
            } else {
                (0, 0, c + 1)
            }
        }
        Some('~') => {
            let (a, b, _) = minimum;
            if longueur_originale == 1 {
                (a + 1, 0, 0)
            } else {
                (a, b + 1, 0)
            }
        }
        // Ni `^` ni `~` : version exacte.
        _ => return Ok(courant == minimum),
    };
    Ok(minimum <= courant && courant < maximum)
}

// =============================================================== manifestes

/// [`lire_json`] : le fichier doit contenir un **objet** JSON.
pub fn lire_json(chemin: &Path) -> Result<Json, ErreurPaquet> {
    let brut = std::fs::read(chemin).map_err(|erreur| {
        // Python colle le message de l'OS : « No such file or directory ».
        ErreurPaquet::nouveau(format!(
            "impossible de lire {} : {}",
            chemin.display(),
            message_os(&erreur)
        ))
    })?;
    let texte = String::from_utf8(brut).map_err(|erreur| {
        ErreurPaquet::nouveau(format!(
            "impossible de lire {} : {}",
            chemin.display(),
            erreur.utf8_error()
        ))
    })?;
    let valeur = analyser(&texte).map_err(|erreur| {
        ErreurPaquet::nouveau(format!("impossible de lire {} : {}", chemin.display(), erreur.message))
    })?;
    if !valeur.est_objet() {
        return Err(ErreurPaquet::nouveau(format!(
            "{} doit contenir un objet JSON",
            chemin.display()
        )));
    }
    Ok(valeur)
}

/// Le message de l'`OSError` de Python pour les deux cas qui comptent ici.
/// `std::io::Error` n'expose pas le `strerror` : on le nomme pour rester
/// lisible, sans prétendre à la parité mot pour mot des erreurs système.
fn message_os(erreur: &std::io::Error) -> String {
    match erreur.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        std::io::ErrorKind::IsADirectory => "Is a directory".to_string(),
        _ => erreur.to_string(),
    }
}

/// `chemin_sur` : un chemin relatif portable, segment par segment. Rend le
/// chemin découpé (`PurePosixPath` de Python, réduit à ses morceaux).
pub fn chemin_sur(chemin: &str) -> Result<Vec<String>, ErreurPaquet> {
    let interdit = chemin.is_empty()
        || chemin.contains('\\')
        || chemin.contains(':')
        || chemin.contains('\0')
        || chemin.starts_with('/')
        || chemin
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..");
    if interdit {
        return Err(ErreurPaquet::nouveau(format!(
            "chemin de paquet interdit : {}",
            repr_py(chemin)
        )));
    }
    let segments: Vec<String> = chemin.split('/').map(str::to_string).collect();
    for segment in &segments {
        // Le nom **avant** le premier point : `con.txt` est réservé sous Windows.
        let reserve = segment
            .split('.')
            .next()
            .unwrap_or("")
            .to_uppercase();
        if non_portable(segment) || nom_reserve_windows(&reserve) {
            return Err(ErreurPaquet::nouveau(format!(
                "chemin de paquet non portable : {}",
                repr_py(chemin)
            )));
        }
    }
    Ok(segments)
}

fn non_portable(segment: &str) -> bool {
    segment.ends_with('.')
        || segment.ends_with(' ')
        || segment
            .chars()
            .any(|c| (c as u32) < 32 || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
}

fn nom_reserve_windows(nom: &str) -> bool {
    matches!(nom, "CON" | "PRN" | "AUX" | "NUL")
        || ((nom.starts_with("COM") || nom.starts_with("LPT"))
            && nom.len() == 4
            && nom.as_bytes()[3].is_ascii_digit()
            && nom.as_bytes()[3] != b'0')
}

/// `valider_manifeste` : rend le manifeste **complété** (`point_entree` et
/// `dependances` ont une valeur par défaut), l'ordre des clés d'origine
/// préservé — `{**objet, ...}` met à jour en place.
pub fn valider_manifeste(objet: &Json) -> Result<Json, ErreurPaquet> {
    let Some(paires) = objet.objet() else {
        return Err(ErreurPaquet::nouveau("le manifeste doit être un objet JSON"));
    };
    match objet.obtenir("nom") {
        Some(Json::Texte(nom)) if nom_valide(nom) => {}
        _ => {
            return Err(ErreurPaquet::nouveau(
                "nom de paquet invalide (exemple : maths-plus)",
            ))
        }
    }
    match objet.obtenir("version") {
        Some(Json::Texte(v)) => {
            version_valid(v)?;
        }
        _ => {
            // `version(None)` : le `repr()` de Python rend `None`.
            return Err(ErreurPaquet::nouveau(
                "version invalide : None (attendu : majeur.mineur.correctif)",
            ));
        }
    }
    if let Some(description) = objet.obtenir("description") {
        if !description.est_chaine() {
            return Err(ErreurPaquet::nouveau("description doit être un texte"));
        }
    }
    let entree = objet.texte_ou_vide("point_entree");
    let entree = if entree.is_empty() && objet.obtenir("point_entree").is_none() {
        "module.nck".to_string()
    } else {
        entree
    };
    chemin_sur(&entree)?;
    if !entree.ends_with(".nck") {
        return Err(ErreurPaquet::nouveau(
            "point_entree doit désigner un fichier .nck",
        ));
    }
    let dependances = match objet.obtenir("dependances") {
        None => Json::Objet(Vec::new()),
        Some(deps) if deps.est_objet() => deps.clone(),
        Some(_) => {
            return Err(ErreurPaquet::nouveau(
                "dependances doit être un objet JSON",
            ))
        }
    };
    for (nom, contrainte) in dependances.objet().expect("objet vérifié") {
        match contrainte {
            Json::Texte(c) if nom_valide(nom) => {
                // Une contrainte impossible lève ici, pas à l'installation.
                accepte("0.0.0", c)?;
            }
            _ => {
                return Err(ErreurPaquet::nouveau(
                    "dépendance invalide : nom et contrainte de version attendus",
                ))
            }
        }
    }
    let mut complet = Json::Objet(paires.clone());
    complet.mettre("point_entree", Json::Texte(entree));
    complet.mettre("dependances", dependances);
    Ok(complet)
}

/// La contrainte d'une dépendance, ou `"*"` si le manifeste n'en donne pas.
pub fn contraintes(manifeste: &Json) -> Vec<(String, String)> {
    match manifeste.obtenir("dependances") {
        Some(Json::Objet(paires)) => paires
            .iter()
            .filter_map(|(nom, valeur)| match valeur {
                Json::Texte(c) => Some((nom.clone(), c.clone())),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `projet` : le dossier du `paquet.json` le plus proche, en remontant.
pub fn projet(depuis: Option<&Path>) -> Result<PathBuf, ErreurPaquet> {
    let base = match depuis {
        Some(chemin) => PathBuf::from(absolutiser(&chemin.to_string_lossy())),
        None => std::env::current_dir()
            .map(|dossier| PathBuf::from(absolutiser(&dossier.to_string_lossy())))
            .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?,
    };
    let mut dossier = Some(base.as_path());
    while let Some(courant) = dossier {
        if courant.join(MANIFESTE).is_file() {
            return Ok(courant.to_path_buf());
        }
        dossier = courant.parent();
    }
    Err(ErreurPaquet::nouveau(
        "aucun paquet.json trouvé ; lancez `nck init` dans votre projet",
    ))
}

/// `nck init` : le manifeste (jamais écrasé) et un `module.nck` de départ.
pub fn initialiser(nom: Option<&str>) -> Result<PathBuf, ErreurPaquet> {
    let racine = std::env::current_dir()
        .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    let chemin = racine.join(MANIFESTE);
    if chemin.exists() {
        return Err(ErreurPaquet::nouveau(
            "paquet.json existe déjà ; aucun fichier n'a été modifié",
        ));
    }
    let nom = match nom {
        Some(nom) => nom.to_string(),
        None => {
            let dossier = racine
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            dossier.to_lowercase().replace('_', "-")
        }
    };
    let brouillon = Json::Objet(vec![
        ("nom".into(), Json::Texte(nom)),
        ("version".into(), Json::Texte("0.1.0".into())),
        ("description".into(), Json::Texte(String::new())),
        ("point_entree".into(), Json::Texte("module.nck".into())),
        ("dependances".into(), Json::Objet(Vec::new())),
    ]);
    let manifeste = valider_manifeste(&brouillon)?;
    std::fs::write(&chemin, ecrire_json(&manifeste))
        .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    let entree = racine.join("module.nck");
    if !entree.exists() {
        std::fs::write(&entree, "// Point d’entrée du paquet NCK.\n")
            .map_err(|erreur| ErreurPaquet::nouveau(erreur.to_string()))?;
    }
    Ok(chemin)
}

/// `entree_paquet` : le fichier d'entrée du manifeste, **dans** le paquet.
pub fn entree_paquet(dossier: &Path) -> Result<PathBuf, ErreurPaquet> {
    let manifeste = valider_manifeste(&lire_json(&dossier.join(MANIFESTE))?)?;
    let point = manifeste.texte_ou_vide("point_entree");
    let entree = dossier.join(&point);
    let dedans = entree
        .starts_with(&dossier)
        && dossier
            .components()
            .count()
            <= entree.components().count();
    if !dedans || !entree.is_file() {
        return Err(ErreurPaquet::nouveau(format!(
            "point d'entrée introuvable ou hors du paquet : {}",
            entree.display()
        )));
    }
    Ok(entree)
}

/// `lister` : dépendances directes et transitives, telles que la CLI les rend.
pub fn lister() -> Result<Vec<String>, ErreurPaquet> {
    let racine = projet(None)?;
    let manifeste = valider_manifeste(&lire_json(&racine.join(MANIFESTE))?)?;
    let directes = contraintes(&manifeste);
    let modules = racine.join("nck_modules");
    let mut noms: BTreeSet<String> = directes.iter().map(|(nom, _)| nom.clone()).collect();
    if modules.is_dir() {
        if let Ok(entrees) = std::fs::read_dir(&modules) {
            for entree in entrees.flatten() {
                let nom = entree.file_name().to_string_lossy().to_string();
                if entree.path().is_dir() && nom_valide(&nom) {
                    noms.insert(nom);
                }
            }
        }
    }
    let mut lignes = Vec::new();
    for nom in noms {
        let dossier = modules.join(&nom);
        if dossier.is_dir() {
            let leur = valider_manifeste(&lire_json(&dossier.join(MANIFESTE))?)?;
            let etiquette = if directes.iter().any(|(d, _)| d == &nom) {
                "directe"
            } else {
                "transitive"
            };
            lignes.push(format!(
                "{}@{} ({})",
                nom,
                leur.texte_ou_vide("version"),
                etiquette
            ));
        } else {
            lignes.push(format!("{nom} : non installé — lancez `nck installer`"));
        }
    }
    Ok(lignes)
}

// ======================================================================== JSON
//
// Le sous-ensemble de JSON que lisent et écrivent `paquet.json` et
// `paquet.verrou.json` : objets, tableaux, chaînes, nombres, booléens, `null`.
//
// L'**écriture** reproduit `json.dumps(objet, ensure_ascii=False, indent=2)` :
// ordre des clés **d'insertion** (les `dict` Python conservent leur ordre),
// conteneurs vides sur une seule ligne (`{}`, `[]`), deux espaces par niveau,
// et échappements limités à `"` `\` et aux caractères de commande < 0x20 — le
// DEL (0x7f) et le non-ASCII sortent **tels quels**. `paquet.verrou.json` est
// versionné : chaque octet compte.

/// Une valeur JSON. `Objet` garde l'ordre d'insertion (Python : `dict`).
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Nul,
    Booleen(bool),
    Entier(i64),
    Reel(f64),
    Texte(String),
    Liste(Vec<Json>),
    Objet(Vec<(String, Json)>),
}

impl Json {
    /// `objet[cle]`, sans lever.
    pub fn obtenir(&self, cle: &str) -> Option<&Json> {
        match self {
            Json::Objet(paires) => paires.iter().find(|(c, _)| c == cle).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `objet[cle] = valeur` : **mise à jour en place** si la clé existe, sinon
    /// ajout à la fin — l'ordre du Python, que `valider_manifeste` dépend.
    pub fn mettre(&mut self, cle: &str, valeur: Json) {
        if let Json::Objet(paires) = self {
            for (_, existante) in paires.iter_mut() {
                let _ = existante;
                break;
            }
            if let Some((_, place)) = paires.iter_mut().find(|(c, _)| c == cle) {
                *place = valeur;
                return;
            }
            paires.push((cle.to_string(), valeur));
        }
    }

    /// `isinstance(objet.get(cle), str)` + la valeur.
    pub fn texte(&self, cle: &str) -> Option<&str> {
        match self.obtenir(cle) {
            Some(Json::Texte(t)) => Some(t),
            _ => None,
        }
    }

    /// Un objet JSON, ou `None` (le test `isinstance(..., dict)` du Python).
    pub fn objet(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Objet(paires) => Some(paires),
            _ => None,
        }
    }

    pub fn est_chaine(&self) -> bool {
        matches!(self, Json::Texte(_))
    }

    pub fn est_objet(&self) -> bool {
        matches!(self, Json::Objet(_))
    }

    /// Une chaîne vide par défaut : `objet.get(cle, "")`.
    pub fn texte_ou_vide(&self, cle: &str) -> String {
        self.texte(cle).unwrap_or("").to_string()
    }
}

// ------------------------------------------------------------------- lecture

/// [`lire_json`] sur une chaîne : le parseur, avec les messages d'`json` de
/// Python (« Expecting value: line 1 column 1 (char 0) »).
pub fn analyser(brut: &str) -> Result<Json, ErreurPaquet> {
    let mut parseur = Parseur {
        caracteres: brut.chars().collect(),
        index: 0,
    };
    parseur.espaces();
    let valeur = parseur.valeur()?;
    parseur.espaces();
    if parseur.index < parseur.caracteres.len() {
        return Err(parseur.erreur("Extra data"));
    }
    Ok(valeur)
}

struct Parseur {
    caracteres: Vec<char>,
    index: usize,
}

impl Parseur {
    /// L'erreur du Python, position **ligne/colonne 1-based** et décalage en
    /// *caractères* (`len(avant)`), pas en octets.
    fn erreur(&self, message: &str) -> ErreurPaquet {
        let avant: String = self.caracteres[..self.index.min(self.caracteres.len())].iter().collect();
        let avant_lignes: Vec<&str> = avant.split('\n').collect();
        let ligne = avant_lignes.len();
        let colonne = avant_lignes[ligne - 1].chars().count() + 1;
        ErreurPaquet::nouveau(format!(
            "{message}: line {ligne} column {colonne} (char {})",
            avant.chars().count()
        ))
    }

    fn espaces(&mut self) {
        while let Some(c) = self.caracteres.get(self.index) {
            if matches!(c, ' ' | '\t' | '\n' | '\r') {
                self.index += 1;
            } else {
                break;
            }
        }
    }

    fn valeur(&mut self) -> Result<Json, ErreurPaquet> {
        self.espaces();
        // Le caractère est **copié** : `match` sur un emprunt bloquerait les
        // appels mutables des branches.
        match self.caracteres.get(self.index).copied() {
            None => Err(self.erreur("Expecting value")),
            Some('{') => self.objet(),
            Some('[') => self.liste(),
            Some('"') => Ok(Json::Texte(self.chaine()?)),
            Some('t') if self.mot("true") => Ok(Json::Booleen(true)),
            Some('f') if self.mot("false") => Ok(Json::Booleen(false)),
            Some('n') if self.mot("null") => Ok(Json::Nul),
            Some(c) if c == '-' || c.is_ascii_digit() => self.nombre(),
            Some(_) => Err(self.erreur("Expecting value")),
        }
    }

    /// Un mot réservé ; en cas d'échec, la position **revient** (Python ne
    /// consomme pas ce qu'il n'a pas reconnu).
    fn mot(&mut self, mot: &str) -> bool {
        let fin = self.index + mot.chars().count();
        if fin > self.caracteres.len() {
            return false;
        }
        if self.caracteres[self.index..fin]
            .iter()
            .collect::<String>()
            != mot
        {
            return false;
        }
        self.index = fin;
        true
    }

    fn nombre(&mut self) -> Result<Json, ErreurPaquet> {
        let debut = self.index;
        if self.caracteres.get(self.index) == Some(&'-') {
            self.index += 1;
        }
        while let Some(c) = self.caracteres.get(self.index) {
            if c.is_ascii_digit() {
                self.index += 1;
            } else {
                break;
            }
        }
        let mut reel = false;
        if self.caracteres.get(self.index) == Some(&'.') {
            reel = true;
            self.index += 1;
            while let Some(c) = self.caracteres.get(self.index) {
                if c.is_ascii_digit() {
                    self.index += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.caracteres.get(self.index), Some('e') | Some('E')) {
            reel = true;
            self.index += 1;
            if matches!(self.caracteres.get(self.index), Some('+') | Some('-')) {
                self.index += 1;
            }
            while let Some(c) = self.caracteres.get(self.index) {
                if c.is_ascii_digit() {
                    self.index += 1;
                } else {
                    break;
                }
            }
        }
        let brut: String = self.caracteres[debut..self.index].iter().collect();
        if reel {
            brut.parse::<f64>()
                .map(Json::Reel)
                .map_err(|_| self.erreur("Expecting value"))
        } else {
            brut.parse::<i64>()
                .map(Json::Entier)
                .map_err(|_| self.erreur("Expecting value"))
        }
    }

    fn chaine(&mut self) -> Result<String, ErreurPaquet> {
        let debut = self.index;
        self.index += 1; // le guillemet ouvrant
        let mut texte = String::new();
        loop {
            let Some(c) = self.caracteres.get(self.index) else {
                self.index = debut;
                return Err(self.erreur("Unterminated string starting at"));
            };
            self.index += 1;
            match c {
                '"' => return Ok(texte),
                '\\' => {
                    let Some(echapement) = self.caracteres.get(self.index) else {
                        self.index = debut;
                        return Err(self.erreur("Unterminated string starting at"));
                    };
                    self.index += 1;
                    match echapement {
                        '"' => texte.push('"'),
                        '\\' => texte.push('\\'),
                        '/' => texte.push('/'),
                        'b' => texte.push('\u{8}'),
                        'f' => texte.push('\u{c}'),
                        'n' => texte.push('\n'),
                        'r' => texte.push('\r'),
                        't' => texte.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let Some(digit) = self.caracteres.get(self.index) else {
                                    return Err(self.erreur("Invalid \\uXXXX escape"));
                                };
                                let invalide = || ErreurPaquet::nouveau(
                                    "Invalid \\uXXXX escape: line 1 column 1 (char 0)",
                                );
                                code = code * 16 + digit.to_digit(16).ok_or_else(invalide)?;
                                self.index += 1;
                            }
                            // Les couples surrogés : le Python les recompose.
                            if (0xD800..0xDC00).contains(&code) {
                                if self.caracteres.get(self.index) == Some(&'\\')
                                    && self.caracteres.get(self.index + 1) == Some(&'u')
                                {
                                    self.index += 2;
                                    let mut pair = 0u32;
                                    for _ in 0..4 {
                                        let Some(digit) = self.caracteres.get(self.index) else {
                                            return Err(self.erreur("Invalid \\uXXXX escape"));
                                        };
                                        pair = pair * 16 + digit.to_digit(16).ok_or_else(|| {
                                            ErreurPaquet::nouveau("Invalid \\uXXXX escape")
                                        })?;
                                        self.index += 1;
                                    }
                                    if (0xDC00..0xE000).contains(&pair) {
                                        let complet =
                                            0x10000 + (code - 0xD800) * 0x400 + (pair - 0xDC00);
                                        if let Some(caractere) = char::from_u32(complet) {
                                            texte.push(caractere);
                                            continue;
                                        }
                                    }
                                }
                            }
                            if let Some(caractere) = char::from_u32(code) {
                                texte.push(caractere);
                            }
                        }
                        _ => return Err(self.erreur("Invalid \\escape")),
                    }
                }
                _ => texte.push(*c),
            }
        }
    }

    fn liste(&mut self) -> Result<Json, ErreurPaquet> {
        self.index += 1;
        let mut elements = Vec::new();
        loop {
            self.espaces();
            match self.caracteres.get(self.index).copied() {
                Some(']') => {
                    self.index += 1;
                    return Ok(Json::Liste(elements));
                }
                Some(',') => self.index += 1,
                Some(_) => elements.push(self.valeur()?),
                None => return Err(self.erreur("Expecting value")),
            }
        }
    }

    fn objet(&mut self) -> Result<Json, ErreurPaquet> {
        self.index += 1;
        let mut paires: Vec<(String, Json)> = Vec::new();
        loop {
            self.espaces();
            match self.caracteres.get(self.index).copied() {
                Some('}') => {
                    self.index += 1;
                    return Ok(Json::Objet(paires));
                }
                Some(',') => {
                    self.index += 1;
                    self.espaces();
                    if self.caracteres.get(self.index) != Some(&'"') {
                        return Err(self.erreur(
                            "Expecting property name enclosed in double quotes",
                        ));
                    }
                }
                Some('"') => {}
                _ => {
                    return Err(self.erreur(
                        "Expecting property name enclosed in double quotes",
                    ))
                }
            }
            let cle = self.chaine()?;
            self.espaces();
            if self.caracteres.get(self.index) != Some(&':') {
                return Err(self.erreur("Expecting ':' delimiter"));
            }
            self.index += 1;
            let valeur = self.valeur()?;
            paires.push((cle, valeur));
        }
    }
}

// ------------------------------------------------------------------ écriture

/// [`Json`] en texte, comme `json.dumps(valeur, ensure_ascii=False, indent=2)`.
pub fn ecrire_json(valeur: &Json) -> String {
    let mut sortie = String::new();
    ecrire(&mut sortie, valeur, 0);
    sortie.push('\n'); // `+ '\n'` dans paquets.py
    sortie
}

fn ecrire(sortie: &mut String, valeur: &Json, niveau: usize) {
    match valeur {
        Json::Nul => sortie.push_str("null"),
        Json::Booleen(true) => sortie.push_str("true"),
        Json::Booleen(false) => sortie.push_str("false"),
        Json::Entier(n) => sortie.push_str(&n.to_string()),
        Json::Reel(n) => sortie.push_str(&reel_py(*n)),
        Json::Texte(t) => {
            ecrire_chaine(sortie, t);
        }
        Json::Liste(elements) => {
            if elements.is_empty() {
                sortie.push_str("[]");
                return;
            }
            sortie.push_str("[\n");
            for (index, element) in elements.iter().enumerate() {
                indentation(sortie, niveau + 1);
                ecrire(sortie, element, niveau + 1);
                if index + 1 < elements.len() {
                    sortie.push(',');
                }
                sortie.push('\n');
            }
            indentation(sortie, niveau);
            sortie.push(']');
        }
        Json::Objet(paires) => {
            if paires.is_empty() {
                sortie.push_str("{}");
                return;
            }
            sortie.push_str("{\n");
            for (index, (cle, element)) in paires.iter().enumerate() {
                indentation(sortie, niveau + 1);
                ecrire_chaine(sortie, cle);
                sortie.push_str(": ");
                ecrire(sortie, element, niveau + 1);
                if index + 1 < paires.len() {
                    sortie.push(',');
                }
                sortie.push('\n');
            }
            indentation(sortie, niveau);
            sortie.push('}');
        }
    }
}

fn indentation(sortie: &mut String, niveau: usize) {
    for _ in 0..niveau * 2 {
        sortie.push(' ');
    }
}

/// `repr()` d'un réel par `json` : la forme la plus courte qui relit juste,
/// avec `.0` quand il n'y a ni point ni exposant (`1.0`, pas `1`).
fn reel_py(valeur: f64) -> String {
    if valeur.is_nan() {
        return "NaN".to_string();
    }
    if valeur.is_infinite() {
        return if valeur > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    let brut = format!("{valeur}");
    if brut.contains(['.', 'e', 'E']) {
        brut
    } else {
        format!("{brut}.0")
    }
}

/// Les échappements de `json` : `"` `\` et les caractères < 0x20. Le reste —
/// dont le DEL et le non-ASCII — sort tel quel (`ensure_ascii=False`).
fn ecrire_chaine(sortie: &mut String, texte: &str) {
    sortie.push('"');
    for c in texte.chars() {
        match c {
            '"' => sortie.push_str("\\\""),
            '\\' => sortie.push_str("\\\\"),
            '\u{8}' => sortie.push_str("\\b"),
            '\u{c}' => sortie.push_str("\\f"),
            '\n' => sortie.push_str("\\n"),
            '\r' => sortie.push_str("\\r"),
            '\t' => sortie.push_str("\\t"),
            c if (c as u32) < 0x20 => sortie.push_str(&format!("\\u{:04x}", c as u32)),
            c => sortie.push(c),
        }
    }
    sortie.push('"');
}

// =============================================================== tests unitaires

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_paquet() {
        for bon in ["a", "aba", "maths", "maths-plus", "a1", "a-b-c", "x9-y0"] {
            assert!(nom_valide(bon), "{bon} devrait être valide");
        }
        for mauvais in ["", "A", "1a", "-a", "a-", "a--b", "a_b", "a.b", "a b"] {
            assert!(!nom_valide(mauvais), "{mauvais} ne devrait pas être valide");
        }
    }

    #[test]
    fn versions_et_leurs_erreurs() {
        assert_eq!(version_valid("1.2.3").unwrap(), (1, 2, 3));
        assert_eq!(version_valid("0.0.0").unwrap(), (0, 0, 0));
        assert_eq!(version_valid("10.20.30").unwrap(), (10, 20, 30));
        for invalide in ["1", "1.2", "1.2.3.4", "01.2.3", "1.02.3", "a.b.c", "", "1.2.x"] {
            let erreur = version_valid(invalide).expect_err(&format!("{invalide} devrait être refusée"));
            assert!(
                erreur.message.starts_with("version invalide : "),
                "{}",
                erreur.message
            );
        }
        // Le message rend la valeur avec le `repr()` du Python.
        let erreur = version_valid("1.2").unwrap_err();
        assert_eq!(erreur.message, "version invalide : '1.2' (attendu : majeur.mineur.correctif)");
    }

    /// La table entière vient du moteur Python (`nck.paquets.accepte`) :
    /// `12 versions × 13 contraintes`. Les attentes ci-dessous ne sont pas
    /// écrites à la main — elles sont confrontées au Python.
    #[test]
    fn contraintes_de_version_sur_toute_la_table() {
        // Trois états : `true`, `false`, et `Err` — une contrainte impossible
        // (`1`, `01.0.0`, `1.2`) **lève**, elle ne rend pas `faux`.
        const TABLE: &[(&str, &str, Option<bool>)] = &[
            ("0.0.0", "*", Some(true)),
            ("0.0.0", "1.2.3", Some(false)),
            ("0.0.0", "^1.0.0", Some(false)),
            ("0.0.0", "^0.1.0", Some(false)),
            ("0.0.0", "^0.0.1", Some(false)),
            ("0.0.0", "~1.2.0", Some(false)),
            ("0.0.0", "~1", Some(false)),
            ("0.0.0", "^1", Some(false)),
            ("0.0.0", "^0", Some(true)),
            ("0.0.0", "1", None),
            ("0.0.0", "0.0.0", Some(true)),
            ("0.0.0", "~0.1", Some(false)),
            ("0.0.0", "^10.0.0", Some(false)),
            ("0.0.0", "01.0.0", None),
            ("0.0.0", "1.2", None),
            ("0.0.1", "*", Some(true)),
            ("0.0.1", "1.2.3", Some(false)),
            ("0.0.1", "^1.0.0", Some(false)),
            ("0.0.1", "^0.1.0", Some(false)),
            ("0.0.1", "^0.0.1", Some(true)),
            ("0.0.1", "~1.2.0", Some(false)),
            ("0.0.1", "~1", Some(false)),
            ("0.0.1", "^1", Some(false)),
            ("0.0.1", "^0", Some(false)),
            ("0.0.1", "1", None),
            ("0.0.1", "0.0.0", Some(false)),
            ("0.0.1", "~0.1", Some(false)),
            ("0.0.1", "^10.0.0", Some(false)),
            ("0.0.1", "01.0.0", None),
            ("0.0.1", "1.2", None),
            ("0.1.0", "*", Some(true)),
            ("0.1.0", "1.2.3", Some(false)),
            ("0.1.0", "^1.0.0", Some(false)),
            ("0.1.0", "^0.1.0", Some(true)),
            ("0.1.0", "^0.0.1", Some(false)),
            ("0.1.0", "~1.2.0", Some(false)),
            ("0.1.0", "~1", Some(false)),
            ("0.1.0", "^1", Some(false)),
            ("0.1.0", "^0", Some(false)),
            ("0.1.0", "1", None),
            ("0.1.0", "0.0.0", Some(false)),
            ("0.1.0", "~0.1", Some(true)),
            ("0.1.0", "^10.0.0", Some(false)),
            ("0.1.0", "01.0.0", None),
            ("0.1.0", "1.2", None),
            ("0.2.0", "*", Some(true)),
            ("0.2.0", "1.2.3", Some(false)),
            ("0.2.0", "^1.0.0", Some(false)),
            ("0.2.0", "^0.1.0", Some(false)),
            ("0.2.0", "^0.0.1", Some(false)),
            ("0.2.0", "~1.2.0", Some(false)),
            ("0.2.0", "~1", Some(false)),
            ("0.2.0", "^1", Some(false)),
            ("0.2.0", "^0", Some(false)),
            ("0.2.0", "1", None),
            ("0.2.0", "0.0.0", Some(false)),
            ("0.2.0", "~0.1", Some(false)),
            ("0.2.0", "^10.0.0", Some(false)),
            ("0.2.0", "01.0.0", None),
            ("0.2.0", "1.2", None),
            ("1.0.0", "*", Some(true)),
            ("1.0.0", "1.2.3", Some(false)),
            ("1.0.0", "^1.0.0", Some(true)),
            ("1.0.0", "^0.1.0", Some(false)),
            ("1.0.0", "^0.0.1", Some(false)),
            ("1.0.0", "~1.2.0", Some(false)),
            ("1.0.0", "~1", Some(true)),
            ("1.0.0", "^1", Some(true)),
            ("1.0.0", "^0", Some(false)),
            ("1.0.0", "1", None),
            ("1.0.0", "0.0.0", Some(false)),
            ("1.0.0", "~0.1", Some(false)),
            ("1.0.0", "^10.0.0", Some(false)),
            ("1.0.0", "01.0.0", None),
            ("1.0.0", "1.2", None),
            ("1.0.5", "*", Some(true)),
            ("1.0.5", "1.2.3", Some(false)),
            ("1.0.5", "^1.0.0", Some(true)),
            ("1.0.5", "^0.1.0", Some(false)),
            ("1.0.5", "^0.0.1", Some(false)),
            ("1.0.5", "~1.2.0", Some(false)),
            ("1.0.5", "~1", Some(true)),
            ("1.0.5", "^1", Some(true)),
            ("1.0.5", "^0", Some(false)),
            ("1.0.5", "1", None),
            ("1.0.5", "0.0.0", Some(false)),
            ("1.0.5", "~0.1", Some(false)),
            ("1.0.5", "^10.0.0", Some(false)),
            ("1.0.5", "01.0.0", None),
            ("1.0.5", "1.2", None),
            ("1.2.3", "*", Some(true)),
            ("1.2.3", "1.2.3", Some(true)),
            ("1.2.3", "^1.0.0", Some(true)),
            ("1.2.3", "^0.1.0", Some(false)),
            ("1.2.3", "^0.0.1", Some(false)),
            ("1.2.3", "~1.2.0", Some(true)),
            ("1.2.3", "~1", Some(true)),
            ("1.2.3", "^1", Some(true)),
            ("1.2.3", "^0", Some(false)),
            ("1.2.3", "1", None),
            ("1.2.3", "0.0.0", Some(false)),
            ("1.2.3", "~0.1", Some(false)),
            ("1.2.3", "^10.0.0", Some(false)),
            ("1.2.3", "01.0.0", None),
            ("1.2.3", "1.2", None),
            ("1.2.9", "*", Some(true)),
            ("1.2.9", "1.2.3", Some(false)),
            ("1.2.9", "^1.0.0", Some(true)),
            ("1.2.9", "^0.1.0", Some(false)),
            ("1.2.9", "^0.0.1", Some(false)),
            ("1.2.9", "~1.2.0", Some(true)),
            ("1.2.9", "~1", Some(true)),
            ("1.2.9", "^1", Some(true)),
            ("1.2.9", "^0", Some(false)),
            ("1.2.9", "1", None),
            ("1.2.9", "0.0.0", Some(false)),
            ("1.2.9", "~0.1", Some(false)),
            ("1.2.9", "^10.0.0", Some(false)),
            ("1.2.9", "01.0.0", None),
            ("1.2.9", "1.2", None),
            ("1.3.0", "*", Some(true)),
            ("1.3.0", "1.2.3", Some(false)),
            ("1.3.0", "^1.0.0", Some(true)),
            ("1.3.0", "^0.1.0", Some(false)),
            ("1.3.0", "^0.0.1", Some(false)),
            ("1.3.0", "~1.2.0", Some(false)),
            ("1.3.0", "~1", Some(true)),
            ("1.3.0", "^1", Some(true)),
            ("1.3.0", "^0", Some(false)),
            ("1.3.0", "1", None),
            ("1.3.0", "0.0.0", Some(false)),
            ("1.3.0", "~0.1", Some(false)),
            ("1.3.0", "^10.0.0", Some(false)),
            ("1.3.0", "01.0.0", None),
            ("1.3.0", "1.2", None),
            ("2.0.0", "*", Some(true)),
            ("2.0.0", "1.2.3", Some(false)),
            ("2.0.0", "^1.0.0", Some(false)),
            ("2.0.0", "^0.1.0", Some(false)),
            ("2.0.0", "^0.0.1", Some(false)),
            ("2.0.0", "~1.2.0", Some(false)),
            ("2.0.0", "~1", Some(false)),
            ("2.0.0", "^1", Some(false)),
            ("2.0.0", "^0", Some(false)),
            ("2.0.0", "1", None),
            ("2.0.0", "0.0.0", Some(false)),
            ("2.0.0", "~0.1", Some(false)),
            ("2.0.0", "^10.0.0", Some(false)),
            ("2.0.0", "01.0.0", None),
            ("2.0.0", "1.2", None),
            ("9.9.9", "*", Some(true)),
            ("9.9.9", "1.2.3", Some(false)),
            ("9.9.9", "^1.0.0", Some(false)),
            ("9.9.9", "^0.1.0", Some(false)),
            ("9.9.9", "^0.0.1", Some(false)),
            ("9.9.9", "~1.2.0", Some(false)),
            ("9.9.9", "~1", Some(false)),
            ("9.9.9", "^1", Some(false)),
            ("9.9.9", "^0", Some(false)),
            ("9.9.9", "1", None),
            ("9.9.9", "0.0.0", Some(false)),
            ("9.9.9", "~0.1", Some(false)),
            ("9.9.9", "^10.0.0", Some(false)),
            ("9.9.9", "01.0.0", None),
            ("9.9.9", "1.2", None),
            ("10.0.0", "*", Some(true)),
            ("10.0.0", "1.2.3", Some(false)),
            ("10.0.0", "^1.0.0", Some(false)),
            ("10.0.0", "^0.1.0", Some(false)),
            ("10.0.0", "^0.0.1", Some(false)),
            ("10.0.0", "~1.2.0", Some(false)),
            ("10.0.0", "~1", Some(false)),
            ("10.0.0", "^1", Some(false)),
            ("10.0.0", "^0", Some(false)),
            ("10.0.0", "1", None),
            ("10.0.0", "0.0.0", Some(false)),
            ("10.0.0", "~0.1", Some(false)),
            ("10.0.0", "^10.0.0", Some(true)),
            ("10.0.0", "01.0.0", None),
            ("10.0.0", "1.2", None),
        ];
        for (version, contrainte, attendu) in TABLE {
            let obtenu = accepte(version, contrainte);
            match attendu {
                Some(voulue) => assert_eq!(
                    obtenu.expect("la contrainte devrait être valide"),
                    *voulue,
                    "{version} acceptée par {contrainte}"
                ),
                None => assert!(obtenu.is_err(), "{version} / {contrainte} : erreur attendue"),
            }
        }
    }

    #[test]
    fn contraintes_incompatibles_sont_refusees() {
        // `accepte("0.0.0", …)` valide la contrainte elle-même : une contrainte
        // impossible doit lever, pas rendre `faux`.
        for mauvaise in ["", "^", "~", "1.2", "a.b.c", "01.0.0"] {
            assert!(accepte("0.0.0", mauvaise).is_err(), "{mauvaise} devrait être refusée");
        }
    }
}

// -------------------------------------------- confrontation au `json` Python

#[cfg(test)]
mod tests_json {
    use super::*;

    /// Les mêmes valeurs, écrites par les deux moteurs : la table vient de
    /// `json.dumps(valeur, ensure_ascii=False, indent=2)`.
    #[test]
    fn ecriture_identique_au_python() {
        let cas: Vec<(Json, &str)> = vec![
            (
                Json::Objet(vec![
                    ("nom".into(), Json::Texte("maths".into())),
                    ("dependances".into(), Json::Objet(vec![])),
                ]),
                "{\n  \"nom\": \"maths\",\n  \"dependances\": {}\n}\n",
            ),
            (
                Json::Objet(vec![
                    ("a".into(), Json::Liste(vec![])),
                    ("b".into(), Json::Objet(vec![])),
                    ("c".into(), Json::Liste(vec![Json::Entier(1), Json::Entier(2)])),
                    (
                        "d".into(),
                        Json::Objet(vec![("e".into(), Json::Liste(vec![]))]),
                    ),
                ]),
                "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1,\n    2\n  ],\n  \"d\": {\n    \"e\": []\n  }\n}\n",
            ),
            (
                Json::Objet(vec![
                    ("t".into(), Json::Texte("ligne\nseparee".into())),
                    ("g".into(), Json::Texte("guillemets \" et \\ antislash".into())),
                    ("s".into(), Json::Texte("\u{7f} et \u{1}".into())),
                ]),
                "{\n  \"t\": \"ligne\\nseparee\",\n  \"g\": \"guillemets \\\" et \\\\ antislash\",\n  \"s\": \"\u{7f} et \\u0001\"\n}\n",
            ),
            (
                Json::Objet(vec![
                    ("u".into(), Json::Texte("éàü 中文".into())),
                    ("n".into(), Json::Entier(1)),
                    ("f".into(), Json::Reel(1.5)),
                    ("g".into(), Json::Reel(1.0)),
                    ("h".into(), Json::Booleen(true)),
                    ("i".into(), Json::Nul),
                ]),
                "{\n  \"u\": \"éàü 中文\",\n  \"n\": 1,\n  \"f\": 1.5,\n  \"g\": 1.0,\n  \"h\": true,\n  \"i\": null\n}\n",
            ),
            (
                Json::Objet(vec![(
                    "imbri".into(),
                    Json::Objet(vec![(
                        "x".into(),
                        Json::Liste(vec![Json::Entier(1), Json::Objet(vec![("y".into(), Json::Entier(2))])]),
                    )]),
                )]),
                "{\n  \"imbri\": {\n    \"x\": [\n      1,\n      {\n        \"y\": 2\n      }\n    ]\n  }\n}\n",
            ),
        ];
        for (valeur, attendu) in cas {
            assert_eq!(ecrire_json(&valeur), attendu, "écriture de {valeur:?}");
        }
    }

    /// Lecture → écriture : un manifeste relu doit se réécrire à l'identique.
    #[test]
    fn aller_retour_identique() {
        let brut = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../exemples/paquets/maths-plus/paquet.json"
        ))
        .expect("le manifeste d'exemple doit exister");
        let valeur = analyser(&brut).expect("manifeste valide");
        assert_eq!(ecrire_json(&valeur), brut, "le manifeste doit aller-retourner tel quel");
    }

    #[test]
    fn ordre_des_cles_conserve_a_la_mise_a_jour() {
        // `valider_manifeste` fait `{**objet, "point_entree": …, "dependances": …}` :
        // les clés existantes gardent leur place.
        let mut objet = Json::Objet(vec![
            ("nom".into(), Json::Texte("a".into())),
            ("version".into(), Json::Texte("1".into())),
            ("description".into(), Json::Texte("".into())),
        ]);
        objet.mettre("point_entree", Json::Texte("module.nck".into()));
        objet.mettre("dependances", Json::Objet(vec![]));
        assert_eq!(
            ecrire_json(&objet),
            "{\n  \"nom\": \"a\",\n  \"version\": \"1\",\n  \"description\": \"\",\n  \"point_entree\": \"module.nck\",\n  \"dependances\": {}\n}\n"
        );
    }

    /// Les messages d'erreur, au format `json` de Python
    /// (« Expecting value: line 1 column 1 (char 0) »).
    #[test]
    fn messages_d_erreur_au_format_python() {
        let cas = [
            ("", "Expecting value: line 1 column 1 (char 0)"),
            ("{", "Expecting property name enclosed in double quotes: line 1 column 2 (char 1)"),
            ("{\"a\"", "Expecting ':' delimiter: line 1 column 5 (char 4)"),
            ("{\"a\": }", "Expecting value: line 1 column 7 (char 6)"),
            ("{} extra", "Extra data: line 1 column 4 (char 3)"),
            ("{\"a\": 1,}", "Expecting property name enclosed in double quotes: line 1 column 9 (char 8)"),
            ("[1,", "Expecting value: line 1 column 4 (char 3)"),
            ("\"abc", "Unterminated string starting at: line 1 column 1 (char 0)"),
            ("{\"a\": tru}", "Expecting value: line 1 column 7 (char 6)"),
        ];
        for (brut, attendu) in cas {
            let erreur = analyser(brut).expect_err(&format!("{brut:?} devrait être refusée"));
            assert_eq!(erreur.message, attendu, "message pour {brut:?}");
        }
    }

    #[test]
    fn echappements_lus() {
        let valeur = analyser(r#"{"a": "l\nigne", "b": "\u00e9", "c": "\ud83d\ude00", "d": "\t"}"#)
            .expect("échappements valides");
        assert_eq!(valeur.texte("a"), Some("l\nigne"));
        assert_eq!(valeur.texte("b"), Some("é"));
        assert_eq!(valeur.texte("c"), Some("😀")); // couple surrogé recomposé
        assert_eq!(valeur.texte("d"), Some("\t"));
    }
}

// ------------------------------------- manifestation : confrontation Python

#[cfg(test)]
mod tests_manifeste {
    use super::*;

    #[test]
    fn repr_identique_au_python() {
        // Table générée depuis `repr()` de Python 3.11.
        let cas: &[(&str, &str)] = &[
            ("module.nck", "'module.nck'"),
            ("a\u{0000}b", "'a\\x00b'"),
            ("a\u{0001}b", "'a\\x01b'"),
            ("ab", "'a\\x7fb'"),
            ("ab", "'a\\x80b'"),
            ("ab", "'a\\x9fb'"),
            ("a b", "'a\\xa0b'"),
            ("a­b", "'a\\xadb'"),
            ("a​b", "'a\\u200bb'"),
            ("a b", "'a\\u2028b'"),
            ("src/../x", "'src/../x'"),
            ("é/ü.nck", "'é/ü.nck'"),
            ("a\"b", "'a\"b'"),
            ("a'b", "\"a'b\""),
            ("a\tb", "'a\\tb'"),
            ("a\nb", "'a\\nb'"),
            ("a\\b", "'a\\\\b'"),
            ("a￿b", "'a\\uffffb'"),
            ("a😀b", "'a😀b'"),
            ("a　b", "'a\\u3000b'"),
            ("a b", "'a\\u1680b'"),
            ("", "''"),
            ("CON.txt", "'CON.txt'"),
        ];
        for (brut, attendu) in cas {
            assert_eq!(crate::verificateur::repr_py(brut), *attendu, "repr de {brut:?}");
        }
    }

    #[test]
    fn chemin_sur_identique_au_python() {
        // Trois états comme pour les contraintes : accepté, interdit, non portable.
        let cas: &[(&str, Option<&str>)] = &[
            ("module.nck", Some("module.nck")),
            ("a/b.nck", Some("a/b.nck")),
            ("", None), // chemin de paquet interdit : ''
            ("a//b", None), // chemin de paquet interdit : 'a//b'
            (".", None), // chemin de paquet interdit : '.'
            ("..", None), // chemin de paquet interdit : '..'
            ("a/./b", None), // chemin de paquet interdit : 'a/./b'
            ("a/../b", None), // chemin de paquet interdit : 'a/../b'
            ("/abs", None), // chemin de paquet interdit : '/abs'
            ("a\\b", None), // chemin de paquet interdit : 'a\\\\b'
            ("c:x", None), // chemin de paquet interdit : 'c:x'
            ("a\u{0000}b", None), // chemin de paquet interdit : 'a\\x00b'
            ("con", None), // chemin de paquet non portable : 'con'
            ("CON.txt", None), // chemin de paquet non portable : 'CON.txt'
            ("com1", None), // chemin de paquet non portable : 'com1'
            ("com0", Some("com0")),
            ("lpt9", None), // chemin de paquet non portable : 'lpt9'
            ("aux", None), // chemin de paquet non portable : 'aux'
            ("nul", None), // chemin de paquet non portable : 'nul'
            ("prn", None), // chemin de paquet non portable : 'prn'
            ("conin", Some("conin")),
            ("x/con/y", None), // chemin de paquet non portable : 'x/con/y'
            ("a.", None), // chemin de paquet non portable : 'a.'
            ("a ", None), // chemin de paquet non portable : 'a '
            ("a b", Some("a b")),
            ("a<b", None), // chemin de paquet non portable : 'a<b'
            ("a>b", None), // chemin de paquet non portable : 'a>b'
            ("a\"b", None), // chemin de paquet non portable : 'a"b'
            ("a|b", None), // chemin de paquet non portable : 'a|b'
            ("a?b", None), // chemin de paquet non portable : 'a?b'
            ("a*b", None), // chemin de paquet non portable : 'a*b'
            ("a\u{0001}b", None), // chemin de paquet non portable : 'a\\x01b'
            ("é/ü.nck", Some("é/ü.nck")),
            ("CON/PRN", None), // chemin de paquet non portable : 'CON/PRN'
            ("a/CON", None), // chemin de paquet non portable : 'a/CON'
            ("sub/../x", None), // chemin de paquet interdit : 'sub/../x'
            ("...", None), // chemin de paquet non portable : '...'
            ("..a", Some("..a")),
            ("a..b", Some("a..b")),
            (".hidden", Some(".hidden")),
            ("a/.hidden", Some("a/.hidden")),
            ("a b", Some("a b")),
            ("a​b", Some("a​b")),
            ("CON .txt", Some("CON .txt")),
            ("con..x", None), // chemin de paquet non portable : 'con..x'
            ("COM1.txt", None), // chemin de paquet non portable : 'COM1.txt'
            ("lpt0", Some("lpt0")),
            ("x/", None), // chemin de paquet interdit : 'x/'
            ("/", None), // chemin de paquet interdit : '/'
            ("a/b/c.nck", Some("a/b/c.nck")),
        ];
        for (chemin, attendu) in cas {
            match (chemin_sur(chemin), attendu) {
                (Ok(segments), Some(attendu)) => {
                    assert_eq!(segments.join("/"), *attendu, "chemin acceptable {chemin:?}")
                }
                (Err(_), None) => {}
                (resultat, attendu) => panic!("chemin {chemin:?} : attendu {attendu:?}, obtenu {resultat:?}"),
            }
        }
    }

    #[test]
    fn valider_manifeste_messages_du_python() {
        let cas: &[(&str, Option<&str>)] = &[
            (r#"{}"#, Some("nom de paquet invalide (exemple : maths-plus)")),
            (r#"{"nom": "maths-plus"}"#, Some("version invalide : None (attendu : majeur.mineur.correctif)")),
            (r#"{"nom": "Maths", "version": "1.0.0"}"#, Some("nom de paquet invalide (exemple : maths-plus)")),
            (r#"{"nom": "maths-plus", "version": "1"}"#, Some("version invalide : '1' (attendu : majeur.mineur.correctif)")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "description": 1}"#, Some("description doit être un texte")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "point_entree": "module.txt"}"#, Some("point_entree doit désigner un fichier .nck")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "point_entree": "../x.nck"}"#, Some("chemin de paquet interdit : '../x.nck'")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": []}"#, Some("dependances doit être un objet JSON")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"x": 1}}"#, Some("dépendance invalide : nom et contrainte de version attendus")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"X": "1.0.0"}}"#, Some("dépendance invalide : nom et contrainte de version attendus")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"x": "1"}}"#, Some("version invalide : '1' (attendu : majeur.mineur.correctif)")),
            (r#"{"nom": "maths-plus", "version": "1.0.0", "dependances": {"x": "*"}}"#, None),
        ];
        for (brut, attendu) in cas {
            let objet = analyser(brut).expect("le corpus est du JSON valide");
            match (valider_manifeste(&objet), attendu) {
                (Ok(_), None) => {}
                (Err(e), Some(attendu)) => assert_eq!(e.message, *attendu, "manifeste {brut}"),
                (resultat, attendu) => panic!("manifeste {brut} : attendu {attendu:?}, obtenu {resultat:?}"),
            }
        }
    }
}
