//! Système de types de NCK : représentation, affichage, compatibilité et unification.
//!
//! Portage fidèle de `nck/types_nck.py` (paquet **P2** — voir `moteur/PLAN.md`).
//!
//! En Python, `Type` est une `@dataclass(frozen=True)` avec quatre sous-classes
//! (`TypeFonction`, `TypeClasse`, `TypeEnum`, `TypeModule`). En Rust, cette
//! hiérarchie est modélisée par l'énumérateur fermé [`Type`], dont l'égalité
//! structurelle (`PartialEq`), le formatage (`Display`), [`compatible`] et
//! [`unifier`] reproduisent à l'octet près le comportement de référence.

use std::fmt;

/// Type d'une fonction NCK (`fonction(p1, p2) -> retour`).
///
/// Miroir de `TypeFonction` dans `nck/types_nck.py`.
/// Le champ `obligatoires` vaut `-1` lorsque tous les paramètres fixes sont
/// requis sans compte explicite (cas des annotations `fonction<A, B>` et des
/// types attendus construits par les natifs), exactement comme le défaut Python
/// (`obligatoires: int = -1`) afin de préserver l'égalité structurelle.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeFonction {
    pub parametres: Vec<Type>,
    pub retour: Box<Type>,
    /// Nombre de paramètres sans valeur par défaut (`-1` : tous les fixes).
    pub obligatoires: isize,
    /// `true` si le dernier élément de `parametres` porte `...args`.
    pub variadique: bool,
}

impl TypeFonction {
    /// Construit un `TypeFonction` avec `obligatoires = -1` et `variadique = false`
    /// (équivalent de `TypeFonction("fonction", (), params, retour)` en Python).
    pub fn nouvelle(parametres: Vec<Type>, retour: Type) -> Self {
        Self {
            parametres,
            retour: Box::new(retour),
            obligatoires: -1,
            variadique: false,
        }
    }

    /// Construit un `TypeFonction` complet.
    pub fn avec_arite(
        parametres: Vec<Type>,
        retour: Type,
        obligatoires: isize,
        variadique: bool,
    ) -> Self {
        Self {
            parametres,
            retour: Box::new(retour),
            obligatoires,
            variadique,
        }
    }

    /// Paramètres non variadiques (`self.parametres[:-1]` si `variadique`, tous sinon).
    pub fn fixes(&self) -> &[Type] {
        if self.variadique {
            let fin = self.parametres.len().saturating_sub(1);
            &self.parametres[..fin]
        } else {
            &self.parametres
        }
    }

    /// Nombre minimum d'arguments requis à l'appel.
    pub fn minimum(&self) -> usize {
        let n = self.fixes().len();
        if self.obligatoires < 0 {
            n
        } else {
            (self.obligatoires as usize).min(n)
        }
    }

    /// Nombre maximum d'arguments acceptés (`None` si variadique).
    pub fn maximum(&self) -> Option<usize> {
        if self.variadique {
            None
        } else {
            Some(self.parametres.len())
        }
    }
}

impl fmt::Display for TypeFonction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let min = self.minimum();
        let mut morceaux: Vec<String> = self
            .fixes()
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i >= min {
                    format!("{}?", p)
                } else {
                    p.to_string()
                }
            })
            .collect();
        if self.variadique {
            if let Some(dernier) = self.parametres.last() {
                morceaux.push(format!("...{}", dernier));
            }
        }
        write!(f, "fonction({}) -> {}", morceaux.join(", "), self.retour)
    }
}

/// Type d'une instance de classe (`Personne`, `Erreur`…).
///
/// `ancetres` contient les noms des classes parentes du plus proche au plus
/// éloigné, comme en Python.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeClasse {
    pub nom: String,
    pub ancetres: Vec<String>,
}

impl TypeClasse {
    pub fn nouvelle(nom: impl Into<String>, ancetres: Vec<String>) -> Self {
        Self {
            nom: nom.into(),
            ancetres,
        }
    }

    /// Vrai si cette classe est `nom` ou hérite de `nom`.
    pub fn herite_de(&self, nom: &str) -> bool {
        self.nom == nom || self.ancetres.iter().any(|a| a == nom)
    }
}

impl fmt::Display for TypeClasse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.nom)
    }
}

