//! Analyse d'un fichier pour l'éditeur — **paquet P6**.
//!
//! Portage de `nck/analyse.py` : diagnostics, autocomplétion, survol, aide à la
//! signature et définition, tous calculés à partir des **enregistrements**
//! laissés par le vérificateur de types. Les positions sont en base 1, comme
//! les erreurs du langage.
//!
//! La partie délicate est l'**analyse tolérante** : pendant la frappe, le
//! fichier est incomplet et le vérificateur échoue. On neutralise alors la
//! ligne du curseur, puis les lignes fautives (cinq fois au plus), pour garder
//! un maximum de symboles — les diagnostics, eux, restent ceux de la première
//! passe.

use crate::documentation::{methodes_par_type, mots_cles_doc, natifs_doc, types_doc};
use crate::erreurs::ErreurNck;
use crate::parseur::parser;
use crate::paquets::Json;
use crate::types_nck::Type;
use crate::verificateur::{Enregistrement, EtatPartage, InfoClasse, Symbole, Verificateur};
use std::cell::RefCell;
use std::rc::Rc;

/// Les types simples, dans l'ordre de la complétion (`TYPES_SIMPLES`).
pub const TYPES_SIMPLES: [&str; 9] = [
    "entier",
    "reel",
    "texte",
    "booleen",
    "liste",
    "dico",
    "fonction",
    "quelconque",
    "rien",
];

/// `GENRE_COMPLETION` : le genre d'un symbole → le nom d'item de VS Code.
fn genre_completion(genre: &str) -> &'static str {
    match genre {
        "variable" => "Variable",
        "constante" => "Constant",
        "paramètre" => "Variable",
        "fonction" => "Function",
        "classe" => "Class",
        "module" => "Module",
        "natif" => "Function",
        "champ" => "Field",
        "méthode" => "Method",
        "soi" => "Variable",
        "parent" => "Variable",
        "statique" => "Method",
        "motcle" => "Keyword",
        "type" => "TypeParameter",
        _ => "Text",
    }
}

/// `_bloc_code` : un bloc Markdown pour le survol.
fn bloc_code(texte: &str) -> String {
    format!("```nck\n{texte}\n```")
}

