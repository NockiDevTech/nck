//! Vérificateur de types statique : signale les erreurs avant l'exécution.
//! — **Paquet P2, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/verificateur.py` (1408 lignes, référence gelée — R9) :
//! messages d'erreur, positions et suggestions identiques au bit près (R1, R6).
//! Le module embarque aussi la **table de vérification des fonctions natives**
//! (`nck/natifs.py`, partie `verifier`/`attendu` uniquement — le portage complet
//! des natives reste au paquet P3) et la table `METHODES_PAR_TYPE`
//! (`nck/documentation.py`, P7) : sans elles, `verifier` divergerait de Python
//! sur le moindre appel natif.
//!
//! ## Décisions de portage
//!
//! - **Les annotations de nœuds vivent dans une table latérale** ([`Annotations`],
//!   clé = `(ligne, colonne, discriminant de variante)`), pas dans l'AST : le
//!   contrat gelé `verifier(prog: &Programme, …)` prend une référence
//!   **immuable** (R4) et l'AST Rust n'a pas les champs dynamiques que le
//!   Python ajoute (`e.type = t` etc. — `# type: ignore[attr-defined]` partout
//!   dans `verificateur.py`). En P2, seuls `type_` (relu par `i_Affectation`)
//!   et `type_attendu` (le canal `typer` → `e_FonctionAnonyme` /
//!   `e_Conditionnelle`) sont lus ; P3 étendra la table additivement.
//! - **Pas de cache d'expressions** : le Python ne met pas en cache
//!   (`expression` re-dispatche à chaque appel) ; ici non plus. Les relectures
//!   d'annotations (`objet.type`, `cible.type`) lisent la table, sans
//!   réévaluer.
//! - **`position_nom` / `position_nom2` (P6)** : ces attributs de
//!   `parseur.py` sont désormais des champs **additifs** de `arbre.rs`
//!   (R4, accord utilisateur). [`declarer_a`] distingue la position du nœud
//!   (l'erreur « déjà déclaré » la pointe) de celle du nom (symbole et
//!   enregistrement). Les enregistrements d'éditeur sont donc identiques au
//!   Python, ce que vérifie `tests_analyse`. Seul `ligne_fin` reste absent :
//!   le vérificateur retombe sur `f.ligne`.

use crate::arbre::*;
use crate::erreurs::ErreurNck;
use crate::types_nck::{
    booleen, cle_de, compatible, dico_de, dico_vide, element_de, entier, est_dico, est_liste,
    est_numerique, est_optionnel, liste_de, liste_vide, nul, optionnel_de, quelconque, reel, rien,
    sans_nul, texte, types_cles, unifier, valeur_de, Type, TypeFonction,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::OnceLock;

// ---------------------------------------------------------- constantes Python

/// `TYPE_META_CLASSE = Type("classe")` — type du symbole désignant une classe.
pub fn type_meta_classe() -> Type {
    Type::nouveau("classe")
}

/// `TYPE_ERREUR = TypeClasse("Erreur")` — classe intégrée.
pub fn type_erreur() -> Type {
    Type::classe("Erreur", vec![])
}

/// `INFERER = Type("<à déduire>")` — sentinelle de déduction du type de retour
/// (fonction anonyme sans annotation de retour).
pub fn inferer() -> Type {
    Type::nouveau("<à déduire>")
}

/// `TYPE_META_ENUM = Type("enumeration")` — type du symbole désignant une
/// énumération (ex : `Couleur`).
pub fn type_meta_enum() -> Type {
    Type::nouveau("enumeration")
}

/// `Type("natif")` — type des symboles de fonctions natives.
pub fn type_natif() -> Type {
    Type::nouveau("natif")
}

/// `Verificateur.OPERATEURS_CLASSE` — surcharge d'opérateurs par méthode.
pub fn operateurs_classe() -> &'static [(&'static str, &'static str)] {
    &[
        ("+", "plus"),
        ("-", "moins"),
        ("*", "fois"),
        ("/", "divise"),
        ("%", "modulo"),
        ("<", "inferieur"),
        (">", "inferieur"),
        ("<=", "inferieur"),
        (">=", "inferieur"),
        ("==", "egal"),
        ("!=", "egal"),
    ]
}

/// Recherche dans [`operateurs_classe`] (miroir de `OPERATEURS_CLASSE.get(op)`).
pub fn operateur_classe_nom(op: &str) -> Option<&'static str> {
    operateurs_classe().iter().find(|(o, _)| *o == op).map(|(_, m)| *m)
}

/// `METHODES_PAR_TYPE` (documentation.py) — méthodes utilisables en notation
/// `valeur.nom(args)` ≡ `nom(valeur, args)`. L'ordre des listes est l'ordre
/// d'origine : il paraît dans les messages « (disponibles : …) » de
/// `e_methode_native`.
pub fn methodes_par_type() -> &'static BTreeMap<&'static str, &'static [&'static str]> {
    static T: OnceLock<BTreeMap<&'static str, &'static [&'static str]>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m: BTreeMap<&'static str, &'static [&'static str]> = BTreeMap::new();
        m.insert(
            "liste",
            &[
                "longueur", "ajouter", "inserer", "retirer", "contient", "position", "appliquer",
                "filtrer", "reduire", "chaque", "trouver", "tous", "au_moins_un", "trier",
                "inverser", "copier", "tranche", "somme", "minimum", "maximum", "joindre",
                "texte", "vers_json",
            ],
        );
        m.insert(
            "texte",
            &[
                "longueur", "contient", "position", "tranche", "majuscule", "minuscule", "nettoyer",
                "remplacer", "decouper", "commence_par", "termine_par", "code", "formater",
                "est_nombre", "est_entier", "remplir_gauche", "remplir_droite", "entier", "reel",
                "booleen", "depuis_json", "lire_fichier", "lire_lignes", "ecrire_fichier",
                "fichier_existe", "dossier_existe",
            ],
        );
        m.insert(
            "dico",
            &[
                "longueur", "contient", "cles", "valeurs", "obtenir", "fusionner", "copier",
                "vers_json",
            ],
        );
        m.insert(
            "entier",
            &[
                "texte", "reel", "absolu", "puissance", "caractere", "division_entiere", "date",
                "formater_date",
            ],
        );
        m.insert(
            "reel",
            &[
                "texte", "entier", "absolu", "racine", "puissance", "arrondir", "plancher",
                "plafond", "date", "formater_date",
            ],
        );
        m.insert("booleen", &["texte", "entier"]);
        m
    })
}

// ------------------------------------------------------------------- aides OS

/// `os.path.basename` : délègue à `std::path`, qui suit la sémantique de la
/// plateforme — `/` seul sur POSIX (où `\` est un caractère de nom de fichier,
/// comme en Python), `/` **et** `\` sur Windows (comme `os.path.basename` de
/// Python sous Windows). Les deux moteurs divergent donc jamais.
pub fn basename_os(chemin: &str) -> &str {
    std::path::Path::new(chemin)
        .file_name()
        .and_then(|nom| nom.to_str())
        .unwrap_or("")
}

/// `nom_module(chemin)` (modules.py) : nom du fichier sans extension, puis
/// `re.sub(r"\W", "_", base)`. `\w` Unicode ≈ `is_alphanumeric() || '_'`.
pub fn nom_module(chemin: &str) -> String {
    let brut = std::path::Path::new(chemin)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    brut
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
        .collect()
}

/// `repr()` Python d'une chaîne, pour les messages (« le champ 'nom' … »).
/// Les noms NCK sont des identifiants (guillemets/apostrophes impossibles) :
/// le cas courant est simplement `'nom'`. Les échappements couvrent les
/// caractères spéciaux (`\n`, `\r`, `\t`, `\\`, guillemets) et, comme
/// Python, les caractères **non imprimables** — `\x00`, `\x01`, `\x7f` —
/// que le gestionnaire de paquets peut recevoir d'un chemin hostile.
pub fn repr_py(s: &str) -> String {
    let guillemet = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut sortie = String::with_capacity(s.len() + 2);
    sortie.push(guillemet);
    for c in s.chars() {
        match c {
            '\\' => sortie.push_str("\\\\"),
            '\n' => sortie.push_str("\\n"),
            '\r' => sortie.push_str("\\r"),
            '\t' => sortie.push_str("\\t"),
            g if g == guillemet => {
                sortie.push('\\');
                sortie.push(g);
            }
            // `repr` échappe tout ce qui n'est pas imprimable : contrôles,
            // format, séparateurs de ligne, espaces insécables… (catégorie
            // Unicode « Other » ou « Separator »).
            c if non_imprimable(c) => sortie.push_str(&echappement_unicode(c)),
            _ => sortie.push(c),
        }
    }
    sortie.push(guillemet);
    sortie
}
/// Les caractères que `repr()` de Python échappe : catégories Unicode
/// `Cc`, `Cf`, `Cs`, `Co`, `Cn` et `Z*` — plus les deux caractères de l'espace
/// ASCII que `str.isprintable()` exclut déjà (0x20 est imprimable).
fn non_imprimable(c: char) -> bool {
    let code = c as u32;
    matches!(code, 0x00..=0x1F | 0x7F..=0x9F)
        // Espaces et format : insécable, trait d'union conditionnel, séparateurs
        // de ligne, marques de direction, sélecteurs de variante…
        || matches!(
            code,
            0x00A0
                | 0x00AD
                | 0x0600..=0x0605
                | 0x061C
                | 0x06DD
                | 0x070F
                | 0x1680
                | 0x180E
                | 0x2000..=0x200F
                | 0x2028..=0x202F
                | 0x205F..=0x2064
                | 0x2066..=0x2069
                | 0x3000
                | 0xFEFF
                | 0xFFF9..=0xFFFB
        )
        // Non-caractères et plans privés : Python les échappe aussi.
        || matches!(code, 0xFDD0..=0xFDEF)
        || (code & 0xFFFE) == 0xFFFE
        || matches!(code, 0xE000..=0xF8FF | 0xF0000..=0x10FFFF)
}

/// L'échappement de `repr` : `\x00` pour les contrôles, `\uXXXX` au-delà,
/// `\UXXXXXXXX` pour les caractères hors du plan multilingue de base.
fn echappement_unicode(c: char) -> String {
    let code = c as u32;
    if code <= 0xFF {
        format!("\\x{code:02x}")
    } else if code <= 0xFFFF {
        format!("\\u{code:04x}")
    } else {
        format!("\\U{code:08x}")
    }
}

// ============================================================ natifs : types

/// Type attendu d'un argument natif : un seul type, ou une liste
/// d'alternatives (Python : `Type | tuple[Type, ...]` dans `simple`).
#[derive(Clone, Debug)]
pub enum AttenduNatif {
    Un(Type),
    UnDes(Vec<Type>),
}

impl AttenduNatif {
    fn un(t: Type) -> AttenduNatif {
        AttenduNatif::Un(t)
    }
    fn un_des(types: Vec<Type>) -> AttenduNatif {
        AttenduNatif::UnDes(types)
    }
}

/// Corps de la vérification d'un natif : soit `simple(nom, params, retour)`
/// (déclaratif), soit une fonction dédiée (Python : `_v_*`).
pub enum VerifNatif {
    Simple {
        params: Vec<AttenduNatif>,
        retour: Type,
    },
    Custom(fn(&[Type], &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck>),
}

/// `Natif` (natifs.py) — **partie vérification uniquement** : le champ
/// d'exécution `fn` (runtime) appartient au paquet P3 (`natifs.rs`).
pub struct Natif {
    pub nom: &'static str,
    pub verifier: VerifNatif,
    /// `(index, types_precedents) -> Option<type attendu>` : typage contextuel
    /// des fonctions anonymes (`_attendu_element`, `_attendu_reduire`).
    /// **Incohérence Python conservée** : l'indice est 0-based dans
    /// `e_appel` (types sans le receiver) mais 1-based dans `e_methode_native`
    /// (types avec `t_obj` prependé) — les deux coïncident sur l'argument
    /// visé par les callbacks existants.
    pub attendu: Option<fn(usize, &[Type]) -> Option<Type>>,
}

impl Natif {
    fn nouveau(nom: &'static str, verifier: VerifNatif) -> Natif {
        Natif { nom, verifier, attendu: None }
    }

    fn custom(nom: &'static str, f: fn(&[Type], &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck>) -> Natif {
        Natif::nouveau(nom, VerifNatif::Custom(f))
    }

    fn simple(nom: &'static str, params: Vec<AttenduNatif>, retour: Type) -> Natif {
        Natif::nouveau(nom, VerifNatif::Simple { params, retour })
    }

    fn avec_attendu(
        mut self,
        f: fn(usize, &[Type]) -> Option<Type>,
    ) -> Natif {
        self.attendu = Some(f);
        self
    }