/// Type d'une valeur d'énumération (`Couleur.ROUGE`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeEnum {
    pub nom: String,
    pub valeurs: Vec<String>,
}

impl TypeEnum {
    pub fn nouvelle(nom: impl Into<String>, valeurs: Vec<String>) -> Self {
        Self {
            nom: nom.into(),
            valeurs,
        }
    }
}

impl fmt::Display for TypeEnum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.nom)
    }
}

/// Type d'un module importé (`importer "x.nck"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeModule {
    pub nom: String,
    pub chemin: String,
}

impl TypeModule {
    pub fn nouveau(nom: impl Into<String>, chemin: impl Into<String>) -> Self {
        Self {
            nom: nom.into(),
            chemin: chemin.into(),
        }
    }
}

impl fmt::Display for TypeModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "module({})", self.nom)
    }
}

/// Énumérateur exhaustif des types statiques NCK.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    /// `entier`
    Entier,
    /// `reel`
    Reel,
    /// `texte`
    Texte,
    /// `booleen`
    Booleen,
    /// `rien`
    Rien,
    /// `nul`
    Nul,
    /// `quelconque`
    Quelconque,
    /// `?` — paramètre interne des littéraux vides `[]` et `{}`.
    Inconnu,
    /// `liste<T>` (`liste<?>` pour un littéral `[]`).
    Liste(Box<Type>),
    /// `dico<K, V>` (`dico<?, ?>` pour un littéral `{}`).
    Dico(Box<Type>, Box<Type>),
    /// `optionnel<T>`, affiché `T?`.
    Optionnel(Box<Type>),
    /// `fonction(…) -> …` (`TypeFonction`).
    Fonction(TypeFonction),
    /// Instance de classe (`TypeClasse`).
    Classe(TypeClasse),
    /// Valeur d'énumération (`TypeEnum`).
    Enum(TypeEnum),
    /// Module importé (`TypeModule`).
    Module(TypeModule),
    /// `Type("classe")` — symbole désignant une classe elle-même.
    MetaClasse,
    /// `Type("enumeration")` — symbole désignant une énumération elle-même.
    MetaEnum,
    /// `Type("natif")` — fonction native intégrée.
    Natif,
    /// `Type("<à déduire>")` — retour de fonction anonyme en cours d'inférence.
    Inferer,
}

impl Type {
    /// Équivalent de l'attribut `t.nom` de la dataclass Python `Type`.
    pub fn nom(&self) -> &str {
        match self {
            Type::Entier => "entier",
            Type::Reel => "reel",
            Type::Texte => "texte",
            Type::Booleen => "booleen",
            Type::Rien => "rien",
            Type::Nul => "nul",
            Type::Quelconque => "quelconque",
            Type::Inconnu => "?",
            Type::Liste(_) => "liste",
            Type::Dico(_, _) => "dico",
            Type::Optionnel(_) => "optionnel",
            Type::Fonction(_) => "fonction",
            Type::Classe(c) => &c.nom,
            Type::Enum(e) => &e.nom,
            Type::Module(m) => &m.nom,
            Type::MetaClasse => "classe",
            Type::MetaEnum => "enumeration",
            Type::Natif => "natif",
            Type::Inferer => "<à déduire>",
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Liste(elem) => write!(f, "liste<{}>", elem),
            Type::Dico(k, v) => write!(f, "dico<{}, {}>", k, v),
            Type::Optionnel(interne) => write!(f, "{}?", interne),
            Type::Fonction(tf) => tf.fmt(f),
            Type::Classe(tc) => tc.fmt(f),
            Type::Enum(te) => te.fmt(f),
            Type::Module(tm) => tm.fmt(f),
            autre => f.write_str(autre.nom()),
        }
    }
}

// ---------- Constantes et constructeurs miroirs de `nck/types_nck.py` ----------

pub const ENTIER: Type = Type::Entier;
pub const REEL: Type = Type::Reel;
pub const TEXTE: Type = Type::Texte;
pub const BOOLEEN: Type = Type::Booleen;
pub const RIEN: Type = Type::Rien;
pub const NUL: Type = Type::Nul;
pub const QUELCONQUE: Type = Type::Quelconque;

/// Types primitifs autorisés comme clés de dictionnaire (hors `quelconque` et énums).
pub const TYPES_CLES: &[Type] = &[ENTIER, TEXTE, BOOLEEN];