/// `_parametres_de` : découpe `f(a: entier, b: liste<texte> = …)` en morceaux,
/// en respectant les imbrications `(<[`.
pub fn parametres_de(signature: &str) -> Vec<String> {
    let caracteres: Vec<char> = signature.chars().collect();
    let Some(debut) = caracteres.iter().position(|c| *c == '(') else {
        return Vec::new();
    };
    let mut profondeur = 0i32;
    let mut fin = None;
    for (indice, caractere) in caracteres.iter().enumerate().skip(debut) {
        match caractere {
            '(' | '<' | '[' => profondeur += 1,
            ')' | '>' | ']' => {
                profondeur -= 1;
                if profondeur == 0 {
                    fin = Some(indice);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(fin) = fin else {
        return Vec::new();
    };
    let interieur: String = caracteres[debut + 1..fin].iter().collect();
    let mut parametres = Vec::new();
    let mut courant = String::new();
    let mut profondeur = 0i32;
    for caractere in interieur.chars() {
        match caractere {
            '(' | '<' | '[' => profondeur += 1,
            ')' | '>' | ']' => profondeur -= 1,
            _ => {}
        }
        if caractere == ',' && profondeur == 0 {
            parametres.push(courant.trim().to_string());
            courant.clear();
        } else {
            courant.push(caractere);
        }
    }
    if !courant.trim().is_empty() {
        parametres.push(courant.trim().to_string());
    }
    parametres
}

/// Un item de complétion, dans la forme que le client d'éditeur attend.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub nom: String,
    pub genre: String,
    pub detail: String,
    pub doc: String,
    pub insertion: String,
}

impl Item {
    pub fn vers_json(&self) -> Json {
        Json::Objet(vec![
            ("nom".into(), Json::Texte(self.nom.clone())),
            ("genre".into(), Json::Texte(self.genre.clone())),
            ("detail".into(), Json::Texte(self.detail.clone())),
            ("doc".into(), Json::Texte(self.doc.clone())),
            ("insertion".into(), Json::Texte(self.insertion.clone())),
        ])
    }
}

/// `Analyse` : le fichier analysé, son vérificateur, et l'erreur éventuelle.
pub struct Analyse {
    pub source: String,
    pub fichier: String,
    pub lignes: Vec<String>,
    pub erreur: Option<ErreurNck>,
    pub verif: Verificateur,
}

impl Analyse {
    /// `Analyse(source, fichier, ligne_curseur)` — analyse, puis reprise
    /// tolérante si la première passe a échoué.
    pub fn nouveau(source: &str, fichier: &str, ligne_curseur: Option<usize>) -> Analyse {
        let lignes: Vec<String> = source.lines().map(str::to_string).collect();
        let mut analyse = Analyse {
            source: source.to_string(),
            fichier: fichier.to_string(),
            lignes,
            erreur: None,
            verif: Verificateur::nouveau(fichier),
        };
        analyse.verif = analyse.analyser(source);
        if analyse.erreur.is_some() {
            analyse.reprendre(ligne_curseur);
        }
        analyse
    }

    /// `_analyser` : le vérificateur d'une source, l'erreur retenue s'il y en a.
    fn analyser(&mut self, source: &str) -> Verificateur {
        let etat = Rc::new(RefCell::new(EtatPartage::nouveau()));
        let mut verif = Verificateur::avec(&self.fichier, false, etat);
        match parser(source, &self.fichier) {
            Ok(programme) => match verif.verifier_programme(&programme) {
                Ok(()) => {}
                Err(erreur) => self.erreur = Some(erreur),
            },
            Err(erreur) => self.erreur = Some(erreur),
        }
        verif
    }

    /// La reprise tolérante : neutraliser la ligne du curseur, puis les lignes
    /// fautives, en gardant la vérification la plus riche.
    fn reprendre(&mut self, ligne_curseur: Option<usize>) {
        let erreur_initiale = self.erreur.clone();
        let mut lignes = self.lignes.clone();
        let mut meilleur = std::mem::replace(&mut self.verif, Verificateur::nouveau(&self.fichier));
        let mut a_essayer: Vec<usize> = ligne_curseur.into_iter().collect();
        for _ in 0..5 {
            if a_essayer.is_empty() {
                match &self.erreur {
                    None => break,
                    Some(erreur) if erreur.fichier != self.fichier => break,
                    Some(erreur) => a_essayer.push(erreur.ligne),
                }
            }
            let numero = a_essayer.remove(0);
            if numero == 0 || numero > lignes.len() || lignes[numero - 1].trim().is_empty() {
                continue;
            }
            // Une ligne qui ouvre un bloc ne peut pas être supprimée sans
            // casser la structure : on s'arrête là.
            if lignes[numero - 1].trim_end().ends_with(':') {
                break;
            }
            lignes[numero - 1] = String::new();
            self.erreur = None;
            let verification = self.analyser(&lignes.join("\n"));
            if verification.enregistrements.len() >= meilleur.enregistrements.len() {
                meilleur = verification;
            }
            if self.erreur.is_none() {
                break;
            }
        }
        self.verif = meilleur;
        self.erreur = erreur_initiale;
    }
}

// ============================================================== diagnostics

/// `IDENT` : l'identifiant NCK, pour mesurer un mot et le trouver.
fn est_ident_debut(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn est_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Les `(debut, fin, texte)` des identifiants d'une ligne, en **colonnes**
/// (indices de caractères, 0-based), comme `re.finditer(IDENT, texte)`.
fn identifiants(texte: &str) -> Vec<(usize, usize, String)> {
    let caracteres: Vec<char> = texte.chars().collect();
    let mut trouves = Vec::new();
    let mut indice = 0;
    while indice < caracteres.len() {
        if est_ident_debut(caracteres[indice]) {
            let debut = indice;
            while indice < caracteres.len() && est_ident(caracteres[indice]) {
                indice += 1;
            }
            trouves.push((debut, indice, caracteres[debut..indice].iter().collect()));
        } else {
            indice += 1;
        }
    }
    trouves
}

/// Le mot de `texte` qui commence à `colonne0` (0-based), s'il en est un.
fn identifiant_a(texte: &str, colonne0: usize) -> Option<(usize, String)> {
    identifiants(texte)
        .into_iter()
        .find(|(debut, _, _)| *debut == colonne0)
        .map(|(debut, _, nom)| (debut, nom))
}

impl Analyse {
    /// `diagnostics()` : un seul diagnostic, celui de la première erreur. Une
    /// erreur dans un module importé est signalée sur la ligne 1 du fichier
    /// courant, avec le nom du module.
    pub fn diagnostics(&self) -> Vec<Json> {
        let Some(erreur) = &self.erreur else {
            return Vec::new();
        };
        if erreur.fichier != self.fichier {
            return vec![Json::Objet(vec![
                ("ligne".into(), Json::Entier(1)),
                ("colonne".into(), Json::Entier(1)),
                ("longueur".into(), Json::Entier(1)),
                (
                    "message".into(),
                    Json::Texte(format!(
                        "{} dans {}:{} : {}",
                        erreur.espece.nom(), erreur.fichier, erreur.ligne, erreur.message
                    )),
                ),
                ("gravite".into(), Json::Texte("erreur".into())),
            ])];
        }
        // La longueur de l'identifiant fautif, quand la position tombe sur un.
        let mut longueur = 1usize;
        if erreur.ligne > 0 && erreur.ligne <= self.lignes.len() && erreur.colonne > 0 {
            let ligne: Vec<char> = self.lignes[erreur.ligne - 1].chars().collect();
            let debut = erreur.colonne - 1;
            if debut < ligne.len() {
                if let Some((_, nom)) = identifiant_a(&self.lignes[erreur.ligne - 1], debut) {
                    longueur = nom.chars().count();
                }
                let _ = ligne;
            }
        }
        vec![Json::Objet(vec![
            ("ligne".into(), Json::Entier(erreur.ligne as i64)),
            (
                "colonne".into(),
                Json::Entier(erreur.colonne.max(1) as i64),
            ),
            ("longueur".into(), Json::Entier(longueur as i64)),
            (
                "message".into(),
                Json::Texte(format!("{} : {}", erreur.espece.nom(), erreur.message)),
            ),
            ("gravite".into(), Json::Texte("erreur".into())),
        ])]
    }

    // ------------------------------------------------------------- aides

    /// `mot_a` : l'identifiant sous le curseur et sa colonne de début (1-based).
    ///
    /// Les colonnes sont des **caractères** (Python) et non des octets.
    pub fn mot_a(&self, ligne: usize, colonne: usize) -> Option<(String, usize)> {
        if ligne == 0 || ligne > self.lignes.len() {
            return None;
        }
        let texte = &self.lignes[ligne - 1];
        for (debut, fin, nom) in identifiants(texte) {
            // `m.start() < colonne <= m.end()` ou `m.start() == colonne - 1`
            if (debut < colonne && colonne <= fin) || debut == colonne.saturating_sub(1) {
                return Some((nom, debut + 1));
            }
        }
        None
    }

    /// `enregistrement_a` : celui qui couvre la position ; une déclaration
    /// l'emporte sur une utilisation.
    pub fn enregistrement_a(&self, ligne: usize, colonne: usize) -> Option<&Enregistrement> {
        let mut meilleur: Option<&Enregistrement> = None;
        for enregistrement in &self.verif.enregistrements {
            let couvre = enregistrement.ligne == ligne
                && enregistrement.colonne <= colonne
                && colonne <= enregistrement.colonne + enregistrement.longueur;
            if couvre {
                match meilleur {
                    None => meilleur = Some(enregistrement),
                    Some(actuel) if enregistrement.declaration && !actuel.declaration => {
                        meilleur = Some(enregistrement)
                    }
                    Some(_) => {}
                }
            }
        }
        meilleur
    }

    /// `_dans_portee` : la portée englobante, `None` à la racine.
    fn dans_portee(enregistrement: &Enregistrement, ligne: usize) -> bool {
        match enregistrement.portee {
            None => true,
            Some((debut, fin)) => debut <= ligne && ligne <= fin,
        }
    }

    /// `symbole_visible` : la dernière déclaration de `nom` visible à `ligne`.
    pub fn symbole_visible(&self, nom: &str, ligne: usize) -> Option<&Enregistrement> {
        let candidats: Vec<&Enregistrement> = self
            .verif
            .enregistrements
            .iter()
            .filter(|e| e.declaration && e.nom == nom && Self::dans_portee(e, ligne))
            .collect();
        if candidats.is_empty() {
            return None;
        }
        // La plus proche au-dessus ; sinon une fonction ou une classe hissée.
        match candidats
            .iter()
            .filter(|e| e.ligne <= ligne)
            .max_by_key(|e| e.ligne)
        {
            Some(enregistrement) => Some(enregistrement),
            None => candidats.first().copied(),
        }
    }

    /// `classe_a` : la classe dont la portée contient `ligne`.
    pub fn classe_a(&self, ligne: usize) -> Option<InfoClasse> {
        let etat = self.verif.etat();
        for enregistrement in &self.verif.enregistrements {
            if let (Some(classe), Some((debut, fin))) =
                (&enregistrement.classe, enregistrement.portee)
            {
                if classe.est_classe() && debut <= ligne && ligne <= fin {
                    if let Some(info) = etat.classes.get(classe.nom()) {
                        return Some(info.clone());
                    }
                }
            }
        }
        None
    }
}

// =================================================================== survol

impl Analyse {
    /// `description(sym, nom)` : le contenu Markdown d'un survol.
    pub fn description(&self, symbole: Option<&Symbole>, nom: &str) -> String {
        let Some(symbole) = symbole else {
            return nom.to_string();
        };
        if symbole.genre == "natif" {
            if let Some((signature, description)) = natifs_doc(nom) {
                return format!("{}\n\n{}", bloc_code(signature), description);
            }
        }
        if symbole.genre == "classe" {
            let etat = self.verif.etat();
            if let Some(info) = etat.classes.get(nom) {
                let mut lignes = vec![bloc_code(&info.signature())];
                if !info.methodes.is_empty() {
                    let methodes: Vec<String> =
                        info.methodes.iter().map(|(m, _)| format!("`{m}`")).collect();
                    lignes.push(format!("Méthodes : {}", methodes.join(", ")));
                }
                if !info.statiques.is_empty() {
                    let statiques: Vec<String> = info
                        .statiques
                        .iter()
                        .map(|(m, _)| format!("`{nom}.{m}()`"))
                        .collect();
                    lignes.push(format!("Statiques : {}", statiques.join(", ")));
                }
                if !info.constantes.is_empty() {
                    let constantes: Vec<String> = info
                        .constantes
                        .iter()
                        .map(|(c, _)| format!("`{nom}.{c}`"))
                        .collect();
                    lignes.push(format!("Constantes : {}", constantes.join(", ")));
                }
                return lignes.join("\n\n");
            }
        }
        bloc_code(&symbole.description)
    }

    /// `survol(ligne, colonne)` : la description sous le curseur, `None` si
    /// rien de connu ne s'y trouve.
    pub fn survol(&self, ligne: usize, colonne: usize) -> Option<Json> {
        if let Some(enregistrement) = self.enregistrement_a(ligne, colonne) {
            return Some(Json::Objet(vec![
                (
                    "contenu".into(),
                    Json::Texte(self.description(enregistrement.symbole.as_ref(), &enregistrement.nom)),
                ),
                ("ligne".into(), Json::Entier(enregistrement.ligne as i64)),
                ("colonne".into(), Json::Entier(enregistrement.colonne as i64)),
                ("longueur".into(), Json::Entier(enregistrement.longueur as i64)),
            ]));
        }
        let (nom, debut) = self.mot_a(ligne, colonne)?;
        let longueur = nom.chars().count();
        let contenu = if let Some(doc) = mots_cles_doc(&nom) {
            format!("**{nom}** (mot-clé)\n\n{doc}")
        } else if let Some(doc) = types_doc(&nom) {
            format!("**{nom}** (type)\n\n{doc}")
        } else if let Some((signature, description)) = natifs_doc(&nom) {
            format!("{}\n\n{}", bloc_code(signature), description)
        } else if let Some(declaration) = self.symbole_visible(&nom, ligne) {
            self.description(declaration.symbole.as_ref(), &nom)
        } else {
            return None;
        };
        Some(Json::Objet(vec![
            ("contenu".into(), Json::Texte(contenu)),
            ("ligne".into(), Json::Entier(ligne as i64)),
            ("colonne".into(), Json::Entier(debut as i64)),
            ("longueur".into(), Json::Entier(longueur as i64)),
        ]))
    }

    // ------------------------------------------------------------ définition

    /// `definition(ligne, colonne)` : l'endroit où le symbole est déclaré.
    /// Rien pour les natives et les symboles sans position.
    pub fn definition(&self, ligne: usize, colonne: usize) -> Option<Json> {
        let enregistrement = self.enregistrement_a(ligne, colonne);
        let mut symbole = enregistrement.and_then(|e| e.symbole.as_ref());
        if symbole.is_none() {
            let (nom, _) = self.mot_a(ligne, colonne)?;
            symbole = self
                .symbole_visible(&nom, ligne)
                .and_then(|declaration| declaration.symbole.as_ref());
        }
        let symbole = symbole?;
        if symbole.position == (0, 0) || symbole.genre == "natif" {
            return None;
        }
        let fichier = if symbole.fichier.is_empty() {
            self.fichier.clone()
        } else {
            symbole.fichier.clone()
        };
        Some(Json::Objet(vec![
            ("fichier".into(), Json::Texte(fichier)),
            ("ligne".into(), Json::Entier(symbole.position.0 as i64)),
            ("colonne".into(), Json::Entier(symbole.position.1 as i64)),
        ]))
    }
}

// ================================================================ complétion

impl Analyse {
    fn item(&self, nom: &str, genre: &str, detail: &str, doc: &str, insertion: Option<&str>) -> Item {
        Item {
            nom: nom.to_string(),
            genre: genre_completion(genre).to_string(),
            detail: detail.to_string(),
            doc: doc.to_string(),
            insertion: insertion.unwrap_or(nom).to_string(),
        }
    }

    /// `completions(ligne, colonne)` : après un point, les membres ; après
    /// `importer "…`, rien ; sinon les symboles généraux.
    pub fn completions(&self, ligne: usize, colonne: usize) -> Vec<Json> {
        let texte = self.texte_avant(ligne, colonne);
        if let Some((base, _)) = membre_apres_point(&texte) {
            return self
                .completions_membres(&base, ligne)
                .into_iter()
                .map(|item| item.vers_json())
                .collect();
        }
        if est_dans_import(&texte) {
            return Vec::new();
        }
        self.completions_generales(ligne)
            .into_iter()
            .map(|item| item.vers_json())
            .collect()
    }

    /// Le texte de la ligne jusqu'au curseur (Python : `[:colonne - 1]`).
    fn texte_avant(&self, ligne: usize, colonne: usize) -> String {
        if ligne == 0 || ligne > self.lignes.len() || colonne == 0 {
            return String::new();
        }
        let caracteres: Vec<char> = self.lignes[ligne - 1].chars().collect();
        caracteres[..(colonne - 1).min(caracteres.len())]
            .iter()
            .collect()
    }

    /// `_completions_membres(base, ligne)` : les membres de `base`.
    fn completions_membres(&self, base: &str, ligne: usize) -> Vec<Item> {
        let mut items = Vec::new();
        let prive_ok = base == "soi" || base == "parent";
        let etat = self.verif.etat();
        let mut type_: Option<Type> = None;

        if base == "soi" {
            type_ = self.classe_a(ligne).map(|info| info.type_.clone());
        } else if base == "parent" {
            type_ = self
                .classe_a(ligne)
                .and_then(|info| info.parent.clone())
                .and_then(|parent| etat.classes.get(&parent).map(|info| info.type_.clone()));
        } else if let Some(info) = etat.classes.get(base) {
            // `Classe.` : méthodes statiques et constantes.
            for (nom, type_constante) in &info.constantes {
                items.push(self.item(
                    nom,
                    "constante",
                    &type_constante
                        .as_ref()
                        .map(|t| t.to_string())
                        .unwrap_or_default(),
                    &description_de(&info.descriptions, nom),
                    None,
                ));
            }
            for (nom, type_methode) in &info.statiques {
                let sans_parametres = match type_methode.comme_fonction() {
                    Some(f) => f.parametres.is_empty(),
                    None => true,
                };
                let insertion = if sans_parametres {
                    format!("{nom}()")
                } else {
                    format!("{nom}(")
                };
                items.push(self.item(
                    nom,
                    "fonction",
                    &type_methode.to_string(),
                    &description_de(&info.descriptions, nom),
                    Some(&insertion),
                ));
            }
            return items;
        } else if let Some(enumeration) = etat.enums.get(base) {
            let valeurs = enumeration.valeurs();
            for (indice, valeur) in valeurs.iter().enumerate() {
                items.push(self.item(
                    valeur,
                    "constante",
                    base,
                    &format!("{base}.{valeur} (valeur {indice} de l'énumération)"),
                    None,
                ));
            }
            items.push(self.item(
                "valeurs",
                "champ",
                &format!("liste<{base}>"),
                "Toutes les valeurs de l'énumération, dans l'ordre.",
                None,
            ));
            return items;
        } else if let Some(declaration) = self.symbole_visible(base, ligne) {
            if let Some(symbole) = &declaration.symbole {
                type_ = Some(symbole.type_.clone());
            }
        }

        // Une énumération : `nom` et `indice` sur chaque valeur.
        if let Some(type_) = &type_ {
            if type_.est_enumeration() {
                items.push(self.item(
                    "nom",
                    "champ",
                    "texte",
                    "Nom de la valeur (ex : \"ROUGE\").",
                    None,
                ));
                items.push(self.item(
                    "indice",
                    "champ",
                    "entier",
                    "Position de la valeur dans l'énumération (0, 1, 2…).",
                    None,
                ));
                return items;
            }
        }

        // Notation méthode sur une valeur de base : liste.ajouter(x), texte.majuscule()…
        if let Some(type_) = &type_ {
            if !type_.est_classe() && !type_.est_module() {
                if let Some(methodes) = methodes_par_type(type_.nom()) {
                    for nom in methodes {
                        let (signature, doc) = natifs_doc(nom).unwrap_or((nom, ""));
                        let signature = if signature == *nom { "" } else { signature };
                        // Signature sans le premier paramètre (la valeur elle-même).
                        let (reste, retour) = decouper_signature(signature);
                        let sans_parametres = reste.is_empty();
                        let insertion = if sans_parametres {
                            format!("{nom}()")
                        } else {
                            format!("{nom}(")
                        };
                        items.push(self.item(
                            nom,
                            "méthode",
                            &format!("({reste}){retour}"),
                            doc,
                            Some(&insertion),
                        ));
                    }
                    return items;
                }
            }
        }

        if let Some(type_) = &type_ {
            if type_.est_classe() {
                if let Some(info) = etat.classes.get(type_.nom()) {
                    for (nom, type_champ) in &info.champs {
                        if nom.starts_with('_') && !prive_ok {
                            continue;
                        }
                        items.push(self.item(
                            nom,
                            "champ",
                            &type_champ.to_string(),
                            &description_de(&info.descriptions, nom),
                            None,
                        ));
                    }
                    for (nom, type_methode) in &info.methodes {
                        if nom.starts_with('_') && !prive_ok {
                            continue;
                        }
                        let sans_parametres = match type_methode.comme_fonction() {
                            Some(f) => f.parametres.is_empty(),
                            None => true,
                        };
                        let insertion = if sans_parametres {
                            format!("{nom}()")
                        } else {
                            format!("{nom}(")
                        };
                        items.push(self.item(
                            nom,
                            "méthode",
                            &type_methode.to_string(),
                            &description_de(&info.descriptions, nom),
                            Some(&insertion),
                        ));
                    }
                }
            } else if type_.est_module() {
                if let Some(module) = etat.modules.get(type_.chemin()) {
                    let mut exports: Vec<(&String, &Symbole)> = module.exports.iter().collect();
                    exports.sort_by(|(a, _), (b, _)| a.cmp(b));
                    for (nom, symbole) in exports {
                        let detail = if symbole.genre == "classe" {
                            "classe".to_string()
                        } else {
                            symbole.type_.to_string()
                        };
                        items.push(self.item(
                            nom,
                            &symbole.genre,
                            &detail,
                            &symbole.description,
                            None,
                        ));
                    }
                }
            }
        }
        items
    }

    /// `_completions_generales` : symboles visibles, natives, `Erreur`,
    /// mots-clés, `soi` et types simples — dans cet ordre.
    fn completions_generales(&self, ligne: usize) -> Vec<Item> {
        let mut items = Vec::new();
        let mut vus: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

        // Les déclarations visibles, de la plus basse à la plus haute.
        let mut enregistrements: Vec<&Enregistrement> = self.verif.enregistrements.iter().collect();
        enregistrements.sort_by(|a, b| b.ligne.cmp(&a.ligne));
        for enregistrement in enregistrements {
            if !enregistrement.declaration
                || vus.contains(&enregistrement.nom)
                || enregistrement.symbole.is_none()
            {
                continue;
            }
            let symbole = enregistrement.symbole.as_ref().expect("vérifié");
            if !Self::dans_portee(enregistrement, ligne) {
                continue;
            }
            // Une déclaration **sous** le curseur n'est visible que si elle est
            // hissée (fonction ou classe).
            if enregistrement.ligne > ligne && symbole.genre != "fonction" && symbole.genre != "classe" {
                continue;
            }
            vus.insert(enregistrement.nom.clone());
            let detail = if symbole.genre == "classe" || symbole.genre == "module" {
                symbole.genre.clone()
            } else {
                symbole.type_.to_string()
            };
            let insertion = if symbole.type_.est_fonction() {
                let sans_parametres = symbole
                    .type_
                    .comme_fonction()
                    .map(|f| f.parametres.is_empty())
                    .unwrap_or(true);
                if sans_parametres {
                    format!("{}()", enregistrement.nom)
                } else {
                    format!("{}(", enregistrement.nom)
                }
            } else if symbole.genre == "classe" {
                format!("{}(", enregistrement.nom)
            } else {
                enregistrement.nom.clone()
            };
            let doc = self.description(Some(symbole), &enregistrement.nom);
            items.push(self.item(
                &enregistrement.nom,
                &symbole.genre,
                &detail,
                &doc,
                Some(&insertion),
            ));
        }

        // Les natives, sauf celles déjà déclarées par l'utilisateur.
        for nom in crate::verificateur::noms_natifs() {
            if vus.contains(nom) {
                continue;
            }
            let (signature, doc) = natifs_doc(nom).unwrap_or((nom, ""));
            let sans_parametres = signature
                .split("->")
                .next()
                .map(|avant| avant.contains("()"))
                .unwrap_or(false);
            let insertion = if sans_parametres {
                format!("{nom}()")
            } else {
                format!("{nom}(")
            };
            items.push(self.item(nom, "natif", signature, doc, Some(&insertion)));
        }

        items.push(self.item(
            "Erreur",
            "classe",
            "classe Erreur(message: texte)",
            types_doc("Erreur").unwrap_or(""),
            Some("Erreur("),
        ));
        for mot in mots_cles_tries() {
            items.push(self.item(mot, "motcle", "mot-clé", mots_cles_doc(mot).unwrap_or(""), None));
        }
        items.push(self.item(
            "soi",
            "soi",
            "objet courant",
            mots_cles_doc("soi").unwrap_or(""),
            None,
        ));
        for nom in TYPES_SIMPLES {
            items.push(self.item(nom, "type", "type", types_doc(nom).unwrap_or(""), None));
        }
        items
    }
}

/// `sorted(MOTS_CLES)` du lexeur : les mots-clés, dans l'ordre alphabétique.
pub fn mots_cles_tries() -> Vec<&'static str> {
    // Python : `sorted(MOTS_CLES)` — l'ordre de `MOTS_CLES` est celui du
    // fichier de constantes, la liste de l'éditeur est alphabétique.
    let mut mots: Vec<&'static str> = crate::lexeur::MOTS_CLES.iter().copied().collect();
    mots.sort_unstable();
    mots
}

/// `re.search(rf"({IDENT})\\s*\\.\\s*({IDENT})?$", texte)` : la base d'un accès
/// membre en cours de frappe (`liste.` ou `liste.aju`).
fn membre_apres_point(texte: &str) -> Option<(String, String)> {
    let caracteres: Vec<char> = texte.chars().collect();
    let mut fin = caracteres.len();
    // Le membre en cours (identifiant, éventuellement vide).
    let mut debut_membre = fin;
    while debut_membre > 0 && est_ident(caracteres[debut_membre - 1]) {
        debut_membre -= 1;
    }
    if debut_membre < caracteres.len() && !est_ident_debut(caracteres[debut_membre]) {
        return None; // un membre ne commence pas par un chiffre
    }
    let membre: String = caracteres[debut_membre..fin].iter().collect();
    fin = debut_membre;
    // Les espaces, puis le point.
    while fin > 0 && caracteres[fin - 1].is_whitespace() {
        fin -= 1;
    }
    if fin == 0 || caracteres[fin - 1] != '.' {
        return None;
    }
    fin -= 1;
    while fin > 0 && caracteres[fin - 1].is_whitespace() {
        fin -= 1;
    }
    let mut debut_base = fin;
    while debut_base > 0 && est_ident(caracteres[debut_base - 1]) {
        debut_base -= 1;
    }
    if debut_base == fin || !est_ident_debut(caracteres[debut_base]) {
        return None;
    }
    let base: String = caracteres[debut_base..fin].iter().collect();
    Some((base, membre))
}

/// `re.search(r'(importer|depuis)\\s+"[^"]*$', texte)` : dans une chaîne
/// d'import, on ne complète pas (c'est un chemin, pas un symbole).
fn est_dans_import(texte: &str) -> bool {
    let caracteres: Vec<char> = texte.chars().collect();
    // Cherche une chaîne ouverte : un guillemet non refermé.
    let mut dernier_guillemet = None;
    for (indice, caractere) in caracteres.iter().enumerate() {
        if *caractere == '"' {
            dernier_guillemet = match dernier_guillemet {
                None => Some(indice),
                Some(_) => None,
            };
        }
    }
    let Some(ouverture) = dernier_guillemet else {
        return false;
    };
    // Avant le guillemet : `importer` ou `depuis`, puis des espaces.
    let avant: String = caracteres[..ouverture].iter().collect();
    let avant = avant.trim_end();
    let Some(mot) = avant.split_whitespace().last() else {
        return false;
    };
    mot == "importer" || mot == "depuis"
}

/// `_parametres_de` puis découpe `(reste)` / `retour` d'une signature native.
fn decouper_signature(signature: &str) -> (String, String) {
    let Some(debut) = signature.find('(') else {
        return (String::new(), String::new());
    };
    let Some(fin) = signature.rfind(')') else {
        return (String::new(), String::new());
    };
    let interieur = &signature[debut + 1..fin];
    let reste = match interieur.split_once(", ") {
        Some((_, apres)) => apres.to_string(),
        None => String::new(),
    };
    let retour = signature[fin + 1..].to_string();
    (reste, retour)
}

fn description_de(descriptions: &[(String, String)], nom: &str) -> String {
    descriptions
        .iter()
        .find(|(n, _)| n == nom)
        .map(|(_, d)| d.clone())
        .unwrap_or_default()
}

// ========================================================= aide à la signature

impl Analyse {
    /// `signature(ligne, colonne)` : la signature de l'appel en cours de
    /// frappe, l'index du paramètre actif, et sa documentation.
    pub fn signature(&self, ligne: usize, colonne: usize) -> Option<Json> {
        if ligne == 0 || ligne > self.lignes.len() || colonne == 0 {
            return None;
        }
        let caracteres: Vec<char> = self.lignes[ligne - 1].chars().collect();
        let texte: Vec<char> = caracteres[..(colonne - 1).min(caracteres.len())].to_vec();

        // Remonter jusqu'à la parenthèse ouvrante non fermée, en comptant les
        // virgules de niveau 0 et en ignorant les chaînes.
        let mut profondeur = 0i32;
        let mut virgules = 0usize;
        let mut dans_texte: Option<char> = None;
        let mut position = texte.len() as i64 - 1;
        while position >= 0 {
            let indice = position as usize;
            let caractere = texte[indice];
            if let Some(guillemet) = dans_texte {
                let echappe = indice > 0 && texte[indice - 1] == '\\';
                if caractere == guillemet && !echappe {
                    dans_texte = None;
                }
            } else if caractere == '"' || caractere == '\'' {
                dans_texte = Some(caractere);
            } else if matches!(caractere, ')' | ']' | '}') {
                profondeur += 1;
            } else if matches!(caractere, '(' | '[' | '{') {
                if profondeur == 0 {
                    if caractere != '(' {
                        return None;
                    }
                    break;
                }
                profondeur -= 1;
            } else if caractere == ',' && profondeur == 0 {
                virgules += 1;
            }
            position -= 1;
        }
        if position < 0 {
            return None;
        }
        let avant: String = texte[..position as usize].iter().collect();
        let avant = avant.trim_end();
        let (base, nom) = fonction_appelee(avant)?;
        let (label, doc) = self.signature_de(base.as_deref(), &nom, ligne)?;
        let parametres = parametres_de(&label);
        let actif = virgules.min(parametres.len().saturating_sub(1));
        Some(Json::Objet(vec![
            ("label".into(), Json::Texte(label)),
            ("doc".into(), Json::Texte(doc)),
            (
                "parametres".into(),
                Json::Liste(parametres.into_iter().map(Json::Texte).collect()),
            ),
            ("actif".into(), Json::Entier(actif as i64)),
        ]))
    }

    /// `_signature_de(base, nom, ligne)` : `(signature, documentation)`.
    fn signature_de(&self, base: Option<&str>, nom: &str, ligne: usize) -> Option<(String, String)> {
        if let Some(base) = base {
            let type_ = if base == "soi" {
                self.classe_a(ligne).map(|info| info.type_.clone())
            } else {
                self.symbole_visible(base, ligne)
                    .and_then(|declaration| declaration.symbole.as_ref())
                    .map(|symbole| symbole.type_.clone())
            };
            let etat = self.verif.etat();
            if let Some(type_) = &type_ {
                if type_.est_classe() {
                    let info = etat.classes.get(type_.nom())?;
                    if info.methodes.iter().any(|(m, _)| m == nom) {
                        return Some((
                            description_de(&info.descriptions, nom),
                            String::new(),
                        ));
                    }
                    return None;
                }
                if type_.est_module() {
                    if let Some(module) = etat.modules.get(type_.chemin()) {
                        if let Some(symbole) = module.exports.get(nom) {
                            return self.signature_symbole(symbole, nom);
                        }
                    }
                }
            }
            return None;
        }
        if let Some(declaration) = self.symbole_visible(nom, ligne) {
            if let Some(symbole) = &declaration.symbole {
                return self.signature_symbole(symbole, nom);
            }
        }
        if let Some((signature, doc)) = natifs_doc(nom) {
            return Some((signature.to_string(), doc.to_string()));
        }
        if nom == "Erreur" {
            return Some((
                "Erreur(message: texte)".to_string(),
                types_doc("Erreur").unwrap_or("").to_string(),
            ));
        }
        None
    }

    /// `_signature_symbole(sym, nom)`.
    fn signature_symbole(&self, symbole: &Symbole, nom: &str) -> Option<(String, String)> {
        if symbole.genre == "natif" {
            return natifs_doc(nom).map(|(s, d)| (s.to_string(), d.to_string()));
        }
        if symbole.genre == "classe" {
            let etat = self.verif.etat();
            if let Some(info) = etat.classes.get(nom) {
                return Some((info.signature(), "constructeur".to_string()));
            }
        }
        if symbole.type_.est_fonction() {
            return Some((symbole.description.clone(), String::new()));
        }
        None
    }
}

/// `re.search(rf"(?:({IDENT})\s*\.\s*)?({IDENT})$", avant)` : la fonction
/// appelée, et sa base éventuelle (`maths.carre`).
fn fonction_appelee(avant: &str) -> Option<(Option<String>, String)> {
    let caracteres: Vec<char> = avant.chars().collect();
    let mut fin = caracteres.len();
    while fin > 0 && est_ident(caracteres[fin - 1]) {
        fin -= 1;
    }
    if fin == caracteres.len() || !est_ident_debut(caracteres[fin]) {
        return None;
    }
    let nom: String = caracteres[fin..].iter().collect();
    let mut position = fin;
    // `.` éventuel, avec ses espaces
    let mut apres = position;
    while apres > 0 && caracteres[apres - 1].is_whitespace() {
        apres -= 1;
    }
    if apres == 0 || caracteres[apres - 1] != '.' {
        return Some((None, nom));
    }
    apres -= 1;
    while apres > 0 && caracteres[apres - 1].is_whitespace() {
        apres -= 1;
    }
    let mut debut = apres;
    while debut > 0 && est_ident(caracteres[debut - 1]) {
        debut -= 1;
    }
    if debut == apres || !est_ident_debut(caracteres[debut]) {
        return Some((None, nom));
    }
    let base: String = caracteres[debut..apres].iter().collect();
    let _ = position;
    position = debut;
    let _ = position;
    Some((Some(base), nom))
}


// ======================================== confrontation à `nck/analyse.py`
//
// Le corpus est écrit par ``outils/parity_analyse.py` (supprimé en P8)` : pour chaque scène (un
// programme complet) et chaque requête (survol, complétion, signature…), la
// réponse **exacte** du moteur Python. On compare le JSON rendu, pas quelques
// champs : un ordre d'items différent est un écart.

#[cfg(test)]
mod tests_analyse {
    use super::*;

    fn corpus() -> Json {
        let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("ors")
            .join("analyse")
            .join("reference.json");
        let brut = std::fs::read_to_string(&chemin).unwrap_or_else(|e| {
            panic!(
                "corpus analyse absent ({} : {e}) : or figé manquant : relancer `python3 outils/figer_ors.py`",
                chemin.display()
            )
        });
        crate::paquets::analyser(&brut).expect("corpus JSON valide")
    }

    /// Le JSON qu'un client d'éditeur recevrait (même écriture que Python).
    fn rendre(resultat: &Json) -> String {
        let mut texte = crate::paquets::ecrire_json(resultat);
        if texte.ends_with('\n') {
            texte.pop();
        }
        texte
    }

    #[test]
    fn reponses_identiques_au_python() {
        let corpus = corpus();
        let Json::Liste(scenes) = &corpus else {
            panic!("le corpus doit être une liste de scènes");
        };
        assert!(!scenes.is_empty(), "aucune scène");
        let mut requetes = 0;
        for scene in scenes {
            let nom = scene.texte_ou_vide("nom");
            let source = scene.texte_ou_vide("source");
            let analyse = Analyse::nouveau(&source, "t.nck", None);
            let Some(Json::Liste(entrees)) = scene.obtenir("requetes") else {
                panic!("scène {nom} sans requêtes");
            };
            for entree in entrees {
                let requete = entree.obtenir("requete").expect("requete");
                let attendu = entree.obtenir("resultat").expect("resultat");
                let methode = requete.texte_ou_vide("methode");
                let entier = |cle: &str| -> usize {
                    match requete.obtenir(cle) {
                        Some(Json::Entier(n)) => *n as usize,
                        _ => 0,
                    }
                };
                let obtenu: Json = match methode.as_str() {
                    "analyser" => Json::Liste(analyse.diagnostics()),
                    "completions" => {
                        Json::Liste(analyse.completions(entier("ligne"), entier("colonne")))
                    }
                    "survol" => analyse
                        .survol(entier("ligne"), entier("colonne"))
                        .unwrap_or(Json::Nul),
                    "definition" => analyse
                        .definition(entier("ligne"), entier("colonne"))
                        .unwrap_or(Json::Nul),
                    "signature" => analyse
                        .signature(entier("ligne"), entier("colonne"))
                        .unwrap_or(Json::Nul),
                    autre => panic!("méthode inconnue : {autre}"),
                };
                let (texte_obtenu, texte_attendu) = (rendre(&obtenu), rendre(attendu));
                if texte_obtenu != texte_attendu {
                    // Écrire les deux réponses : un diff lisible vaut mieux
                    // qu'une assertion de 8 000 caractères.
                    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("..")
                        .join("target")
                        .join("analyse-ecart");
                    let _ = std::fs::create_dir_all(&dossier);
                    let _ = std::fs::write(dossier.join("obtenu.json"), &texte_obtenu);
                    let _ = std::fs::write(dossier.join("attendu.json"), &texte_attendu);
                    panic!(
                        "scène {nom}, {methode} l{}c{} : voir target/analyse-ecart/",
                        entier("ligne"),
                        entier("colonne")
                    );
                }
                requetes += 1;
            }
        }
        assert!(requetes >= 18, "{requetes} requêtes comparées");
    }

    /// **Toutes** les positions d'éditeur, pas seulement celles des requêtes :
    /// chaque enregistrement (déclaration ou usage) doit tomber au même
    /// endroit qu'en Python. C'est l'exigence qui a motivé `position_nom`.
    #[test]
    fn enregistrements_identiques_au_python() {
        let corpus = corpus();
        let Json::Liste(scenes) = &corpus else {
            panic!("le corpus doit être une liste de scènes");
        };
        let mut total = 0;
        for scene in scenes {
            let nom = scene.texte_ou_vide("nom");
            let source = scene.texte_ou_vide("source");
            let Some(Json::Liste(attendus)) = scene.obtenir("enregistrements") else {
                continue; // scène sans enregistrements exportés
            };
            let analyse = Analyse::nouveau(&source, "t.nck", None);
            let obtenus = &analyse.verif.enregistrements;
            assert_eq!(
                obtenus.len(),
                attendus.len(),
                "scène {nom} : {} enregistrements côté Rust, {} côté Python",
                obtenus.len(),
                attendus.len()
            );
            for (k, attendu) in attendus.iter().enumerate() {
                let obtenu = &obtenus[k];
                let champ = |cle: &str| {
                    attendu
                        .obtenir(cle)
                        .map(|v| match v {
                            Json::Texte(t) => t.clone(),
                            Json::Entier(n) => n.to_string(),
                            Json::Booleen(b) => b.to_string(),
                            Json::Nul => String::new(),
                            autre => crate::paquets::ecrire_json(autre),
                        })
                        .unwrap_or_default()
                };
                let reel = [
                    ("nom", obtenu.nom.clone()),
                    ("ligne", obtenu.ligne.to_string()),
                    ("colonne", obtenu.colonne.to_string()),
                    ("longueur", obtenu.longueur.to_string()),
                    ("declaration", obtenu.declaration.to_string()),
                    ("genre", obtenu.symbole.as_ref().map(|s| s.genre.clone()).unwrap_or_default()),
                    ("type", obtenu.symbole.as_ref().map(|s| s.type_.to_string()).unwrap_or_default()),
                ];
                for (cle, valeur) in reel {
                    assert_eq!(
                        valeur,
                        champ(cle),
                        "scène {nom}, enregistrement {k} ({}), champ « {cle} »",
                        obtenu.nom
                    );
                }
                total += 1;
            }
        }
        assert!(total >= 40, "{total} enregistrements comparés");
    }

    /// Les fonctions pures, cas par cas.
    #[test]
    fn parametres_de_signature() {
        assert_eq!(
            parametres_de("ecrire(...valeurs) -> rien"),
            vec!["...valeurs".to_string()]
        );
        assert_eq!(
            parametres_de("f(a: entier, b: liste<texte> = …) -> T"),
            vec!["a: entier".to_string(), "b: liste<texte> = …".to_string()]
        );
        assert_eq!(parametres_de("f() -> rien"), Vec::<String>::new());
        assert_eq!(parametres_de("sans parentheses"), Vec::<String>::new());
        // Une virgule dans un type paramétré ne sépare pas deux paramètres.
        assert_eq!(
            parametres_de("f(d: dico<texte, entier>, n: entier) -> rien"),
            vec!["d: dico<texte, entier>".to_string(), "n: entier".to_string()]
        );
    }
}