    /// `natif.verifier(types, erreur)` — `erreur` fabrique l'`ErreurType`
    /// **sans la lever** (Python : `lambda msg: self.erreur(msg, a)` ;
    /// c'est l'appelant qui lève).
    pub fn verifier(
        &self,
        types: &[Type],
        erreur: &dyn Fn(String) -> ErreurNck,
    ) -> Result<Type, ErreurNck> {
        match &self.verifier {
            VerifNatif::Simple { params, retour } => verifier_simple(self.nom, params, retour, types, erreur),
            VerifNatif::Custom(f) => f(types, erreur),
        }
    }
}

// ------------------------------------------------- aides (natifs.py privées)

/// `_arite(nom, types, mini, maxi, erreur)`.
fn arite(
    nom: &str,
    types: &[Type],
    mini: usize,
    maxi: Option<usize>,
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<(), ErreurNck> {
    let n = types.len();
    if n < mini || maxi.map(|m| n > m).unwrap_or(false) {
        let attendu = if maxi == Some(mini) {
            format!("{} argument(s)", mini)
        } else if maxi.is_none() {
            format!("au moins {} argument(s)", mini)
        } else {
            format!("entre {} et {} arguments", mini, maxi.unwrap())
        };
        return Err(erreur(format!("'{}' attend {}, mais {} fourni(s)", nom, attendu, n)));
    }
    Ok(())
}

/// `_exiger(nom, t, attendu, position, erreur)` — `QUELCONQUE` passe toujours ;
/// sinon au moins une alternative doit être compatible.
fn exiger(
    nom: &str,
    t: &Type,
    attendu: &AttenduNatif,
    position: usize,
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<(), ErreurNck> {
    let attendus: &[Type] = match attendu {
        AttenduNatif::Un(t) => std::slice::from_ref(t),
        AttenduNatif::UnDes(v) => v.as_slice(),
    };
    if t == quelconque() || attendus.iter().any(|a| compatible(t, a)) {
        return Ok(());
    }
    let noms = attendus
        .iter()
        .map(|a| a.to_string())
        .collect::<Vec<_>>()
        .join(" ou ");
    Err(erreur(format!(
        "argument {} de '{}' : {} attendu, mais {} fourni",
        position, nom, noms, t
    )))
}

/// `_exiger_liste(nom, t, position, erreur)`.
fn exiger_liste(
    nom: &str,
    t: &Type,
    position: usize,
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<(), ErreurNck> {
    if t != quelconque() && !est_liste(t) {
        return Err(erreur(format!(
            "argument {} de '{}' : liste attendue, mais {} fournie",
            position, nom, t
        )));
    }
    Ok(())
}

/// Le `verifier` produit par `simple(nom, params, retour)`.
fn verifier_simple(
    nom: &str,
    params: &[AttenduNatif],
    retour: &Type,
    types: &[Type],
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<Type, ErreurNck> {
    arite(nom, types, params.len(), Some(params.len()), erreur)?;
    for (i, (t, p)) in types.iter().zip(params.iter()).enumerate() {
        exiger(nom, t, p, i + 1, erreur)?;
    }
    Ok(retour.clone())
}

// ------------------------------------------------- vérificateurs personnalisés

/// `_v_ecrire` — pas de vérification d'arité (Python : retourne RIEN seul).
fn v_ecrire(_types: &[Type], _erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    Ok(rien().clone())
}

/// `_v_lire`.
fn v_lire(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("lire", types, 0, Some(1), erreur)?;
    if let Some(t) = types.first() {
        exiger("lire", t, &AttenduNatif::un(texte().clone()), 1, erreur)?;
    }
    Ok(texte().clone())
}

/// `_v_est_un`.
fn v_est_un(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("est_un", types, 2, Some(2), erreur)?;
    if types[1] != *quelconque() && types[1].nom() != "classe" {
        return Err(erreur(format!(
            "argument 2 de 'est_un' : une classe attendue (ex : est_un(x, Personne)), mais {} fourni",
            types[1]
        )));
    }
    Ok(booleen().clone())
}

/// `_v_longueur`.
fn v_longueur(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("longueur", types, 1, Some(1), erreur)?;
    let t = &types[0];
    if t != quelconque() && t != texte() && !est_liste(t) && !est_dico(t) {
        return Err(erreur(format!(
            "'longueur' attend une liste, un dico ou un texte, mais {} fourni",
            t
        )));
    }
    Ok(entier().clone())
}

/// `_v_intervalle`.
fn v_intervalle(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("intervalle", types, 1, Some(3), erreur)?;
    for (i, t) in types.iter().enumerate() {
        exiger("intervalle", t, &AttenduNatif::un(entier().clone()), i + 1, erreur)?;
    }
    Ok(liste_de(entier()))
}

/// `_v_ajouter`.
fn v_ajouter(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("ajouter", types, 2, Some(2), erreur)?;
    exiger_liste("ajouter", &types[0], 1, erreur)?;
    if est_liste(&types[0]) {
        let elem = element_de(&types[0]);
        if !compatible(&types[1], &elem) {
            return Err(erreur(format!(
                "impossible d'ajouter un {} dans une {}",
                types[1], types[0]
            )));
        }
    }
    Ok(rien().clone())
}

/// `_v_retirer`.
fn v_retirer(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("retirer", types, 1, Some(2), erreur)?;
    if est_dico(&types[0]) {
        arite("retirer", types, 2, Some(2), erreur)?;
        exiger("retirer", &types[1], &AttenduNatif::un(cle_de(&types[0])), 2, erreur)?;
        return Ok(valeur_de(&types[0]));
    }
    exiger_liste("retirer", &types[0], 1, erreur)?;
    if types.len() == 2 {
        exiger("retirer", &types[1], &AttenduNatif::un(entier().clone()), 2, erreur)?;
    }
    Ok(element_de(&types[0]))
}

/// `_v_inserer`.
fn v_inserer(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("inserer", types, 3, Some(3), erreur)?;
    exiger_liste("inserer", &types[0], 1, erreur)?;
    exiger("inserer", &types[1], &AttenduNatif::un(entier().clone()), 2, erreur)?;
    if est_liste(&types[0]) && !compatible(&types[2], &element_de(&types[0])) {
        return Err(erreur(format!(
            "impossible d'insérer un {} dans une {}",
            types[2], types[0]
        )));
    }
    Ok(rien().clone())
}

/// `_v_contient`.
fn v_contient(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("contient", types, 2, Some(2), erreur)?;
    let t = &types[0];
    if t == texte() {
        exiger("contient", &types[1], &AttenduNatif::un(texte().clone()), 2, erreur)?;
    } else if est_dico(t) {
        exiger("contient", &types[1], &AttenduNatif::un(cle_de(t)), 2, erreur)?;
    } else if t != quelconque() && !est_liste(t) {
        return Err(erreur(format!(
            "'contient' attend une liste, un dico ou un texte, mais {} fourni",
            t
        )));
    }
    Ok(booleen().clone())
}

/// `_v_dico1(nom, resultat)` — `cles` / `valeurs`.
fn v_dico1(
    nom: &'static str,
    accessor: fn(&Type) -> Type,
    types: &[Type],
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<Type, ErreurNck> {
    arite(nom, types, 1, Some(1), erreur)?;
    let t = &types[0];
    if t != quelconque() && !est_dico(t) {
        return Err(erreur(format!("'{}' attend un dico, mais {} fourni", nom, t)));
    }
    Ok(liste_de(&accessor(t)))
}

fn cle_simpl(t: &Type) -> Type {
    cle_de(t)
}
fn valeur_simpl(t: &Type) -> Type {
    valeur_de(t)
}

fn v_cles(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_dico1("cles", cle_simpl, types, erreur)
}

fn v_valeurs(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_dico1("valeurs", valeur_simpl, types, erreur)
}

/// `_v_obtenir`.
fn v_obtenir(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("obtenir", types, 2, Some(3), erreur)?;
    let t = &types[0];
    if t != quelconque() && !est_dico(t) {
        return Err(erreur(format!("'obtenir' attend un dico, mais {} fourni", t)));
    }
    exiger("obtenir", &types[1], &AttenduNatif::un(cle_de(t)), 2, erreur)?;
    if types.len() == 3 {
        let attendu = valeur_de(t);
        if !compatible(&types[2], &attendu) {
            return Err(erreur(format!(
                "argument 3 de 'obtenir' : {} attendu, mais {} fourni",
                attendu, types[2]
            )));
        }
        return Ok(attendu);
    }
    Ok(optionnel_de(&valeur_de(t))) // nul si la clé est absente
}

/// `_v_fusionner`.
fn v_fusionner(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("fusionner", types, 2, Some(2), erreur)?;
    for (i, t) in types.iter().enumerate() {
        if t != quelconque() && !est_dico(t) {
            return Err(erreur(format!(
                "argument {} de 'fusionner' : dico attendu, mais {} fourni",
                i + 1,
                t
            )));
        }
    }
    if est_dico(&types[0]) && est_dico(&types[1]) {
        Ok(unifier(&types[0], &types[1]))
    } else {
        Ok(quelconque().clone())
    }
}

/// `_v_position`.
fn v_position(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("position", types, 2, Some(2), erreur)?;
    let t = &types[0];
    if t == texte() {
        exiger("position", &types[1], &AttenduNatif::un(texte().clone()), 2, erreur)?;
    } else if t != quelconque() && !est_liste(t) {
        return Err(erreur(format!(
            "'position' attend une liste ou un texte, mais {} fourni",
            t
        )));
    }
    Ok(entier().clone())
}

/// `_v_liste_meme(types, erreur, nom, dico_ok=False)` — `trier`/`inverser`/`copier`.
fn v_liste_meme(
    nom: &'static str,
    dico_ok: bool,
    types: &[Type],
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<Type, ErreurNck> {
    arite(nom, types, 1, Some(1), erreur)?;
    if dico_ok && est_dico(&types[0]) {
        return Ok(types[0].clone());
    }
    exiger_liste(nom, &types[0], 1, erreur)?;
    if est_liste(&types[0]) {
        Ok(types[0].clone())
    } else {
        Ok(liste_de(quelconque()))
    }
}

fn v_trier(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_liste_meme("trier", false, types, erreur)
}
fn v_inverser(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_liste_meme("inverser", false, types, erreur)
}
fn v_copier(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_liste_meme("copier", true, types, erreur)
}

/// `_v_ordre_sup(nom, types, erreur, retour_bool)` — fonctions d'ordre
/// supérieur sur les listes ; retourne `(elem, retour)`.
fn v_ordre_sup(
    nom: &str,
    types: &[Type],
    erreur: &dyn Fn(String) -> ErreurNck,
    retour_bool: bool,
) -> Result<(Type, Type), ErreurNck> {
    arite(nom, types, 2, Some(2), erreur)?;
    exiger_liste(nom, &types[0], 1, erreur)?;
    let elem = if est_liste(&types[0]) {
        element_de(&types[0])
    } else {
        quelconque().clone()
    };
    let tf = &types[1];
    if tf == quelconque() {
        return Ok((elem, quelconque().clone()));
    }
    let cf = match tf.comme_fonction() {
        Some(cf) => cf.clone(),
        None => {
            return Err(erreur(format!(
                "argument 2 de '{}' : une fonction attendue, mais {} fourni",
                nom, tf
            )))
        }
    };
    if cf.minimum() > 1 || cf.maximum().map(|m| m < 1).unwrap_or(false) {
        return Err(erreur(format!(
            "argument 2 de '{}' : la fonction doit accepter 1 paramètre (un élément), mais : {}",
            nom, tf
        )));
    }
    let fixes = cf.fixes();
    if !fixes.is_empty() && !compatible(&elem, &fixes[0]) {
        return Err(erreur(format!(
            "argument 2 de '{}' : la fonction attend un {}, mais les éléments sont des {}",
            nom, fixes[0], elem
        )));
    }
    if retour_bool && *cf.retour != *booleen() && *cf.retour != *quelconque() {
        return Err(erreur(format!(
            "argument 2 de '{}' : la fonction doit retourner un booleen, mais retourne un {}",
            nom, cf.retour
        )));
    }
    Ok((elem, (*cf.retour).clone()))
}

/// `_v_appliquer`.
fn v_appliquer(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    let (_, retour) = v_ordre_sup("appliquer", types, erreur, false)?;
    if retour == *rien() {
        return Err(erreur(
            "argument 2 de 'appliquer' : la fonction doit retourner une valeur (utilisez 'chaque' pour un simple parcours)"
                .to_string(),
        ));
    }
    Ok(liste_de(&retour))
}

/// `filtrer` (lambda Python).
fn v_filtrer(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    let (elem, _) = v_ordre_sup("filtrer", types, erreur, true)?;
    Ok(liste_de(&elem))
}

/// `chaque` (lambda Python).
fn v_chaque(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_ordre_sup("chaque", types, erreur, false)?;
    Ok(rien().clone())
}

/// `trouver` (lambda Python).
fn v_trouver(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    let (elem, _) = v_ordre_sup("trouver", types, erreur, true)?;
    Ok(optionnel_de(&elem))
}

/// `tous` (lambda Python).
fn v_tous(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_ordre_sup("tous", types, erreur, true)?;
    Ok(booleen().clone())
}

/// `au_moins_un` (lambda Python).
fn v_au_moins_un(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_ordre_sup("au_moins_un", types, erreur, true)?;
    Ok(booleen().clone())
}

/// `_v_reduire`.
fn v_reduire(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("reduire", types, 3, Some(3), erreur)?;
    exiger_liste("reduire", &types[0], 1, erreur)?;
    let elem = if est_liste(&types[0]) {
        element_de(&types[0])
    } else {
        quelconque().clone()
    };
    let tf = &types[1];
    let init = &types[2];
    if tf == quelconque() {
        return Ok(init.clone());
    }
    let cf = match tf.comme_fonction() {
        Some(cf) if cf.fixes().len() == 2 => cf.clone(),
        _ => {
            return Err(erreur(format!(
                "argument 2 de 'reduire' : une fonction (accumulateur, element) attendue, mais {} fourni",
                tf
            )))
        }
    };
    let fixes = cf.fixes();
    if !compatible(&elem, &fixes[1]) {
        return Err(erreur(format!(
            "argument 2 de 'reduire' : le 2e paramètre de la fonction doit accepter un {}",
            elem
        )));
    }
    if !compatible(init, &fixes[0]) || !compatible(&cf.retour, &fixes[0]) {
        return Err(erreur(format!(
            "'reduire' : la valeur initiale ({}), le 1er paramètre ({}) et le retour ({}) de la fonction doivent avoir le même type",
            init, fixes[0], cf.retour
        )));
    }
    Ok((*cf.retour).clone())
}

/// `_v_tranche`.
fn v_tranche(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("tranche", types, 2, Some(3), erreur)?;
    let t = &types[0];
    if t != quelconque() && t != texte() && !est_liste(t) {
        return Err(erreur(format!(
            "'tranche' attend une liste ou un texte, mais {} fourni",
            t
        )));
    }
    for (i, a) in types.iter().enumerate().skip(1) {
        exiger("tranche", a, &AttenduNatif::un(entier().clone()), i + 1, erreur)?;
    }
    Ok(t.clone())
}

/// `_v_somme`.
fn v_somme(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("somme", types, 1, Some(1), erreur)?;
    exiger_liste("somme", &types[0], 1, erreur)?;
    let e = element_de(&types[0]);
    if e != *quelconque() && !est_numerique(&e) {
        return Err(erreur(format!(
            "'somme' attend une liste de nombres, mais {} fournie",
            types[0]
        )));
    }
    if est_numerique(&e) {
        Ok(e)
    } else {
        Ok(quelconque().clone())
    }
}

/// `_v_minmax(nom)` — `minimum` / `maximum`.
fn v_minmax(
    nom: &'static str,
    types: &[Type],
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<Type, ErreurNck> {
    arite(nom, types, 1, None, erreur)?;
    if types.len() == 1 {
        exiger_liste(nom, &types[0], 1, erreur)?;
        return Ok(element_de(&types[0]));
    }
    let mut t = types[0].clone();
    for (i, a) in types.iter().enumerate() {
        exiger(
            nom,
            a,
            &AttenduNatif::un_des(vec![entier().clone(), reel().clone(), texte().clone()]),
            i + 1,
            erreur,
        )?;
        t = unifier(&t, a);
    }
    Ok(t)
}

fn v_minimum(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_minmax("minimum", types, erreur)
}
fn v_maximum(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_minmax("maximum", types, erreur)
}

/// `_v_decouper`.
fn v_decouper(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("decouper", types, 1, Some(2), erreur)?;
    exiger("decouper", &types[0], &AttenduNatif::un(texte().clone()), 1, erreur)?;
    if types.len() == 2 {
        exiger("decouper", &types[1], &AttenduNatif::un(texte().clone()), 2, erreur)?;
    }
    Ok(liste_de(texte()))
}

/// `_v_joindre`.
fn v_joindre(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("joindre", types, 1, Some(2), erreur)?;
    exiger_liste("joindre", &types[0], 1, erreur)?;
    if types.len() == 2 {
        exiger("joindre", &types[1], &AttenduNatif::un(texte().clone()), 2, erreur)?;
    }
    Ok(texte().clone())
}

/// `_v_num1(nom, retour=None)` — `absolu`, `racine`, `plancher`, `plafond`.
fn v_num1(
    nom: &'static str,
    retour: Option<Type>,
    types: &[Type],
    erreur: &dyn Fn(String) -> ErreurNck,
) -> Result<Type, ErreurNck> {
    arite(nom, types, 1, Some(1), erreur)?;
    exiger(nom, &types[0], &AttenduNatif::un(reel().clone()), 1, erreur)?;
    if let Some(r) = retour {
        return Ok(r);
    }
    if types[0] == *entier() || types[0] == *reel() {
        Ok(types[0].clone())
    } else {
        Ok(reel().clone())
    }
}

fn v_absolu(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_num1("absolu", None, types, erreur)
}
fn v_racine(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_num1("racine", Some(reel().clone()), types, erreur)
}
fn v_plancher(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_num1("plancher", Some(entier().clone()), types, erreur)
}
fn v_plafond(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    v_num1("plafond", Some(entier().clone()), types, erreur)
}

/// `_v_puissance`.
fn v_puissance(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("puissance", types, 2, Some(2), erreur)?;
    exiger("puissance", &types[0], &AttenduNatif::un(reel().clone()), 1, erreur)?;
    exiger("puissance", &types[1], &AttenduNatif::un(reel().clone()), 2, erreur)?;
    if types[0] == *entier() && types[1] == *entier() {
        Ok(entier().clone())
    } else {
        Ok(reel().clone())
    }
}

/// `_v_arrondir`.
fn v_arrondir(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("arrondir", types, 1, Some(2), erreur)?;
    exiger("arrondir", &types[0], &AttenduNatif::un(reel().clone()), 1, erreur)?;
    if types.len() == 2 {
        exiger("arrondir", &types[1], &AttenduNatif::un(entier().clone()), 2, erreur)?;
        return Ok(reel().clone());
    }
    Ok(entier().clone())
}

/// `_v_div_entiere`.
fn v_division_entiere(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("division_entiere", types, 2, Some(2), erreur)?;
    exiger("division_entiere", &types[0], &AttenduNatif::un(entier().clone()), 1, erreur)?;
    exiger("division_entiere", &types[1], &AttenduNatif::un(entier().clone()), 2, erreur)?;
    Ok(entier().clone())
}

/// `_v_aleatoire`.
fn v_aleatoire(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("aleatoire", types, 0, Some(2), erreur)?;
    for (i, t) in types.iter().enumerate() {
        exiger("aleatoire", t, &AttenduNatif::un(entier().clone()), i + 1, erreur)?;
    }
    if types.is_empty() {
        Ok(reel().clone())
    } else {
        Ok(entier().clone())
    }
}

/// `quitter` (lambda Python).
fn v_quitter(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("quitter", types, 0, Some(1), erreur)?;
    Ok(rien().clone())
}

/// `verifier` (lambda Python).
fn v_verifier_natif(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("verifier", types, 1, Some(2), erreur)?;
    Ok(rien().clone())
}

/// `_v_lister_dossier`.
fn v_lister_dossier(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("lister_dossier", types, 0, Some(1), erreur)?;
    if let Some(t) = types.first() {
        exiger("lister_dossier", t, &AttenduNatif::un(texte().clone()), 1, erreur)?;
    }
    Ok(liste_de(texte()))
}

/// `joindre_chemin` (lambda Python).
fn v_joindre_chemin(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("joindre_chemin", types, 1, None, erreur)?;
    for (i, t) in types.iter().enumerate() {
        exiger("joindre_chemin", t, &AttenduNatif::un(texte().clone()), i + 1, erreur)?;
    }
    Ok(texte().clone())
}

/// `_v_vers_json`.
fn v_vers_json(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("vers_json", types, 1, Some(2), erreur)?;
    if types.len() == 2 {
        exiger("vers_json", &types[1], &AttenduNatif::un(booleen().clone()), 2, erreur)?;
    }
    Ok(texte().clone())
}

/// `_v_date`.
fn v_date(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("date", types, 0, Some(1), erreur)?;
    if let Some(t) = types.first() {
        exiger("date", t, &AttenduNatif::un(reel().clone()), 1, erreur)?;
    }
    Ok(dico_de(texte(), entier()))
}

/// `_v_formater_date`.
fn v_formater_date(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("formater_date", types, 0, Some(2), erreur)?;
    if !types.is_empty() {
        exiger("formater_date", &types[0], &AttenduNatif::un(texte().clone()), 1, erreur)?;
    }
    if types.len() == 2 {
        exiger("formater_date", &types[1], &AttenduNatif::un(reel().clone()), 2, erreur)?;
    }
    Ok(texte().clone())
}

/// `creer_date` (lambda Python).
fn v_creer_date(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("creer_date", types, 3, Some(6), erreur)?;
    for (i, t) in types.iter().enumerate() {
        exiger("creer_date", t, &AttenduNatif::un(entier().clone()), i + 1, erreur)?;
    }
    Ok(reel().clone())
}

/// `_v_variable_env`.
fn v_variable_env(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("variable_env", types, 1, Some(2), erreur)?;
    for (i, t) in types.iter().enumerate() {
        exiger("variable_env", t, &AttenduNatif::un(texte().clone()), i + 1, erreur)?;
    }
    Ok(texte().clone())
}

/// `_v_formater`.
fn v_formater(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("formater", types, 1, None, erreur)?;
    exiger("formater", &types[0], &AttenduNatif::un(texte().clone()), 1, erreur)?;
    Ok(texte().clone())
}

/// `_attendu_element(index, types)` — pour `f(liste, fonction)` : la fonction
/// attendue reçoit un élément de la liste.
fn attendu_element(index: usize, types: &[Type]) -> Option<Type> {
    if index == 1 {
        if !types.is_empty() && est_liste(&types[0]) {
            return Some(Type::fonction(vec![element_de(&types[0])], quelconque().clone(), -1, false));
        }
        return Some(Type::fonction(vec![quelconque().clone()], quelconque().clone().clone(), -1, false));
    }
    None
}

/// `_attendu_reduire(index, types)`.
fn attendu_reduire(index: usize, types: &[Type]) -> Option<Type> {
    if index == 1 && !types.is_empty() {
        let elem = if est_liste(&types[0]) {
            element_de(&types[0])
        } else {
            quelconque().clone()
        };
        return Some(Type::fonction(vec![quelconque().clone(), elem], quelconque().clone(), -1, false));
    }
    None
}
/// `base_executer(identifiant, sql, parametres = [])` et
/// `base_lire(identifiant, sql, parametres = [])` : le troisième argument est
/// **optionnel** (le module NCK le fournit toujours, mais un programme peut
/// omettre la liste quand il n'y a aucun paramètre à lier).
fn v_base_executer(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("base_executer", types, 2, Some(3), erreur)?;
    exiger("base_executer", &types[0], &AttenduNatif::un(entier().clone()), 1, erreur)?;
    exiger("base_executer", &types[1], &AttenduNatif::un(texte().clone()), 2, erreur)?;
    if let Some(t) = types.get(2) {
        exiger(
            "base_executer",
            t,
            &AttenduNatif::un(liste_de(quelconque())),
            3,
            erreur,
        )?;
    }
    Ok(entier().clone())
}

fn v_base_lire(types: &[Type], erreur: &dyn Fn(String) -> ErreurNck) -> Result<Type, ErreurNck> {
    arite("base_lire", types, 2, Some(3), erreur)?;
    exiger("base_lire", &types[0], &AttenduNatif::un(entier().clone()), 1, erreur)?;
    exiger("base_lire", &types[1], &AttenduNatif::un(texte().clone()), 2, erreur)?;
    if let Some(t) = types.get(2) {
        exiger(
            "base_lire",
            t,
            &AttenduNatif::un(liste_de(quelconque())),
            3,
            erreur,
        )?;
    }
    Ok(liste_de(&dico_de(texte(), quelconque())))
}


/// `NATIFS` (natifs.py) — table complète des 80 natives, **vérification
/// uniquement**. Ordre d'insertion Python conservé par clé (BTreeMap :
/// l'ordre n'est observable nulle part — tout ce qui est itéré est trié).
pub fn natifs() -> &'static BTreeMap<&'static str, Natif> {
    static T: OnceLock<BTreeMap<&'static str, Natif>> = OnceLock::new();
    T.get_or_init(|| {
        let a = AttenduNatif::un;
        let mut m: BTreeMap<&'static str, Natif> = BTreeMap::new();
        // entrées / sorties
        m.insert("ecrire", Natif::custom("ecrire", v_ecrire));
        m.insert("lire", Natif::custom("lire", v_lire));
        // conversions
        m.insert("texte", Natif::simple("texte", vec![a(quelconque().clone())], texte().clone()));
        m.insert("entier", Natif::simple("entier", vec![a(quelconque().clone())], entier().clone()));
        m.insert("reel", Natif::simple("reel", vec![a(quelconque().clone())], reel().clone()));
        m.insert("booleen", Natif::simple("booleen", vec![a(quelconque().clone())], booleen().clone()));
        m.insert("type_de", Natif::simple("type_de", vec![a(quelconque().clone())], texte().clone()));
        m.insert("est_un", Natif::custom("est_un", v_est_un));
        // listes et textes
        m.insert("longueur", Natif::custom("longueur", v_longueur));
        m.insert("intervalle", Natif::custom("intervalle", v_intervalle));
        m.insert("ajouter", Natif::custom("ajouter", v_ajouter));
        m.insert("retirer", Natif::custom("retirer", v_retirer));
        m.insert("inserer", Natif::custom("inserer", v_inserer));
        m.insert("contient", Natif::custom("contient", v_contient));
        // dictionnaires
        m.insert("cles", Natif::custom("cles", v_cles));
        m.insert("valeurs", Natif::custom("valeurs", v_valeurs));
        m.insert("obtenir", Natif::custom("obtenir", v_obtenir));
        m.insert("fusionner", Natif::custom("fusionner", v_fusionner));
        m.insert("position", Natif::custom("position", v_position));
        // fonctions d'ordre supérieur
        m.insert(
            "appliquer",
            Natif::custom("appliquer", v_appliquer).avec_attendu(attendu_element),
        );
        m.insert(
            "filtrer",
            Natif::custom("filtrer", v_filtrer).avec_attendu(attendu_element),
        );
        m.insert(
            "chaque",
            Natif::custom("chaque", v_chaque).avec_attendu(attendu_element),
        );
        m.insert(
            "trouver",
            Natif::custom("trouver", v_trouver).avec_attendu(attendu_element),
        );
        m.insert("tous", Natif::custom("tous", v_tous).avec_attendu(attendu_element));
        m.insert(
            "au_moins_un",
            Natif::custom("au_moins_un", v_au_moins_un).avec_attendu(attendu_element),
        );
        m.insert(
            "reduire",
            Natif::custom("reduire", v_reduire).avec_attendu(attendu_reduire),
        );
        m.insert("trier", Natif::custom("trier", v_trier));
        m.insert("inverser", Natif::custom("inverser", v_inverser));
        m.insert("copier", Natif::custom("copier", v_copier));
        m.insert("tranche", Natif::custom("tranche", v_tranche));
        m.insert("somme", Natif::custom("somme", v_somme));
        m.insert("minimum", Natif::custom("minimum", v_minimum));
        m.insert("maximum", Natif::custom("maximum", v_maximum));
        // textes
        m.insert("majuscule", Natif::simple("majuscule", vec![a(texte().clone())], texte().clone()));
        m.insert("minuscule", Natif::simple("minuscule", vec![a(texte().clone())], texte().clone()));
        m.insert("nettoyer", Natif::simple("nettoyer", vec![a(texte().clone())], texte().clone()));
        m.insert(
            "remplacer",
            Natif::simple("remplacer", vec![a(texte().clone()), a(texte().clone()), a(texte().clone())], texte().clone()),
        );
        m.insert("decouper", Natif::custom("decouper", v_decouper));
        m.insert("joindre", Natif::custom("joindre", v_joindre));
        m.insert("commence_par", Natif::simple("commence_par", vec![a(texte().clone()), a(texte().clone())], booleen().clone()));
        m.insert("termine_par", Natif::simple("termine_par", vec![a(texte().clone()), a(texte().clone())], booleen().clone()));
        m.insert("caractere", Natif::simple("caractere", vec![a(entier().clone())], texte().clone()));
        m.insert("code", Natif::simple("code", vec![a(texte().clone())], entier().clone()));
        // mathématiques
        m.insert("absolu", Natif::custom("absolu", v_absolu));
        m.insert("racine", Natif::custom("racine", v_racine));
        m.insert("puissance", Natif::custom("puissance", v_puissance));
        m.insert("arrondir", Natif::custom("arrondir", v_arrondir));
        m.insert("plancher", Natif::custom("plancher", v_plancher));
        m.insert("plafond", Natif::custom("plafond", v_plafond));
        m.insert("division_entiere", Natif::custom("division_entiere", v_division_entiere));
        m.insert("aleatoire", Natif::custom("aleatoire", v_aleatoire));
        m.insert("horloge", Natif::simple("horloge", vec![], reel().clone()));
        m.insert("attendre", Natif::simple("attendre", vec![a(reel().clone())], rien().clone()));
        m.insert("quitter", Natif::custom("quitter", v_quitter));
        m.insert("verifier", Natif::custom("verifier", v_verifier_natif));
        // fichiers
        m.insert("lire_fichier", Natif::simple("lire_fichier", vec![a(texte().clone())], texte().clone()));
        m.insert("lire_lignes", Natif::simple("lire_lignes", vec![a(texte().clone())], liste_de(texte())));
        m.insert("ecrire_fichier", Natif::simple("ecrire_fichier", vec![a(texte().clone()), a(texte().clone())], rien().clone()));
        m.insert("ajouter_fichier", Natif::simple("ajouter_fichier", vec![a(texte().clone()), a(texte().clone())], rien().clone()));
        m.insert("fichier_existe", Natif::simple("fichier_existe", vec![a(texte().clone())], booleen().clone()));
        m.insert("dossier_existe", Natif::simple("dossier_existe", vec![a(texte().clone())], booleen().clone()));
        m.insert("supprimer_fichier", Natif::simple("supprimer_fichier", vec![a(texte().clone())], rien().clone()));
        m.insert("creer_dossier", Natif::simple("creer_dossier", vec![a(texte().clone())], rien().clone()));
        m.insert("lister_dossier", Natif::custom("lister_dossier", v_lister_dossier));
        m.insert("joindre_chemin", Natif::custom("joindre_chemin", v_joindre_chemin));
        // JSON
        m.insert("vers_json", Natif::custom("vers_json", v_vers_json));
        // -- base de données (natives ajoutées après le portage Python) ------
        m.insert(
            "base_ouvrir",
            Natif::simple("base_ouvrir", vec![a(texte().clone())], entier().clone()),
        );
        m.insert(
            "base_fermer",
            Natif::simple("base_fermer", vec![a(entier().clone())], rien().clone()),
        );
        m.insert("base_executer", Natif::custom("base_executer", v_base_executer));
        m.insert("base_lire", Natif::custom("base_lire", v_base_lire));
        m.insert(
            "base_derniere_erreur",
            Natif::simple("base_derniere_erreur", vec![], texte().clone()),
        );
        m.insert(
            "base_dernier_identifiant",
            Natif::simple("base_dernier_identifiant", vec![a(entier().clone())], entier().clone()),
        );
        m.insert(
            "base_version",
            Natif::simple("base_version", vec![], texte().clone()),
        );
        m.insert("depuis_json", Natif::simple("depuis_json", vec![a(texte().clone())], quelconque().clone()));
        // date et heure
        m.insert("maintenant", Natif::simple("maintenant", vec![], reel().clone()));
        m.insert("date", Natif::custom("date", v_date));
        m.insert("formater_date", Natif::custom("formater_date", v_formater_date));
        m.insert("creer_date", Natif::custom("creer_date", v_creer_date));
        // système
        m.insert("arguments", Natif::simple("arguments", vec![], liste_de(texte())));
        m.insert("variable_env", Natif::custom("variable_env", v_variable_env));
        m.insert("dossier_courant", Natif::simple("dossier_courant", vec![], texte().clone()));
        m.insert("ecrire_erreur", Natif::custom("ecrire_erreur", v_ecrire));
        // texte (suite)
        m.insert("formater", Natif::custom("formater", v_formater));
        m.insert("est_nombre", Natif::simple("est_nombre", vec![a(texte().clone())], booleen().clone()));
        m.insert("est_entier", Natif::simple("est_entier", vec![a(texte().clone())], booleen().clone()));
        m.insert("remplir_gauche", Natif::simple("remplir_gauche", vec![a(texte().clone()), a(entier().clone()), a(texte().clone())], texte().clone()));
        m.insert("remplir_droite", Natif::simple("remplir_droite", vec![a(texte().clone()), a(entier().clone()), a(texte().clone())], texte().clone()));
        m
    })
}

/// Noms des natives (miroir de `for nom in NATIFS` de `Verificateur.__init__`).
/// Les natifs, **dans l'ordre de `nck/natifs.py`** : l'éditeur liste les
/// complétions générales dans cet ordre (le `BTreeMap` de [`natifs`] trie).
pub fn noms_natifs() -> Vec<&'static str> {
    vec![
    "ecrire", "lire", "texte", "entier", "reel", "booleen", "type_de", "est_un", "longueur",
    "intervalle", "ajouter", "retirer", "inserer", "contient", "cles", "valeurs", "obtenir",
    "fusionner", "position", "appliquer", "filtrer", "chaque", "trouver", "tous",
    "au_moins_un", "reduire", "trier", "inverser", "copier", "tranche", "somme", "minimum",
    "maximum", "majuscule", "minuscule", "nettoyer", "remplacer", "decouper", "joindre",
    "commence_par", "termine_par", "caractere", "code", "absolu", "racine", "puissance",
    "arrondir", "plancher", "plafond", "division_entiere", "aleatoire", "horloge", "attendre",
    "quitter", "verifier", "lire_fichier", "lire_lignes", "ecrire_fichier", "ajouter_fichier",
    "fichier_existe", "dossier_existe", "supprimer_fichier", "creer_dossier", "lister_dossier",
    "joindre_chemin", "vers_json", "depuis_json", "maintenant", "date", "formater_date",
    "creer_date", "arguments", "variable_env", "dossier_courant", "ecrire_erreur", "formater",
    "est_nombre", "est_entier", "remplir_gauche", "remplir_droite",
    ]
}

// ========================================================== modules : crochets

/// `Module` (modules.py) — champs utiles à la vérification ; `env`/`execute`
/// (interpréteur, P3) sont ajoutés par P3 si besoin.
#[derive(Clone)]
pub struct ModuleCharge {
    pub chemin: String,
    pub nom: String,
    pub source: Option<String>,
    pub programme: Option<Programme>,
    pub exports: BTreeMap<String, Symbole>,
    pub natif: Option<String>,
    pub verifie: bool,
    /// **P3** : annotations posées par le sous-vérificateur du module
    /// (Python : les attributs `noeud.type` etc. vivent sur les nœuds de
    /// `m.programme`, partagés avec l'interpréteur). L'interpréteur les relit
    /// pour exécuter le module déjà vérifié sans le revérifier.
    pub annotations: Option<Annotations>,
}

impl ModuleCharge {
    /// `Module(chemin)` — `nom = nom_module(chemin)`.
    pub fn nouveau(chemin: String) -> ModuleCharge {
        let nom = nom_module(&chemin);
        ModuleCharge {
            chemin,
            nom,
            source: None,
            programme: None,
            exports: BTreeMap::new(),
            natif: None,
            verifie: false,
            annotations: None,
        }
    }
}

/// Crochet de résolution des `importer` (miroir de `Chargeur.resoudre`,
/// modules.py — portage complet : paquet P5).
///
/// Le Python lève `ErreurType(message, noeud.ligne, noeud.colonne,
/// depuis_fichier)` ; les messages exacts (« module introuvable : … »,
/// « paquet introuvable : … », « un module doit être un fichier .nck ou un nom
/// de paquet … », « impossible de lire le module … ») appartiennent à P5.
pub trait ResolveurModules {
    fn resoudre(
        &mut self,
        chemin: &str,
        depuis_fichier: &str,
        ligne: usize,
        colonne: usize,
    ) -> Result<ModuleCharge, ErreurNck>;
}

/// Crochet de parsing des modules importés (miroir de
/// `Chargeur.charger_programme` → `parseur.parser` — paquet P1).
pub trait ParseurNck {
    fn parser(&self, source: &str, fichier: &str) -> Result<Programme, ErreurNck>;
}

/// Adaptateur : le parseur P1 est une fonction libre `parser(source, fichier)`.
pub struct ParseurFonction(pub fn(&str, &str) -> Result<Programme, ErreurNck>);

impl ParseurNck for ParseurFonction {
    fn parser(&self, source: &str, fichier: &str) -> Result<Programme, ErreurNck> {
        (self.0)(source, fichier)
    }
}

/// Une exportation du module natif `gui` (gui.py `EXPORTS` — paquet P7).
#[derive(Clone)]
pub struct ExportGui {
    pub type_: Type,
    pub signature: String,
}

// ================================================================== symboles

/// `Symbole` (verificateur.py) — entrée de portée.
#[derive(Clone, Debug)]
pub struct Symbole {
    pub type_: Type,
    pub constante: bool,
    pub initialisee: bool,
    /// variable, constante, fonction, classe, module, parametre, natif,
    /// statut, soi, parent, champ, méthode, énumération…
    pub genre: String,
    /// Texte affiché au survol (signature…).
    pub description: String,
    /// `(ligne, colonne)` de la déclaration.
    pub position: (usize, usize),
    pub fichier: String,
    /// Type d'origine quand le symbole a été affiné (`T?` → `T`, règle E3).
    pub type_declare: Option<Type>,
}

impl Symbole {
    /// `Symbole(type_)` — défauts Python : `constante=False`,
    /// `initialisee=True`, `genre="variable"`, `description=""`,
    /// `position=(0, 0)`, `fichier=""`, `type_declare=None`.
    pub fn nouveau(type_: Type) -> Symbole {
        Symbole {
            type_,
            constante: false,
            initialisee: true,
            genre: "variable".to_string(),
            description: String::new(),
            position: (0, 0),
            fichier: String::new(),
            type_declare: None,
        }
    }
}

/// `Portee` (verificateur.py) — un niveau de la pile de portées.
///
/// `fonction_racine` reproduit `p.fonction is p` : le niveau **est** la portée
/// racine de la fonction englobante. C'est le cas de la portée initiale et de
/// toute portée ouverte par `ouvrir(nouvelle_fonction = true)` (déclaration de
/// fonction, forme bloc d'une fonction anonyme) ; les portées de bloc
/// (`ouvrir()`) **héritent** de la fonction englobante et ne sont donc jamais
/// racines. `visible_dans_fonction` s'arrête au premier niveau racine.
pub struct NiveauPortee {
    pub symboles: BTreeMap<String, Symbole>,
    pub fonction_racine: bool,
}

impl NiveauPortee {
    pub fn nouvelle(fonction_racine: bool) -> NiveauPortee {
        NiveauPortee {
            symboles: BTreeMap::new(),
            fonction_racine,
        }
    }
}

/// `InfoClasse` (verificateur.py).
///
/// Les dictionnaires Python deviennent des `Vec` **ordonnés** (remplacement en
/// place si la clé existe — sémantique `dict`) : l'ordre de `champs` est
/// observable (`e_construction`, messages « disponibles »).
#[derive(Clone)]
pub struct InfoClasse {
    pub nom: String,
    pub type_: Type,
    /// Python : référence à l'`InfoClasse` du parent. Ici : **nom** — les noms
    /// de classes sont uniques (un doublon est une erreur de
    /// `pre_declarer_fonctions`) et le parent est toujours dans `classes`.
    pub parent: Option<String>,
    pub champs: Vec<(String, Type)>,
    pub defauts: BTreeSet<String>,
    pub methodes: Vec<(String, Type)>,
    pub statiques: Vec<(String, Type)>,
    /// `None` = pas d'annotation (déduction en `i_decl_classe`).
    pub constantes: Vec<(String, Option<Type>)>,
    pub abstraites: BTreeSet<String>,
    pub descriptions: Vec<(String, String)>,
    /// `(membre, fichier, ligne, colonne)` — Python : `positions[membre]`.
    pub positions: Vec<(String, String, usize, usize)>,
    pub prete: bool,
    /// Python : `info.symbole` (posé par `type: ignore` en pré-déclaration).
    pub symbole: Option<Symbole>,
}

impl InfoClasse {
    pub fn nouveau(nom: &str, type_: Type, parent: Option<String>) -> InfoClasse {
        InfoClasse {
            nom: nom.to_string(),
            type_,
            parent,
            champs: Vec::new(),
            defauts: BTreeSet::new(),
            methodes: Vec::new(),
            statiques: Vec::new(),
            constantes: Vec::new(),
            abstraites: BTreeSet::new(),
            descriptions: Vec::new(),
            positions: Vec::new(),
            prete: false,
            symbole: None,
        }
    }

    pub fn champ(&self, nom: &str) -> Option<&Type> {
        self.champs.iter().find(|(n, _)| n == nom).map(|(_, t)| t)
    }
    pub fn methode(&self, nom: &str) -> Option<&Type> {
        self.methodes.iter().find(|(n, _)| n == nom).map(|(_, t)| t)
    }
    pub fn statique(&self, nom: &str) -> Option<&Type> {
        self.statiques.iter().find(|(n, _)| n == nom).map(|(_, t)| t)
    }
    /// `info.constantes.get(nom)` — `None` si absente, `Some(None)` si présente
    /// sans annotation (les deux déclenchent la déduction, comme le Python).
    pub fn constante(&self, nom: &str) -> Option<Option<Type>> {
        self.constantes
            .iter()
            .find(|(n, _)| n == nom)
            .map(|(_, t)| t.clone())
    }
    pub fn description(&self, nom: &str) -> Option<&str> {
        self.descriptions
            .iter()
            .find(|(n, _)| n == nom)
            .map(|(_, d)| d.as_str())
    }
    /// Position d'un membre : `(fichier, ligne, colonne)` — Python
    /// `info.positions.get(nom, (self.fichier, 0, 0))` ; `None` = absent
    /// (l'appelant retombe sur son propre fichier, position `(0, 0)`).
    pub fn position_brute(&self, nom: &str) -> (Option<&str>, usize, usize) {
        match self.positions.iter().find(|(n, _, _, _)| n == nom) {
            Some((_, f, l, c)) => (Some(f.as_str()), *l, *c),
            None => (None, 0, 0),
        }
    }

    /// `InfoClasse.signature()`.
    pub fn signature(&self) -> String {
        let params: Vec<String> = self
            .champs
            .iter()
            .map(|(n, t)| {
                if self.defauts.contains(n) {
                    format!("{}: {} = …", n, t)
                } else {
                    format!("{}: {}", n, t)
                }
            })
            .collect();
        let base = match &self.parent {
            Some(p) => format!("classe {} herite {}", self.nom, p),
            None => format!("classe {}", self.nom),
        };
        let suffixe = if !self.abstraites.is_empty() {
            "  (abstraite)"
        } else {
            ""
        };
        format!("{}({}){}", base, params.join(", "), suffixe)
    }
}

/// Un enregistrement pour l'éditeur (autocomplétion, survol) — Python :
/// `{ligne, colonne, longueur, nom, symbole, genre}` + `portee`/`classe`
/// (consommés par P6).
#[derive(Clone, Debug)]
pub struct Enregistrement {
    pub ligne: usize,
    pub colonne: usize,
    /// `len(nom)` en Python = nombre de **caractères** (R5).
    pub longueur: usize,
    pub nom: String,
    pub symbole: Option<Symbole>,
    pub declaration: bool,
    /// Python : `pile_fonctions[-1]` = `(ligne début, ligne fin)` de la
    /// fonction englobante, `None` au niveau racine.
    pub portee: Option<(usize, usize)>,
    pub classe: Option<Type>,
}

// ============================================================ état partagé

/// État partagé entre les vérificateurs d'un même programme — Python :
/// `chargeur` (`modules`, `en_cours`, `enums`) + `classes` + `classe_fichier`,
/// partagés par les sous-vérificateurs créés dans `i_Importer`
/// (`Verificateur(m.chemin, chargeur=…, classes=…)`).
pub struct EtatPartage {
    pub classes: BTreeMap<String, InfoClasse>,
    pub classe_fichier: BTreeMap<String, String>,
    pub enums: BTreeMap<String, Type>,
    pub modules: BTreeMap<String, ModuleCharge>,
    /// Pile des modules en cours de vérification (détection de cycles).
    pub en_cours: Vec<String>,
    /// Crochets optionnels (P1 parseur, P5 modules, P7 gui).
    pub resolveur: Option<Rc<RefCell<dyn ResolveurModules>>>,
    pub parseur: Option<Rc<dyn ParseurNck>>,
    pub exports_gui: Option<Rc<dyn Fn() -> BTreeMap<String, ExportGui>>>,
}

impl EtatPartage {
    /// État vierge + classe intégrée `Erreur` (Python : `Verificateur.__init__`,
    /// garde `if "Erreur" not in self.classes`).
    pub fn nouveau() -> EtatPartage {
        let mut etat = EtatPartage {
            classes: BTreeMap::new(),
            classe_fichier: BTreeMap::new(),
            enums: BTreeMap::new(),
            modules: BTreeMap::new(),
            en_cours: Vec::new(),
            resolveur: None,
            parseur: None,
            exports_gui: None,
        };
        if !etat.classes.contains_key("Erreur") {
            let mut erreur = InfoClasse::nouveau("Erreur", type_erreur(), None);
            erreur.champs.push(("message".to_string(), texte().clone()));
            erreur.prete = true;
            etat.classes.insert("Erreur".to_string(), erreur);
        }
        etat
    }
}

// ============================================================== annotations

/// Clé d'un nœud : `(ligne, colonne, discriminant de variante)`.
///
/// Le Python annotate les nœuds directement (`e.type = t`) ; l'AST Rust étant
/// gelé sans ces champs (R4), la table latérale utilise `(ligne, colonne)`
/// comme identité de nœud. Deux nœuds **de la même variante** ne peuvent pas
/// commencer à la même position dans un arbre (la grammaire NCK ne permet pas
/// l'imbrication transparente de même variante) — les clés sont donc
/// distinctes en pratique ; les variantes différentes sont séparées par le
/// discriminant.
pub type CleNoeud = (usize, usize, u8);

const D_LITTERAL: u8 = 0;
const D_TEXTE_FORMATE: u8 = 1;
const D_LISTE_LIT: u8 = 2;
const D_DICO_LIT: u8 = 3;
const D_IDENTIFIANT: u8 = 4;
const D_UNAIRE: u8 = 5;
const D_BINAIRE: u8 = 6;
const D_LOGIQUE: u8 = 7;
const D_APPEL: u8 = 8;
const D_INDEX: u8 = 9;
const D_MEMBRE: u8 = 10;
const D_FONCTION_ANONYME: u8 = 11;
const D_CONDITIONNELLE: u8 = 12;
const D_ETALEMENT: u8 = 13;

// Discriminants des **instructions** (P3) : à partir de 100, jamais confondus
// avec les expressions (0 à 13). Deux instructions de la même variante ne
// peuvent pas commencer à la même position, comme pour les expressions.
const D_DECL_VARIABLE: u8 = 100;
const D_AFFECTATION: u8 = 101;
const D_RETOURNER: u8 = 102;
const D_DECL_MULTIPLE: u8 = 103;
const D_AFFECTATION_MULTIPLE: u8 = 104;
const D_ATTRAPER: u8 = 105;
const D_DECL_CLASSE: u8 = 106;
const D_CHAMP: u8 = 107;

/// Clé d'une instruction (voir [`CleNoeud`] : les instructions partagent la
/// table des expressions, avec des discriminants ≥ 100).
pub fn cle_instr(ligne: usize, colonne: usize, disc: u8) -> CleNoeud {
    (ligne, colonne, disc)
}

/// Discriminant de variante d'une `Expr` (pour [`CleNoeud`]).
pub fn disc_expr(e: &Expr) -> u8 {
    match e {
        Expr::Litteral(_) => D_LITTERAL,
        Expr::TexteFormate(_) => D_TEXTE_FORMATE,
        Expr::ListeLit(_) => D_LISTE_LIT,
        Expr::DicoLit(_) => D_DICO_LIT,
        Expr::Identifiant(_) => D_IDENTIFIANT,
        Expr::Unaire(_) => D_UNAIRE,
        Expr::Binaire(_) => D_BINAIRE,
        Expr::Logique(_) => D_LOGIQUE,
        Expr::Appel(_) => D_APPEL,
        Expr::Index(_) => D_INDEX,
        Expr::Membre(_) => D_MEMBRE,
        Expr::FonctionAnonyme(_) => D_FONCTION_ANONYME,
        Expr::Conditionnelle(_) => D_CONDITIONNELLE,
        Expr::Etalement(_) => D_ETALEMENT,
    }
}

/// Clé d'une expression.
pub fn cle_expr(e: &Expr) -> CleNoeud {
    let (l, c) = e.position();
    (l, c, disc_expr(e))
}

/// Clé d'une expression à partir de sa position seulement (évite un clone).
pub fn cle_expr_pos(ligne: usize, colonne: usize, disc: u8) -> CleNoeud {
    (ligne, colonne, disc)
}

// ------------------------------------------------------------------ P3
//
// Clés des nœuds **annotés et lus par l'interpréteur** (`nck/interpreteur.py`
// lit `d.verif_runtime`, `a.classe`, `cl.type`…). Les discriminants des
// instructions sont privés à ce module : ces helpers exposent le calcul de la
// clé sans ouvrir les constantes.

/// Clé du `DeclVariable` annoté (`d.type`, `d.verif_runtime`).
pub fn cle_decl_variable(d: &DeclVariable) -> CleNoeud {
    (d.ligne, d.colonne, D_DECL_VARIABLE)
}

/// Clé de l'`Affectation` annotée (`a.type`, `a.verif_runtime`).
pub fn cle_affectation(a: &Affectation) -> CleNoeud {
    (a.ligne, a.colonne, D_AFFECTATION)
}

/// Clé du `Retourner` annoté (`r.type_attendu`, `r.verif_runtime`).
pub fn cle_retourner(r: &Retourner) -> CleNoeud {
    (r.ligne, r.colonne, D_RETOURNER)
}

/// Clé du `DeclMultiple` annoté (`d.types`).
pub fn cle_decl_multiple(d: &DeclMultiple) -> CleNoeud {
    (d.ligne, d.colonne, D_DECL_MULTIPLE)
}

/// Clé de l'`AffectationMultiple` annotée (`a.types`).
pub fn cle_affectation_multiple(a: &AffectationMultiple) -> CleNoeud {
    (a.ligne, a.colonne, D_AFFECTATION_MULTIPLE)
}

/// Clé de la clause `attraper` annotée (`cl.type`).
pub fn cle_attraper(cl: &Attraper) -> CleNoeud {
    (cl.ligne, cl.colonne, D_ATTRAPER)
}

/// Clé du `DeclClasse` annoté (`c.info` : `ancetres`, `abstraites`).
pub fn cle_decl_classe(c: &DeclClasse) -> CleNoeud {
    (c.ligne, c.colonne, D_DECL_CLASSE)
}

/// Clé du `Champ` annoté (`ch.type`).
pub fn cle_champ(ch: &Champ) -> CleNoeud {
    (ch.ligne, ch.colonne, D_CHAMP)
}

/// Clé de l'`Appel` annoté (`a.natif`, `a.methode_native`, `a.classe`).
pub fn cle_appel(a: &Appel) -> CleNoeud {
    (a.ligne, a.colonne, D_APPEL)
}

/// Clé de la `FonctionAnonyme` annotée (`fa.corps_est_instruction`).
pub fn cle_fonction_anonyme(fa: &FonctionAnonyme) -> CleNoeud {
    (fa.ligne, fa.colonne, D_FONCTION_ANONYME)
}

/// Annotations latérales d'un nœud (miroir des attributs dynamiques Python).
///
/// P2 n'écrit/relit que `type_` et `type_attendu` ; P3 (interpréteur) étend
/// cette structure additivement : chaque champ correspond à un attribut posé par
/// `nck/verificateur.py` et **lus par `nck/interpreteur.py`**. Un champ absent
/// vaut `None`, comme un attribut Python jamais posé — l'interpréteur traite
/// alors `None` comme `False`/`None` exactement où le Python teste l'attribut.
#[derive(Clone, Default)]
pub struct AnnotationNoeud {
    /// `e.type = t` — posé par `expression` sur chaque nœud évalué ; aussi
    /// `d.type` ([`D_DECL_VARIABLE`]), `a.type` ([`D_AFFECTATION`]),
    /// `cl.type` ([`D_ATTRAPER`]), `ch.type` ([`D_CHAMP`]).
    pub type_: Option<Type>,
    /// `e.attendu` — canal `typer` vers `e_fonction_anonyme` /
    /// `e_conditionnelle` (typage contextuel) ; aussi `r.type_attendu`
    /// ([`D_RETOURNER`]).
    pub type_attendu: Option<Type>,
    /// `d.verif_runtime` / `a.verif_runtime` / `r.verif_runtime` — contrôle
    /// runtime de la valeur (déclaration, affectation, retour) quand le type
    /// statique de la valeur est `?` mais que la cible est typée.
    pub verif_runtime: Option<bool>,
    /// `d.types` ([`D_DECL_MULTIPLE`]) / `a.types` ([`D_AFFECTATION_MULTIPLE`])
    /// — un type par nom/cible.
    pub types: Option<Vec<Type>>,
    /// `fa.corps_est_instruction` — la forme courte d'une fonction anonyme a un
    /// corps de type `rien` : l'interpréteur la compile en instruction, sans
    /// `retourner` implicite.
    pub corps_est_instruction: Option<bool>,
    /// `a.natif` — nom de la fonction native liée à l'appel (Python : l'objet
    /// `NATIFS[nom]` ; l'interpréteur appelle [`crate::natifs::appeler_native`]).
    pub natif: Option<String>,
    /// `a.methode_native` — `liste.ajouter(x)` ≡ `ajouter(liste, x)`.
    pub methode_native: Option<bool>,
    /// `a.classe` — nom de la classe construite (`Vecteur(1, 2)`).
    pub classe: Option<String>,
    /// `c.info` (réduit) — `info.type.ancetres` : noms des classes parentes,
    /// transitif, dans l'ordre de [`Type::classe`].
    pub ancetres: Option<Vec<String>>,
    /// `c.info` (réduit) — `info.abstraites` : méthodes abstraites non
    /// implémentées, **triées** (Python : un `set`, mais le seul usage visible
    /// est `', '.join(sorted(abstraites))`).
    pub abstraites: Option<Vec<String>>,
}

#[derive(Clone, Default)]
pub struct Annotations {
    table: HashMap<CleNoeud, AnnotationNoeud>,
}

impl Annotations {
    /// `e.attribut = valeur` (création paresseuse de l'entrée).
    pub fn ecrire(&mut self, cle: CleNoeud, f: impl FnOnce(&mut AnnotationNoeud)) {
        let entree = self.table.entry(cle).or_insert_with(AnnotationNoeud::default);
        f(entree);
    }
    pub fn lire(&self, cle: &CleNoeud) -> Option<AnnotationNoeud> {
        self.table.get(cle).cloned()
    }
    /// `e.type` (clone).
    pub fn type_noeud(&self, cle: &CleNoeud) -> Option<Type> {
        self.table.get(cle).and_then(|a| a.type_.clone())
    }
}

// ================================================================ vérificateur

/// `Verificateur` (verificateur.py).
pub struct Verificateur {
    pub fichier: String,
    /// En mode interactif, une expression seule est autorisée (sa valeur est
    /// affichée).
    pub mode_repl: bool,
    etat: Rc<RefCell<EtatPartage>>,
    /// Pile de portées — `portee[0]` est la racine (`self.racine`).
    portee: Vec<NiveauPortee>,
    type_retour_attendu: Option<Type>,
    inference_retour: Vec<Type>,
    profondeur_boucle: usize,
    /// Pour l'éditeur : déclarations/utilisations (P6).
    pub enregistrements: Vec<Enregistrement>,
    /// `(ligne début, ligne fin)` des fonctions englobantes.
    pile_fonctions: Vec<(usize, usize)>,
    classe_courante: Option<Type>,
    annotations: Annotations,
}

impl Verificateur {
    /// `Verificateur(fichier="<entrée>")` — état vierge.
    pub fn nouveau(fichier: &str) -> Verificateur {
        Verificateur::avec(fichier, false, Rc::new(RefCell::new(EtatPartage::nouveau())))
    }

    /// `Verificateur(fichier, mode_repl, chargeur, classes)` — état partagé
    /// (sous-vérificateurs de `i_importer`, interpréteur P3, REPL).
    pub fn avec(fichier: &str, mode_repl: bool, etat: Rc<RefCell<EtatPartage>>) -> Verificateur {
        let mut v = Verificateur {
            fichier: fichier.to_string(),
            mode_repl,
            etat,
            portee: vec![NiveauPortee::nouvelle(true)],
            type_retour_attendu: None,
            inference_retour: Vec::new(),
            profondeur_boucle: 0,
            enregistrements: Vec::new(),
            pile_fonctions: Vec::new(),
            classe_courante: None,
            annotations: Annotations::default(),
        };
        // `for nom in NATIFS: symboles[nom] = Symbole(Type("natif"), constante=True, genre="natif")`
        let racine = v.portee.first_mut().expect("la racine est poussée ci-dessus");
        // Les 80 natives du portage, puis celles ajoutées après (base de
        // données) : toutes doivent être dans la portée, sinon le programme
        // est refusé avant même d'atteindre le dispatch.
        let ajoutees = crate::natifs_sqlite::NOMS_NATIFS_SQLITE;
        for nom in noms_natifs().into_iter().chain(ajoutees.iter().copied()) {
            let mut sym = Symbole::nouveau(type_natif());
            sym.constante = true;
            sym.genre = "natif".to_string();
            racine.symboles.insert(nom.to_string(), sym);
        }
        // Classe intégrée `Erreur` (base de toutes les erreurs levées/attrapées).
        let mut sym_erreur = Symbole::nouveau(type_meta_classe());
        sym_erreur.constante = true;
        sym_erreur.genre = "classe".to_string();
        sym_erreur.description = "classe Erreur(message: texte)".to_string();
        racine.symboles.insert("Erreur".to_string(), sym_erreur);
        v
    }

    /// Accès aux annotations latérales (P3).
    pub fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    // -------------------------------------------------------------- portées

    /// `ouvrir(nouvelle_fonction=False)`.
    /// Python : `Portee(self.portee, None if nouvelle_fonction
    /// else self.portee.fonction)` — une portée de fonction devient sa propre
    /// racine ; une portée de bloc hérite de la fonction englobante (elle n'est
    /// donc pas racine, et `visible_dans_fonction` traverse jusqu'à elle).
    pub fn ouvrir(&mut self, nouvelle_fonction: bool) {
        self.portee.push(NiveauPortee::nouvelle(nouvelle_fonction));
    }

    /// `fermer()` — Python : `assert self.portee.parent is not None` ;
    /// invariant : la racine n'est jamais fermée.
    pub fn fermer(&mut self) {
        self.portee.pop();
    }

    /// `self.portee is self.racine`.
    pub fn est_racine(&self) -> bool {
        self.portee.len() == 1
    }

    /// `portee.chercher(nom)` (clone).
    pub fn chercher(&self, nom: &str) -> Option<Symbole> {
        self.portee
            .iter()
            .rev()
            .find_map(|n| n.symboles.get(nom).cloned())
    }

    /// Mutation du symbole partagé (Python : `sym.initialisee = True`,
    /// `sym_affine.type = sym_affine.type_declare`).
    pub fn mut_symbole(&mut self, nom: &str, f: impl FnOnce(&mut Symbole)) {
        for niveau in self.portee.iter_mut().rev() {
            if let Some(sym) = niveau.symboles.get_mut(nom) {
                f(sym);
                return;
            }
        }
    }

    /// `portee.visible_dans_fonction(nom)` — la marche s'arrête à la racine de
    /// fonction (qui est aussi la racine générale).
    pub fn visible_dans_fonction(&self, nom: &str) -> bool {
        for niveau in self.portee.iter().rev() {
            if niveau.symboles.contains_key(nom) {
                return true;
            }
            if niveau.fonction_racine {
                return false;
            }
        }
        false
    }

    // ---------------------------------------------------------------- erreurs

    /// `erreur(message, noeud)` — `ErreurType(message, noeud.ligne,
    /// noeud.colonne, self.fichier)`.
    pub fn erreur(&self, message: String, ligne: usize, colonne: usize) -> ErreurNck {
        ErreurNck::de_type(message, ligne, colonne, self.fichier.clone())
    }

    /// `_erreur_sinon_nul(base, td, noeud)`.
    fn erreur_sinon_nul(&self, base: &Type, td: &Type, ligne: usize, colonne: usize) -> ErreurNck {
        self.erreur(
            format!("'??' : la valeur de repli doit être un {}, mais c'est un {}", base, td),
            ligne,
            colonne,
        )
    }

    /// `aide_optionnel(t)` (`@staticmethod`).
    pub fn aide_optionnel(t: &Type) -> String {
        if est_optionnel(t) {
            " (la valeur peut être nul : testez-la avec 'si x != nul' ou donnez une valeur de repli avec 'x ?? valeur')".to_string()
        } else {
            String::new()
        }
    }

    // ------------------------------------------------------------ résolutions

    /// `resoudre_type(annot)` — annotation syntaxique → [`Type`].
    ///
    /// **L'ordre des tests est la sémantique** (optionnel → simples → liste →
    /// dico → classes → enums → fonction → suggestions), comme dans le Python.
    pub fn resoudre_type(&mut self, annot: &TypeAnnot) -> Result<Type, ErreurNck> {
        let nom = annot.nom.as_str();
        if nom == "optionnel" {
            // Python : `annot.params[0]` → IndexError si absent ; le parseur ne
            // produit jamais `optionnel` sans paramètre (`T?`).
            let interne = match annot.params.first() {
                Some(p) => self.resoudre_type(p)?,
                None => {
                    return Err(self.erreur(
                        "'optionnel' attend un paramètre (ex : texte?)".to_string(),
                        annot.ligne,
                        annot.colonne,
                    ))
                }
            };
            if interne == *rien() || interne == *nul() || interne == *quelconque() {
                return Err(self.erreur(
                    format!(
                        "'{}?' n'a pas de sens : seul un type précis peut être optionnel (ex : texte?)",
                        interne
                    ),
                    annot.ligne,
                    annot.colonne,
                ));
            }
            return Ok(optionnel_de(&interne));
        }
        if let Some(t) = crate::types_nck::type_simple(nom) {
            if !annot.params.is_empty() {
                return Err(self.erreur(
                    format!("le type '{}' ne prend pas de paramètre", nom),
                    annot.ligne,
                    annot.colonne,
                ));
            }
            return Ok(t.clone());
        }
        if nom == "liste" {
            if annot.params.is_empty() {
                return Ok(liste_de(quelconque()));
            }
            if annot.params.len() != 1 {
                return Err(self.erreur(
                    "'liste' prend exactement un paramètre, ex : liste<entier>".to_string(),
                    annot.ligne,
                    annot.colonne,
                ));
            }
            return Ok(liste_de(&self.resoudre_type(&annot.params[0])?));
        }
        if nom == "dico" {
            if annot.params.is_empty() {
                return Ok(dico_de(quelconque(), quelconque()));
            }
            if annot.params.len() != 2 {
                return Err(self.erreur(
                    "'dico' prend deux paramètres, ex : dico<texte, entier>".to_string(),
                    annot.ligne,
                    annot.colonne,
                ));
            }
            let k = self.resoudre_type(&annot.params[0])?;
            if !types_cles().iter().any(|t| **t == k) && k != *quelconque() && !k.est_enumeration() {
                return Err(self.erreur(
                    format!(
                        "une clé de dictionnaire doit être un texte, un entier ou un booleen, pas un {}",
                        k
                    ),
                    annot.params[0].ligne,
                    annot.params[0].colonne,
                ));
            }
            return Ok(dico_de(&k, &self.resoudre_type(&annot.params[1])?));
        }
        let type_classe = self.etat.borrow().classes.get(nom).map(|i| i.type_.clone());
        if let Some(t) = type_classe {
            if !annot.params.is_empty() {
                return Err(self.erreur(
                    format!("la classe '{}' ne prend pas de paramètre de type", nom),
                    annot.ligne,
                    annot.colonne,
                ));
            }
            return Ok(t);
        }
        if let Some(t) = self.etat.borrow().enums.get(nom).cloned() {
            return Ok(t);
        }
        if nom == "fonction" {
            if annot.params.is_empty() {
                return Err(self.erreur(
                    "un type fonction s'écrit fonction<param1, param2, retour>".to_string(),
                    annot.ligne,
                    annot.colonne,
                ));
            }
            let mut types = Vec::with_capacity(annot.params.len());
            for p in &annot.params {
                types.push(self.resoudre_type(p)?);
            }
            let (fixes, dernieres) = types.split_at(types.len() - 1);
            return Ok(Type::fonction(fixes.to_vec(), dernieres[0].clone(), -1, false));
        }
        let suggestion = Self::suggestion_type_inconnu(nom);
        let aide = match suggestion {
            Some(s) => format!(" (vouliez-vous dire '{}' ?)", s),
            None => String::new(),
        };
        Err(self.erreur(
            format!("type inconnu '{}'{}", nom, aide),
            annot.ligne,
            annot.colonne,
        ))
    }

    /// Table de suggestions du Python (`resoudre_type`) — clé : `nom.lower()`.
    fn suggestion_type_inconnu(nom: &str) -> Option<&'static str> {
        let bas = nom.to_lowercase();
        Some(match bas.as_str() {
            "int" => "entier",
            "float" => "reel",
            "str" | "string" => "texte",
            "bool" => "booleen",
            "number" | "double" => "reel",
            "void" => "rien",
            "any" => "quelconque",
            "list" => "liste",
            "chaine" => "texte",
            "dict" | "map" | "dictionnaire" => "dico",
            "object" => "dico ou classe",
            "nombre" => "entier ou reel",
            _ => return None,
        })
    }

    // ----------------------------------------------------------- déclarations

    /// `declarer(nom, type_, noeud, constante=False, initialisee=True,
    /// genre=None, description="")`.
    ///
    /// Python : `pos = getattr(noeud, "position_nom", None) or (noeud.ligne,
    /// noeud.colonne)` — `position_nom` n'existe pas dans l'AST gelé (posé par
    /// `parseur.py`) : on retombe toujours sur `(ligne, colonne)` ; seule la
    /// position dans les enregistrements d'éditeur en souffre (documenté).
    pub fn declarer(
        &mut self,
        nom: &str,
        type_: Type,
        ligne: usize,
        colonne: usize,
        constante: bool,
        initialisee: bool,
        genre: Option<&str>,
        description: &str,
    ) -> Result<Symbole, ErreurNck> {
        self.declarer_a(
            nom, type_, ligne, colonne, ligne, colonne, constante, initialisee, genre, description,
        )
    }

    /// `declarer` avec la position du **nœud** (`ligne`, `colonne`) séparée de
    /// celle du **nom** (`nom_ligne`, `nom_colonne`) : c'est le cas de tous les
    /// nœuds qui portent `position_nom` (déclaration, fonction, classe…).
    #[allow(clippy::too_many_arguments)]
    pub fn declarer_a(
        &mut self,
        nom: &str,
        type_: Type,
        ligne: usize,
        colonne: usize,
        nom_ligne: usize,
        nom_colonne: usize,
        constante: bool,
        initialisee: bool,
        genre: Option<&str>,
        description: &str,
    ) -> Result<Symbole, ErreurNck> {
        let natif_autorise = self.est_racine() && natifs().contains_key(nom);
        if self.visible_dans_fonction(nom) && !natif_autorise {
            return Err(self.erreur(
                format!("'{}' est déjà déclaré dans cette portée", nom),
                ligne,
                colonne,
            ));
        }
        let genre = genre.map(str::to_string).unwrap_or_else(|| {
            if constante {
                "constante".to_string()
            } else {
                "variable".to_string()
            }
        });
        let description = if description.is_empty() {
            format!("{} {}: {}", genre, nom, type_)
        } else {
            description.to_string()
        };
        let position = (nom_ligne, nom_colonne);
        let mut sym = Symbole::nouveau(type_);
        sym.constante = constante;
        sym.initialisee = initialisee;
        sym.genre = genre;
        sym.description = description;
        sym.position = position;
        sym.fichier = self.fichier.clone();
        if let Some(niveau) = self.portee.last_mut() {
            niveau.symboles.insert(nom.to_string(), sym.clone());
        }
        // L'enregistrement pointe le nom ; l'erreur éventuelle, le nœud.
        self.enregistrer(nom_ligne, nom_colonne, nom, Some(&sym), true, Some(position));
        Ok(sym)
    }

    /// `enregistrer(noeud, nom, sym, declaration=False, position=None)` —
    /// donnée éditeur (P6).
    pub fn enregistrer(
        &mut self,
        ligne: usize,
        colonne: usize,
        nom: &str,
        sym: Option<&Symbole>,
        declaration: bool,
        position: Option<(usize, usize)>,
    ) {
        let portee = self.pile_fonctions.last().copied();
        let (l, c) = position.unwrap_or((ligne, colonne));
        self.enregistrements.push(Enregistrement {
            ligne: l,
            colonne: c,
            longueur: nom.chars().count(),
            nom: nom.to_string(),
            symbole: sym.cloned(),
            declaration,
            portee,
            classe: self.classe_courante.clone(),
        });
    }
}

// --------------------------------------------------- position des instructions

/// `(ligne, colonne)` d'une instruction — le trait [`Positionne`] (ajout pur
/// Rust de l'AST gelé) couvre déjà `Instr`.
pub fn position_instr(i: &Instr) -> (usize, usize) {
    i.position()
}

/// `_contient_arret(bloc)` — le bloc contient-il un « arreter » s'appliquant à
/// la boucle courante (hors boucles et fonctions imbriquées) ?
///
/// Le Python visite par réflexion (`dataclasses.fields`) tous les sous-nœuds ;
/// la récursion explicite ici est équivalente : `Arreter` ne peut apparaître
/// qu'en position d'instruction, et les sous-arbres d'expressions n'en
/// contiennent jamais.
pub fn contient_arret(bloc: &Bloc) -> bool {
    fn visiter_si(s: &Si) -> bool {
        visiter_bloc(&s.alors)
            || match &s.sinon {
                Some(BrancheSinon::Bloc(b)) => visiter_bloc(b),
                Some(BrancheSinon::Si(inner)) => visiter_si(inner),
                None => false,
            }
    }
    fn visiter_bloc(b: &Bloc) -> bool {
        b.instructions.iter().any(visiter_instr)
    }
    fn visiter_instr(i: &Instr) -> bool {
        match i {
            Instr::Arreter(_) => true,
            // Python : isinstance(n, (TantQue, Pour, DeclFonction,
            // FonctionAnonyme, DeclClasse)) → False (pas de descente).
            Instr::TantQue(_) | Instr::Pour(_) | Instr::DeclFonction(_) | Instr::DeclClasse(_) => {
                false
            }
            Instr::Si(s) => visiter_si(s),
            Instr::Essayer(e) => {
                visiter_bloc(&e.corps)
                    || e.clauses.iter().any(|cl| visiter_bloc(&cl.corps))
                    || e.enfin.as_ref().map(visiter_bloc).unwrap_or(false)
            }
            Instr::Selon(s) => {
                s.cas.iter().any(|cas| visiter_bloc(&cas.corps))
                    || s.sinon.as_ref().map(visiter_bloc).unwrap_or(false)
            }
            Instr::Bloc(b) => visiter_bloc(b),
            _ => false,
        }
    }
    visiter_bloc(bloc)
}

// -------------------------------------------------------- programme complet

impl Verificateur {
    /// `verifier_programme(prog)` — imports d'abord (E1 : une classe importée
    /// peut servir de type ou de parent), puis pré-déclarations, puis le reste.
    /// L'état partagé (classes, énumérations, modules) — l'éditeur le lit
    /// (P6, `analyse.rs`). L'emprunt vaut pour la durée de la lecture.
    pub fn etat(&self) -> std::cell::Ref<'_, EtatPartage> {
        self.etat.borrow()
    }

    pub fn verifier_programme(&mut self, prog: &Programme) -> Result<(), ErreurNck> {
        for instr in &prog.instructions {
            if matches!(instr, Instr::Importer(_)) {
                self.instruction(instr)?;
            }
        }
        self.pre_declarer_fonctions(&prog.instructions)?;
        for instr in &prog.instructions {
            if !matches!(instr, Instr::Importer(_)) {
                self.instruction(instr)?;
            }
        }
        Ok(())
    }

    /// `pre_declarer_fonctions(instructions)` — les fonctions et classes sont
    /// visibles dans tout leur bloc, même avant leur définition.
    pub fn pre_declarer_fonctions(&mut self, instructions: &[Instr]) -> Result<(), ErreurNck> {
        // 0. énumérations
        for instr in instructions {
            if let Instr::DeclEnum(e) = instr {
                {
                    let etat = self.etat.borrow();
                    if etat.enums.contains_key(&e.nom) || etat.classes.contains_key(&e.nom) {
                        return Err(self.erreur(
                            format!("'{}' est déjà défini (énumération ou classe)", e.nom),
                            e.ligne,
                            e.colonne,
                        ));
                    }
                }
                let t = Type::enumeration(&e.nom, e.valeurs.clone());
                self.etat.borrow_mut().enums.insert(e.nom.clone(), t.clone());
                // Python : la position vient de `noeud.position_nom`.
                let (e_ligne, e_colonne) = e.position_nom.unwrap_or((e.ligne, e.colonne));
                self.declarer_a(
                    &e.nom,
                    type_meta_enum(),
                    e.ligne,
                    e.colonne,
                    e_ligne,
                    e_colonne,
                    true,
                    true,
                    Some("enumeration"),
                    &format!("enumeration {}: {}", e.nom, e.valeurs.join(", ")),
                )?;
                // `instr.type_enum = t` : annotation lue par l'interpréteur (P3).
            }
        }
        // 1. noms des classes (une classe parente doit être déclarée avant ses enfants)
        for instr in instructions {
            if let Instr::DeclClasse(c) = instr {
                {
                    let conflit: Option<Option<String>> = {
                        let etat = self.etat.borrow();
                        if etat.classes.contains_key(&c.nom) {
                            Some(etat.classe_fichier.get(&c.nom).cloned())
                        } else {
                            None
                        }
                    };
                    if let Some(autre_opt) = conflit {
                        // Python distingue « absente » (classe intégrée) de
                        // « présente » ; `classe_fichier` est toujours renseigné
                        // pour les classes du programme, `None` = intégrée (Erreur).
                        let fichier = self.fichier.clone();
                        return Err(match autre_opt {
                            None => self.erreur(
                                format!("la classe '{}' existe déjà (classe intégrée)", c.nom),
                                c.ligne,
                                c.colonne,
                            ),
                            Some(autre) if autre == fichier => self.erreur(
                                format!("la classe '{}' est définie deux fois", c.nom),
                                c.ligne,
                                c.colonne,
                            ),
                            Some(autre) => self.erreur(
                                format!(
                                    "la classe '{}' est définie à la fois dans {} et dans {} : les noms de classes doivent être uniques entre modules",
                                    c.nom,
                                    basename_os(&autre),
                                    basename_os(&fichier)
                                ),
                                c.ligne,
                                c.colonne,
                            ),
                        });
                    }
                }
                let parent = match &c.parent {
                    Some(nom_parent) => {
                        let info = self.etat.borrow().classes.get(nom_parent).cloned();
                        match info {
                            Some(i) => Some(i),
                            None => {
                                return Err(self.erreur(
                                    format!(
                                        "classe parente '{}' inconnue (elle doit être déclarée avant '{}')",
                                        nom_parent, c.nom
                                    ),
                                    c.ligne,
                                    c.colonne,
                                ))
                            }
                        }
                    }
                    None => None,
                };
                let ancetres: Vec<String> = match &parent {
                    Some(p) => {
                        let mut v = vec![p.nom.clone()];
                        v.extend(p.type_.ancetres().iter().cloned());
                        v
                    }
                    None => Vec::new(),
                };
                let type_classe = Type::classe(&c.nom, ancetres);
                let parent_nom = parent.as_ref().map(|p| p.nom.clone());
                let (c_ligne, c_colonne) = c.position_nom.unwrap_or((c.ligne, c.colonne));
                let sym = self.declarer_a(
                    &c.nom,
                    type_meta_classe(),
                    c.ligne,
                    c.colonne,
                    c_ligne,
                    c_colonne,
                    true,
                    true,
                    Some("classe"),
                    "",
                )?;
                let mut info = InfoClasse::nouveau(&c.nom, type_classe, parent_nom);
                info.symbole = Some(sym);
                self
                    .etat
                    .borrow_mut()
                    .classes
                    .insert(c.nom.clone(), info);
                self
                    .etat
                    .borrow_mut()
                    .classe_fichier
                    .insert(c.nom.clone(), self.fichier.clone());
                // `instr.info = info` : annotation lue par `_signatures_classe`
                // et `i_decl_classe` ; ici, le nom de classe est unique (un
                // doublon est une erreur ci-dessus) → `classes[nom]` ≡ `info`.
            }
        }
        // 2. champs et signatures des méthodes (peuvent référencer n'importe
        //    quelle classe du bloc)
        for instr in instructions {
            if let Instr::DeclClasse(c) = instr {
                self.signatures_classe(c)?;
            }
        }
        // 3. signatures des fonctions
        for instr in instructions {
            if let Instr::DeclFonction(f) = instr {
                let t = self.type_fonction_decl(f)?;
                let description = Self::signature_fonction(f, &t, "fonction ");
                let (f_ligne, f_colonne) = f.position_nom.unwrap_or((f.ligne, f.colonne));
                self.declarer_a(
                    &f.nom,
                    t,
                    f.ligne,
                    f.colonne,
                    f_ligne,
                    f_colonne,
                    true,
                    true,
                    Some("fonction"),
                    &description,
                )?;
            }
        }
        Ok(())
    }

    /// `signature_fonction(f, t, prefixe="fonction ")` (`@staticmethod`).
    pub fn signature_fonction(f: &DeclFonction, t: &Type, prefixe: &str) -> String {
        let cf = match t.comme_fonction() {
            Some(cf) => cf,
            None => return format!("{}{}", prefixe, f.nom),
        };
        let mut params: Vec<String> = Vec::new();
        for (p, tp) in f.parametres.iter().zip(cf.parametres.iter()) {
            let prefixe_p = if p.variadique { "..." } else { "" };
            let defaut = if p.defaut.is_some() { " = …" } else { "" };
            params.push(format!("{}{}: {}{}", prefixe_p, p.nom, tp, defaut));
        }
        let retour = if *cf.retour != *rien() {
            format!(" -> {}", cf.retour)
        } else {
            String::new()
        };
        format!("{}{}({}){}", prefixe, f.nom, params.join(", "), retour)
    }

    /// `_type_fonction(f)` — signature d'une fonction ou méthode déclarée.
    ///
    /// Le parseur garantit l'annotation des paramètres des fonctions nommées
    /// (`parametres(types_facultatifs=False)` : `':' attendu après le paramètre`).
    pub fn type_fonction_decl(&mut self, f: &DeclFonction) -> Result<Type, ErreurNck> {
        let variadique = f.parametres.last().map(|p| p.variadique).unwrap_or(false);
        let obligatoires = f
            .parametres
            .iter()
            .filter(|p| p.defaut.is_none() && !p.variadique)
            .count() as i32;
        let mut params: Vec<Type> = Vec::with_capacity(f.parametres.len());
        for p in &f.parametres {
            let annot = p.type_annot.as_ref().expect(
                "invariant parseur : les paramètres des fonctions nommées sont annotés",
            );
            let t = self.resoudre_type(annot)?;
            if p.variadique && !est_liste(&t) {
                return Err(self.erreur(
                    format!(
                        "le paramètre '...{}' doit être une liste (ex : ...{}: liste<entier>), pas un {}",
                        p.nom, p.nom, t
                    ),
                    p.ligne,
                    p.colonne,
                ));
            }
            params.push(t);
        }
        let retour = self.resoudre_type(&f.type_retour)?;
        Ok(Type::fonction(params, retour, obligatoires, variadique))
    }

    /// `_signatures_classe(c)` — constantes, champs, méthodes.
    ///
    /// Copie du parent d'abord (l'ordre de pré-déclaration garantit que le
    /// parent est signé avant l'enfant), puis accumulation locale, puis écriture
    /// unique de l'`InfoClasse` (règle d'emprunt Rust ; le Python mute en place).
    pub fn signatures_classe(&mut self, c: &DeclClasse) -> Result<(), ErreurNck> {
        let (mut champs, mut defauts, mut methodes, mut statiques, mut constantes, mut abstraites) = {
            let etat = self.etat.borrow();
            let info = etat
                .classes
                .get(&c.nom)
                .expect("classe pré-déclarée (pass 1)");
            let mut champs = Vec::new();
            let mut defauts = BTreeSet::new();
            let mut methodes = Vec::new();
            let mut statiques = Vec::new();
            let mut constantes = Vec::new();
            let mut abstraites = BTreeSet::new();
            if let Some(pn) = &info.parent {
                let parent = etat
                    .classes
                    .get(pn)
                    .expect("parent signé avant l'enfant (ordre de pré-déclaration)");
                champs = parent.champs.clone();
                defauts = parent.defauts.clone();
                methodes = parent.methodes.clone();
                statiques = parent.statiques.clone();
                constantes = parent.constantes.clone();
                abstraites = parent.abstraites.clone();
            }
            (champs, defauts, methodes, statiques, constantes, abstraites)
        };
        let noms_champs_parent: Vec<String> = {
            let etat = self.etat.borrow();
            let info = etat.classes.get(&c.nom).expect("classe pré-déclarée");
            match &info.parent {
                Some(pn) => etat
                    .classes
                    .get(pn)
                    .map(|p| p.champs.iter().map(|(n, _)| n.clone()).collect())
                    .unwrap_or_default(),
                None => Vec::new(),
            }
        };
        let mut descriptions: Vec<(String, String)> = Vec::new();
        let mut positions: Vec<(String, String, usize, usize)> = Vec::new();
        let fichier = self.fichier.clone();

        // Constantes.
        for cst in &c.constantes {
            {
                let deja = constantes.iter().any(|(n, _)| *n == cst.nom);
                if deja {
                    return Err(self.erreur(
                        format!("la constante '{}' est déjà définie dans la classe parente", cst.nom),
                        cst.ligne,
                        cst.colonne,
                    ));
                }
            }
            let type_cst = match &cst.type_annot {
                Some(a) => Some(self.resoudre_type(a)?),
                None => None,
            };
            constantes.push((cst.nom.clone(), type_cst));
        }

        // Champs.
        for champ in &c.champs {
            if champs.iter().any(|(n, _)| *n == champ.nom) {
                let origine = if noms_champs_parent.iter().any(|n| *n == champ.nom) {
                    "la classe parente"
                } else {
                    "cette classe"
                };
                return Err(self.erreur(
                    format!("le champ '{}' est déjà défini dans {}", champ.nom, origine),
                    champ.ligne,
                    champ.colonne,
                ));
            }
            if methodes.iter().any(|(n, _)| *n == champ.nom) {
                return Err(self.erreur(
                    format!("'{}' est déjà une méthode de la classe parente", champ.nom),
                    champ.ligne,
                    champ.colonne,
                ));
            }
            let t = self.resoudre_type(&champ.type_annot)?;
            if t == *rien() {
                return Err(self.erreur(
                    "un champ ne peut pas être de type 'rien'".to_string(),
                    champ.type_annot.ligne,
                    champ.type_annot.colonne,
                ));
            }
            let defaut = if champ.defaut.is_some() { " = …" } else { "" };
            descriptions.push((
                champ.nom.clone(),
                format!("champ {}: {}{}", champ.nom, t, defaut),
            ));
            positions.push((champ.nom.clone(), fichier.clone(), champ.ligne, champ.colonne));
            if champ.defaut.is_some() {
                defauts.insert(champ.nom.clone());
            }
            champs.push((champ.nom.clone(), t));
        }

        // Méthodes.
        let mut noms: BTreeSet<String> = BTreeSet::new();
        for m in &c.methodes {
            if noms.contains(&m.nom) {
                return Err(self.erreur(
                    format!("la méthode '{}' est définie deux fois", m.nom),
                    m.ligne,
                    m.colonne,
                ));
            }
            if champs.iter().any(|(n, _)| *n == m.nom) {
                return Err(self.erreur(
                    format!("'{}' est déjà un champ : impossible d'avoir une méthode du même nom", m.nom),
                    m.ligne,
                    m.colonne,
                ));
            }
            noms.insert(m.nom.clone());
            let t = self.type_fonction_decl(m)?;
            if m.nom == "valider" {
                let cf = t.comme_fonction().expect("type_fonction_decl");
                if !cf.parametres.is_empty() || *cf.retour != *rien() {
                    return Err(self.erreur(
                        "la méthode spéciale 'valider' ne prend aucun paramètre et ne retourne rien"
                            .to_string(),
                        m.ligne,
                        m.colonne,
                    ));
                }
            }
            if m.statique {
                if m.abstraite {
                    return Err(self.erreur(
                        "une méthode ne peut pas être à la fois statique et abstraite".to_string(),
                        m.ligne,
                        m.colonne,
                    ));
                }
                if methodes.iter().any(|(n, _)| *n == m.nom) {
                    return Err(self.erreur(
                        format!("'{}' est déjà une méthode d'objet dans la classe parente", m.nom),
                        m.ligne,
                        m.colonne,
                    ));
                }
                let description = Self::signature_fonction(m, &t, "statique ");
                statiques.push((m.nom.clone(), t));
                descriptions.push((m.nom.clone(), description));
                positions.push((m.nom.clone(), fichier.clone(), m.ligne, m.colonne));
                continue;
            }
            if statiques.iter().any(|(n, _)| *n == m.nom) {
                return Err(self.erreur(
                    format!("'{}' est déjà une méthode statique dans la classe parente", m.nom),
                    m.ligne,
                    m.colonne,
                ));
            }
            if m.abstraite {
                abstraites.insert(m.nom.clone());
            } else {
                abstraites.remove(&m.nom); // discard
            }
            // Compatible avec celle de la classe parente, le cas échéant.
            let ancienne = methodes
                .iter()
                .find(|(n, _)| *n == m.nom)
                .map(|(_, t)| t.clone());
            if let Some(ancienne) = &ancienne {
                if !compatible(&t, ancienne) {
                    return Err(self.erreur(
                        format!(
                            "la méthode '{}' ({}) n'est pas compatible avec celle de la classe parente ({})",
                            m.nom, t, ancienne
                        ),
                        m.ligne,
                        m.colonne,
                    ));
                }
            }
            // Remplacement sémantique de dictionnaire : la position d'origine est
            // conservée quand la clé existe déjà.
            let prefixe = if m.abstraite { "abstraite " } else { "méthode " };
            let description = Self::signature_fonction(m, &t, prefixe);
            match methodes.iter().position(|(n, _)| *n == m.nom) {
                Some(i) => methodes[i] = (m.nom.clone(), t.clone()),
                None => methodes.push((m.nom.clone(), t.clone())),
            }
            match descriptions.iter().position(|(n, _)| *n == m.nom) {
                Some(i) => descriptions[i] = (m.nom.clone(), description),
                None => descriptions.push((m.nom.clone(), description)),
            }
            match positions.iter().position(|(n, _, _, _)| *n == m.nom) {
                Some(i) => positions[i] = (m.nom.clone(), fichier.clone(), m.ligne, m.colonne),
                None => positions.push((m.nom.clone(), fichier.clone(), m.ligne, m.colonne)),
            }
        }

        // Écriture finale de l'InfoClasse (`info.prete = True` + signature du symbole).
        let nom_classe = c.nom.clone();
        let mut etat = self.etat.borrow_mut();
        if let Some(info) = etat.classes.get_mut(&nom_classe) {
            info.champs = champs;
            info.defauts = defauts;
            info.methodes = methodes;
            info.statiques = statiques;
            info.constantes = constantes;
            info.abstraites = abstraites;
            info.descriptions = descriptions;
            info.positions = positions;
            info.prete = true;
            if info.symbole.is_some() {
                let signature = info.signature();
                if let Some(symbole) = &mut info.symbole {
                    symbole.description = signature;
                }
            }
        }
        Ok(())
    }
}

// =============================================================== instructions

impl Verificateur {
    /// `instruction(instr)` — dispatch par variante (le Python fait
    /// `getattr(self, "i_" + type(instr).__name__)`) ; `Ok(true)` = l'instruction
    /// termine toujours le bloc (retourner / arreter).
    pub fn instruction(&mut self, instr: &Instr) -> Result<bool, ErreurNck> {
        match instr {
            Instr::DeclEnum(_) => Ok(false),
            Instr::DeclMultiple(d) => self.i_decl_multiple(d),
            Instr::AffectationMultiple(a) => self.i_affectation_multiple(a),
            Instr::DeclVariable(d) => self.i_decl_variable(d),
            Instr::Affectation(a) => self.i_affectation(a),
            Instr::ExprInstr(e) => self.i_expr_instr(e),
            Instr::Bloc(b) => self.i_bloc(b),
            Instr::Si(s) => self.i_si(s),
            Instr::TantQue(t) => self.i_tant_que(t),
            Instr::Pour(p) => self.i_pour(p),
            Instr::DeclFonction(f) => self.i_decl_fonction(f),
            Instr::DeclClasse(c) => self.i_decl_classe(c),
            Instr::Essayer(e) => self.i_essayer(e),
            Instr::Lever(l) => self.i_lever(l),
            Instr::Importer(imp) => self.i_importer(imp),
            Instr::Selon(s) => self.i_selon(s),
            Instr::Retourner(r) => self.i_retourner(r),
            Instr::Arreter(a) => self.i_arreter(a),
            Instr::Continuer(c) => self.i_continuer(c),
        }
    }

    /// `i_DeclClasse(c)` — défauts des champs, constantes (déduction ou
    /// vérification), corps des méthodes. L'`InfoClasse` vient de la
    /// pré-déclaration (noms de classes uniques → `classes[nom]` ≡ `c.info`).
    fn i_decl_classe(&mut self, c: &DeclClasse) -> Result<bool, ErreurNck> {
        // Valeurs par défaut des champs.
        for champ in &c.champs {
            if let Some(defaut) = &champ.defaut {
                let t = self.expression(defaut)?;
                // `champ.type` (annoté par `_signatures_classe`) : re-résolution
                // — même valeur (résolution pure, classes déjà déclarées).
                let type_champ = self.resoudre_type(&champ.type_annot)?;
                if !compatible(&t, &type_champ) {
                    let (l, col) = defaut.position();
                    return Err(self.erreur(
                        format!(
                            "le champ '{}' est de type {}, mais sa valeur par défaut est un {}",
                            champ.nom, type_champ, t
                        ),
                        l,
                        col,
                    ));
                }
            }
        }
        // Constantes : déduction ou vérification.
        // Particularité Python conservée : `info.constantes.get(nom)` confond
        // « absente » et « présente sans annotation » (valeur `None`) — les deux
        // déclenchent la déduction.
        for cst in &c.constantes {
            // Invariant parseur : une constante a toujours `= valeur`.
            let t = self
                .expression(
                    cst.valeur
                        .as_ref()
                        .expect("invariant parseur : constante avec '=' valeur"),
                )?
                .clone();
            let attendu = {
                let etat = self.etat.borrow();
                etat
                    .classes
                    .get(&c.nom)
                    .and_then(|i| i.constante(&cst.nom))
                    .flatten()
            };
            let t_final = match attendu {
                None => {
                    if t == *nul() || t == *rien() || t == *liste_vide() {
                        return Err(self.erreur(
                            format!(
                                "impossible de déduire le type de la constante '{}' : précisez-le",
                                cst.nom
                            ),
                            cst.ligne,
                            cst.colonne,
                        ));
                    }
                    t.clone()
                }
                Some(attendu) => {
                    if !compatible(&t, &attendu) {
                        let (l, col) = cst
                            .valeur
                            .as_ref()
                            .map(|v| v.position())
                            .unwrap_or((cst.ligne, cst.colonne));
                        return Err(self.erreur(
                            format!(
                                "la constante '{}' est de type {}, mais reçoit un {}",
                                cst.nom, attendu, t
                            ),
                            l,
                            col,
                        ));
                    }
                    attendu
                }
            };
            let description = format!(
                "constante {}.{}: {}",
                c.nom,
                cst.nom,
                t_final
            );
            let fichier = self.fichier.clone();
            let nom_cst = cst.nom.clone();
            let mut etat = self.etat.borrow_mut();
            if let Some(info) = etat.classes.get_mut(&c.nom) {
                // `info.constantes[nom] = t` (déduction ou confirmation).
                let mut pose = false;
                for (n, t_c) in info.constantes.iter_mut() {
                    if *n == nom_cst {
                        *t_c = Some(t_final.clone());
                        pose = true;
                        break;
                    }
                }
                if !pose {
                    info.constantes.push((nom_cst.clone(), Some(t_final.clone())));
                }
                match info.descriptions.iter().position(|(n, _)| *n == nom_cst) {
                    Some(i) => info.descriptions[i] = (nom_cst.clone(), description),
                    None => info.descriptions.push((nom_cst.clone(), description)),
                }
                match info.positions.iter().position(|(n, _, _, _)| *n == nom_cst) {
                    Some(i) => {
                        info.positions[i] = (nom_cst.clone(), fichier, cst.ligne, cst.colonne)
                    }
                    None => info
                        .positions
                        .push((nom_cst.clone(), fichier, cst.ligne, cst.colonne)),
                }
            }
        }
        // Corps des méthodes.
        let (type_soi, type_parent) = {
            let etat = self.etat.borrow();
            let info = etat.classes.get(&c.nom).expect("classe pré-déclarée");
            let parent = info
                .parent
                .as_ref()
                .and_then(|pn| etat.classes.get(pn))
                .map(|p| p.type_.clone());
            (info.type_.clone(), parent)
        };
        let ancienne = self.classe_courante.replace(type_soi.clone());
        for m in &c.methodes {
            self.verifier_decorateurs(m)?;
            if m.statique {
                self.verifier_fonction(m, None, None)?;
            } else if m.corps.is_some() {
                self.verifier_fonction(m, Some(type_soi.clone()), type_parent.clone())?;
            }
        }
        self.classe_courante = ancienne;
        // Annotations P3 lues par l'interpréteur : `c.info`, réduit aux deux
        // champs qu'il lit (`info.type.ancetres` et `info.abstraites`), et
        // `ch.type` (le type résolu de chaque champ — Python le pose dans
        // `_signatures_classe`, déjà joué ici).
        let (ancetres, abstraites) = {
            let etat = self.etat.borrow();
            let info = etat.classes.get(&c.nom).expect("classe pré-déclarée");
            (
                info.type_.ancetres().to_vec(),
                info.abstraites.iter().cloned().collect(),
            )
        };
        let cle = cle_instr(c.ligne, c.colonne, D_DECL_CLASSE);
        self.annotations.ecrire(cle, |ann| {
            ann.ancetres = Some(ancetres);
            ann.abstraites = Some(abstraites);
        });
        for champ in &c.champs {
            let type_champ = self.resoudre_type(&champ.type_annot)?;
            let cle_champ = cle_instr(champ.ligne, champ.colonne, D_CHAMP);
            self.annotations
                .ecrire(cle_champ, |ann| ann.type_ = Some(type_champ.clone()));
        }
        Ok(false)
    }

    /// `_verifier_decorateurs(f)` — chaque décorateur est une fonction
    /// (arité 1, retour fonction ou quelconque).
    fn verifier_decorateurs(&mut self, f: &DeclFonction) -> Result<(), ErreurNck> {
        for d in &f.decorateurs {
            let (ld, cd) = d.position();
            let td = self.expression(d)?;
            if td == *quelconque() {
                continue;
            }
            let cf = match td.comme_fonction() {
                Some(cf) => cf.clone(),
                None => {
                    return Err(self.erreur(
                        format!("un décorateur doit être une fonction, mais '@' reçoit un {}", td),
                        ld,
                        cd,
                    ))
                }
            };
            if cf.minimum() > 1 || cf.maximum().map(|m| m < 1).unwrap_or(false) {
                return Err(self.erreur(
                    format!(
                        "un décorateur doit accepter exactement 1 argument (la fonction décorée), mais celui-ci : {}",
                        td
                    ),
                    ld,
                    cd,
                ));
            }
            if *cf.retour == *rien() {
                return Err(self.erreur(
                    "un décorateur doit retourner une fonction (celle qui remplacera la fonction décorée)"
                        .to_string(),
                    ld,
                    cd,
                ));
            }
            if *cf.retour != *quelconque() && !cf.retour.est_fonction() {
                return Err(self.erreur(
                    format!(
                        "un décorateur doit retourner une fonction, mais celui-ci retourne un {}",
                        cf.retour
                    ),
                    ld,
                    cd,
                ));
            }
        }
        Ok(())
    }

    /// `affinements(e)` — (types affinés si vraie, si fausse) pour une
    /// condition : reconnaît `x == nul`, `x != nul`, `non …`, `a et b`, `a ou b`.
    fn affinements(&mut self, e: &Expr) -> (BTreeMap<String, Type>, BTreeMap<String, Type>) {
        if let Expr::Binaire(b) = e {
            if b.op == "==" || b.op == "!=" {
                let ident: &str = match (&*b.droite, &*b.gauche) {
                    (Expr::Litteral(dl), Expr::Identifiant(g))
                        if matches!(dl.valeur, ValeurLitteral::Nul) =>
                    {
                        &g.nom
                    }
                    (Expr::Identifiant(d), Expr::Litteral(gl))
                        if matches!(gl.valeur, ValeurLitteral::Nul) =>
                    {
                        &d.nom
                    }
                    _ => return (BTreeMap::new(), BTreeMap::new()),
                };
                let sym = match self.chercher(ident) {
                    Some(s) => s,
                    None => return (BTreeMap::new(), BTreeMap::new()),
                };
                if !est_optionnel(&sym.type_) {
                    return (BTreeMap::new(), BTreeMap::new());
                }
                let precis = BTreeMap::from([(ident.to_string(), sans_nul(&sym.type_))]);
                return if b.op == "!=" {
                    (precis, BTreeMap::new())
                } else {
                    (BTreeMap::new(), precis)
                };
            }
        }
        if let Expr::Unaire(u) = e {
            if u.op == "non" {
                let (v, f) = self.affinements(&u.operande);
                return (f, v);
            }
        }
        if let Expr::Logique(l) = e {
            let (v1, f1) = self.affinements(&l.gauche);
            let (v2, f2) = self.affinements(&l.droite);
            if l.op == "et" {
                let mut vrai = v1;
                for (k, t) in v2 {
                    vrai.insert(k, t);
                }
                let faux: BTreeMap<String, Type> = f1
                    .into_iter()
                    .filter(|(k, t)| f2.get(k).map(|t2| t2 == t).unwrap_or(false))
                    .collect();
                return (vrai, faux);
            }
            let vrai: BTreeMap<String, Type> = v1
                .into_iter()
                .filter(|(k, t)| v2.get(k).map(|t2| t2 == t).unwrap_or(false))
                .collect();
            let mut faux = f1;
            for (k, t) in f2 {
                faux.insert(k, t);
            }
            return (vrai, faux);
        }
        (BTreeMap::new(), BTreeMap::new())
    }

    /// `affiner(precis)` — décline dans la portée courante des copies affinées
    /// des symboles (`T?` devient `T`). Écriture directe (pas de vérification
    /// « déjà déclaré », comme le Python).
    fn affiner(&mut self, precis: &BTreeMap<String, Type>) {
        for (nom, t) in precis {
            let sym = match self.chercher(nom) {
                Some(s) => s,
                None => continue,
            };
            let mut copie = Symbole::nouveau(t.clone());
            copie.constante = sym.constante;
            copie.initialisee = true;
            copie.genre = sym.genre.clone();
            copie.description = sym.description.clone();
            copie.position = sym.position;
            copie.fichier = sym.fichier.clone();
            copie.type_declare = Some(sym.type_declare.clone().unwrap_or_else(|| sym.type_.clone()));
            if let Some(niveau) = self.portee.last_mut() {
                niveau.symboles.insert(nom.clone(), copie);
            }
        }
    }

    /// `bloc(bloc, precis=None)` — vérifie un bloc ; `Ok(true)` s'il termine
    /// toujours (retourner / arreter).
    fn bloc(&mut self, bloc: &Bloc, precis: Option<&BTreeMap<String, Type>>) -> Result<bool, ErreurNck> {
        self.ouvrir(false);
        if let Some(p) = precis {
            if !p.is_empty() {
                self.affiner(p);
            }
        }
        self.pre_declarer_fonctions(&bloc.instructions)?;
        let mut termine = false;
        for instr in &bloc.instructions {
            if termine {
                let (l, c) = position_instr(instr);
                return Err(self.erreur(
                    "code inatteignable : l'instruction précédente quitte toujours le bloc".to_string(),
                    l,
                    c,
                ));
            }
            termine = self.instruction(instr)?;
        }
        self.fermer();
        Ok(termine)
    }

    /// `condition(e, mot)` — la condition doit être un booléen (ou quelconque).
    fn condition(&mut self, e: &Expr, mot: &str) -> Result<(), ErreurNck> {
        let t = self.expression(e)?;
        if t != *booleen() && t != *quelconque() {
            let (l, c) = e.position();
            return Err(self.erreur(
                format!("la condition de '{}' doit être un booleen, mais c'est un {}", mot, t),
                l,
                c,
            ));
        }
        Ok(())
    }

    /// `typer(e, attendu)` — comme [`expression`][Self::expression], mais
    /// transmet le type attendu (typage contextuel des fonctions anonymes et
    /// des conditionnelles) via l'annotation `e.attendu`.
    fn typer(&mut self, e: &Expr, attendu: Option<&Type>) -> Result<Type, ErreurNck> {
        if let (Expr::FonctionAnonyme(_), Some(a)) = (e, attendu) {
            if a.est_fonction() {
                let cle = cle_expr(e);
                self.annotations.ecrire(cle, |ann| ann.type_attendu = Some(a.clone()));
            }
        } else if let (Expr::Conditionnelle(_), Some(a)) = (e, attendu) {
            let cle = cle_expr(e);
            self.annotations.ecrire(cle, |ann| ann.type_attendu = Some(a.clone()));
        }
        self.expression(e)
    }

    /// `_types_multiples(valeurs, n, noeud)` — types des n valeurs d'une
    /// affectation multiple (n expressions, ou une liste à déstructurer).
    ///
    /// Invariant parseur : `len(valeurs)` vaut 1 ou n (sinon « N variables mais
    /// M valeurs » au parsing).
    fn types_multiples(&mut self, valeurs: &[Expr], n: usize) -> Result<Vec<Type>, ErreurNck> {
        if valeurs.len() == n {
            let mut types = Vec::with_capacity(n);
            for v in valeurs {
                types.push(self.expression(v)?);
            }
            for (v, t) in valeurs.iter().zip(types.iter()) {
                if *t == *rien() {
                    let (l, c) = v.position();
                    return Err(self.erreur(
                        "cette valeur est le résultat d'une fonction qui ne retourne rien".to_string(),
                        l,
                        c,
                    ));
                }
            }
            return Ok(types);
        }
        let premiere = valeurs
            .first()
            .expect("invariant parseur : déstructuration avec au moins une valeur");
        let t = self.expression(premiere)?;
        if t == *quelconque() {
            return Ok(vec![quelconque().clone(); n]);
        }
        if !est_liste(&t) {
            let (l, c) = premiere.position();
            return Err(self.erreur(
                format!(
                    "pour déstructurer, la valeur doit être une liste (de {} éléments), mais c'est un {}",
                    n, t
                ),
                l,
                c,
            ));
        }
        let elem = element_de(&t);
        let elem = if elem.nom() == "?" { quelconque().clone() } else { elem };
        Ok(vec![elem; n])
    }

    /// `i_DeclMultiple(d)` — `variable a, b = 1, 2` ou déstructuration.
    fn i_decl_multiple(&mut self, d: &DeclMultiple) -> Result<bool, ErreurNck> {
        let types = self.types_multiples(&d.valeurs, d.noms.len())?;
        for ((nom, t), pos) in d.noms.iter().zip(types.iter()).zip(d.positions.iter()) {
            if *t == *nul() {
                return Err(self.erreur(
                    format!(
                        "impossible de déduire le type de '{}' depuis 'nul' : utilisez une déclaration simple avec un type",
                        nom
                    ),
                    d.ligne,
                    d.colonne,
                ));
            }
            let mut t = t.clone();
            if t == *liste_vide() {
                t = liste_de(quelconque());
            } else if t == *dico_vide() {
                t = dico_de(quelconque(), quelconque());
            }
            // Python : `faux = Identifiant(nom, pos) ; faux.position_nom = pos ;
            // declarer(nom, t, faux, d.constante)` — déclaré à la position du nom.
            self.declarer(nom, t, pos.0, pos.1, d.constante, true, None, "")?;
        }
        // `d.types` : annotation lue par l'interpréteur (P3), qui la compare à
        // chaque valeur au runtime. `d.constante` n'est pas lus par
        // l'interpréteur : les constantes sont refusées à la vérification.
        let cle = cle_instr(d.ligne, d.colonne, D_DECL_MULTIPLE);
        self.annotations
            .ecrire(cle, |ann| ann.types = Some(types.clone()));
        Ok(false)
    }

    /// `i_AffectationMultiple(a)` — `a, b = b, a`.
    fn i_affectation_multiple(&mut self, a: &AffectationMultiple) -> Result<bool, ErreurNck> {
        let mut cibles_types: Vec<Type> = Vec::new();
        for c in &a.cibles {
            if let Expr::Identifiant(ident) = c {
                let sym = match self.chercher(&ident.nom) {
                    Some(s) => s,
                    None => {
                        return Err(self.erreur(
                            format!("variable '{}' inconnue", ident.nom),
                            ident.ligne,
                            ident.colonne,
                        ))
                    }
                };
                if sym.constante {
                    return Err(self.erreur(
                        format!("'{}' est une constante : impossible de la modifier", ident.nom),
                        ident.ligne,
                        ident.colonne,
                    ));
                }
                self.enregistrer(ident.ligne, ident.colonne, &ident.nom, Some(&sym), false, None);
                self.mut_symbole(&ident.nom, |s| s.initialisee = true);
                let t = sym.type_declare.clone().unwrap_or_else(|| sym.type_.clone());
                // `c.type = …` : annotation lue par l'interpréteur (P3).
                let cle = cle_expr(c);
                self.annotations.ecrire(cle, |ann| ann.type_ = Some(t.clone()));
                cibles_types.push(t);
            } else {
                cibles_types.push(self.expression(c)?);
            }
        }
        let types = self.types_multiples(&a.valeurs, a.cibles.len())?;
        for ((c, tc), tv) in a.cibles.iter().zip(cibles_types.iter()).zip(types.iter()) {
            if !compatible(tv, tc) {
                let nom_cible = match c {
                    Expr::Identifiant(i) => i.nom.clone(),
                    Expr::Membre(m) => m.nom.clone(),
                    _ => "cette cible".to_string(),
                };
                return Err(self.erreur(
                    format!(
                        "impossible d'affecter un {} à '{}' de type {}{}",
                        tv,
                        nom_cible,
                        tc,
                        Self::aide_optionnel(tv)
                    ),
                    a.ligne,
                    a.colonne,
                ));
            }
        }
        // `a.types = cibles_types` : annotation lue par l'interpréteur (P3).
        let cle = cle_instr(a.ligne, a.colonne, D_AFFECTATION_MULTIPLE);
        self.annotations
            .ecrire(cle, |ann| ann.types = Some(cibles_types.clone()));
        Ok(false)
    }

    /// `i_DeclVariable(d)` — déclaration typée ou déduite.
    fn i_decl_variable(&mut self, d: &DeclVariable) -> Result<bool, ErreurNck> {
        let mut t_annot: Option<Type> = None;
        if let Some(a) = &d.type_annot {
            let t = self.resoudre_type(a)?;
            if t == *rien() {
                return Err(self.erreur(
                    "une variable ne peut pas être de type 'rien'".to_string(),
                    a.ligne,
                    a.colonne,
                ));
            }
            t_annot = Some(t);
        }
        // `d.verif_runtime` : annotation P3 (interpréteur), hors périmètre P2.
        if let Some(valeur) = &d.valeur {
            let t_val = self.typer(valeur, t_annot.as_ref())?;
            if t_val == *rien() {
                let (l, c) = valeur.position();
                return Err(self.erreur(
                    format!(
                        "la variable '{}' reçoit le résultat d'une fonction qui ne retourne rien",
                        d.nom
                    ),
                    l,
                    c,
                ));
            }
            match t_annot {
                None => {
                    if t_val == *nul() {
                        return Err(self.erreur(
                            format!(
                                "impossible de déduire le type de '{}' depuis 'nul' : précisez le type",
                                d.nom
                            ),
                            d.ligne,
                            d.colonne,
                        ));
                    }
                    if t_val == *liste_vide() {
                        t_annot = Some(liste_de(quelconque()));
                    } else if t_val == *dico_vide() {
                        t_annot = Some(dico_de(quelconque(), quelconque()));
                    } else {
                        t_annot = Some(t_val.clone());
                    }
                }
                Some(ref annot) => {
                    if !compatible(&t_val, annot) {
                        let (l, c) = valeur.position();
                        return Err(self.erreur(
                            format!(
                                "'{}' est de type {}, mais reçoit un {}{}",
                                d.nom,
                                annot,
                                t_val,
                                Self::aide_optionnel(&t_val)
                            ),
                            l,
                            c,
                        ));
                    }
                }
            }
            // Python : `d.verif_runtime = (t_val == QUELCONQUE and t_annot !=
            // QUELCONQUE)` — annotation lue par l'interpréteur (P3). Seule la
            // valeur `vrai` est écrite : l'interpréteur traite l'absence comme
            // `False`.
            if t_val == *quelconque() {
                let typed = t_annot.as_ref().expect("invariant : type résolu");
                if typed != quelconque() {
                    let cle = cle_instr(d.ligne, d.colonne, D_DECL_VARIABLE);
                    self.annotations
                        .ecrire(cle, |ann| ann.verif_runtime = Some(true));
                }
            }
        }
        // Invariant parseur : « un type (': entier') ou une valeur ('= ...') ».
        let t_annot =
            t_annot.expect("invariant parseur : variable avec type ou valeur");
        // `d.type` : annotation lue par l'interpréteur (P3). (`d.verif_runtime`
        // est écrite plus haut, seulement quand elle vaut `vrai`.)
        let cle = cle_instr(d.ligne, d.colonne, D_DECL_VARIABLE);
        let type_declare = t_annot.clone();
        self.annotations
            .ecrire(cle, |ann| ann.type_ = Some(type_declare));
        let (d_ligne, d_colonne) = d.position_nom.unwrap_or((d.ligne, d.colonne));
        self.declarer_a(
            &d.nom,
            t_annot,
            d.ligne,
            d.colonne,
            d_ligne,
            d_colonne,
            d.constante,
            d.valeur.is_some(),
            None,
            "",
        )?;
        Ok(false)
    }

    /// `i_Affectation(a)` — `x = 1`, `x += 1`, `dico["k"] = …`, `obj.champ = …`.
    fn i_affectation(&mut self, a: &Affectation) -> Result<bool, ErreurNck> {
        let t_cible: Type;
        // `sym_affine` (Python : la référence du symbole, si `type_declare`) —
        // E3 : l'affinement `T?` → `T` ne tient plus si la valeur ne l'est pas.
        let mut sym_affine: Option<String> = None;
        if let Expr::Identifiant(ident) = &*a.cible {
            let sym = match self.chercher(&ident.nom) {
                Some(s) => s,
                None => {
                    return Err(self.erreur(
                        format!("variable '{}' inconnue", ident.nom),
                        ident.ligne,
                        ident.colonne,
                    ))
                }
            };
            self.enregistrer(ident.ligne, ident.colonne, &ident.nom, Some(&sym), false, None);
            if sym.constante {
                return Err(self.erreur(
                    format!("'{}' est une constante : impossible de la modifier", ident.nom),
                    ident.ligne,
                    ident.colonne,
                ));
            }
            t_cible = sym.type_declare.clone().unwrap_or_else(|| sym.type_.clone());
            // `a.cible.type = t_cible` : annotation lue par l'interpréteur (P3).
            let cle = cle_expr(&a.cible);
            self.annotations.ecrire(cle, |ann| ann.type_ = Some(t_cible.clone()));
            if sym.type_declare.is_some() {
                sym_affine = Some(ident.nom.clone());
            }
            if a.op != "=" && !sym.initialisee {
                return Err(self.erreur(
                    format!("'{}' est utilisée avant d'avoir reçu une valeur", ident.nom),
                    ident.ligne,
                    ident.colonne,
                ));
            }
            self.mut_symbole(&ident.nom, |s| s.initialisee = true);
        } else if let Expr::Membre(membre) = &*a.cible {
            t_cible = self.expression(&a.cible)?;
            // `t_obj = a.cible.objet.type` (annoté par `expression(a.cible)`).
            let t_obj = self
                .annotations
                .type_noeud(&cle_expr(&membre.objet))
                .expect("objet typé par expression(cible)");
            if t_obj.est_module() {
                return Err(self.erreur(
                    format!(
                        "impossible de modifier '{}' depuis l'extérieur du module '{}'",
                        membre.nom,
                        t_obj.nom()
                    ),
                    membre.ligne,
                    membre.colonne,
                ));
            }
            if t_obj.est_classe() {
                let est_methode = self
                    .etat
                    .borrow()
                    .classes
                    .get(t_obj.nom())
                    .map(|i| i.methode(&membre.nom).is_some())
                    .unwrap_or(false);
                if est_methode {
                    return Err(self.erreur(
                        format!("'{}' est une méthode : impossible de la modifier", membre.nom),
                        membre.ligne,
                        membre.colonne,
                    ));
                }
            }
        } else {
            // Invariant parseur : `assert isinstance(a.cible, Index)`.
            let index = match &*a.cible {
                Expr::Index(i) => i,
                _ => {
                    return Err(self.erreur(
                        "cette cible d'affectation est invalide".to_string(),
                        a.ligne,
                        a.colonne,
                    ))
                }
            };
            t_cible = self.expression(&a.cible)?;
            // `t_conteneur = a.cible.cible.type` (annoté par `expression(a.cible)`).
            let t_conteneur = self
                .annotations
                .type_noeud(&cle_expr(&index.cible))
                .expect("conteneur typé par expression(cible)");
            if t_conteneur == *texte() {
                return Err(self.erreur(
                    "un texte ne peut pas être modifié caractère par caractère".to_string(),
                    index.ligne,
                    index.colonne,
                ));
            }
        }
        let t_val = self.typer(&a.valeur, Some(&t_cible))?;
        let t_res = if a.op == "=" {
            t_val.clone()
        } else {
            // `self.type_binaire(a.op[0], …)` — premier caractère de l'opérateur.
            let op0: String = a.op.chars().take(1).collect();
            self.type_binaire(&op0, &t_cible, &t_val, a.ligne, a.colonne)?
        };
        if t_res == *rien() {
            let (l, c) = a.valeur.position();
            return Err(self.erreur(
                "affectation d'une valeur de type 'rien'".to_string(),
                l,
                c,
            ));
        }
        if !compatible(&t_res, &t_cible) {
            let (l, c) = a.valeur.position();
            return Err(self.erreur(
                format!(
                    "impossible d'affecter un {} à une cible de type {}{}",
                    t_res,
                    t_cible,
                    Self::aide_optionnel(&t_res)
                ),
                l,
                c,
            ));
        }
        // E3 : l'affinement `T?` → `T` ne tient plus si la valeur ne l'est pas.
        if let Some(nom) = sym_affine {
            let reinitialiser = {
                let sym = self.chercher(&nom);
                match sym {
                    Some(sym) => !compatible(&t_res, &sym.type_),
                    None => false,
                }
            };
            if reinitialiser {
                self.mut_symbole(&nom, |s| {
                    if let Some(td) = s.type_declare.clone() {
                        s.type_ = td;
                    }
                });
            }
        }
        // `a.verif_runtime` / `a.type` : annotations lues par l'interpréteur
        // (P3). `a.verif_runtime` n'est écrit que quand il vaut `vrai` (Python :
        // `(t_res == QUELCONQUE and t_cible != QUELCONQUE)`).
        if t_res == *quelconque() && t_cible != *quelconque() {
            let cle = cle_instr(a.ligne, a.colonne, D_AFFECTATION);
            self.annotations
                .ecrire(cle, |ann| ann.verif_runtime = Some(true));
        }
        let cle = cle_instr(a.ligne, a.colonne, D_AFFECTATION);
        let type_cible = t_cible.clone();
        self.annotations
            .ecrire(cle, |ann| ann.type_ = Some(type_cible));
        Ok(false)
    }

    /// `i_ExprInstr(e)` — expression seule : seule la forme appel (ou le mode
    /// REPL) est autorisée.
    fn i_expr_instr(&mut self, e: &ExprInstr) -> Result<bool, ErreurNck> {
        if !matches!(&*e.expr, Expr::Appel(_)) && !self.mode_repl {
            let t = self.expression(&e.expr)?;
            return Err(self.erreur(
                format!(
                    "cette expression de type {} n'a aucun effet (oubli d'une affectation ou d'un appel ?)",
                    t
                ),
                e.ligne,
                e.colonne,
            ));
        }
        self.expression(&e.expr)?;
        Ok(false)
    }

    /// `i_Bloc(b)`.
    fn i_bloc(&mut self, b: &Bloc) -> Result<bool, ErreurNck> {
        self.bloc(b, None)
    }

    /// `i_Si(s)` — avec affinement des types par la condition.
    fn i_si(&mut self, s: &Si) -> Result<bool, ErreurNck> {
        self.condition(&s.condition, "si")?;
        let (si_vrai, si_faux) = self.affinements(&s.condition);
        let t1 = self.bloc(&s.alors, Some(&si_vrai))?;
        let t2;
        match &s.sinon {
            None => {
                if t1 && !si_faux.is_empty() {
                    // `si x == nul: retourner fin` → x est précis ensuite
                    self.affiner(&si_faux);
                }
                return Ok(false);
            }
            Some(BrancheSinon::Si(inner)) => {
                self.ouvrir(false);
                self.affiner(&si_faux);
                t2 = self.i_si(inner)?;
                self.fermer();
            }
            Some(BrancheSinon::Bloc(b)) => {
                t2 = self.bloc(b, Some(&si_faux))?;
            }
        }
        if t1 && !t2 && !si_faux.is_empty() {
            self.affiner(&si_faux);
        }
        if t2 && !t1 && !si_vrai.is_empty() {
            self.affiner(&si_vrai);
        }
        Ok(t1 && t2)
    }

    /// `i_TantQue(t)`.
    fn i_tant_que(&mut self, t: &TantQue) -> Result<bool, ErreurNck> {
        self.condition(&t.condition, "tantque")?;
        let (si_vrai, _) = self.affinements(&t.condition);
        self.profondeur_boucle += 1;
        self.bloc(&t.corps, Some(&si_vrai))?;
        self.profondeur_boucle -= 1;
        // `tantque vrai:` sans 'arreter' ne rend jamais la main : ce qui suit
        // est inatteignable.
        if let Expr::Litteral(l) = &*t.condition {
            if matches!(l.valeur, ValeurLitteral::Booleen(true)) && !contient_arret(&t.corps) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `i_Pour(p)` — `pour x dans …`, `pour i, x dans …`, `pour cle, valeur dans dico`.
    fn i_pour(&mut self, p: &Pour) -> Result<bool, ErreurNck> {
        let t_it = self.expression(&p.iterable)?;
        let t_var = if t_it == *texte() {
            texte().clone()
        } else if est_liste(&t_it) {
            element_de(&t_it)
        } else if est_dico(&t_it) {
            cle_de(&t_it) // on parcourt les clés
        } else if t_it == *quelconque() {
            quelconque().clone()
        } else if t_it == *entier() {
            entier().clone() // `pour i dans 10` équivaut à intervalle(10)
        } else {
            let (l, c) = p.iterable.position();
            return Err(self.erreur(
                format!("impossible de parcourir une valeur de type {}", t_it),
                l,
                c,
            ));
        };
        // `p.type_iterable` : annotation lue par l'interpréteur (P3).
        self.ouvrir(false);
        let (p_ligne, p_colonne) = p.position_nom.unwrap_or((p.ligne, p.colonne));
        if let Some(variable2) = &p.variable2 {
            let (t1, t2) = if est_dico(&t_it) {
                (cle_de(&t_it), valeur_de(&t_it))
            } else if t_it == *quelconque() {
                (quelconque().clone(), quelconque().clone())
            } else {
                (entier().clone(), t_var.clone()) // pour indice, element dans liste/texte
            };
            if p.variable == *variable2 {
                return Err(self.erreur(
                    format!("les deux variables de la boucle ont le même nom '{}'", p.variable),
                    p.ligne,
                    p.colonne,
                ));
            }
            self.declarer_a(&p.variable, t1, p.ligne, p.colonne, p_ligne, p_colonne, false, true, None, "")?;
            // `position_nom2` (attribut dynamique absent de l'AST gelé) : le
            // Python repositionne le 2e symbole ; ici il reste sur `p` —
            // divergence limitée aux enregistrements d'éditeur (documenté).
            // Python : le second symbole porte `position_nom2` s'il existe.
            let (v2_ligne, v2_colonne) = p
                .position_nom2
                .or(p.position_nom)
                .unwrap_or((p.ligne, p.colonne));
            self.declarer_a(variable2, t2, p.ligne, p.colonne, v2_ligne, v2_colonne, false, true, None, "")?;
        } else {
            self.declarer_a(&p.variable, t_var, p.ligne, p.colonne, p_ligne, p_colonne, false, true, None, "")?;
        }
        self.profondeur_boucle += 1;
        self.bloc(&p.corps, None)?;
        self.profondeur_boucle -= 1;
        self.fermer();
        Ok(false)
    }

    /// `i_DeclFonction(f)` — fonction de niveau principal (ou de bloc).
    fn i_decl_fonction(&mut self, f: &DeclFonction) -> Result<bool, ErreurNck> {
        // Python : « fonction non pré-déclarée (ne devrait pas arriver) » —
        // structurellement impossible ici : `verifier_programme` et `bloc`
        // pré-déclarent toutes les `DeclFonction` de leur liste avant passage.
        if f.corps.is_none() {
            return Err(self.erreur(
                "une fonction abstraite n'est possible que dans une classe".to_string(),
                f.ligne,
                f.colonne,
            ));
        }
        self.verifier_decorateurs(f)?;
        self.verifier_fonction(f, None, None)
    }

    /// `_verifier_fonction(f, soi, parent)` — corps d'une fonction ou méthode.
    ///
    /// Python lit `f.type` (posé en pré-déclaration) ; ici la signature est
    /// re-résolue — même valeur (résolution pure après pré-déclaration).
    fn verifier_fonction(
        &mut self,
        f: &DeclFonction,
        soi: Option<Type>,
        parent: Option<Type>,
    ) -> Result<bool, ErreurNck> {
        let t = self.type_fonction_decl(f)?;
        let cf = t
            .comme_fonction()
            .expect("type_fonction_decl produit un type fonction")
            .clone();
        // Valeurs par défaut : typées dans la portée ENCADRANTE (avant d'ouvrir
        // la portée de la fonction) — ordre du Python conservé.
        for (p, tp) in f.parametres.iter().zip(cf.parametres.iter()) {
            if let Some(defaut) = &p.defaut {
                let td = self.expression(defaut)?;
                if !compatible(&td, tp) {
                    let (l, c) = defaut.position();
                    return Err(self.erreur(
                        format!(
                            "la valeur par défaut du paramètre '{}' doit être un {}, mais c'est un {}",
                            p.nom, tp, td
                        ),
                        l,
                        c,
                    ));
                }
            }
        }
        let ancien_retour = self
            .type_retour_attendu
            .replace(cf.retour.as_ref().clone());
        let ancienne_boucle = std::mem::replace(&mut self.profondeur_boucle, 0);
        self.ouvrir(true);
        // `ligne_fin` (attribut dynamique absent de l'AST gelé) : le Python
        // retombe sur `f.ligne`.
        self.pile_fonctions.push((f.ligne, f.ligne));
        if let Some(soi) = soi {
            let description = format!("soi: {}", soi);
            let (soi_ligne, soi_colonne) = f.position_nom.unwrap_or((f.ligne, f.colonne));
            self.declarer_a("soi", soi, f.ligne, f.colonne, soi_ligne, soi_colonne, true, true, Some("soi"), &description)?;
        }
        if let Some(parent) = parent {
            let description = format!("parent: {}", parent);
            let (soi_ligne, soi_colonne) = f.position_nom.unwrap_or((f.ligne, f.colonne));
            self.declarer_a(
                "parent",
                parent,
                f.ligne,
                f.colonne,
                soi_ligne,
                soi_colonne,
                true,
                true,
                Some("parent"),
                &description,
            )?;
        }
        let mut noms: BTreeSet<String> = BTreeSet::new();
        for (p, tp) in f.parametres.iter().zip(cf.parametres.iter()) {
            if noms.contains(&p.nom) {
                return Err(self.erreur(
                    format!("paramètre '{}' en double", p.nom),
                    p.ligne,
                    p.colonne,
                ));
            }
            if *tp == *rien() {
                return Err(self.erreur(
                    "un paramètre ne peut pas être de type 'rien'".to_string(),
                    p.ligne,
                    p.colonne,
                ));
            }
            noms.insert(p.nom.clone());
            self.declarer(&p.nom, tp.clone(), p.ligne, p.colonne, false, true, Some("paramètre"), "")?;
        }
        // Les appelants vérifient `corps` avant d'appeler (i_decl_fonction :
        // erreur « abstraite » ; i_decl_classe : `elif m.corps is not None`).
        let corps = f
            .corps
            .as_ref()
            .expect("invariant appelant : corps présent");
        let termine = self.bloc(corps, None)?;
        self.pile_fonctions.pop();
        self.fermer();
        if *cf.retour != *rien() && !termine {
            return Err(self.erreur(
                format!(
                    "la fonction '{}' doit retourner un {} dans tous les cas (il manque un 'retourner' à la fin ?)",
                    f.nom, cf.retour
                ),
                f.ligne,
                f.colonne,
            ));
        }
        self.type_retour_attendu = ancien_retour;
        self.profondeur_boucle = ancienne_boucle;
        Ok(false)
    }

    /// `i_Retourner(r)`.
    fn i_retourner(&mut self, r: &Retourner) -> Result<bool, ErreurNck> {
        let attendu = match &self.type_retour_attendu {
            Some(t) => t.clone(),
            None => {
                return Err(self.erreur(
                    "'retourner' en dehors d'une fonction".to_string(),
                    r.ligne,
                    r.colonne,
                ))
            }
        };
        if attendu == inferer() {
            let valeur = match &r.valeur {
                Some(v) => v,
                None => {
                    // `r.verif_runtime = False` : annotation P3.
                    return Ok(true);
                }
            };
            let t = self.expression(valeur)?;
            if t == *rien() {
                let (l, c) = valeur.position();
                return Err(self.erreur(
                    "'retourner' reçoit le résultat d'une fonction qui ne retourne rien".to_string(),
                    l,
                    c,
                ));
            }
            self.inference_retour.push(t);
            return Ok(true);
        }
        let valeur = match &r.valeur {
            Some(v) => v,
            None => {
                if attendu != *rien() {
                    return Err(self.erreur(
                        format!(
                            "cette fonction doit retourner un {}, mais 'retourner' est vide",
                            attendu
                        ),
                        r.ligne,
                        r.colonne,
                    ));
                }
                return Ok(true);
            }
        };
        let t = self.typer(valeur, Some(&attendu))?;
        if attendu == *rien() {
            let (l, c) = valeur.position();
            return Err(self.erreur(
                "cette fonction ne retourne rien ('rien') : utilisez 'retourner' sans valeur".to_string(),
                l,
                c,
            ));
        }
        if !compatible(&t, &attendu) {
            let (l, c) = valeur.position();
            return Err(self.erreur(
                format!(
                    "la fonction doit retourner un {}, mais retourne un {}{}",
                    attendu,
                    t,
                    Self::aide_optionnel(&t)
                ),
                l,
                c,
            ));
        }
        // `r.verif_runtime` / `r.type_attendu` : annotations P3. Python pose
        // `type_attendu` inconditionnellement sur ce chemin, mais l'interpréteur
        // ne le lit que sous `verif_runtime` — d'où l'écriture conditionnelle.
        if t == *quelconque() && attendu != *quelconque() {
            let cle = cle_instr(r.ligne, r.colonne, D_RETOURNER);
            let attendu_annotation = attendu.clone();
            self.annotations.ecrire(cle, |ann| {
                ann.verif_runtime = Some(true);
                ann.type_attendu = Some(attendu_annotation);
            });
        }
        Ok(true)
    }
}

// ---- suite des instructions (chunk 5c) ----

impl Verificateur {
    /// `i_Essayer(e)`.
    fn i_essayer(&mut self, e: &Essayer) -> Result<bool, ErreurNck> {
        let mut termine = self.bloc(&e.corps, None)?;
        for cl in &e.clauses {
            let t = match &cl.type_annot {
                Some(a) => self.resoudre_type(a)?,
                None => type_erreur().clone(),
            };
            if !(t.est_classe() && t.herite_de("Erreur")) {
                let (l, c) = match &cl.type_annot {
                    Some(a) => (a.ligne, a.colonne),
                    None => (cl.ligne, cl.colonne),
                };
                return Err(self.erreur(
                    format!(
                        "'attraper' attend une classe d'erreur (héritant de Erreur), mais {} fourni",
                        t
                    ),
                    l,
                    c,
                ));
            }
            // `cl.type = t` : annotation lue par l'interpréteur (P3) — le nom
            // de la classe attrapée (`cl.type.nom` côté Python).
            let cle = cle_instr(cl.ligne, cl.colonne, D_ATTRAPER);
            let type_attendu = t.clone();
            self.annotations
                .ecrire(cle, |ann| ann.type_ = Some(type_attendu));
            self.ouvrir(false);
            let (cl_ligne, cl_colonne) = cl.position_nom.unwrap_or((cl.ligne, cl.colonne));
            self.declarer_a(&cl.variable, t, cl.ligne, cl.colonne, cl_ligne, cl_colonne, false, true, None, "")?;
            termine = self.bloc(&cl.corps, None)? && termine;
            self.fermer();
        }
        if let Some(enfin) = &e.enfin {
            if self.bloc(enfin, None)? {
                termine = true;
            }
        }
        Ok(termine)
    }

    /// `i_Lever(l)` — un texte ou une erreur (classe héritant de Erreur).
    ///
    /// Python : `l.est_texte = (t == TEXTE)` — annotation lue par
    /// l'interpréteur (P3), hors périmètre P2.
    fn i_lever(&mut self, l: &Lever) -> Result<bool, ErreurNck> {
        let t = self.expression(&l.valeur)?;
        if t == *texte() || t == *quelconque() || (t.est_classe() && t.herite_de("Erreur")) {
            return Ok(true);
        }
        let (lv, cv) = l.valeur.position();
        Err(self.erreur(
            format!(
                "'lever' attend un texte ou une erreur (classe héritant de Erreur), mais {} fourni",
                t
            ),
            lv,
            cv,
        ))
    }

    /// `i_Importer(imp)` — vérifie le module importé (sous-vérificateur partagé)
    /// et déclare ses exportations.
    ///
    /// Les erreurs « module/paquet introuvable » appartiennent au crochet
    /// [`ResolveurModules`] (P5) ; celui-ci lève l'`ErreurType` lui-même.
    fn i_importer(&mut self, imp: &Importer) -> Result<bool, ErreurNck> {
        if !self.est_racine() {
            return Err(self.erreur(
                "'importer' doit être placé au niveau principal du fichier (pas dans une fonction ou un bloc)".to_string(),
                imp.ligne,
                imp.colonne,
            ));
        }
        let (chemin, est_natif_gui, module_existant) = {
            let mut etat = self.etat.borrow_mut();
            let resolveur = etat
                .resolveur
                .as_ref()
                .ok_or_else(|| self.erreur(
                    "aucun résolveur de modules n'est branché (import impossible)".to_string(),
                    imp.ligne,
                    imp.colonne,
                ))?
                .clone();
            let m = resolveur
                .borrow_mut()
                .resoudre(&imp.chemin, &self.fichier, imp.ligne, imp.colonne)?;
            if etat.en_cours.iter().any(|c| *c == m.chemin) {
                let mut cycle: Vec<String> = etat
                    .en_cours
                    .iter()
                    .map(|c| basename_os(c).to_string())
                    .collect();
                cycle.push(basename_os(&m.chemin).to_string());
                return Err(self.erreur(
                    format!("import circulaire : {}", cycle.join(" -> ")),
                    imp.ligne,
                    imp.colonne,
                ));
            }
            let est_natif_gui = m.natif.as_deref() == Some("gui");
            let module_existant = etat.modules.get(&m.chemin).cloned();
            // `Chargeur.resoudre` enregistre le module dans `modules` (miroir) :
            // une seconde résolution du même chemin réutilise l'entrée existante.
            etat
                .modules
                .entry(m.chemin.clone())
                .or_insert_with(|| m.clone());
            (m.chemin.clone(), est_natif_gui, module_existant)
        };
        // Cycle : `en_cours` est poussé pendant la vérification du module
        // (dépilement garanti, comme le `finally` du Python).
        self.etat.borrow_mut().en_cours.push(chemin.clone());
        let resultat = self.verifier_module_importe(&chemin, est_natif_gui, module_existant);
        self.etat.borrow_mut().en_cours.pop();
        let exports = resultat?;

        // `imp.module = m` : annotation lue par l'interpréteur (P3).
        if let Some(noms) = &imp.noms {
            for nom in noms {
                let sym = match exports.get(nom) {
                    Some(s) => s.clone(),
                    None => {
                        let mut dispo: Vec<&str> = exports.keys().map(|k| k.as_str()).collect();
                        dispo.sort_unstable();
                        let liste = if dispo.is_empty() {
                            "aucun".to_string()
                        } else {
                            dispo.join(", ")
                        };
                        return Err(self.erreur(
                            format!(
                                "le module \"{}\" ne définit pas '{}' (disponibles : {})",
                                imp.chemin, nom, liste
                            ),
                            imp.ligne,
                            imp.colonne,
                        ));
                    }
                };
                if !sym.initialisee {
                    return Err(self.erreur(
                        format!("'{}' n'a pas de valeur dans le module \"{}\"", nom, imp.chemin),
                        imp.ligne,
                        imp.colonne,
                    ));
                }
                self.declarer(nom, sym.type_, imp.ligne, imp.colonne, true, true, Some(&sym.genre), &sym.description)?;
            }
        } else {
            let alias = imp
                .alias
                .clone()
                .unwrap_or_else(|| nom_module(&imp.chemin));
            // Python : `imp.alias = alias` — annotation P3.
            let module = Type::module(
                &nom_module(&imp.chemin),
                &chemin,
            );
            let description = format!("module {} (\"{}\")", alias, imp.chemin);
            self.declarer(&alias, module, imp.ligne, imp.colonne, true, true, Some("module"), &description)?;
        }
        Ok(false)
    }

    /// Vérifie (ou charge, pour `gui`) le module importé et rend ses
    /// exportations (miroir du bloc `if not m.verifie` de `i_Importer`).
    ///
    /// `module_existant` : l'entrée du même chemin dans la table des modules
    /// (None = première rencontre) ; `verifie` est porté par cette entrée.
    fn verifier_module_importe(
        &mut self,
        chemin_module: &str,
        est_natif_gui: bool,
        module_existant: Option<ModuleCharge>,
    ) -> Result<BTreeMap<String, Symbole>, ErreurNck> {
        if module_existant.as_ref().map(|m| m.verifie).unwrap_or(false) {
            return Ok(module_existant.expect("vérifié ci-dessus").exports);
        }
        let (exports, programme_module, annotations_module) = if est_natif_gui {
            // `from .gui import EXPORTS` → hooks P7.
            let hook = self
                .etat
                .borrow()
                .exports_gui
                .as_ref()
                .ok_or_else(|| self.erreur(
                    "le module natif 'gui' n'est pas disponible (aucun crochet exports_gui)".to_string(),
                    0,
                    0,
                ))?
                .clone();
            let mut exports = BTreeMap::new();
            for (nom, export) in hook() {
                let mut sym = Symbole::nouveau(export.type_);
                sym.constante = true;
                sym.genre = "fonction".to_string();
                sym.description = export.signature;
                sym.fichier = chemin_module.to_string();
                exports.insert(nom, sym);
            }
            (exports, None, None)
        } else {
            // `self.chargeur.charger_programme(m)` : `parser(m.source or "",
            // m.chemin)` puis sous-vérificateur partagé.
            let (source, fichier_module) = {
                let etat = self.etat.borrow();
                let m = etat
                    .modules
                    .get(chemin_module)
                    .or_else(|| module_existant.as_ref())
                    .expect("le module est dans la table après résolution")
                    .clone();
                (m.source.clone().unwrap_or_default(), chemin_module.to_string())
            };
            let parseur = self
                .etat
                .borrow()
                .parseur
                .as_ref()
                .ok_or_else(|| self.erreur(
                    "aucun parseur n'est branché (module import impossible)".to_string(),
                    0,
                    0,
                ))?
                .clone();
            let prog = parseur.parser(&source, &fichier_module)?;
            // Sous-vérificateur avec l'état partagé (classes, enums, modules,
            // classe_fichier) — Python : `Verificateur(m.chemin, chargeur=…,
            // classes=…)` ; une erreur remonte telle quelle (fichier = chemin
            // du module) et l'import n'est pas marqué vérifié.
            let mut sous = Verificateur::avec(&fichier_module, false, self.etat.clone());
            sous.verifier_programme(&prog)?;
            let mut exports = BTreeMap::new();
            for (nom, sym) in sous.portee.first().expect("racine poussée").symboles.iter() {
                if natifs().contains_key(nom.as_str()) || nom == "Erreur" {
                    continue;
                }
                exports.insert(nom.clone(), sym.clone());
            }
            // **P3** : le module vérifié est mis en cache avec son programme et
            // ses annotations — Python partage les mêmes objets (`m.programme`,
            // attributs posés sur les nœuds) entre le vérificateur et
            // l'interpréteur.
            (exports, Some(prog), Some(sous.annotations().clone()))
        };
        let mut etat = self.etat.borrow_mut();
        let entree = etat
            .modules
            .entry(chemin_module.to_string())
            .or_insert_with(|| ModuleCharge::nouveau(chemin_module.to_string()));
        entree.exports = exports.clone();
        if programme_module.is_some() {
            entree.programme = programme_module;
            entree.annotations = annotations_module;
        }
        entree.verifie = true;
        Ok(exports)
    }

    /// `i_Selon(s)`.
    fn i_selon(&mut self, s: &Selon) -> Result<bool, ErreurNck> {
        let t = self.expression(&s.sujet)?;
        if t == *rien() {
            let (l, c) = s.sujet.position();
            return Err(self.erreur(
                "'selon' ne peut pas porter sur une valeur de type 'rien'".to_string(),
                l,
                c,
            ));
        }
        let mut termine = true;
        let mut couverts: BTreeSet<String> = BTreeSet::new();
        let est_enum = t.est_enumeration();
        for cas in &s.cas {
            for v in &cas.valeurs {
                let tv = self.expression(v)?;
                if t != *quelconque() && tv != *quelconque() && !compatible(&tv, &t) && !compatible(&t, &tv) {
                    let (l, c) = v.position();
                    return Err(self.erreur(
                        format!("ce 'cas' ({}) ne peut jamais correspondre à un {}", tv, t),
                        l,
                        c,
                    ));
                }
                if est_enum {
                    if let Expr::Membre(membre) = v {
                        if couverts.contains(&membre.nom) {
                            let (l, c) = v.position();
                            return Err(self.erreur(
                                format!("le cas '{}.{}' est traité deux fois", t.nom(), membre.nom),
                                l,
                                c,
                            ));
                        }
                        couverts.insert(membre.nom.clone());
                    }
                }
            }
            termine = self.bloc(&cas.corps, None)? && termine;
        }
        match &s.sinon {
            None => {
                if est_enum {
                    let manquants: Vec<String> = t
                        .valeurs()
                        .iter()
                        .filter(|v| !couverts.contains(*v))
                        .map(|v| format!("{}.{}", t.nom(), v))
                        .collect();
                    if !manquants.is_empty() {
                        return Err(self.erreur(
                            format!(
                                "ce 'selon' sur {} n'est pas complet : il manque {} (ajoutez les cas manquants ou un 'sinon')",
                                t.nom(),
                                manquants.join(", ")
                            ),
                            s.ligne,
                            s.colonne,
                        ));
                    }
                    return Ok(termine);
                }
                Ok(false)
            }
            Some(sinon) => Ok(self.bloc(sinon, None)? && termine),
        }
    }

    /// `i_Arreter(a)`.
    fn i_arreter(&mut self, a: &Arreter) -> Result<bool, ErreurNck> {
        if self.profondeur_boucle == 0 {
            return Err(self.erreur(
                "'arreter' en dehors d'une boucle".to_string(),
                a.ligne,
                a.colonne,
            ));
        }
        Ok(true)
    }

    /// `i_Continuer(c)`.
    fn i_continuer(&mut self, c: &Continuer) -> Result<bool, ErreurNck> {
        if self.profondeur_boucle == 0 {
            return Err(self.erreur(
                "'continuer' en dehors d'une boucle".to_string(),
                c.ligne,
                c.colonne,
            ));
        }
        Ok(true)
    }
}

// ================================================================= expressions

impl Verificateur {
    /// `expression(e)` — dispatch par variante ; écrit `e.type = t` dans la
    /// table d'annotations (Python : attribut dynamique sur le nœud).
    pub fn expression(&mut self, e: &Expr) -> Result<Type, ErreurNck> {
        let t = match e {
            Expr::Litteral(n) => self.e_litteral(n)?,
            Expr::TexteFormate(n) => self.e_texte_formate(n)?,
            Expr::ListeLit(n) => self.e_liste_lit(n)?,
            Expr::DicoLit(n) => self.e_dico_lit(n)?,
            Expr::Identifiant(n) => self.e_identifiant(n)?,
            Expr::Unaire(n) => self.e_unaire(n)?,
            Expr::Binaire(n) => self.e_binaire(n)?,
            Expr::Logique(n) => self.e_logique(n)?,
            Expr::Appel(n) => self.e_appel(n)?,
            Expr::Index(n) => self.e_index(n)?,
            Expr::Membre(n) => self.e_membre(n)?,
            Expr::FonctionAnonyme(n) => self.e_fonction_anonyme(n)?,
            Expr::Conditionnelle(n) => self.e_conditionnelle(n)?,
            Expr::Etalement(n) => self.e_etalement(n)?,
        };
        let cle = cle_expr(e);
        self.annotations.ecrire(cle, |ann| ann.type_ = Some(t.clone()));
        Ok(t)
    }

    /// `e_Litteral(l)` — Python teste `v is None` (→ NUL), puis bool, int,
    /// float, sinon texte ; [`ValeurLitteral`] porte déjà le discriminant.
    fn e_litteral(&mut self, l: &Litteral) -> Result<Type, ErreurNck> {
        Ok(match &l.valeur {
            ValeurLitteral::Entier(_) => entier().clone(),
            ValeurLitteral::Reel(_) => reel().clone(),
            ValeurLitteral::Texte(_) => texte().clone(),
            ValeurLitteral::Booleen(_) => booleen().clone(),
            ValeurLitteral::Nul => nul().clone(),
        })
    }

    /// `e_TexteFormate(t)` — les parties interpolées doivent produire une valeur.
    fn e_texte_formate(&mut self, t: &TexteFormate) -> Result<Type, ErreurNck> {
        for partie in &t.parties {
            if let PartieAst::Code(expr) = partie {
                if self.expression(expr)? == *rien() {
                    let (l, c) = expr.position();
                    return Err(self.erreur(
                        "cette expression ne produit aucune valeur (type 'rien')".to_string(),
                        l,
                        c,
                    ));
                }
            }
        }
        Ok(texte().clone())
    }

    /// `e_ListeLit(l)` — unification des éléments ; `rien`/`nul` interdits.
    fn e_liste_lit(&mut self, l: &ListeLit) -> Result<Type, ErreurNck> {
        if l.elements.is_empty() {
            return Ok(liste_vide().clone());
        }
        let mut t = self.expression(&l.elements[0])?;
        for element in &l.elements[1..] {
            let te = self.expression(element)?;
            t = unifier(&t, &te);
        }
        if t == *rien() || t == *nul() {
            return Err(self.erreur(
                "une liste ne peut pas contenir de valeurs 'rien' ou 'nul'".to_string(),
                l.ligne,
                l.colonne,
            ));
        }
        Ok(liste_de(&t))
    }

    /// `e_DicoLit(d)` — clés restreintes (TYPES_CLES, quelconque, énumération) ;
    /// valeurs sans `rien`/`nul`.
    fn e_dico_lit(&mut self, d: &DicoLit) -> Result<Type, ErreurNck> {
        if d.entrees.is_empty() {
            return Ok(dico_vide().clone());
        }
        let mut tk: Option<Type> = None;
        let mut tv: Option<Type> = None;
        for (cle, valeur) in &d.entrees {
            let k = self.expression(cle)?;
            if !types_cles().iter().any(|t| **t == k)
                && k != *quelconque()
                && !k.est_enumeration()
            {
                let (l, c) = cle.position();
                return Err(self.erreur(
                    format!(
                        "une clé de dictionnaire doit être un texte, un entier ou un booleen, pas un {}",
                        k
                    ),
                    l,
                    c,
                ));
            }
            let v = self.expression(valeur)?;
            if v == *rien() || v == *nul() {
                let (l, c) = valeur.position();
                return Err(self.erreur(
                    "un dictionnaire ne peut pas contenir de valeurs 'rien' ou 'nul'".to_string(),
                    l,
                    c,
                ));
            }
            tk = Some(match tk {
                None => k,
                Some(t) => unifier(&t, &k),
            });
            tv = Some(match tv {
                None => v,
                Some(t) => unifier(&t, &v),
            });
        }
        Ok(dico_de(
            tk.as_ref().expect("entrees non vides"),
            tv.as_ref().expect("entrees non vides"),
        ))
    }

    /// `e_Identifiant(i)` — avec la règle E3 : depuis une fermeture, la
    /// variable peut avoir changé → retour au type déclaré.
    fn e_identifiant(&mut self, i: &Identifiant) -> Result<Type, ErreurNck> {
        let sym = self.chercher(&i.nom);
        if let Some(sym) = &sym {
            if sym.type_declare.is_some() && !self.visible_dans_fonction(&i.nom) {
                // depuis une fermeture, la variable peut avoir changé : on
                // revient au type déclaré (E3)
                self.enregistrer(i.ligne, i.colonne, &i.nom, Some(sym), false, None);
                return Ok(sym
                    .type_declare
                    .clone()
                    .expect("type_declare vérifié ci-dessus"));
            }
        }
        let sym = match sym {
            None => {
                if i.nom == "parent" {
                    return Err(self.erreur(
                        "'parent' ne s'utilise que dans une méthode d'une classe qui 'herite' d'une autre"
                            .to_string(),
                        i.ligne,
                        i.colonne,
                    ));
                }
                return Err(self.erreur(
                    format!("variable '{}' inconnue", i.nom),
                    i.ligne,
                    i.colonne,
                ));
            }
            Some(s) => s,
        };
        self.enregistrer(i.ligne, i.colonne, &i.nom, Some(&sym), false, None);
        if !sym.initialisee {
            return Err(self.erreur(
                format!("'{}' est utilisée avant d'avoir reçu une valeur", i.nom),
                i.ligne,
                i.colonne,
            ));
        }
        Ok(sym.type_.clone())
    }

    /// `e_Unaire(u)` — `non` (booléen) et `-` (nombre).
    fn e_unaire(&mut self, u: &Unaire) -> Result<Type, ErreurNck> {
        let t = self.expression(&u.operande)?;
        if u.op == "non" {
            if t != *booleen() && t != *quelconque() {
                return Err(self.erreur(
                    format!("'non' attend un booleen, mais reçoit un {}", t),
                    u.ligne,
                    u.colonne,
                ));
            }
            return Ok(booleen().clone());
        }
        if t == *quelconque() {
            return Ok(quelconque().clone());
        }
        if !est_numerique(&t) {
            return Err(self.erreur(
                format!("'-' attend un nombre, mais reçoit un {}", t),
                u.ligne,
                u.colonne,
            ));
        }
        Ok(t)
    }

    /// `e_Etalement(e)` — `...liste`.
    fn e_etalement(&mut self, e: &Etalement) -> Result<Type, ErreurNck> {
        let t = self.expression(&e.valeur)?;
        if t != *quelconque() && !est_liste(&t) {
            return Err(self.erreur(
                format!("'...' s'applique à une liste, mais reçoit un {}", t),
                e.ligne,
                e.colonne,
            ));
        }
        Ok(t)
    }

    /// `e_Binaire(b)` — `type_binaire(op, tg, td, b)`.
    fn e_binaire(&mut self, b: &Binaire) -> Result<Type, ErreurNck> {
        let tg = self.expression(&b.gauche)?;
        let td = self.expression(&b.droite)?;
        self.type_binaire(&b.op, &tg, &td, b.ligne, b.colonne)
    }

    /// `e_Logique(l)` — `a et b` / `a ou b`, avec affinement de la droite
    /// (`x != nul et f(x)` : à droite de 'et', x est précis).
    fn e_logique(&mut self, l: &Logique) -> Result<Type, ErreurNck> {
        let t = self.expression(&l.gauche)?;
        if t != *booleen() && t != *quelconque() {
            let (lg, cg) = l.gauche.position();
            return Err(self.erreur(
                format!("'{}' attend des booleens, mais reçoit un {}", l.op, t),
                lg,
                cg,
            ));
        }
        let (si_vrai, si_faux) = self.affinements(&l.gauche);
        let precis = if l.op == "et" { si_vrai } else { si_faux };
        self.ouvrir(false);
        self.affiner(&precis);
        let t = self.expression(&l.droite)?;
        self.fermer();
        if t != *booleen() && t != *quelconque() {
            let (ld, cd) = l.droite.position();
            return Err(self.erreur(
                format!("'{}' attend des booleens, mais reçoit un {}", l.op, t),
                ld,
                cd,
            ));
        }
        Ok(booleen().clone())
    }

    /// `e_Index(i)` — accès dico (clé), texte/liste (entier).
    fn e_index(&mut self, i: &Index) -> Result<Type, ErreurNck> {
        let tc = self.expression(&i.cible)?;
        let ti = self.expression(&i.index)?;
        if est_dico(&tc) {
            let cle = cle_de(&tc);
            if !compatible(&ti, &cle) {
                let (l, c) = i.index.position();
                return Err(self.erreur(
                    format!("la clé doit être un {}, mais c'est un {}", cle, ti),
                    l,
                    c,
                ));
            }
            return Ok(valeur_de(&tc));
        }
        if tc == *quelconque() {
            return Ok(quelconque().clone());
        }
        if ti != *entier() && ti != *quelconque() {
            let (l, c) = i.index.position();
            return Err(self.erreur(
                format!("l'index doit être un entier, mais c'est un {}", ti),
                l,
                c,
            ));
        }
        if tc == *texte() {
            return Ok(texte().clone());
        }
        if est_liste(&tc) {
            return Ok(element_de(&tc));
        }
        // second test QUELCONQUE du Python : inchangeable (inatteignable),
        // conservé pour la parité.
        if tc == *quelconque() {
            return Ok(quelconque().clone());
        }
        Err(self.erreur(
            format!("impossible d'indexer une valeur de type {}", tc),
            i.ligne,
            i.colonne,
        ))
    }
}

// ---- suite des expressions (chunk 6b) : membres ----

/// Nom de l'objet d'un `Membre` quand il est nommable (Identifiant ou autre
/// Membre) — Python : `m.objet.nom` (Identifiant et Membre ont `.nom`).
fn nom_objet_membre(m: &Membre) -> Option<String> {
    match &*m.objet {
        Expr::Identifiant(i) => Some(i.nom.clone()),
        Expr::Membre(mb) => Some(mb.nom.clone()),
        _ => None,
    }
}

impl Verificateur {
    /// `e_Membre(m)` — `objet.champ` / `objet.methode` (valeur, pas appel) /
    /// `module.fonction` / `Classe.statique` / `Enum.valeur`.
    fn e_membre(&mut self, m: &Membre) -> Result<Type, ErreurNck> {
        let t = self.expression(&m.objet)?;
        let (ml, mc) = (m.ligne, m.colonne);
        if t == *quelconque() {
            return Ok(quelconque().clone());
        }

        // -- module importé.
        if t.est_module() {
            let exports = {
                let etat = self.etat.borrow();
                etat.modules.get(t.chemin()).map(|module| module.exports.clone())
            };
            let exports = match exports {
                // Python : KeyError sur `modules[t.chemin]` — inatteignable
                // (le module est enregistré à la résolution) ; erreur de filet.
                Some(exports) => exports,
                None => {
                    return Err(self.erreur(
                        format!("le module '{}' est inconnu", t.nom()),
                        ml,
                        mc,
                    ))
                }
            };
            return match exports.get(&m.nom) {
                Some(sym) => {
                    self.enregistrer(ml, mc, &m.nom, Some(sym), false, None);
                    Ok(sym.type_.clone())
                }
                None => {
                    let mut dispo: Vec<&str> = exports.keys().map(|k| k.as_str()).collect();
                    dispo.sort_unstable();
                    let liste = if dispo.is_empty() {
                        "aucun".to_string()
                    } else {
                        dispo.join(", ")
                    };
                    Err(self.erreur(
                        format!(
                            "le module '{}' ne définit pas '{}' (disponibles : {})",
                            t.nom(),
                            m.nom,
                            liste
                        ),
                        ml,
                        mc,
                    ))
                }
            }
        // -- énumération elle-même (`Couleur`, `mon_module.Couleur`) : valeurs
        //    et `.valeurs`.
        } else if t == type_meta_enum() {
            let te = nom_objet_membre(m)
                .and_then(|nom| self.etat.borrow().enums.get(&nom).cloned());
            if let Some(te) = te {
                if let Some(indice) = te.valeurs().iter().position(|v| *v == m.nom) {
                    let mut sym = Symbole::nouveau(te.clone());
                    sym.constante = true;
                    sym.genre = "constante".to_string();
                    sym.description = format!(
                        "{}.{} (valeur {} de l'énumération)",
                        te.nom(),
                        m.nom,
                        indice
                    );
                    self.enregistrer(ml, mc, &m.nom, Some(&sym), false, None);
                    return Ok(te);
                }
                if m.nom == "valeurs" {
                    return Ok(liste_de(&te));
                }
                return Err(self.erreur(
                    format!(
                        "l'énumération '{}' n'a pas de valeur '{}' (valeurs : {})",
                        te.nom(),
                        m.nom,
                        te.valeurs().join(", ")
                    ),
                    ml,
                    mc,
                ));
            }
            // condition Python non satisfaite → chute vers le test « non-classe ».
            if !t.est_classe() {
                return self.membre_inconnu(&t, m, ml, mc);
            }
            unreachable!("type_meta_enum n'est pas un TypeClasse")
        // -- valeur d'énumération : `.nom` / `.indice`.
        } else if t.est_enumeration() {
            if m.nom == "nom" {
                return Ok(texte().clone());
            }
            if m.nom == "indice" {
                return Ok(entier().clone());
            }
            return Err(self.erreur(
                format!(
                    "une valeur de '{}' n'a que '.nom' (texte) et '.indice' (entier), pas '.{}'",
                    t.nom(),
                    m.nom
                ),
                ml,
                mc,
            ));
        // -- classe elle-même : méthodes statiques et constantes.
        } else if t == type_meta_classe() {
            let info = match &*m.objet {
                Expr::Identifiant(i) => {
                    self.etat.borrow().classes.get(&i.nom).cloned()
                }
                _ => None,
            };
            if let Some(info) = info {
                let est_statique = info.statiques.iter().any(|(n, _)| *n == m.nom);
                let est_constante = info.constante(&m.nom).is_some();
                if est_statique || est_constante {
                    let (fichier_opt, pl, pc) = info.position_brute(&m.nom);
                    let t_membre = info
                        .statique(&m.nom)
                        .cloned()
                        .or_else(|| info.constante(&m.nom).flatten())
                        // Constante sans annotation, consultée avant sa
                        // déduction (`i_DeclClasse`) : Python propage un type
                        // `None` (état dégénéré, injoignable par le parcours
                        // normal) ; ici, `quelconque` (divergence documentée).
                        .unwrap_or_else(|| quelconque().clone());
                    let mut sym = Symbole::nouveau(t_membre);
                    sym.constante = true;
                    sym.genre = if est_statique { "statique" } else { "constante" }.to_string();
                    sym.description = info.description(&m.nom).unwrap_or(&m.nom).to_string();
                    sym.position = (pl, pc);
                    sym.fichier = fichier_opt.unwrap_or(self.fichier.as_str()).to_string();
                    self.enregistrer(ml, mc, &m.nom, Some(&sym), false, None);
                    return Ok(sym.type_);
                }
                if info
                    .methodes
                    .iter()
                    .any(|(n, _)| *n == m.nom)
                    || info.champs.iter().any(|(n, _)| *n == m.nom)
                {
                    return Err(self.erreur(
                        format!(
                            "'{}' est un membre d'objet : il faut un objet '{}' pour y accéder (ou déclarez la méthode 'statique')",
                            m.nom, info.nom
                        ),
                        ml,
                        mc,
                    ));
                }
                let mut noms: Vec<&str> = info
                    .statiques
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .chain(info.constantes.iter().map(|(n, _)| n.as_str()))
                    .collect();
                noms.sort_unstable();
                let dispo = if noms.is_empty() {
                    "aucun".to_string()
                } else {
                    noms.join(", ")
                };
                return Err(self.erreur(
                    format!(
                        "la classe '{}' n'a pas de méthode statique ni de constante '{}' (disponibles : {})",
                        info.nom, m.nom, dispo
                    ),
                    ml,
                    mc,
                ));
            }
            // condition Python non satisfaite → chute vers le test « non-classe ».
            if !t.est_classe() {
                return self.membre_inconnu(&t, m, ml, mc);
            }
            unreachable!("type_meta_classe n'est pas un TypeClasse")
        // -- type sans champ ni méthode (texte, entier, liste…).
        } else if !t.est_classe() {
            return self.membre_inconnu(&t, m, ml, mc);
        }

        // -- instance de classe.
        let info = {
            let etat = self.etat.borrow();
            etat
                .classes
                .get(t.nom())
                .cloned()
                // Python : KeyError — inatteignable (toute TypeClasse vient
                // d'une déclaration enregistrée).
                .expect("classe enregistrée")
        };
        if m.nom.starts_with('_')
            && (info.champ(&m.nom).is_some() || info.methode(&m.nom).is_some())
        {
            let autorise = matches!(&*m.objet, Expr::Identifiant(i) if i.nom == "soi" || i.nom == "parent");
            if !autorise {
                return Err(self.erreur(
                    format!(
                        "'{}' est privé (son nom commence par '_') : accessible seulement via 'soi.{}' dans les méthodes de '{}'",
                        m.nom,
                        m.nom,
                        t.nom()
                    ),
                    ml,
                    mc,
                ));
            }
        }
        if info.champ(&m.nom).is_some() || info.methode(&m.nom).is_some() {
            let (fichier_opt, pl, pc) = info.position_brute(&m.nom);
            let est_champ = info.champ(&m.nom).is_some();
            let t_membre = info
                .champ(&m.nom)
                .cloned()
                .or_else(|| info.methode(&m.nom).cloned())
                .expect("membre présent");
            let mut sym = Symbole::nouveau(t_membre);
            sym.genre = if est_champ { "champ" } else { "méthode" }.to_string();
            sym.description = info.description(&m.nom).unwrap_or(&m.nom).to_string();
            sym.position = (pl, pc);
            sym.fichier = fichier_opt.unwrap_or(self.fichier.as_str()).to_string();
            self.enregistrer(ml, mc, &m.nom, Some(&sym), false, None);
        }
        if let Some(tc) = info.champ(&m.nom) {
            return Ok(tc.clone());
        }
        if let Some(tm) = info.methode(&m.nom) {
            return Ok(tm.clone());
        }
        let proches: Vec<String> = info
            .champs
            .iter()
            .chain(info.methodes.iter())
            .map(|(n, _)| n.clone())
            .filter(|n| n.to_lowercase() == m.nom.to_lowercase())
            .collect();
        let aide = match proches.first() {
            Some(p) => format!(" (vouliez-vous dire '{}' ?)", p),
            None => String::new(),
        };
        Err(self.erreur(
            format!(
                "la classe '{}' n'a pas de champ ni de méthode '{}'{}",
                t.nom(),
                m.nom,
                aide
            ),
            ml,
            mc,
        ))
    }

    /// Message commun « type sans champ ni méthode » (chute des branches
    /// meta-enum / meta-classe du Python).
    fn membre_inconnu(&self, t: &Type, m: &Membre, ml: usize, mc: usize) -> Result<Type, ErreurNck> {
        let dispo = methodes_par_type().get(t.nom()).copied();
        if let Some(dispo) = dispo {
            if dispo.contains(&m.nom.as_str()) {
                return Err(self.erreur(
                    format!(
                        "'{}' est une méthode : il faut l'appeler avec des parenthèses, ex : .{}()",
                        m.nom, m.nom
                    ),
                    ml,
                    mc,
                ));
            }
        }
        Err(self.erreur(
            format!(
                "une valeur de type {} n'a pas de champ ni de méthode ('.{}'){}",
                t,
                m.nom,
                Self::aide_optionnel(t)
            ),
            ml,
            mc,
        ))
    }
}

// ---- suite des expressions (chunk 6c) : appels ----

impl Verificateur {
    /// `e_Appel(a)` — construction, méthode native, fonction native ou appel
    /// générique (dans cet ordre, comme le Python).
    fn e_appel(&mut self, a: &Appel) -> Result<Type, ErreurNck> {
        // 1. construction via un identifiant de classe.
        if let Expr::Identifiant(ident) = &*a.cible {
            let sym = self.chercher(&ident.nom);
            if let Some(sym) = &sym {
                if sym.type_ == type_meta_classe()
                    && self.etat.borrow().classes.contains_key(&ident.nom)
                {
                    let info = self
                        .etat
                        .borrow()
                        .classes
                        .get(&ident.nom)
                        .cloned()
                        .expect("présente");
                    return self.e_construction(a, &info);
                }
            }
        }
        // 2. cible Membre : construction via module, ou méthode native.
        if let Expr::Membre(membre) = &*a.cible {
            let t_obj = self.expression(&membre.objet)?;
            if t_obj.est_module() {
                let sym = {
                    let etat = self.etat.borrow();
                    etat
                        .modules
                        .get(t_obj.chemin())
                        .and_then(|module| module.exports.get(&membre.nom).cloned())
                };
                if let Some(sym) = &sym {
                    if sym.type_ == type_meta_classe()
                        && self.etat.borrow().classes.contains_key(&membre.nom)
                    {
                        let info = self
                            .etat
                            .borrow()
                            .classes
                            .get(&membre.nom)
                            .cloned()
                            .expect("présente");
                        return self.e_construction(a, &info);
                    }
                }
            }
            // `base = t_obj.nom` sauf classe/module/fonction/énumération.
            let base = if t_obj.est_classe()
                || t_obj.est_module()
                || t_obj.est_fonction()
                || t_obj.est_enumeration()
            {
                None
            } else {
                Some(t_obj.nom())
            };
            if let Some(b) = base {
                if methodes_par_type().contains_key(b) {
                    return self.e_methode_native(a, &t_obj);
                }
            }
        }
        // 3. arguments nommés hors construction.
        if let Some((_, valeur)) = a.nommes.first() {
            let (l, c) = valeur.position();
            return Err(self.erreur(
                "les arguments nommés ('nom = valeur') ne sont possibles que pour créer un objet (ex : Personne(nom = \"Awa\"))"
                    .to_string(),
                l,
                c,
            ));
        }
        // 4. fonction native (identifiant au type `natif`).
        if let Expr::Identifiant(ident) = &*a.cible {
            let est_natif = natifs().contains_key(ident.nom.as_str())
                && self
                    .chercher(&ident.nom)
                    .map(|sym| sym.type_ == type_natif())
                    .unwrap_or(false);
            if est_natif {
                let natif = natifs()
                    .get(ident.nom.as_str())
                    .expect("présence vérifiée ci-dessus");
                // `a.cible.type = Type("natif")` : annotation P3.
                let cle = cle_expr(&a.cible);
                self.annotations
                    .ecrire(cle, |ann| ann.type_ = Some(type_natif().clone()));
                let sym = self.chercher(&ident.nom);
                self.enregistrer(
                    ident.ligne,
                    ident.colonne,
                    &ident.nom,
                    sym.as_ref(),
                    false,
                    None,
                );
                if a.arguments.iter().any(|arg| matches!(arg, Expr::Etalement(_))) {
                    return Err(self.erreur(
                        format!("'...' n'est pas possible avec la fonction native '{}'", ident.nom),
                        a.ligne,
                        a.colonne,
                    ));
                }
                let mut types: Vec<Type> = Vec::with_capacity(a.arguments.len());
                for (i, arg) in a.arguments.iter().enumerate() {
                    // Python : 0-based ici (1-based dans `e_MethodeNative`) —
                    // incohérence conservée (voir [`Natif::attendu`]).
                    let attendu = natif.attendu.map(|f| f(i, &types)).flatten();
                    types.push(self.typer(arg, attendu.as_ref())?);
                }
                for (arg, t) in a.arguments.iter().zip(types.iter()) {
                    if *t == *rien() {
                        let (l, c) = arg.position();
                        return Err(self.erreur(
                            "cet argument est le résultat d'une fonction qui ne retourne rien"
                                .to_string(),
                            l,
                            c,
                        ));
                    }
                }
                // `a.natif` : annotation P3 — l'interpréteur appelle la native
                // directement (par son nom). `a.verifs_runtime` n'est pas lu par
                // l'interpréteur : les natives font leurs propres contrôles.
                let cle = cle_expr_pos(a.ligne, a.colonne, D_APPEL);
                let nom_natif = natif.nom.to_string();
                self.annotations
                    .ecrire(cle, |ann| ann.natif = Some(nom_natif));
                let pos = (a.ligne, a.colonne);
                return natif.verifier(&types, &|msg| self.erreur(msg, pos.0, pos.1));
            }
        }
        // 5. appel générique.
        let tc = self.expression(&a.cible)?;
        let mut types: Vec<Type> = Vec::with_capacity(a.arguments.len());
        for (i, arg) in a.arguments.iter().enumerate() {
            let mut attendu: Option<Type> = None;
            if tc.est_fonction() && !matches!(arg, Expr::Etalement(_)) {
                if let Some(cf) = tc.comme_fonction() {
                    let fixes = cf.fixes();
                    if i < fixes.len() {
                        attendu = Some(fixes[i].clone());
                    } else if cf.variadique {
                        // `tc.parametres[-1].params[0]` : élément de la liste
                        // variadique.
                        if let Some(dernier) = cf.parametres.last() {
                            if let Some(elem) = dernier.params().first() {
                                attendu = Some(elem.clone());
                            }
                        }
                    }
                }
            }
            types.push(self.typer(arg, attendu.as_ref())?);
        }
        // `a.natif = None` : annotation P3.
        if tc == *quelconque() {
            // `a.verifs_runtime = ()` : annotation P3.
            return Ok(quelconque().clone());
        }
        let cf = match tc.comme_fonction() {
            Some(cf) => cf.clone(),
            None => {
                let aide = Self::aide_optionnel(&tc);
                return Err(self.erreur(
                    format!(
                        "une valeur de type {} ne peut pas être appelée comme une fonction{}",
                        tc, aide
                    ),
                    a.ligne,
                    a.colonne,
                ));
            }
        };
        let nom = match &*a.cible {
            Expr::Identifiant(i) => i.nom.clone(),
            Expr::Membre(mb) => mb.nom.clone(),
            _ => "la fonction".to_string(),
        };
        let etale = a.arguments.iter().any(|arg| matches!(arg, Expr::Etalement(_)));
        if etale {
            // Le nombre d'arguments n'est connu qu'à l'exécution : on vérifie
            // ce qu'on peut. `a.verifs_runtime = ()` : annotation P3.
            let fixes: Vec<(&Expr, &Type)> = a
                .arguments
                .iter()
                .zip(types.iter())
                .filter(|(arg, _)| !matches!(arg, Expr::Etalement(_)))
                .collect();
            if let Some(maxi) = cf.maximum() {
                if fixes.len() > maxi {
                    return Err(self.erreur(
                        format!("'{}' attend au plus {} argument(s)", nom, maxi),
                        a.ligne,
                        a.colonne,
                    ));
                }
            }
            for (i, (arg, t)) in fixes.iter().enumerate() {
                if i < cf.fixes().len() && !compatible(t, &cf.fixes()[i]) {
                    let (l, c) = arg.position();
                    return Err(self.erreur(
                        format!(
                            "argument {} de '{}' : {} attendu, mais {} fourni",
                            i + 1,
                            nom,
                            cf.fixes()[i],
                            t
                        ),
                        l,
                        c,
                    ));
                }
            }
            return Ok((*cf.retour).clone());
        }
        let n = types.len();
        if n < cf.minimum() || cf.maximum().map(|maxi| n > maxi).unwrap_or(false) {
            let attendu = match cf.maximum() {
                None => format!("au moins {}", cf.minimum()),
                Some(maxi) if cf.minimum() as usize == maxi => format!("{}", maxi),
                Some(maxi) => format!("entre {} et {}", cf.minimum(), maxi),
            };
            return Err(self.erreur(
                format!(
                    "'{}' attend {} argument(s), mais {} fourni(s)",
                    nom, attendu, n
                ),
                a.ligne,
                a.colonne,
            ));
        }
        // Argument par argument.
        let n_fixes = cf.fixes().len();
        let t_reste = if cf.variadique {
            cf.parametres
                .last()
                .and_then(|p| p.params().first().cloned())
                .unwrap_or_else(|| quelconque().clone())
        } else {
            quelconque().clone()
        };
        for (i, (arg, t)) in a.arguments.iter().zip(types.iter()).enumerate() {
            let tp = if i + 1 <= n_fixes {
                &cf.parametres[i]
            } else {
                &t_reste
            };
            if !compatible(t, tp) {
                let (l, c) = arg.position();
                return Err(self.erreur(
                    format!(
                        "argument {} de '{}' : {} attendu, mais {} fourni{}",
                        i + 1,
                        nom,
                        tp,
                        t,
                        Self::aide_optionnel(t)
                    ),
                    l,
                    c,
                ));
            }
            // `verifs.append(t == QUELCONQUE and tp != QUELCONQUE)` :
            // `a.verifs_runtime` est une annotation P3.
        }
        Ok((*cf.retour).clone())
    }

    /// `e_MethodeNative(a, t_obj)` — `liste.ajouter(x)` ≡ `ajouter(liste, x)`.
    fn e_methode_native(&mut self, a: &Appel, t_obj: &Type) -> Result<Type, ErreurNck> {
        // `nom = a.cible.nom` — la cible est un Membre (garanti par e_Appel).
        let nom = match &*a.cible {
            Expr::Membre(membre) => membre.nom.clone(),
            _ => {
                return Err(self.erreur(
                    "cette méthode native est interne : cible invalide".to_string(),
                    a.ligne,
                    a.colonne,
                ))
            }
        };
        let (cl, cc) = a.cible.position();
        let dispo = methodes_par_type()
            .get(t_obj.nom())
            .copied()
            .expect("garanti par e_Appel (base dans METHODES_PAR_TYPE)");
        if !dispo.contains(&nom.as_str()) || !natifs().contains_key(nom.as_str()) {
            let prefixe: String = nom.to_lowercase().chars().take(3).collect();
            let proches: Vec<&&str> = dispo
                .iter()
                .filter(|d| d.to_lowercase().starts_with(&prefixe))
                .collect();
            let aide = match proches.first() {
                Some(p) => format!(" (vouliez-vous dire '{}' ?)", p),
                None => format!(" (disponibles : {})", dispo.join(", ")),
            };
            return Err(self.erreur(
                format!("un {} n'a pas de méthode '{}'{}", t_obj, nom, aide),
                cl,
                cc,
            ));
        }
        if let Some((_, valeur)) = a.nommes.first() {
            let (l, c) = valeur.position();
            return Err(self.erreur(
                "les arguments nommés ne sont pas possibles ici".to_string(),
                l,
                c,
            ));
        }
        if a.arguments.iter().any(|arg| matches!(arg, Expr::Etalement(_))) {
            return Err(self.erreur(
                format!("'...' n'est pas possible avec la méthode native '{}'", nom),
                a.ligne,
                a.colonne,
            ));
        }
        let natif = natifs().get(nom.as_str()).expect("présence vérifiée ci-dessus");
        let mut types: Vec<Type> = Vec::with_capacity(a.arguments.len() + 1);
        types.push(t_obj.clone());
        for (i, arg) in a.arguments.iter().enumerate() {
            // Python : `enumerate(a.arguments, 1)` — 1-based ICI (vs 0-based
            // dans e_Appel) : incohérence conservée (voir [`Natif::attendu`]).
            let attendu = natif.attendu.map(|f| f(i + 1, &types)).flatten();
            types.push(self.typer(arg, attendu.as_ref())?);
        }
        for (arg, t) in a.arguments.iter().zip(types[1..].iter()) {
            if *t == *rien() {
                let (l, c) = arg.position();
                return Err(self.erreur(
                    "cet argument est le résultat d'une fonction qui ne retourne rien".to_string(),
                    l,
                    c,
                ));
            }
        }
        let mut sym = self.chercher(&nom);
        let sym_final = match &sym {
            Some(s) if s.type_ == type_natif() => s.clone(),
            _ => {
                let mut nouveau = Symbole::nouveau(type_natif());
                nouveau.constante = true;
                nouveau.genre = "natif".to_string();
                nouveau.description = nom.clone();
                nouveau
            }
        };
        sym = Some(sym_final);
        self.enregistrer(cl, cc, &nom, sym.as_ref(), false, None);
        // `a.natif` / `a.methode_native` / `a.cible.type` : annotations P3 —
        // `liste.ajouter(x)` s'exécute comme la native `ajouter(liste, x)`.
        // `a.verifs_runtime` n'est pas lu par l'interpréteur.
        let cle = cle_expr_pos(a.ligne, a.colonne, D_APPEL);
        let nom_natif = natif.nom.to_string();
        self.annotations.ecrire(cle, |ann| {
            ann.natif = Some(nom_natif);
            ann.methode_native = Some(true);
        });
        let cle_cible = cle_expr(&a.cible);
        self.annotations
            .ecrire(cle_cible, |ann| ann.type_ = Some(type_natif().clone()));
        let pos = (a.ligne, a.colonne);
        natif.verifier(&types, &|msg| self.erreur(msg, pos.0, pos.1))
    }

    /// `e_Construction(a, info)` — création d'un objet.
    fn e_construction(&mut self, a: &Appel, info: &InfoClasse) -> Result<Type, ErreurNck> {
        // `a.cible.type = TYPE_META_CLASSE` : annotation P3.
        let cle = cle_expr(&a.cible);
        self.annotations
            .ecrire(cle, |ann| ann.type_ = Some(type_meta_classe().clone()));
        let (nom_cible, sym) = match &*a.cible {
            Expr::Identifiant(ident) => {
                let sym = self.chercher(&ident.nom);
                (ident.nom.clone(), sym)
            }
            Expr::Membre(membre) => (membre.nom.clone(), info.symbole.clone()),
            _ => {
                // Python : `a.cible.nom` → AttributeError ; les deux appelants
                // garantissent Identifiant ou Membre.
                return Err(self.erreur(
                    "construction interne : cible invalide".to_string(),
                    a.ligne,
                    a.colonne,
                ));
            }
        };
        let (cl, cc) = a.cible.position();
        self.enregistrer(cl, cc, &nom_cible, sym.as_ref(), false, None);
        // `a.classe = info.nom` : annotation P3 — l'interpréteur construit un
        // objet de cette classe. (`a.natif = None` : une clé absente de la
        // table vaut `None`.)
        let cle = cle_expr_pos(a.ligne, a.colonne, D_APPEL);
        let nom_classe = info.nom.clone();
        self.annotations
            .ecrire(cle, |ann| ann.classe = Some(nom_classe));
        if !info.abstraites.is_empty() {
            let mut noms: Vec<&String> = info.abstraites.iter().collect();
            noms.sort();
            let liste: Vec<String> = noms.iter().map(|n| repr_py(n)).collect();
            return Err(self.erreur(
                format!(
                    "'{}' est abstraite : il manque l'implémentation de {}. Créez une classe enfant qui les implémente",
                    info.nom,
                    liste.join(", ")
                ),
                a.ligne,
                a.colonne,
            ));
        }
        if a.arguments.iter().any(|arg| matches!(arg, Expr::Etalement(_))) {
            return Err(self.erreur(
                "'...' n'est pas possible pour créer un objet".to_string(),
                a.ligne,
                a.colonne,
            ));
        }
        let noms_champs: Vec<&str> = info.champs.iter().map(|(n, _)| n.as_str()).collect();
        if a.arguments.len() > noms_champs.len() {
            return Err(self.erreur(
                format!(
                    "'{}' a {} champ(s), mais {} argument(s) fourni(s)",
                    info.nom,
                    noms_champs.len(),
                    a.arguments.len()
                ),
                a.ligne,
                a.colonne,
            ));
        }
        // `fournis` : dict Python = insertion-ordered (positionnels puis nommés).
        let mut fournis: Vec<(&str, &Expr)> = Vec::new();
        for (nom, arg) in noms_champs.iter().zip(a.arguments.iter()) {
            fournis.push((nom, arg));
        }
        for (nom, arg) in &a.nommes {
            if !info.champs.iter().any(|(n, _)| n == nom) {
                let (l, c) = arg.position();
                return Err(self.erreur(
                    format!("la classe '{}' n'a pas de champ '{}'", info.nom, nom),
                    l,
                    c,
                ));
            }
            if fournis.iter().any(|(n, _)| *n == nom.as_str()) {
                let (l, c) = arg.position();
                return Err(self.erreur(
                    format!("le champ '{}' est fourni deux fois", nom),
                    l,
                    c,
                ));
            }
            fournis.push((nom, arg));
        }
        let manquants: Vec<&&str> = noms_champs
            .iter()
            .filter(|n| {
                !fournis.iter().any(|(fn_, _)| *fn_ == **n) && !info.defauts.contains(**n)
            })
            .collect();
        if !manquants.is_empty() {
            let liste: Vec<String> = manquants.iter().map(|n| repr_py(n)).collect();
            return Err(self.erreur(
                format!(
                    "il manque le(s) champ(s) obligatoire(s) {} pour créer un '{}'",
                    liste.join(", "),
                    info.nom
                ),
                a.ligne,
                a.colonne,
            ));
        }
        for (nom, arg) in &fournis {
            let t_champ = info
                .champ(nom)
                .cloned()
                .expect("champ garanti (positionnel ou nommé vérifié)");
            let t = self.typer(arg, Some(&t_champ))?;
            if !compatible(&t, &t_champ) {
                let (l, c) = arg.position();
                return Err(self.erreur(
                    format!(
                        "champ '{}' de '{}' : {} attendu, mais {} fourni{}",
                        nom,
                        info.nom,
                        t_champ,
                        t,
                        Self::aide_optionnel(&t)
                    ),
                    l,
                    c,
                ));
            }
        }
        // `a.champs_fournis` : annotation P3.
        Ok(info.type_.clone())
    }
}

// ---- suite des expressions (chunk 6d) ----

impl Verificateur {
    /// `e_Conditionnelle(c)` — `condition si alors a sinon b` ; typage
    /// contextuel via `c.attendu` (posé par [`typer`][Self::typer]).
    fn e_conditionnelle(&mut self, c: &Conditionnelle) -> Result<Type, ErreurNck> {
        self.condition(&c.condition, "si")?;
        let (si_vrai, si_faux) = self.affinements(&c.condition);
        let attendu = {
            let cle = (c.ligne, c.colonne, D_CONDITIONNELLE);
            self.annotations.lire(&cle).and_then(|a| a.type_attendu)
        };
        self.ouvrir(false);
        self.affiner(&si_vrai);
        let t1 = self.typer(&c.alors, attendu.as_ref())?;
        self.fermer();
        self.ouvrir(false);
        self.affiner(&si_faux);
        let t2 = self.typer(&c.sinon, attendu.as_ref())?;
        self.fermer();
        if t1 == *rien() || t2 == *rien() {
            return Err(self.erreur(
                "les deux branches de 'si … alors … sinon …' doivent produire une valeur"
                    .to_string(),
                c.ligne,
                c.colonne,
            ));
        }
        if t1 == *nul() && t2 != *nul() {
            return Ok(optionnel_de(&t2));
        }
        if t2 == *nul() && t1 != *nul() {
            return Ok(optionnel_de(&t1));
        }
        if t1 == t2 {
            return Ok(t1);
        }
        if compatible(&t1, &t2) && !compatible(&t2, &t1) {
            return Ok(t2);
        }
        if compatible(&t2, &t1) && !compatible(&t1, &t2) {
            return Ok(t1);
        }
        if compatible(&t1, &t2) {
            return Ok(unifier(&t1, &t2));
        }
        Err(self.erreur(
            format!(
                "les deux branches de 'si … alors … sinon …' ont des types incompatibles : {} et {}",
                t1, t2
            ),
            c.ligne,
            c.colonne,
        ))
    }

    /// `e_FonctionAnonyme(fa)` — `fonction(x): x * 2` ou forme bloc ; typage
    /// contextuel via `fa.attendu` (posé par [`typer`][Self::typer]).
    fn e_fonction_anonyme(&mut self, fa: &FonctionAnonyme) -> Result<Type, ErreurNck> {
        let attendu = {
            let cle = (fa.ligne, fa.colonne, D_FONCTION_ANONYME);
            self.annotations.lire(&cle).and_then(|a| a.type_attendu)
        };
        let attendu_cf: Option<TypeFonction> =
            attendu.as_ref().and_then(|t| t.comme_fonction().cloned());
        let mut params: Vec<Type> = Vec::with_capacity(fa.parametres.len());
        let variadique = fa
            .parametres
            .last()
            .map(|p| p.variadique)
            .unwrap_or(false);
        for (i, p) in fa.parametres.iter().enumerate() {
            let t = if let Some(a) = &p.type_annot {
                self.resoudre_type(a)?
            } else if let Some(cf) = &attendu_cf {
                if i < cf.fixes().len() {
                    cf.fixes()[i].clone()
                } else if cf.variadique {
                    cf.parametres
                        .last()
                        .cloned()
                        .expect("variadique : dernier paramètre présent")
                } else {
                    return Err(self.erreur(
                        format!(
                            "impossible de déduire le type du paramètre '{}' : précisez-le (ex : {}: entier)",
                            p.nom, p.nom
                        ),
                        p.ligne,
                        p.colonne,
                    ));
                }
            } else {
                return Err(self.erreur(
                    format!(
                        "impossible de déduire le type du paramètre '{}' : précisez-le (ex : {}: entier)",
                        p.nom, p.nom
                    ),
                    p.ligne,
                    p.colonne,
                ));
            };
            if p.variadique && !est_liste(&t) {
                return Err(self.erreur(
                    format!("le paramètre '...{}' doit être une liste", p.nom),
                    p.ligne,
                    p.colonne,
                ));
            }
            params.push(t);
        }
        let obligatoires = fa
            .parametres
            .iter()
            .filter(|p| p.defaut.is_none() && !p.variadique)
            .count() as i32;
        let retour_annot = match &fa.type_retour {
            Some(a) => Some(self.resoudre_type(a)?),
            None => None,
        };
        // Vérification du corps (état sauvegardé/restauré comme le Python).
        let nouveau_retour = retour_annot.clone().unwrap_or_else(inferer);
        let ancien_retour = std::mem::replace(&mut self.type_retour_attendu, Some(nouveau_retour));
        let ancienne_boucle = std::mem::replace(&mut self.profondeur_boucle, 0);
        let ancienne_inference = std::mem::replace(&mut self.inference_retour, Vec::new());
        self.ouvrir(true);
        // `ligne_fin` (attribut dynamique absent de l'AST gelé) : on retombe
        // sur `fa.ligne`, comme le Python.
        self.pile_fonctions.push((fa.ligne, fa.ligne));
        let mut noms: BTreeSet<String> = BTreeSet::new();
        for (p, tp) in fa.parametres.iter().zip(params.iter()) {
            if noms.contains(&p.nom) {
                return Err(self.erreur(
                    format!("paramètre '{}' en double", p.nom),
                    p.ligne,
                    p.colonne,
                ));
            }
            noms.insert(p.nom.clone());
            if let Some(defaut) = &p.defaut {
                let td = self.expression(defaut)?;
                if !compatible(&td, tp) {
                    let (l, c) = defaut.position();
                    return Err(self.erreur(
                        format!(
                            "la valeur par défaut du paramètre '{}' doit être un {}, mais c'est un {}",
                            p.nom, tp, td
                        ),
                        l,
                        c,
                    ));
                }
            }
            self.declarer(
                &p.nom,
                tp.clone(),
                p.ligne,
                p.colonne,
                false,
                true,
                Some("paramètre"),
                "",
            )?;
        }
        let retour;
        if let Some(expr) = &fa.expression {
            let t_expr = self.expression(expr)?;
            if t_expr == *rien() {
                // `fa.corps_est_instruction = True` : annotation P3 — l'expression
                // ne rapporte rien (`rien`) : l'interpréteur la compile en
                // instruction, sans `retourner` implicite.
                let cle = cle_expr_pos(fa.ligne, fa.colonne, D_FONCTION_ANONYME);
                self.annotations
                    .ecrire(cle, |ann| ann.corps_est_instruction = Some(true));
                retour = rien().clone();
                if let Some(ra) = &retour_annot {
                    if ra != rien() {
                        let (l, c) = expr.position();
                        return Err(self.erreur(
                            format!(
                                "cette fonction anonyme doit retourner un {}, mais son expression ne retourne rien",
                                ra
                            ),
                            l,
                            c,
                        ));
                    }
                }
            } else {
                // `fa.corps_est_instruction = False` : annotation P3 — la forme
                // courte rapporte sa valeur : `retourner` implicite.
                let cle = cle_expr_pos(fa.ligne, fa.colonne, D_FONCTION_ANONYME);
                self.annotations
                    .ecrire(cle, |ann| ann.corps_est_instruction = Some(false));
                retour = retour_annot.clone().unwrap_or_else(|| t_expr.clone());
                if let Some(ra) = &retour_annot {
                    if !compatible(&t_expr, ra) {
                        let (l, c) = expr.position();
                        return Err(self.erreur(
                            format!(
                                "cette fonction anonyme doit retourner un {}, mais retourne un {}",
                                ra, t_expr
                            ),
                            l,
                            c,
                        ));
                    }
                }
            }
            // Forme courte : la fonction retourne toujours (Python : `termine = True`).
        } else {
            // Invariant parseur : forme expression OU corps bloc.
            let corps = fa
                .corps
                .as_ref()
                .expect("invariant parseur : fonction anonyme avec expression ou corps");
            let termine = self.bloc(corps, None)?;
            retour = match retour_annot {
                Some(ra) => ra,
                None => {
                    let mut r = rien().clone();
                    for t in self.inference_retour.iter() {
                        r = if r == *rien() { t.clone() } else { unifier(&r, t) };
                    }
                    r
                }
            };
            if retour != *rien() && !termine {
                return Err(self.erreur(
                    format!(
                        "cette fonction anonyme doit retourner un {} dans tous les cas (il manque un 'retourner' ?)",
                        retour
                    ),
                    fa.ligne,
                    fa.colonne,
                ));
            }
        }
        self.pile_fonctions.pop();
        self.fermer();
        self.type_retour_attendu = ancien_retour;
        self.profondeur_boucle = ancienne_boucle;
        self.inference_retour = ancienne_inference;
        let t = Type::fonction(params, retour, obligatoires, variadique);
        if let Some(att) = &attendu {
            if !compatible(&t, att) {
                return Err(self.erreur(
                    format!(
                        "cette fonction anonyme ({}) ne correspond pas au type attendu ({})",
                        t, att
                    ),
                    fa.ligne,
                    fa.colonne,
                ));
            }
        }
        // `fa.type_fonction = t` : annotation P3.
        Ok(t)
    }

    /// `type_binaire(op, tg, td, noeud)` — type du résultat d'un opérateur.
    ///
    /// L'ordre des tests EST la sémantique (miroir du Python). `ligne`/`colonne`
    /// = position du nœud passant l'appel (le Binaire, ou l'Affectation pour
    /// les opérateurs composés).
    pub fn type_binaire(
        &mut self,
        op: &str,
        tg: &Type,
        td: &Type,
        ligne: usize,
        colonne: usize,
    ) -> Result<Type, ErreurNck> {
        if op == "??" {
            if *tg == *quelconque() {
                return Ok(quelconque().clone());
            }
            if !est_optionnel(tg) {
                return Err(self.erreur(
                    format!(
                        "'??' est inutile : la valeur de gauche est un {}, elle ne peut jamais être nul",
                        tg
                    ),
                    ligne,
                    colonne,
                ));
            }
            let base = sans_nul(tg);
            if *td == *nul() || est_optionnel(td) {
                if compatible(&sans_nul(td), &base) || *td == *nul() {
                    return Ok(optionnel_de(&base));
                }
                return Err(self.erreur_sinon_nul(&base, td, ligne, colonne));
            }
            if compatible(td, &base) {
                return Ok(base);
            }
            if compatible(&base, td) {
                return Ok(td.clone());
            }
            return Err(self.erreur_sinon_nul(&base, td, ligne, colonne));
        }
        if op == ".." {
            if *tg != *entier() && *tg != *quelconque() {
                return Err(self.erreur(
                    format!("'..' attend deux entiers, mais la borne de gauche est un {}", tg),
                    ligne,
                    colonne,
                ));
            }
            if *td != *entier() && *td != *quelconque() {
                return Err(self.erreur(
                    format!("'..' attend deux entiers, mais la borne de droite est un {}", td),
                    ligne,
                    colonne,
                ));
            }
            return Ok(liste_de(entier()));
        }
        if tg.est_enumeration()
            && td.est_enumeration()
            && tg.nom() == td.nom()
            && matches!(op, "<" | ">" | "<=" | ">=")
        {
            return Ok(booleen().clone());
        }
        if op != "==" && op != "!=" && (est_optionnel(tg) || est_optionnel(td)) {
            let t_opt = if est_optionnel(tg) { tg.clone() } else { td.clone() };
            return Err(self.erreur(
                format!("'{}' impossible sur un {}{}", op, t_opt, Self::aide_optionnel(&t_opt)),
                ligne,
                colonne,
            ));
        }
        if let Some(surcharge) = self.operateur_classe(op, tg, td, ligne, colonne)? {
            return Ok(surcharge);
        }
        if tg.est_classe() && operateur_classe_nom(op).is_some() && op != "==" && op != "!=" {
            return Err(self.erreur(
                format!(
                    "'{}' n'est pas défini pour un {} : ajoutez une méthode '{}(autre: {})' à la classe",
                    op,
                    tg.nom(),
                    operateur_classe_nom(op).expect("vérifié"),
                    tg.nom()
                ),
                ligne,
                colonne,
            ));
        }
        if op == "==" || op == "!=" {
            if *tg != *quelconque()
                && *td != *quelconque()
                && !compatible(tg, td)
                && !compatible(td, tg)
            {
                return Err(self.erreur(
                    format!(
                        "comparaison impossible entre {} et {} (toujours {})",
                        tg,
                        td,
                        if op == "==" { "faux" } else { "vrai" }
                    ),
                    ligne,
                    colonne,
                ));
            }
            return Ok(booleen().clone());
        }
        if op == "<" || op == ">" || op == "<=" || op == ">=" {
            if *tg == *quelconque() || *td == *quelconque() {
                return Ok(booleen().clone());
            }
            if (est_numerique(tg) && est_numerique(td)) || (*tg == *texte() && *td == *texte()) {
                return Ok(booleen().clone());
            }
            return Err(self.erreur(
                format!("'{}' ne peut pas comparer un {} et un {}", op, tg, td),
                ligne,
                colonne,
            ));
        }
        if *tg == *quelconque() || *td == *quelconque() {
            return Ok(quelconque().clone());
        }
        if op == "+" {
            if est_numerique(tg) && est_numerique(td) {
                return Ok(if *tg == *reel() || *td == *reel() {
                    reel().clone()
                } else {
                    entier().clone()
                });
            }
            if *tg == *texte() && *td == *texte() {
                return Ok(texte().clone());
            }
            if est_liste(tg) && est_liste(td) {
                return Ok(unifier(tg, td));
            }
            if *tg == *texte() || *td == *texte() {
                return Err(self.erreur(
                    format!(
                        "impossible d'additionner un {} et un {} : utilisez texte(...) pour convertir",
                        tg, td
                    ),
                    ligne,
                    colonne,
                ));
            }
            return Err(self.erreur(
                format!("impossible d'additionner un {} et un {}", tg, td),
                ligne,
                colonne,
            ));
        }
        if op == "*" {
            if est_numerique(tg) && est_numerique(td) {
                return Ok(if *tg == *reel() || *td == *reel() {
                    reel().clone()
                } else {
                    entier().clone()
                });
            }
            if (*tg == *texte() && *td == *entier()) || (*tg == *entier() && *td == *texte()) {
                return Ok(texte().clone());
            }
            if est_liste(tg) && *td == *entier() {
                return Ok(tg.clone());
            }
            return Err(self.erreur(
                format!("impossible de multiplier un {} et un {}", tg, td),
                ligne,
                colonne,
            ));
        }
        if op == "-" || op == "%" {
            if est_numerique(tg) && est_numerique(td) {
                return Ok(if *tg == *reel() || *td == *reel() {
                    reel().clone()
                } else {
                    entier().clone()
                });
            }
            return Err(self.erreur(
                format!("'{}' attend deux nombres, mais reçoit un {} et un {}", op, tg, td),
                ligne,
                colonne,
            ));
        }
        if op == "/" {
            if est_numerique(tg) && est_numerique(td) {
                return Ok(reel().clone());
            }
            return Err(self.erreur(
                format!("'/' attend deux nombres, mais reçoit un {} et un {}", tg, td),
                ligne,
                colonne,
            ));
        }
        Err(self.erreur(
            format!("opérateur inconnu '{}'", op),
            ligne,
            colonne,
        ))
    }

    /// `_operateur_classe(op, tg, td, noeud)` — surcharge : `a + b` appelle
    /// `a.plus(b)` si la classe définit la méthode. `None` = pas de surcharge.
    fn operateur_classe(
        &mut self,
        op: &str,
        tg: &Type,
        td: &Type,
        ligne: usize,
        colonne: usize,
    ) -> Result<Option<Type>, ErreurNck> {
        let (tg, td) = if op == ">" || op == ">=" {
            (td, tg)
        } else {
            (tg, td)
        };
        if !tg.est_classe() {
            return Ok(None);
        }
        let nom = match operateur_classe_nom(op) {
            Some(n) => n,
            None => return Ok(None),
        };
        let info = {
            let etat = self.etat.borrow();
            etat.classes.get(tg.nom()).cloned()
        };
        let info = match info {
            Some(i) => i,
            None => return Ok(None),
        };
        let tm = match info.methode(nom) {
            Some(t) => t.clone(),
            None => return Ok(None),
        };
        let cf = match tm.comme_fonction() {
            // `info.methodes[nom]` est toujours un TypeFonction (signatures).
            Some(cf) => cf.clone(),
            None => return Ok(None),
        };
        if cf.parametres.len() != 1 || cf.minimum() > 1 {
            return Err(self.erreur(
                format!(
                    "la méthode d'opérateur '{}' de '{}' doit prendre exactement 1 paramètre",
                    nom,
                    tg.nom()
                ),
                ligne,
                colonne,
            ));
        }
        if *td != *quelconque() && !compatible(td, &cf.parametres[0]) {
            return Err(self.erreur(
                format!(
                    "'{}' sur un {} attend un {} à droite, mais reçoit un {}",
                    op,
                    tg.nom(),
                    cf.parametres[0],
                    td
                ),
                ligne,
                colonne,
            ));
        }
        if nom == "egal" || nom == "inferieur" {
            if *cf.retour != *booleen() {
                return Err(self.erreur(
                    format!("la méthode '{}' de '{}' doit retourner un booleen", nom, tg.nom()),
                    ligne,
                    colonne,
                ));
            }
            return Ok(Some(booleen().clone()));
        }
        Ok(Some((*cf.retour).clone()))
    }
}

// ============================================================== point d'entrée

/// `verifier(prog, fichier="<entrée>")` — lève la première [`ErreurNck`].
///
/// Miroir de `nck/verificateur.py :: verifier` : un [`Verificateur`] neuf
/// (état partagé vierge), puis [`verifier_programme`][Verificateur::verifier_programme].
pub fn verifier(prog: &Programme, fichier: &str) -> Result<(), ErreurNck> {
    Verificateur::nouveau(fichier).verifier_programme(prog)
}

/// Variante avec état partagé (sous-vérificateurs, interpréteur P3, REPL) :
/// `verifier_avec(prog, fichier, etat)` — l'état est cloned à l'internal ;
/// les crochets (`resolveur`, `parseur`, `exports_gui`) y sont lus par
/// [`i_importer`][Verificateur::i_importer].
pub fn verifier_avec(
    prog: &Programme,
    fichier: &str,
    etat: Rc<RefCell<EtatPartage>>,
) -> Result<(), ErreurNck> {
    Verificateur::avec(fichier, false, etat).verifier_programme(prog)
}

// ============================================================== tests unitaires
//
// Le balayage de parité (1 491 cas) vit dans `tests/port_verificateur.rs`,
// côté *comportement observable*. Ces tests ciblent la mécanique interne,
// difficile à atteinter depuis l'extérieur : portées, annotations LSP,
// analyse d'arrêt, signatures de classes.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arbre::{
        Arreter, Bloc, Continuer, DeclClasse, DeclFonction, DeclVariable, Expr, Identifiant,
        Litteral, Parametre, TypeAnnot, ValeurLitteral,
    };
    use crate::types_nck::{entier, texte, Type};

    /// Un `Arreter` posé.
    fn arreter(ligne: usize, colonne: usize) -> Instr {
        Instr::Arreter(Arreter { ligne, colonne })
    }

    /// Un bloc contenant `instructions`.
    fn bloc(instructions: Vec<Instr>) -> Bloc {
        Bloc {
            instructions,
            ligne: 1,
            colonne: 1,
        }
    }

    /// `contient_arret` descend dans les blocs mais ne franchit ni les boucles,
    /// ni les fonctions, ni les classes (miroir de `_contient_arret`).
    #[test]
    fn analyse_de_arret() {
        assert!(contient_arret(&bloc(vec![arreter(1, 1)])));
        assert!(!contient_arret(&bloc(vec![])));
        assert!(!contient_arret(&bloc(vec![Instr::Continuer(Continuer {
            ligne: 1,
            colonne: 1
        })])));

        // Dans un `si` / `elif` : oui.
        let si = Instr::Si(Si {
            condition: Box::new(Expr::Identifiant(Identifiant {
                nom: "x".to_string(),
                ligne: 1,
                colonne: 4,
            })),
            alors: bloc(vec![arreter(2, 5)]),
            sinon: Some(BrancheSinon::Si(Box::new(Si {
                condition: Box::new(Expr::Identifiant(Identifiant {
                    nom: "y".to_string(),
                    ligne: 3,
                    colonne: 6,
                })),
                alors: bloc(vec![arreter(4, 5)]),
                sinon: None,
                ligne: 3,
                colonne: 1,
            }))),
            ligne: 1,
            colonne: 1,
        });
        assert!(contient_arret(&bloc(vec![si])));

        // Dans une boucle : non (l'arrêt appartient à la boucle, pas au bloc
        // englobant — c'est tout l'enjeu de `arreter`/`continuer`).
        let boucle = Instr::TantQue(TantQue {
            condition: Box::new(Expr::Identifiant(Identifiant {
                nom: "vrai".to_string(),
                ligne: 1,
                colonne: 10,
            })),
            corps: bloc(vec![arreter(2, 5)]),
            ligne: 1,
            colonne: 1,
        });
        assert!(!contient_arret(&bloc(vec![boucle])));

        // Dans une fonction ou une classe : non.
        let fonction = DeclFonction {
            nom: "f".to_string(),
            parametres: vec![],
            type_retour: TypeAnnot {
                nom: "rien".to_string(),
                params: vec![],
                ligne: 1,
                colonne: 14,
            },
            position_nom: None,
            corps: Some(bloc(vec![arreter(2, 5)])),
            decorateurs: vec![],
            statique: false,
            abstraite: false,
            ligne: 1,
            colonne: 1,
        };
        assert!(!contient_arret(&bloc(vec![Instr::DeclFonction(fonction)])));

        let classe = DeclClasse {
            nom: "P".to_string(),
            parent: None,
            champs: vec![],
            methodes: vec![],
            constantes: vec![],
            position_nom: None,
            ligne: 1,
            colonne: 1,
        };
        assert!(!contient_arret(&bloc(vec![Instr::DeclClasse(classe)])));
    }

    /// Portées : une variable de fonction n'est pas visible hors de sa
    /// fonction ; la portée racine voit les natifs.
    #[test]
    fn portees_imbriquees() {
        let mut v = Verificateur::nouveau("<test>");
        assert!(v.est_racine());
        v.declarer("x", entier().clone(), 1, 1, false, true, None, "variable x: entier")
            .expect("déclaration valide");
        assert!(v.chercher("x").is_some());

        // Ouverture d'une fonction : la portée locale masque la racine.
        v.ouvrir(true);
        assert!(!v.est_racine());
        v.declarer("y", texte().clone(), 2, 1, false, true, None, "variable y: texte")
            .expect("déclaration valide");
        assert!(v.chercher("y").is_some());
        assert!(v.chercher("x").is_some(), "la portée englobante reste visible");

        v.fermer();
        assert!(v.est_racine());
        assert!(v.chercher("y").is_none(), "y était locale à la fonction");
        assert!(v.chercher("x").is_some());
    }

    /// `visible_dans_fonction` : on remonte jusqu'à la première portée **racine**
    /// (la fonction englobante, ou la racine du programme). Les portées de bloc
    /// sont traversées ; une fonction imbriquée s'arrête à sa propre racine.
    #[test]
    fn visibilite_des_portees() {
        let mut v = Verificateur::nouveau("<test>");
        v.declarer("global", entier().clone(), 1, 1, false, true, None, "variable global")
            .expect("déclaration valide");

        // Portée de bloc : traversée jusqu'à la racine.
        v.ouvrir(false);
        assert!(v.visible_dans_fonction("global"), "un bloc voit la racine");
        v.declarer("locale_bloc", entier().clone(), 2, 1, false, true, None, "variable")
            .expect("déclaration valide");
        assert!(v.visible_dans_fonction("locale_bloc"));
        v.fermer();
        assert!(!v.visible_dans_fonction("locale_bloc"), "fermée : plus visible");

        // Portée de fonction : elle devient sa propre racine.
        v.ouvrir(true);
        v.declarer("locale", entier().clone(), 3, 1, false, true, None, "variable")
            .expect("déclaration valide");
        assert!(v.visible_dans_fonction("locale"));
        assert!(
            !v.visible_dans_fonction("global"),
            "la fonction est sa propre racine : la racine n'est pas traversée \
             (c'est ce qui autorise le masquage d'une variable globale)"
        );

        // Bloc dans la fonction : toujours la même fonction englobante.
        v.ouvrir(false);
        assert!(v.visible_dans_fonction("locale"));
        v.fermer();

        // Fonction imbriquée : sa propre racine → elle ne voit PAS la englobante.
        v.ouvrir(true);
        assert!(
            !v.visible_dans_fonction("locale"),
            "une fonction imbriquée ne voit pas les variables de la englobante"
        );
        v.fermer();
        v.fermer();
        assert!(!v.visible_dans_fonction("locale"));
    }

    /// Les annotations LSP : une entrée par nœud, keyed par position.
    #[test]
    fn annotations_par_noeud() {
        let mut annotations = Annotations::default();
        let cle = cle_expr_pos(3, 7, D_IDENTIFIANT);
        annotations.ecrire(cle.clone(), |note| {
            note.type_ = Some(entier().clone());
            note.type_attendu = Some(texte().clone());
        });
        let lue = annotations.lire(&cle).expect("entrée présente");
        assert_eq!(lue.type_, Some(entier().clone()));
        assert_eq!(lue.type_attendu, Some(texte().clone()));
        assert_eq!(annotations.type_noeud(&cle), Some(entier().clone()));
        assert!(annotations.lire(&cle_expr_pos(3, 8, D_IDENTIFIANT)).is_none());
        assert_eq!(lue.type_attendu, Some(texte().clone()));
    }

    /// Deux nœuds à la même position mais de disciplines différentes ne
    /// collide pas (la clé inclut la discipline).
    #[test]
    fn cle_inclut_la_discipline() {
        assert_ne!(cle_expr_pos(1, 1, D_IDENTIFIANT), cle_expr_pos(1, 1, D_BINAIRE));
        assert_eq!(cle_expr_pos(1, 1, D_IDENTIFIANT), cle_expr_pos(1, 1, D_IDENTIFIANT));
        let ident = Expr::Identifiant(Identifiant {
            nom: "x".to_string(),
            ligne: 4,
            colonne: 9,
        });
        assert_eq!(cle_expr(&ident), cle_expr_pos(4, 9, D_IDENTIFIANT));
    }

    /// Signature d'une fonction : `nom(paramètres) -> retour`, avec `...args`.
    #[test]
    fn signature_des_fonctions() {
        let f = DeclFonction {
            nom: "ecrire".to_string(),
            parametres: vec![
                Parametre {
                    nom: "valeurs".to_string(),
                    type_annot: Some(TypeAnnot {
                        nom: "liste".to_string(),
                        params: vec![TypeAnnot {
                            nom: "quelconque".to_string(),
                            params: vec![],
                            ligne: 1,
                            colonne: 20,
                        }],
                        ligne: 1,
                        colonne: 16,
                    }),
                    defaut: None,
                    variadique: true,
                    ligne: 1,
                    colonne: 15,
                },
            ],
            type_retour: TypeAnnot {
                nom: "rien".to_string(),
                params: vec![],
                ligne: 1,
                colonne: 30,
            },
            corps: None,
            decorateurs: vec![],
            statique: false,
            abstraite: false,
            position_nom: None,
            ligne: 1,
            colonne: 1,
        };
        let t = Type::fonction(vec![liste_quelconque()], nul().clone(), 1, true);
        let signature = Verificateur::signature_fonction(&f, &t, "");
        assert_eq!(
            signature,
            "ecrire(...valeurs: liste<quelconque>) -> nul",
            "signature attendue (variadique + type de retour)"
        );
    }

    /// `InfoClasse` : champs, méthodes, constantes, et « disponible » ordonné.
    #[test]
    fn informations_de_classe() {
        let mut info = InfoClasse::nouveau("Personne", Type::classe("Personne", vec![]), None);
        info.champs.push(("nom".to_string(), texte().clone()));
        info.methodes.push(("saluer".to_string(), Type::fonction(vec![], texte().clone(), 0, false)));
        info.constantes.push(("UNITE".to_string(), None));
        assert!(info.champ("nom").is_some());
        assert!(info.champ("age").is_none());
        assert!(info.methode("saluer").is_some());
        assert!(info.methode("courir").is_none());
        assert!(info.statique("aide").is_none());
        assert!(info.description("nom").is_none());
        assert_eq!(info.constante("UNITE"), Some(None));
        assert!(info.position_brute("nom").0.is_none());
        let signature = info.signature();
        assert!(signature.contains("Personne"), "{signature}");
    }

    /// `ModuleCharge` : le nom du module vient du fichier, sans extension.
    #[test]
    fn chargeur_de_module() {
        let module = ModuleCharge::nouveau("dossier/outils/maths.nck".to_string());
        assert_eq!(module.nom, "maths");
        assert_eq!(module.chemin, "dossier/outils/maths.nck");
        assert!(module.source.is_none());
        assert!(module.programme.is_none());
        assert!(!module.verifie);
    }

    /// État partagé vierge : la seule classe pré-enregistrée est `Erreur`
    /// (miroir de `Verificateur.__init__`), et aucun crochet n'est posé.
    #[test]
    fn etat_partage_vierge() {
        let etat = EtatPartage::nouveau();
        assert!(etat.modules.is_empty());
        assert!(etat.enums.is_empty());
        assert!(etat.en_cours.is_empty());
        assert!(etat.resolveur.is_none());
        assert!(etat.parseur.is_none());
        assert!(etat.exports_gui.is_none());
        assert_eq!(etat.classes.len(), 1, "seule la classe `Erreur` est intégrée");
        assert!(etat.classes.contains_key("Erreur"));
        assert!(etat.classe_fichier.is_empty());
        // La classe `Erreur` expose `message: texte`.
        let erreur = &etat.classes["Erreur"];
        assert_eq!(erreur.champ("message"), Some(texte()));
    }

    /// Position d'une instruction : le nœud lui-même.
    #[test]
    fn position_des_instructions() {
        assert_eq!(position_instr(&arreter(5, 3)), (5, 3));
        let decl = Instr::DeclVariable(DeclVariable {
            nom: "x".to_string(),
            type_annot: None,
            position_nom: None,
            valeur: Some(Box::new(Expr::Litteral(Litteral {
                valeur: ValeurLitteral::Entier("1".to_string()),
                ligne: 9,
                colonne: 12,
            }))),
            constante: false,
            ligne: 9,
            colonne: 1,
        });
        assert_eq!(position_instr(&decl), (9, 1));
    }

    /// Liste `<quelconque>` — utilitaire des tests de signature.
    fn liste_quelconque() -> Type {
        crate::types_nck::liste_de(&quelconque().clone())
    }
}