/// Type d'un littéral `[]` (`liste<?>`), compatible avec toute liste.
pub fn liste_vide() -> Type {
    Type::Liste(Box::new(Type::Inconnu))
}

/// Vrai si `t` est exactement `LISTE_VIDE` (`liste<?>`).
pub fn est_liste_vide(t: &Type) -> bool {
    matches!(t, Type::Liste(interne) if **interne == Type::Inconnu)
}

/// Type d'un littéral `{}` (`dico<?, ?>`), compatible avec tout dictionnaire.
pub fn dico_vide() -> Type {
    Type::Dico(Box::new(Type::Inconnu), Box::new(Type::Inconnu))
}

/// Vrai si `t` est exactement `DICO_VIDE` (`dico<?, ?>`).
pub fn est_dico_vide(t: &Type) -> bool {
    matches!(t, Type::Dico(k, v) if **k == Type::Inconnu && **v == Type::Inconnu)
}

/// Résout un nom de `TYPES_SIMPLES` (`entier`, `reel`, `texte`, `booleen`, `rien`, `quelconque`).
pub fn type_simple(nom: &str) -> Option<Type> {
    match nom {
        "entier" => Some(ENTIER),
        "reel" => Some(REEL),
        "texte" => Some(TEXTE),
        "booleen" => Some(BOOLEEN),
        "rien" => Some(RIEN),
        "quelconque" => Some(QUELCONQUE),
        _ => None,
    }
}

/// Construit `liste<t>`.
pub fn liste_de(t: Type) -> Type {
    Type::Liste(Box::new(t))
}

/// Vrai si `t` est une liste (`liste<…>`).
pub fn est_liste(t: &Type) -> bool {
    matches!(t, Type::Liste(_))
}

/// Type des éléments d'une liste (`quelconque` pour `liste<?>` ou hors liste).
pub fn element_de(t: &Type) -> Type {
    match t {
        Type::Liste(e) if **e != Type::Inconnu => (**e).clone(),
        _ => QUELCONQUE,
    }
}

/// Construit `dico<k, v>`.
pub fn dico_de(k: Type, v: Type) -> Type {
    Type::Dico(Box::new(k), Box::new(v))
}

/// Vrai si `t` est un dictionnaire (`dico<…, …>`).
pub fn est_dico(t: &Type) -> bool {
    matches!(t, Type::Dico(_, _))
}

/// Type des clés d'un dictionnaire (`quelconque` pour `dico<?, ?>` ou hors dico).
pub fn cle_de(t: &Type) -> Type {
    match t {
        Type::Dico(k, _) if **k != Type::Inconnu => (**k).clone(),
        _ => QUELCONQUE,
    }
}

/// Type des valeurs d'un dictionnaire (`quelconque` pour `dico<?, ?>` ou hors dico).
pub fn valeur_de(t: &Type) -> Type {
    match t {
        Type::Dico(_, v) if **v != Type::Inconnu => (**v).clone(),
        _ => QUELCONQUE,
    }
}

/// Vrai pour `entier` et `reel`.
pub fn est_numerique(t: &Type) -> bool {
    matches!(t, Type::Entier | Type::Reel)
}

/// `T?` : une valeur de type `T` ou `nul` (idempotent, et laisse `quelconque` / `nul` intacts).
pub fn optionnel_de(t: Type) -> Type {
    if est_optionnel(&t) || matches!(t, Type::Quelconque | Type::Nul) {
        t
    } else {
        Type::Optionnel(Box::new(t))
    }
}

/// Vrai si `t` est un type optionnel `T?`.
pub fn est_optionnel(t: &Type) -> bool {
    matches!(t, Type::Optionnel(_))
}

/// Retire l'enveloppe optionnelle (`T?` → `T`).
pub fn sans_nul(t: &Type) -> Type {
    match t {
        Type::Optionnel(interne) => (**interne).clone(),
        _ => t.clone(),
    }
}

/// Peut-on placer une valeur de type `source` dans un emplacement de type `cible` ?
///
/// Miroir exact de `compatible(source, cible)` dans `nck/types_nck.py`.
pub fn compatible(source: &Type, cible: &Type) -> bool {
    if *cible == QUELCONQUE || *source == QUELCONQUE {
        return true;
    }
    if source == cible {
        return true;
    }
    if let Type::Optionnel(cible_interne) = cible {
        return *source == NUL || compatible(&sans_nul(source), cible_interne);
    }
    if est_optionnel(source) {
        return false;
    }
    if *source == ENTIER && *cible == REEL {
        return true;
    }
    if *source == NUL {
        return matches!(cible, Type::Rien | Type::Nul);
    }
    if let (Type::Liste(es), Type::Liste(ec)) = (source, cible) {
        if **es == Type::Inconnu || **ec == Type::Inconnu {
            return true;
        }
        return compatible(es, ec);
    }
    if let (Type::Dico(ks, vs), Type::Dico(kc, vc)) = (source, cible) {
        if est_dico_vide(source) || est_dico_vide(cible) {
            return true;
        }
        return compatible(ks, kc) && compatible(vs, vc);
    }
    if let (Type::Classe(cs), Type::Classe(cc)) = (source, cible) {
        return cs.herite_de(&cc.nom);
    }
    if let (Type::Fonction(fs), Type::Fonction(fc)) = (source, cible) {
        // La source doit accepter tous les appels valides pour la cible.
        let n = fc.fixes().len();
        if fs.minimum() > fc.minimum() {
            return false;
        }
        if let Some(max_s) = fs.maximum() {
            match fc.maximum() {
                None => return false,
                Some(_) if max_s < n => return false,
                Some(_) => {}
            }
        }
        let s_fixes = fs.fixes();
        let limite = n.min(s_fixes.len());
        let params_ok = s_fixes[..limite]
            .iter()
            .zip(fc.fixes().iter())
            .all(|(s, c)| compatible(c, s));
        return params_ok && compatible(&fs.retour, &fc.retour);
    }
    false
}

/// Type commun de deux valeurs (listes littérales, branches conditionnelles, `fusionner`…).
///
/// Miroir exact de `unifier(a, b)` dans `nck/types_nck.py`.
pub fn unifier(a: &Type, b: &Type) -> Type {
    if a == b {
        return a.clone();
    }
    if let (Type::Classe(ca), Type::Classe(cb)) = (a, b) {
        if ca.herite_de(&cb.nom) {
            return b.clone();
        }
        if cb.herite_de(&ca.nom) {
            return a.clone();
        }
    }
    if est_numerique(a) && est_numerique(b) {
        return REEL;
    }
    if let (Type::Liste(ea), Type::Liste(eb)) = (a, b) {
        if **ea == Type::Inconnu {
            return b.clone();
        }
        if **eb == Type::Inconnu {
            return a.clone();
        }
        return liste_de(unifier(&element_de(a), &element_de(b)));
    }
    if est_dico(a) && est_dico(b) {
        if est_dico_vide(a) {
            return b.clone();
        }
        if est_dico_vide(b) {
            return a.clone();
        }
        return dico_de(unifier(&cle_de(a), &cle_de(b)), unifier(&valeur_de(a), &valeur_de(b)));
    }
    QUELCONQUE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affichage_types_comme_python() {
        assert_eq!(ENTIER.to_string(), "entier");
        assert_eq!(REEL.to_string(), "reel");
        assert_eq!(TEXTE.to_string(), "texte");
        assert_eq!(BOOLEEN.to_string(), "booleen");
        assert_eq!(RIEN.to_string(), "rien");
        assert_eq!(NUL.to_string(), "nul");
        assert_eq!(QUELCONQUE.to_string(), "quelconque");
        assert_eq!(liste_vide().to_string(), "liste<?>");
        assert_eq!(dico_vide().to_string(), "dico<?, ?>");
        assert_eq!(liste_de(ENTIER).to_string(), "liste<entier>");
        assert_eq!(dico_de(TEXTE, ENTIER).to_string(), "dico<texte, entier>");
        assert_eq!(optionnel_de(TEXTE).to_string(), "texte?");
        assert_eq!(
            optionnel_de(optionnel_de(TEXTE)).to_string(),
            "texte?",
            "optionnel_de est idempotent"
        );
        assert_eq!(optionnel_de(QUELCONQUE), QUELCONQUE);
        assert_eq!(optionnel_de(NUL), NUL);

        let tf = Type::Fonction(TypeFonction::avec_arite(
            vec![ENTIER, TEXTE, liste_de(TEXTE)],
            BOOLEEN,
            1,
            true,
        ));
        assert_eq!(tf.to_string(), "fonction(entier, texte?, ...liste<texte>) -> booleen");

        let tc = Type::Classe(TypeClasse::nouvelle("Etudiant", vec!["Personne".into()]));
        assert_eq!(tc.to_string(), "Etudiant");

        let te = Type::Enum(TypeEnum::nouvelle("Couleur", vec!["ROUGE".into()]));
        assert_eq!(te.to_string(), "Couleur");

        let tm = Type::Module(TypeModule::nouveau("maths", "/x/maths.nck"));
        assert_eq!(tm.to_string(), "module(maths)");
    }

    #[test]
    fn compatibilite_nombres_listes_dicos_optionnels() {
        assert!(compatible(&ENTIER, &REEL));
        assert!(!compatible(&REEL, &ENTIER));
        assert!(compatible(&ENTIER, &QUELCONQUE));
        assert!(compatible(&QUELCONQUE, &ENTIER));

        let opt_txt = optionnel_de(TEXTE);
        assert!(compatible(&TEXTE, &opt_txt));
        assert!(compatible(&NUL, &opt_txt));
        assert!(!compatible(&opt_txt, &TEXTE));
        assert!(compatible(&optionnel_de(ENTIER), &optionnel_de(REEL)));

        assert!(compatible(&liste_vide(), &liste_de(TEXTE)));
        assert!(compatible(&liste_de(ENTIER), &liste_de(REEL)));
        assert!(!compatible(&liste_de(REEL), &liste_de(ENTIER)));

        assert!(compatible(&dico_vide(), &dico_de(TEXTE, ENTIER)));
        assert!(compatible(&dico_de(TEXTE, ENTIER), &dico_de(TEXTE, REEL)));
        assert!(!compatible(&dico_de(TEXTE, REEL), &dico_de(TEXTE, ENTIER)));
    }

    #[test]
    fn compatibilite_classes_et_fonctions() {
        let personne = Type::Classe(TypeClasse::nouvelle("Personne", vec![]));
        let etudiant = Type::Classe(TypeClasse::nouvelle("Etudiant", vec!["Personne".into()]));
        assert!(compatible(&etudiant, &personne));
        assert!(!compatible(&personne, &etudiant));

        // Fonction avec défaut compatible avec fonction à 1 argument obligatoire.
        let f_defaut = Type::Fonction(TypeFonction::avec_arite(
            vec![ENTIER, ENTIER],
            TEXTE,
            1,
            false,
        ));
        let f_cible = Type::Fonction(TypeFonction::nouvelle(vec![ENTIER], TEXTE));
        assert!(compatible(&f_defaut, &f_cible));
        assert!(!compatible(&f_cible, &f_defaut));

        // Fonction variadique sans fixe compatible avec fonction fixe (sans panic de slice).
        let f_var = Type::Fonction(TypeFonction::avec_arite(
            vec![liste_de(QUELCONQUE)],
            ENTIER,
            0,
            true,
        ));
        let f_un_arg = Type::Fonction(TypeFonction::nouvelle(vec![ENTIER], ENTIER));
        assert!(compatible(&f_var, &f_un_arg));
    }

    #[test]
    fn unification_branches_et_collections() {
        assert_eq!(unifier(&ENTIER, &REEL), REEL);
        assert_eq!(unifier(&ENTIER, &TEXTE), QUELCONQUE);
        assert_eq!(unifier(&liste_vide(), &liste_de(ENTIER)), liste_de(ENTIER));
        assert_eq!(
            unifier(&liste_de(ENTIER), &liste_de(REEL)),
            liste_de(REEL)
        );
        assert_eq!(
            unifier(&dico_vide(), &dico_de(TEXTE, ENTIER)),
            dico_de(TEXTE, ENTIER)
        );
        let p = Type::Classe(TypeClasse::nouvelle("Personne", vec![]));
        let e = Type::Classe(TypeClasse::nouvelle("Etudiant", vec!["Personne".into()]));
        assert_eq!(unifier(&e, &p), p);
        assert_eq!(unifier(&p, &e), p);
    }
}
