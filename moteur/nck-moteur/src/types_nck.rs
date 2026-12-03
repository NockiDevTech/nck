//! Système de types NCK : compatibilité, inférence. — **Paquet P2, voir `moteur/PLAN.md`**.
//!
//! Portage fidèle de `nck/types_nck.py` (référence gelée, règle R9).
//!
//! ## Décisions de portage
//!
//! - En Python, `Type` est une dataclass `frozen` (égalité **structurelle**) avec
//!   les sous-classes `TypeFonction`, `TypeClasse`, `TypeEnum`, `TypeModule`.
//!   Ici : un seul struct `Type { nom, params, variante }` où `Variante` joue le
//!   rôle de la classe Python. L'égalité dérivée compare `(nom, params, variante)`
//!   exactement comme `@dataclass(frozen=True)` : deux types égaux s'ils sont
//!   « de la même classe » et tous les champs égaux (`TypeClasse("A") !=
//!   Type("A")`, mais `liste_de(ENTIER) == Type("liste", (ENTIER,))`).
//! - Les types de base spéciaux du vérificateur (`Type("?")`, `Type("natif")`,
//!   `Type("<à déduire>")` = sentinelle INFERER, `Type("classe")`,
//!   `Type("enumeration")`) sont des `Variante::DeBase` ordinaires.
//! - `est_optionnel` exclut `TypeFonction`/`TypeClasse` même si `nom == "optionnel"`
//!   : reproduit via `Variante` (un `Type::classe("optionnel", …)` n'est PAS
//!   optionnel, comme en Python grâce à l'`isinstance`).
//! - Les constantes de module Python (`ENTIER`, `LISTE_VIDE`, `TYPES_CLES`, …)
//!   deviennent des fonctions retournant `&'static Type` (via `OnceLock`) :
//!   `String` n'est pas constructible en `const`.
//! - `type_runtime` et `valeur_compatible` opèrent sur des **valeurs
//!   d'exécution** (`crate::natifs::Valeur`) : ajoutés au paquet P3 (interpréteur),
//!   qui en est le premier consommateur. Ils vivent ici, avec le reste du
//!   système de types ; leur source Python est reproduite sous chaque fonction.
//! - États pathologiques impossibles depuis le frontend Python (ex. `Type("liste")`
//!   sans params → `IndexError` en Python) sont traités défensivement en Rust ;
//!   chaque écart est signalé par un commentaire.

use std::fmt;
use std::sync::OnceLock;

use crate::natifs::Valeur;

/// Forme d'un `Type` : joue le rôle des sous-classes Python.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Variante {
    /// `Type` de base : `Type(nom, params)` (entier, texte, liste<T>, dico<K,V>,
    /// optionnel<T>, « ? », « natif », « <à déduire> », …).
    DeBase,
    /// `TypeFonction` : signature d'une fonction.
    Fonction(TypeFonction),
    /// `TypeClasse` : instance de classe ; `ancetres` = noms des classes parentes
    /// (ordre croissant, comme en Python).
    Classe { ancetres: Vec<String> },
    /// `TypeEnum` : valeur d'énumération (`Couleur.ROUGE`) ; `valeurs` = noms dans
    /// l'ordre.
    Enumeration { valeurs: Vec<String> },
    /// `TypeModule` : module importé (`importer "x.nck"`) ; `chemin` = chemin
    /// absolu du fichier.
    Module { chemin: String },
}

/// Signature d'une fonction (miroir de la dataclass Python `TypeFonction`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TypeFonction {
    /// Types des paramètres (le dernier est `...args` si `variadique`).
    pub parametres: Vec<Type>,
    /// Type de retour (Python : `retour: Type = None` — toujours fourni en
    /// pratique). Boîté : `Type` est récursif par ce champ (indirection comme
    /// les objets Python).
    pub retour: Box<Type>,
    /// Nombre de paramètres sans valeur par défaut (`-1` : tous obligatoires).
    pub obligatoires: i32,
    /// Le dernier paramètre est `...args` (liste des arguments restants).
    pub variadique: bool,
}

impl TypeFonction {
    /// Paramètres « fixes » : tous sauf le dernier si variadique.
    pub fn fixes(&self) -> &[Type] {
        if self.variadique {
            &self.parametres[..self.parametres.len().saturating_sub(1)]
        } else {
            &self.parametres
        }
    }

    /// Nombre minimum d'arguments acceptés.
    pub fn minimum(&self) -> usize {
        let n = self.fixes().len();
        if self.obligatoires < 0 {
            n
        } else {
            (self.obligatoires as usize).min(n)
        }
    }

    /// Nombre maximum d'arguments (`None` si variadique).
    pub fn maximum(&self) -> Option<usize> {
        if self.variadique {
            None
        } else {
            Some(self.parametres.len())
        }
    }
}

/// Un type NCK (miroir de `nck/types_nck.py`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Type {
    nom: String,
    params: Vec<Type>,
    variante: Variante,
}

impl Type {
    /// `Type(nom)` — type de base sans paramètres.
    pub fn nouveau(nom: &str) -> Type {
        Type {
            nom: nom.to_string(),
            params: Vec::new(),
            variante: Variante::DeBase,
        }
    }

    /// `Type(nom, params)` — type de base paramétré (`liste<T>`, `dico<K,V>`, …).
    pub fn avec_params(nom: &str, params: Vec<Type>) -> Type {
        Type {
            nom: nom.to_string(),
            params,
            variante: Variante::DeBase,
        }
    }

    /// `TypeClasse(nom, (), ancetres)` — les constructions du moteur ne passent
    /// jamais de `params` (vérifié dans `verificateur.py`).
    pub fn classe(nom: &str, ancetres: Vec<String>) -> Type {
        Type {
            nom: nom.to_string(),
            params: Vec::new(),
            variante: Variante::Classe { ancetres },
        }
    }

    /// `TypeEnum(nom, (), valeurs)`.
    pub fn enumeration(nom: &str, valeurs: Vec<String>) -> Type {
        Type {
            nom: nom.to_string(),
            params: Vec::new(),
            variante: Variante::Enumeration { valeurs },
        }
    }

    /// `TypeModule(nom, (), chemin)`.
    pub fn module(nom: &str, chemin: &str) -> Type {
        Type {
            nom: nom.to_string(),
            params: Vec::new(),
            variante: Variante::Module {
                chemin: chemin.to_string(),
            },
        }
    }

    /// `TypeFonction("fonction", (), parametres, retour, obligatoires, variadique)`.
    pub fn fonction(
        parametres: Vec<Type>,
        retour: Type,
        obligatoires: i32,
        variadique: bool,
    ) -> Type {
        Type {
            nom: "fonction".to_string(),
            params: Vec::new(),
            variante: Variante::Fonction(TypeFonction {
                parametres,
                retour: Box::new(retour),
                obligatoires,
                variadique,
            }),
        }
    }

    /// Le nom du type.
    pub fn nom(&self) -> &str {
        &self.nom
    }

    /// Les paramètres du type (vide pour les types non paramétrés).
    pub fn params(&self) -> &[Type] {
        &self.params
    }

    /// La variante (rôle de la classe Python).
    pub fn variante(&self) -> &Variante {
        &self.variante
    }

    /// `isinstance(t, TypeFonction)`.
    pub fn est_fonction(&self) -> bool {
        matches!(self.variante, Variante::Fonction(_))
    }

    /// La signature si `est_fonction()`.
    pub fn comme_fonction(&self) -> Option<&TypeFonction> {
        match &self.variante {
            Variante::Fonction(f) => Some(f),
            _ => None,
        }
    }

    /// `isinstance(t, TypeClasse)`.
    pub fn est_classe(&self) -> bool {
        matches!(self.variante, Variante::Classe { .. })
    }

    /// Les ancêtres d'une classe (vide si ce n'est pas une classe).
    pub fn ancetres(&self) -> &[String] {
        match &self.variante {
            Variante::Classe { ancetres } => ancetres,
            _ => &[],
        }
    }

    /// `isinstance(t, TypeEnum)`.
    pub fn est_enumeration(&self) -> bool {
        matches!(self.variante, Variante::Enumeration { .. })
    }

    /// Les valeurs d'une énumération, dans l'ordre (vide sinon).
    pub fn valeurs(&self) -> &[String] {
        match &self.variante {
            Variante::Enumeration { valeurs } => valeurs,
            _ => &[],
        }
    }

    /// `isinstance(t, TypeModule)`.
    pub fn est_module(&self) -> bool {
        matches!(self.variante, Variante::Module { .. })
    }

    /// Le chemin d'un module (chaîne vide sinon, comme le défaut Python).
    pub fn chemin(&self) -> &str {
        match &self.variante {
            Variante::Module { chemin } => chemin,
            _ => "",
        }
    }

    /// `TypeClasse.herite_de(nom)` : `self.nom == nom or nom in self.ancetres`.
    ///
    /// En Python la méthode n'existe que sur `TypeClasse` (sinon `AttributeError`,
    /// mais tous les appelants protègent par `isinstance`) ; ici un non-classe
    /// retourne `false` — comportement identique aux sites d'appel.
    pub fn herite_de(&self, nom: &str) -> bool {
        match &self.variante {
            Variante::Classe { ancetres } => {
                self.nom == nom || ancetres.iter().any(|a| a == nom)
            }
            _ => false,
        }
    }
}

impl fmt::Display for Type {
    /// Miroir de `Type.__str__` et des surcharges par sous-classe.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.variante {
            Variante::DeBase => {
                if self.nom == "optionnel" && self.params.len() == 1 {
                    return write!(f, "{}?", self.params[0]);
                }
                if !self.params.is_empty() {
                    write!(f, "{}<", self.nom)?;
                    for (i, p) in self.params.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        write!(f, "{}", p)?;
                    }
                    return write!(f, ">");
                }
                write!(f, "{}", self.nom)
            }
            Variante::Fonction(d) => {
                // Python : params = [str(p) + ("?" si i >= minimum) pour les fixes]
                // puis "...dernier" si variadique ; « fonction(...) -> retour ».
                let minimum = d.minimum();
                let mut parties: Vec<String> = Vec::new();
                for (i, p) in d.fixes().iter().enumerate() {
                    if i >= minimum {
                        parties.push(format!("{}?", p));
                    } else {
                        parties.push(p.to_string());
                    }
                }
                if d.variadique {
                    // Python ferait IndexError sur parametres[-1] si vide — état
                    // impossible depuis le frontend ; on ignore silencieusement.
                    if let Some(dernier) = d.parametres.last() {
                        parties.push(format!("...{}", dernier));
                    }
                }
                write!(f, "fonction({}) -> {}", parties.join(", "), d.retour)
            }
            Variante::Classe { .. } | Variante::Enumeration { .. } => write!(f, "{}", self.nom),
            Variante::Module { .. } => write!(f, "module({})", self.nom),
        }
    }
}

// --------------------------------------------------------------- constantes

/// Constante de module Python : `static` via `OnceLock` (`String` n'est pas
/// constructible en `const`).
macro_rules! type_statique {
    ($nom_fn:ident, $construction:expr) => {
        pub fn $nom_fn() -> &'static Type {
            static T: OnceLock<Type> = OnceLock::new();
            T.get_or_init(|| $construction)
        }
    };
}

type_statique!(entier, Type::nouveau("entier"));
type_statique!(reel, Type::nouveau("reel"));
type_statique!(texte, Type::nouveau("texte"));
type_statique!(booleen, Type::nouveau("booleen"));
type_statique!(rien, Type::nouveau("rien"));
type_statique!(nul, Type::nouveau("nul"));
type_statique!(quelconque, Type::nouveau("quelconque"));
// Type d'un littéral `[]` : compatible avec toute liste.
type_statique!(liste_vide, Type::avec_params("liste", vec![Type::nouveau("?")]));
// Type d'un littéral `{}`.
type_statique!(
    dico_vide,
    Type::avec_params("dico", vec![Type::nouveau("?"), Type::nouveau("?")])
);

/// `TYPES_CLES` : types autorisés comme clés de dictionnaire.
pub fn types_cles() -> &'static [&'static Type] {
    static T: OnceLock<Vec<&'static Type>> = OnceLock::new();
    T.get_or_init(|| vec![entier(), texte(), booleen()])
}

/// `TYPES_SIMPLES` : table (nom → type), dans l'ordre d'insertion Python.
pub fn types_simples() -> &'static [(&'static str, &'static Type)] {
    static T: OnceLock<Vec<(&'static str, &'static Type)>> = OnceLock::new();
    T.get_or_init(|| {
        vec![
            ("entier", entier()),
            ("reel", reel()),
            ("texte", texte()),
            ("booleen", booleen()),
            ("rien", rien()),
            ("quelconque", quelconque()),
        ]
    })
}

/// Recherche dans `TYPES_SIMPLES` (miroir de `TYPES_SIMPLES.get(nom)` /
/// `nom in TYPES_SIMPLES`).
pub fn type_simple(nom: &str) -> Option<&'static Type> {
    types_simples()
        .iter()
        .find(|(n, _)| *n == nom)
        .map(|(_, t)| *t)
}

// ------------------------------------------------------- fonctions de types

/// `liste_de(t)` : `Type("liste", (t,))`.
pub fn liste_de(t: &Type) -> Type {
    Type::avec_params("liste", vec![t.clone()])
}

/// `est_liste(t)` : `t.nom == "liste"` (indépendant de la variante, comme Python).
pub fn est_liste(t: &Type) -> bool {
    t.nom() == "liste"
}

/// `element_de(t)` : élément d'une liste (`QUELCONQUE` si `?` ou non-liste).
///
/// Python ferait `IndexError` sur `Type("liste")` sans params — état impossible
/// depuis le frontend ; on retourne `QUELCONQUE`.
pub fn element_de(t: &Type) -> Type {
    if est_liste(t) {
        if let Some(e) = t.params().first() {
            return if e.nom() == "?" {
                quelconque().clone()
            } else {
                e.clone()
            };
        }
    }
    quelconque().clone()
}

/// `dico_de(k, v)` : `Type("dico", (k, v))`.
pub fn dico_de(k: &Type, v: &Type) -> Type {
    Type::avec_params("dico", vec![k.clone(), v.clone()])
}

/// `est_dico(t)` : `t.nom == "dico"` (indépendant de la variante, comme Python).
pub fn est_dico(t: &Type) -> bool {
    t.nom() == "dico"
}

/// `cle_de(t)` : clé d'un dico (`QUELCONQUE` si `?` ou non-dico).
pub fn cle_de(t: &Type) -> Type {
    if est_dico(t) {
        if let Some(k) = t.params().first() {
            return if k.nom() == "?" {
                quelconque().clone()
            } else {
                k.clone()
            };
        }
    }
    quelconque().clone()
}

/// `valeur_de(t)` : valeur d'un dico (`QUELCONQUE` si `?` ou non-dico).
pub fn valeur_de(t: &Type) -> Type {
    if est_dico(t) {
        if let Some(v) = t.params().get(1) {
            return if v.nom() == "?" {
                quelconque().clone()
            } else {
                v.clone()
            };
        }
    }
    quelconque().clone()
}

/// `est_numerique(t)` : `t in (ENTIER, REEL)`.
pub fn est_numerique(t: &Type) -> bool {
    t == entier() || t == reel()
}

/// `optionnel_de(t)` : `T?` — idempotent ; `QUELCONQUE`/`NUL` inchangés.
pub fn optionnel_de(t: &Type) -> Type {
    if est_optionnel(t) || t == quelconque() || t == nul() {
        t.clone()
    } else {
        Type::avec_params("optionnel", vec![t.clone()])
    }
}

/// `est_optionnel(t)` : `t.nom == "optionnel"` **et** ni `TypeFonction` ni
/// `TypeClasse` (miroir exact de l'`isinstance` Python).
pub fn est_optionnel(t: &Type) -> bool {
    t.nom() == "optionnel"
        && !matches!(t.variante(), Variante::Fonction(_) | Variante::Classe { .. })
}

/// `sans_nul(t)` : retire un `?` (sinon `t` inchangé).
pub fn sans_nul(t: &Type) -> Type {
    if est_optionnel(t) {
        // Python ferait IndexError sur Type("optionnel") sans params — état
        // impossible depuis le frontend ; on retourne t.
        t.params().first().cloned().unwrap_or_else(|| t.clone())
    } else {
        t.clone()
    }
}

/// `compatible(source, cible)` : peut-on placer une valeur de type `source` dans
/// un emplacement de type `cible` ?
///
/// **L'ordre des tests est la sémantique** — le reproduire exactement :
/// quelconque → égalité → cible optionnelle → source optionnelle → entier→réel →
/// nul→(rien, nul) → listes (`?` passeloelle) → dicos (`DICO_VIDE` passeloelle) →
/// classes (héritage) → fonctions (contravariance params, covariance retour).
pub fn compatible(source: &Type, cible: &Type) -> bool {
    if cible == quelconque() || source == quelconque() {
        return true;
    }
    if source == cible {
        return true;
    }
    if est_optionnel(cible) {
        if source == nul() {
            return true;
        }
        // Python ferait IndexError sur cible.params[0] si absent — impossible
        // depuis le frontend ; on refuse.
        return match cible.params().first() {
            Some(p) => compatible(&sans_nul(source), p),
            None => false,
        };
    }
    if est_optionnel(source) {
        return false;
    }
    if source == entier() && cible == reel() {
        return true;
    }
    if source == nul() {
        return cible == rien() || cible == nul();
    }
    if est_liste(source) && est_liste(cible) {
        return match (source.params().first(), cible.params().first()) {
            (Some(ps), Some(pc)) => {
                if ps.nom() == "?" || pc.nom() == "?" {
                    true
                } else {
                    compatible(ps, pc)
                }
            }
            // IndexError en Python — impossible depuis le frontend.
            _ => true,
        };
    }
    if est_dico(source) && est_dico(cible) {
        if source == dico_vide() || cible == dico_vide() {
            return true;
        }
        return match (
            source.params().get(0),
            source.params().get(1),
            cible.params().get(0),
            cible.params().get(1),
        ) {
            (Some(ks), Some(vs), Some(kc), Some(vc)) => {
                compatible(ks, kc) && compatible(vs, vc)
            }
            // IndexError en Python — impossible depuis le frontend.
            _ => true,
        };
    }
    if source.est_classe() && cible.est_classe() {
        return source.herite_de(cible.nom());
    }
    if let (Some(sf), Some(cf)) = (source.comme_fonction(), cible.comme_fonction()) {
        // La source doit accepter tous les appels valides pour la cible.
        let n = cf.fixes().len();
        if sf.minimum() > cf.minimum() {
            return false;
        }
        // Python : `source.maximum is not None and (cible.maximum is None or
        // source.maximum < n)` → faux. (La comparaison utilise `n`, pas
        // `cible.maximum` — reproduit exactement.)
        if let Some(max_source) = sf.maximum() {
            match cf.maximum() {
                None => return false,
                Some(_) => {
                    if max_source < n {
                        return false;
                    }
                }
            }
        }
        // Contravariance : compatible(param_cible, param_source).
        for (s, c) in sf.fixes().iter().take(n).zip(cf.fixes().iter()) {
            if !compatible(c, s) {
                return false;
            }
        }
        // Covariance sur le retour.
        return compatible(&sf.retour, &cf.retour);
    }
    false
}

/// `unifier(a, b)` : type commun de deux valeurs (listes littérales, branches…).
///
/// Classes par héritage, numérique → réel, listes/dicos avec « ? », sinon
/// `QUELCONQUE`. L'ordre des tests est la sémantique.
pub fn unifier(a: &Type, b: &Type) -> Type {
    if a == b {
        return a.clone();
    }
    if a.est_classe() && b.est_classe() {
        if a.herite_de(b.nom()) {
            return b.clone();
        }
        if b.herite_de(a.nom()) {
            return a.clone();
        }
    }
    if est_numerique(a) && est_numerique(b) {
        return reel().clone();
    }
    if est_liste(a) && est_liste(b) {
        // Python ferait IndexError sur params[0] si absent — impossible depuis
        // le frontend ; « ? » absent traité comme non-« ? ».
        let qa = a.params().first().map(|p| p.nom() == "?").unwrap_or(false);
        let qb = b.params().first().map(|p| p.nom() == "?").unwrap_or(false);
        if qa {
            return b.clone();
        }
        if qb {
            return a.clone();
        }
        return liste_de(&unifier(&element_de(a), &element_de(b)));
    }
    if est_dico(a) && est_dico(b) {
        if a == dico_vide() {
            return b.clone();
        }
        if b == dico_vide() {
            return a.clone();
        }
        return dico_de(
            &unifier(&cle_de(a), &cle_de(b)),
            &unifier(&valeur_de(a), &valeur_de(b)),
        );
    }
    quelconque().clone()
}

// ------------------------------------------------- runtime (paquet P3)
//
// `type_runtime` et `valeur_compatible` opèrent sur les **valeurs
// d'exécution** : ils n'ont de sens qu'une fois le type `Valeur` du runtime
// écrit (paquet P3). Ils vivent ici — avec le reste du système de types — et
// lisent `crate::natifs::Valeur`. La source Python est rappelée sous chaque
// fonction (règle R1 : la parité prime).

/// `type_runtime(v)` : type NCK d'une valeur à l'exécution.
///
/// ```python
/// def type_runtime(v: object) -> Type:
///     if v is None: return NUL
///     if v is True or v is False: return BOOLEEN
///     if isinstance(v, int): return ENTIER
///     if isinstance(v, float): return REEL
///     if isinstance(v, str): return TEXTE
///     if isinstance(v, list): return liste_de(QUELCONQUE)
///     if isinstance(v, dict): return dico_de(QUELCONQUE, QUELCONQUE)
///     return QUELCONQUE
/// ```
///
/// Les objets, classes, énumérations, modules et fonctions tombent tous dans
/// `QUELCONQUE` : en Python ils ne sont ni `int`, ni `float`, ni `str`, ni
/// `list`, ni `dict`.
pub fn type_runtime(valeur: &Valeur) -> Type {
    match valeur {
        Valeur::Nul => nul().clone(),
        Valeur::Booleen(_) => booleen().clone(),
        Valeur::Entier(_) => entier().clone(),
        Valeur::Reel(_) => reel().clone(),
        Valeur::Texte(_) => texte().clone(),
        Valeur::Liste(_) => liste_de(quelconque()),
        Valeur::Dico(_) => dico_de(quelconque(), quelconque()),
        Valeur::Objet(_)
        | Valeur::Classe(_)
        | Valeur::ValeurEnum(_)
        | Valeur::Enumeration(_)
        | Valeur::Parent(_)
        | Valeur::Module(_)
        | Valeur::Fonction(_) => quelconque().clone(),
    }
}

/// `valeur_compatible(v, t)` : une valeur correspond-elle à un type, à
/// l'exécution ? (contrôle **profond** pour les listes et les dicos).
///
/// ```python
/// def valeur_compatible(v: object, t: Type) -> bool:
///     if t == QUELCONQUE: return True
///     if est_optionnel(t): return v is None or valeur_compatible(v, t.params[0])
///     if isinstance(t, TypeEnum):
///         return getattr(v, "enum", None) == t.nom and type(v).__name__ == "ValeurEnum"
///     if t == ENTIER: return isinstance(v, int) and not isinstance(v, bool)
///     if t == REEL: return isinstance(v, (int, float)) and not isinstance(v, bool)
///     if t == TEXTE: return isinstance(v, str)
///     if t == BOOLEEN: return isinstance(v, bool)
///     if t in (RIEN, NUL): return v is None
///     if est_liste(t):
///         if not isinstance(v, list): return False
///         elem = element_de(t)
///         if elem == QUELCONQUE: return True
///         return all(valeur_compatible(x, elem) for x in v)
///     if est_dico(t):
///         if not isinstance(v, dict): return False
///         k, val = cle_de(t), valeur_de(t)
///         if k == QUELCONQUE and val == QUELCONQUE: return True
///         return all(valeur_compatible(a, k) and valeur_compatible(b, val)
///                    for a, b in v.items())
///     if isinstance(t, TypeFonction): return callable(v)
///     if isinstance(t, TypeClasse):
///         classe = getattr(v, "classe", None)
///         return classe is not None and (classe.nom == t.nom or t.nom in classe.ancetres)
///     return True
/// ```
///
/// **Ordre et gardes repris à la lettre.** En Python `isinstance(True, int)`
/// est *vrai* : les tests `ENTIER` et `REEL` viennent donc **après** les
/// formes simples mais portent la garde `and not isinstance(v, bool)` — d'où
/// ici `Valeur::Entier`/`Valeur::Reel` refusés pour `BOOLEEN` et inversement,
/// sans jamais tester `Booleen` dans la branche `ENTIER`.
pub fn valeur_compatible(valeur: &Valeur, t: &Type) -> bool {
    if t == quelconque() {
        return true;
    }
    if est_optionnel(t) {
        return matches!(valeur, Valeur::Nul)
            || valeur_compatible(valeur, &t.params()[0]);
    }
    if t.est_enumeration() {
        return match valeur {
            Valeur::ValeurEnum(v) => v.nom_enum == t.nom(),
            _ => false,
        };
    }
    if t == entier() {
        return matches!(valeur, Valeur::Entier(_));
    }
    if t == reel() {
        // Python : `isinstance(v, (int, float))` — un entier passe pour un réel.
        return matches!(valeur, Valeur::Entier(_) | Valeur::Reel(_));
    }
    if t == texte() {
        return matches!(valeur, Valeur::Texte(_));
    }
    if t == booleen() {
        return matches!(valeur, Valeur::Booleen(_));
    }
    if t == rien() || t == nul() {
        return matches!(valeur, Valeur::Nul);
    }
    if est_liste(t) {
        let elements = match valeur {
            Valeur::Liste(elements) => elements,
            _ => return false,
        };
        let elem = element_de(t);
        if elem == *quelconque() {
            return true;
        }
        return elements
            .borrow()
            .iter()
            .all(|x| valeur_compatible(x, &elem));
    }
    if est_dico(t) {
        let entrees = match valeur {
            Valeur::Dico(entrees) => entrees,
            _ => return false,
        };
        let k = cle_de(t);
        let val = valeur_de(t);
        if k == *quelconque() && val == *quelconque() {
            return true;
        }
        return entrees
            .borrow()
            .iter()
            .all(|(a, b)| valeur_compatible(a, &k) && valeur_compatible(b, &val));
    }
    if t.est_fonction() {
        // Python : `callable(v)`. Seules les valeurs `Fonction` le sont ici
        // (les classes et les modules ne sont pas appelables dans NCK).
        return matches!(valeur, Valeur::Fonction(_));
    }
    if t.est_classe() {
        // Python : `getattr(v, "classe", None)` — un objet **et** le proxy
        // `parent` portent leur classe ; la classe elle-même (`Valeur::Classe`)
        // n'a pas d'attribut `classe`.
        let porteuse = match valeur {
            Valeur::Objet(objet) => Some(&objet.classe),
            Valeur::Parent(parent) => Some(&parent.classe),
            _ => None,
        };
        return match porteuse {
            // Python : `classe.nom == t.nom or t.nom in classe.ancetres` — ce
            // sont les ancêtres de la classe de la **valeur**, pas ceux du type.
            Some(classe) => classe.nom == t.nom() || classe.ancetres.iter().any(|a| a == t.nom()),
            None => false,
        };
    }
    true
}

// --------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn affichage_types_base() {
        assert_eq!(entier().to_string(), "entier");
        assert_eq!(Type::nouveau("?").to_string(), "?");
        assert_eq!(liste_vide().to_string(), "liste<?>");
        assert_eq!(dico_vide().to_string(), "dico<?, ?>");
        assert_eq!(liste_de(texte()).to_string(), "liste<texte>");
        assert_eq!(
            dico_de(entier(), texte()).to_string(),
            "dico<entier, texte>"
        );
        assert_eq!(optionnel_de(entier()).to_string(), "entier?");
        assert_eq!(
            optionnel_de(&liste_de(entier())).to_string(),
            "liste<entier>?"
        );
    }

    #[test]
    fn affichage_fonction() {
        let f = Type::fonction(vec![entier().clone(), texte().clone()], booleen().clone(), -1, false);
        assert_eq!(f.to_string(), "fonction(entier, texte) -> booleen");
        let f = Type::fonction(vec![entier().clone(), texte().clone()], booleen().clone(), 1, false);
        assert_eq!(f.to_string(), "fonction(entier, texte?) -> booleen");
        let f = Type::fonction(vec![entier().clone(), texte().clone()], booleen().clone(), 0, false);
        assert_eq!(f.to_string(), "fonction(entier?, texte?) -> booleen");
        let f = Type::fonction(vec![texte().clone()], quelconque().clone(), -1, true);
        assert_eq!(f.to_string(), "fonction(...texte) -> quelconque");
        let f = Type::fonction(
            vec![texte().clone(), entier().clone()],
            quelconque().clone(),
            -1,
            true,
        );
        assert_eq!(f.to_string(), "fonction(texte, ...entier) -> quelconque");
        let f = Type::fonction(vec![], quelconque().clone(), -1, false);
        assert_eq!(f.to_string(), "fonction() -> quelconque");
    }

    #[test]
    fn affichage_classe_enum_module() {
        assert_eq!(Type::classe("Vehicule", vec![]).to_string(), "Vehicule");
        assert_eq!(
            Type::classe("Personne", vec!["Vehicule".to_string()]).to_string(),
            "Personne"
        );
        assert_eq!(
            Type::enumeration("Couleur", vec!["ROUGE".to_string()]).to_string(),
            "Couleur"
        );
        assert_eq!(Type::module("maths", "/x/maths.nck").to_string(), "module(maths)");
    }

    #[test]
    fn egalite_structurelle() {
        // Dataclass frozen : égalité par valeur, classe incluse.
        assert_eq!(Type::nouveau("entier"), *entier());
        assert_eq!(liste_de(entier()), Type::avec_params("liste", vec![entier().clone()]));
        assert_ne!(Type::classe("A", vec![]), Type::nouveau("A"));
        assert_ne!(
            Type::classe("A", vec!["B".to_string()]),
            Type::classe("A", vec![])
        );
        assert_ne!(
            Type::fonction(vec![], quelconque().clone(), -1, false),
            Type::nouveau("fonction")
        );
        // Hashable comme en Python (frozen + eq → hash).
        let mut s = HashSet::new();
        s.insert(entier().clone());
        s.insert(Type::nouveau("entier"));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn est_optionnel_exclut_fonction_et_classe() {
        assert!(est_optionnel(&optionnel_de(entier())));
        assert!(!est_optionnel(entier()));
        // Miroir de l'isinstance Python : une classe nommée « optionnel » n'est
        // pas optionnelle.
        assert!(!est_optionnel(&Type::classe("optionnel", vec![])));
    }

    #[test]
    fn optionnel_de_idempotent_et_constantes() {
        let e = optionnel_de(entier());
        assert_eq!(optionnel_de(&e), e); // idempotent
        assert_eq!(optionnel_de(quelconque()), *quelconque());
        assert_eq!(optionnel_de(nul()), *nul());
        assert_eq!(sans_nul(&e), *entier());
        assert_eq!(sans_nul(entier()), *entier());
        assert_eq!(sans_nul(&optionnel_de(texte())), *texte());
    }

    #[test]
    fn compatible_promotions_et_egalites() {
        assert!(compatible(entier(), reel()));
        assert!(!compatible(reel(), entier()));
        assert!(!compatible(booleen(), entier())); // pas de promotion booléenne
        assert!(!compatible(booleen(), reel()));
        assert!(compatible(nul(), rien()));
        assert!(compatible(nul(), nul()));
        assert!(!compatible(nul(), entier()));
        assert!(compatible(quelconque(), entier()));
        assert!(compatible(entier(), quelconque()));
        assert!(compatible(entier(), entier()));
        assert!(!compatible(texte(), booleen()));
    }

    #[test]
    fn compatible_optionnel() {
        let oe = optionnel_de(entier());
        assert!(compatible(entier(), &oe));
        assert!(compatible(nul(), &oe));
        assert!(!compatible(&oe, entier()));
        assert!(compatible(&oe, &oe));
        assert!(compatible(liste_vide(), &liste_de(entier())));
        assert!(compatible(&liste_de(entier()), liste_vide()));
        assert!(compatible(dico_vide(), &dico_de(entier(), texte())));
        assert!(compatible(&dico_de(entier(), texte()), dico_vide()));
        assert!(!compatible(&dico_de(entier(), texte()), &dico_de(texte(), entier())));
    }

    #[test]
    fn compatible_classes() {
        let vehicule = Type::classe("Vehicule", vec![]);
        let personne = Type::classe("Personne", vec!["Vehicule".to_string()]);
        let animal = Type::classe("Animal", vec![]);
        assert!(compatible(&personne, &vehicule));
        assert!(!compatible(&vehicule, &personne));
        assert!(compatible(&personne, &personne));
        assert!(!compatible(&animal, &vehicule));
        assert!(!compatible(&personne, &Type::nouveau("Personne")));
    }

    #[test]
    fn compatible_fonctions_contravariance() {
        // source accepte tout (quelconque) et retourne nul ⊆ cible (entier)->rien
        let s = Type::fonction(
            vec![quelconque().clone()],
            nul().clone(),
            -1,
            false,
        );
        let c = Type::fonction(vec![entier().clone()], rien().clone(), -1, false);
        assert!(compatible(&s, &c));
        // réciproque : cible accepte tout → source (entier)->nul convient
        let s2 = Type::fonction(vec![entier().clone()], nul().clone(), -1, false);
        let c2 = Type::fonction(vec![quelconque().clone()], rien().clone(), -1, false);
        assert!(compatible(&s2, &c2));
        // retour incompatible → faux
        let s3 = Type::fonction(vec![entier().clone()], texte().clone(), -1, false);
        let c3 = Type::fonction(vec![entier().clone()], nul().clone(), -1, false);
        assert!(!compatible(&s3, &c3));
        // arity : source exige plus que la cible ne peut en fournir
        let s4 = Type::fonction(
            vec![entier().clone(), texte().clone()],
            nul().clone(),
            -1,
            false,
        );
        let c4 = Type::fonction(vec![entier().clone()], nul().clone(), -1, false);
        assert!(!compatible(&s4, &c4));
        // variadique : accepte tout arity
        let s5 = Type::fonction(vec![texte().clone()], quelconque().clone(), -1, true);
        let c5 = Type::fonction(vec![texte().clone()], quelconque().clone(), -1, false);
        assert!(compatible(&s5, &c5));
    }

    #[test]
    fn unifier_tables() {
        assert_eq!(unifier(entier(), reel()), *reel());
        assert_eq!(unifier(reel(), reel()), *reel());
        assert_eq!(unifier(texte(), entier()), *quelconque());
        let vehicule = Type::classe("Vehicule", vec![]);
        let personne = Type::classe("Personne", vec!["Vehicule".to_string()]);
        assert_eq!(unifier(&personne, &vehicule), vehicule);
        // dans les deux sens : le type commun est l'ancêtre (Vehicule)
        assert_eq!(unifier(&vehicule, &personne), vehicule);
        assert_eq!(
            unifier(&liste_de(entier()), &liste_de(texte())),
            liste_de(quelconque())
        );
        assert_eq!(unifier(liste_vide(), &liste_de(entier())), liste_de(entier()));
        // dico + liste : formes différentes → QUELCONQUE
        assert_eq!(
            unifier(&dico_de(entier(), texte()), liste_vide()),
            *quelconque()
        );
        assert_eq!(
            unifier(&dico_de(entier(), texte()), dico_vide()),
            dico_de(entier(), texte())
        );
        assert_eq!(
            unifier(&dico_de(entier(), texte()), &dico_de(texte(), entier())),
            dico_de(quelconque(), quelconque())
        );
        assert_eq!(unifier(&vehicule, entier()), *quelconque());
        assert_eq!(unifier(entier(), entier()), *entier());
    }

    #[test]
    fn herite_de() {
        let personne = Type::classe("Personne", vec!["Vehicule".to_string()]);
        assert!(personne.herite_de("Vehicule"));
        assert!(personne.herite_de("Personne"));
        assert!(!personne.herite_de("Animal"));
        // non-classe : false (Python lève AttributeError, appelants gardés)
        assert!(!entier().herite_de("entier"));
    }

    #[test]
    fn extraction_listes_dicos() {
        assert_eq!(element_de(&liste_de(entier())), *entier());
        assert_eq!(element_de(liste_vide()), *quelconque());
        assert_eq!(element_de(texte()), *quelconque());
        let d = dico_de(entier(), texte());
        assert_eq!(cle_de(&d), *entier());
        assert_eq!(valeur_de(&d), *texte());
        assert_eq!(cle_de(dico_vide()), *quelconque());
        assert_eq!(valeur_de(dico_vide()), *quelconque());
        assert_eq!(cle_de(entier()), *quelconque());
        assert!(est_numerique(entier()) && est_numerique(reel()));
        assert!(!est_numerique(booleen()) && !est_numerique(texte()));
        assert!(est_liste(liste_vide()) && !est_liste(dico_vide()));
        assert!(est_dico(dico_vide()) && !est_dico(liste_vide()));
    }

    #[test]
    fn constantes_de_module() {
        assert_eq!(types_cles().len(), 3);
        assert!(types_cles().contains(&entier()));
        assert!(types_cles().contains(&texte()));
        assert!(types_cles().contains(&booleen()));
        assert!(!types_cles().contains(&reel()));
        assert_eq!(types_simples().len(), 6);
        assert_eq!(type_simple("entier"), Some(entier()));
        assert_eq!(type_simple("quelconque"), Some(quelconque()));
        // « nul » n'est PAS un type simple (miroir du dict Python)
        assert_eq!(type_simple("nul"), None);
        assert_eq!(type_simple("liste"), None);
        assert_eq!(type_simple("optionnel"), None);
        assert_eq!(type_simple("?"), None);
    }

    #[test]
    fn variantes_et_accesseurs() {
        let f = Type::fonction(vec![entier().clone()], texte().clone(), 1, false);
        assert!(f.est_fonction());
        let sig = f.comme_fonction().unwrap();
        assert_eq!(sig.obligatoires, 1);
        assert!(!sig.variadique);
        assert_eq!(sig.fixes().len(), 1);
        assert_eq!(sig.minimum(), 1);
        assert_eq!(sig.maximum(), Some(1));
        assert!(!f.est_classe() && !f.est_enumeration() && !f.est_module());
        let e = Type::enumeration("Couleur", vec!["ROUGE".to_string(), "VERT".to_string()]);
        assert!(e.est_enumeration());
        assert_eq!(e.valeurs(), ["ROUGE", "VERT"]);
        let m = Type::module("maths", "/x/maths.nck");
        assert!(m.est_module());
        assert_eq!(m.chemin(), "/x/maths.nck");
        assert_eq!(entier().chemin(), "");
    }
}

// ==================================================================
// FICHIER GÉNÉRÉ — ors du système de types (paquet P2).
//
// Tableaux attendus calculés depuis `nck/types_nck.py` (moteur Python de
// référence, gelé — règle R9) le 2026-12-03, base `20722cd` :
//   33 types × 33 types → matrice `compatible` (1089 paires) et matrice
//   `unifier` (1089 paires), plus affichage, prédicats, extracteurs et
//   propriétés des fonctions. Ne jamais éditer ces tables à la main :
//   toute divergence signalée est un bug de portage à corriger côté Rust.
// ==================================================================
#[cfg(test)]
mod ors {
    use super::*;

    fn construire(etiquette: &str) -> Type {
        match etiquette {
            "entier" => entier().clone(),
            "reel" => reel().clone(),
            "texte" => texte().clone(),
            "booleen" => booleen().clone(),
            "rien" => rien().clone(),
            "nul" => nul().clone(),
            "quelconque" => quelconque().clone(),
            "interrogation" => Type::nouveau("?"),
            "liste_vide" => liste_vide().clone(),
            "dico_vide" => dico_vide().clone(),
            "liste_entier" => liste_de(entier()),
            "liste_texte" => liste_de(texte()),
            "liste_quelconque" => liste_de(quelconque()),
            "liste_liste_entier" => liste_de(&liste_de(entier())),
            "dico_texte_entier" => dico_de(texte(), entier()),
            "dico_entier_texte" => dico_de(entier(), texte()),
            "dico_quelconque" => dico_de(quelconque(), quelconque()),
            "opt_entier" => optionnel_de(&entier()),
            "opt_liste_entier" => optionnel_de(&liste_de(entier())),
            "opt_quelconque" => optionnel_de(&quelconque()),
            "opt_nul" => optionnel_de(&nul()),
            "classe_Vehicule" => Type::classe("Vehicule", vec![]),
            "classe_Personne" => Type::classe("Personne", vec!["Vehicule".to_string()]),
            "classe_Animal" => Type::classe("Animal", vec![]),
            "enum_Couleur" => Type::enumeration("Couleur", vec!["ROUGE".to_string(), "VERT".to_string()]),
            "module_maths" => Type::module("maths", "/x/maths.nck"),
            "fonction_1x1" => Type::fonction(vec![entier().clone()], reel().clone(), -1, false),
            "fonction_1x1_tous_opt" => Type::fonction(vec![entier().clone()], reel().clone(), 0, false),
            "fonction_2x2" => Type::fonction(vec![entier().clone(), texte().clone()], booleen().clone(), 1, false),
            "fonction_variadique" => Type::fonction(vec![texte().clone()], quelconque().clone(), -1, true),
            "fonction_3x1" => Type::fonction(vec![entier().clone(), reel().clone(), texte().clone()], nul().clone(), 2, false),
            "fonction_0x0" => Type::fonction(vec![], quelconque().clone(), -1, false),
            "fonction_opt_entier" => Type::fonction(vec![optionnel_de(&entier())], texte().clone(), -1, false),
            autre => panic!("étiquette inconnue : {}", autre),
        }
    }

    struct Ligne {
        etiquette: &'static str,
        affichage: &'static str,
        est_liste: bool,
        est_dico: bool,
        est_optionnel: bool,
        est_numerique: bool,
        element_de: &'static str,
        cle_de: &'static str,
        valeur_de: &'static str,
        sans_nul: &'static str,
        optionnel_de_str: &'static str,
        est_fonction: bool,
        herite_vehicule: Option<bool>,
        herite_personne: Option<bool>,
        herite_animal: Option<bool>,
        herite_entier: Option<bool>,
        minimum: Option<usize>,
        maximum: Option<usize>,
        fixes: Option<&'static str>,
    }

    const TABLE: &[Ligne] = &[
    Ligne {
etiquette: "entier",
affichage: "entier",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: true,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "entier",
optionnel_de_str: "entier?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "reel",
affichage: "reel",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: true,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "reel",
optionnel_de_str: "reel?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "texte",
affichage: "texte",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "texte",
optionnel_de_str: "texte?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "booleen",
affichage: "booleen",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "booleen",
optionnel_de_str: "booleen?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "rien",
affichage: "rien",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "rien",
optionnel_de_str: "rien?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "nul",
affichage: "nul",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "nul",
optionnel_de_str: "nul",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "quelconque",
affichage: "quelconque",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "quelconque",
optionnel_de_str: "quelconque",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "interrogation",
affichage: "?",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "?",
optionnel_de_str: "??",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "liste_vide",
affichage: "liste<?>",
est_liste: true,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "liste<?>",
optionnel_de_str: "liste<?>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "dico_vide",
affichage: "dico<?, ?>",
est_liste: false,
est_dico: true,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "dico<?, ?>",
optionnel_de_str: "dico<?, ?>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "liste_entier",
affichage: "liste<entier>",
est_liste: true,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "entier",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "liste<entier>",
optionnel_de_str: "liste<entier>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "liste_texte",
affichage: "liste<texte>",
est_liste: true,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "texte",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "liste<texte>",
optionnel_de_str: "liste<texte>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "liste_quelconque",
affichage: "liste<quelconque>",
est_liste: true,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "liste<quelconque>",
optionnel_de_str: "liste<quelconque>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "liste_liste_entier",
affichage: "liste<liste<entier>>",
est_liste: true,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "liste<entier>",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "liste<liste<entier>>",
optionnel_de_str: "liste<liste<entier>>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "dico_texte_entier",
affichage: "dico<texte, entier>",
est_liste: false,
est_dico: true,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "texte",
valeur_de: "entier",
sans_nul: "dico<texte, entier>",
optionnel_de_str: "dico<texte, entier>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "dico_entier_texte",
affichage: "dico<entier, texte>",
est_liste: false,
est_dico: true,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "entier",
valeur_de: "texte",
sans_nul: "dico<entier, texte>",
optionnel_de_str: "dico<entier, texte>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "dico_quelconque",
affichage: "dico<quelconque, quelconque>",
est_liste: false,
est_dico: true,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "dico<quelconque, quelconque>",
optionnel_de_str: "dico<quelconque, quelconque>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "opt_entier",
affichage: "entier?",
est_liste: false,
est_dico: false,
est_optionnel: true,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "entier",
optionnel_de_str: "entier?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "opt_liste_entier",
affichage: "liste<entier>?",
est_liste: false,
est_dico: false,
est_optionnel: true,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "liste<entier>",
optionnel_de_str: "liste<entier>?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "opt_quelconque",
affichage: "quelconque",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "quelconque",
optionnel_de_str: "quelconque",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "opt_nul",
affichage: "nul",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "nul",
optionnel_de_str: "nul",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "classe_Vehicule",
affichage: "Vehicule",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "Vehicule",
optionnel_de_str: "Vehicule?",
est_fonction: false,
herite_vehicule: Some(true),
herite_personne: Some(false),
herite_animal: Some(false),
herite_entier: Some(false),
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "classe_Personne",
affichage: "Personne",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "Personne",
optionnel_de_str: "Personne?",
est_fonction: false,
herite_vehicule: Some(true),
herite_personne: Some(true),
herite_animal: Some(false),
herite_entier: Some(false),
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "classe_Animal",
affichage: "Animal",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "Animal",
optionnel_de_str: "Animal?",
est_fonction: false,
herite_vehicule: Some(false),
herite_personne: Some(false),
herite_animal: Some(true),
herite_entier: Some(false),
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "enum_Couleur",
affichage: "Couleur",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "Couleur",
optionnel_de_str: "Couleur?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "module_maths",
affichage: "module(maths)",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "module(maths)",
optionnel_de_str: "module(maths)?",
est_fonction: false,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: None,
maximum: None,
fixes: None    },
    Ligne {
etiquette: "fonction_1x1",
affichage: "fonction(entier) -> reel",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction(entier) -> reel",
optionnel_de_str: "fonction(entier) -> reel?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(1),
maximum: Some(1),
fixes: Some("entier")    },
    Ligne {
etiquette: "fonction_1x1_tous_opt",
affichage: "fonction(entier?) -> reel",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction(entier?) -> reel",
optionnel_de_str: "fonction(entier?) -> reel?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(0),
maximum: Some(1),
fixes: Some("entier")    },
    Ligne {
etiquette: "fonction_2x2",
affichage: "fonction(entier, texte?) -> booleen",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction(entier, texte?) -> booleen",
optionnel_de_str: "fonction(entier, texte?) -> booleen?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(1),
maximum: Some(2),
fixes: Some("entier, texte")    },
    Ligne {
etiquette: "fonction_variadique",
affichage: "fonction(...texte) -> quelconque",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction(...texte) -> quelconque",
optionnel_de_str: "fonction(...texte) -> quelconque?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(0),
maximum: None,
fixes: Some("")    },
    Ligne {
etiquette: "fonction_3x1",
affichage: "fonction(entier, reel, texte?) -> nul",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction(entier, reel, texte?) -> nul",
optionnel_de_str: "fonction(entier, reel, texte?) -> nul?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(2),
maximum: Some(3),
fixes: Some("entier, reel, texte")    },
    Ligne {
etiquette: "fonction_0x0",
affichage: "fonction() -> quelconque",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction() -> quelconque",
optionnel_de_str: "fonction() -> quelconque?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(0),
maximum: Some(0),
fixes: Some("")    },
    Ligne {
etiquette: "fonction_opt_entier",
affichage: "fonction(entier?) -> texte",
est_liste: false,
est_dico: false,
est_optionnel: false,
est_numerique: false,
element_de: "quelconque",
cle_de: "quelconque",
valeur_de: "quelconque",
sans_nul: "fonction(entier?) -> texte",
optionnel_de_str: "fonction(entier?) -> texte?",
est_fonction: true,
herite_vehicule: None,
herite_personne: None,
herite_animal: None,
herite_entier: None,
minimum: Some(1),
maximum: Some(1),
fixes: Some("entier?")    },
    ];

    #[test]
    fn ors_proprietes() {
        for g in TABLE {
            let t = construire(g.etiquette);
            assert_eq!(t.to_string(), g.affichage, "str({})", g.etiquette);
            assert_eq!(est_liste(&t), g.est_liste, "est_liste({})", g.etiquette);
            assert_eq!(est_dico(&t), g.est_dico, "est_dico({})", g.etiquette);
            assert_eq!(est_optionnel(&t), g.est_optionnel, "est_optionnel({})", g.etiquette);
            assert_eq!(est_numerique(&t), g.est_numerique, "est_numerique({})", g.etiquette);
            assert_eq!(element_de(&t).to_string(), g.element_de, "element_de({})", g.etiquette);
            assert_eq!(cle_de(&t).to_string(), g.cle_de, "cle_de({})", g.etiquette);
            assert_eq!(valeur_de(&t).to_string(), g.valeur_de, "valeur_de({})", g.etiquette);
            assert_eq!(sans_nul(&t).to_string(), g.sans_nul, "sans_nul({})", g.etiquette);
            assert_eq!(optionnel_de(&t).to_string(), g.optionnel_de_str, "optionnel_de({})", g.etiquette);
            if let Some(attendu) = g.herite_vehicule {
                assert_eq!(t.herite_de("Vehicule"), attendu, "herite_de(Vehicule) de {}", g.etiquette);
            }
            if let Some(attendu) = g.herite_personne {
                assert_eq!(t.herite_de("Personne"), attendu, "herite_de(Personne) de {}", g.etiquette);
            }
            if let Some(attendu) = g.herite_animal {
                assert_eq!(t.herite_de("Animal"), attendu, "herite_de(Animal) de {}", g.etiquette);
            }
            if let Some(attendu) = g.herite_entier {
                assert_eq!(t.herite_de("entier"), attendu, "herite_de(entier) de {}", g.etiquette);
            }
            if g.est_fonction {
                let f = t.comme_fonction().expect("est_fonction");
                assert_eq!(f.minimum(), g.minimum.expect("minimum"), "minimum({})", g.etiquette);
                assert_eq!(f.maximum(), g.maximum, "maximum({})", g.etiquette);
                let fixes = f.fixes().iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
                assert_eq!(fixes, g.fixes.expect("fixes"), "fixes({})", g.etiquette);
            } else {
                assert!(t.comme_fonction().is_none(), "comme_fonction({})", g.etiquette);
            }
        }
    }

    #[test]
    fn ors_compatibilite() {
        for (source, cas) in COMPAT {
            for (cible, attendu) in *cas {
                let obtenu = compatible(&construire(source), &construire(cible));
                assert_eq!(obtenu, *attendu, "compatible({}, {})", source, cible);
            }
        }
    }

    const COMPAT: &[(&str, &[(&str, bool)])] = &[
        ("entier", &[("entier", true), ("reel", true), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", true), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("reel", &[("entier", false), ("reel", true), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("texte", &[("entier", false), ("reel", false), ("texte", true), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("booleen", &[("entier", false), ("reel", false), ("texte", false), ("booleen", true), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("rien", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", true), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("nul", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", true), ("nul", true), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", true), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", true), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("quelconque", &[("entier", true), ("reel", true), ("texte", true), ("booleen", true), ("rien", true), ("nul", true), ("quelconque", true), ("interrogation", true), ("liste_vide", true), ("dico_vide", true), ("liste_entier", true), ("liste_texte", true), ("liste_quelconque", true), ("liste_liste_entier", true), ("dico_texte_entier", true), ("dico_entier_texte", true), ("dico_quelconque", true), ("opt_entier", true), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", true), ("classe_Vehicule", true), ("classe_Personne", true), ("classe_Animal", true), ("enum_Couleur", true), ("module_maths", true), ("fonction_1x1", true), ("fonction_1x1_tous_opt", true), ("fonction_2x2", true), ("fonction_variadique", true), ("fonction_3x1", true), ("fonction_0x0", true), ("fonction_opt_entier", true)]),
        ("interrogation", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", true), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("liste_vide", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", true), ("dico_vide", false), ("liste_entier", true), ("liste_texte", true), ("liste_quelconque", true), ("liste_liste_entier", true), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("dico_vide", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", true), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", true), ("dico_entier_texte", true), ("dico_quelconque", true), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("liste_entier", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", true), ("dico_vide", false), ("liste_entier", true), ("liste_texte", false), ("liste_quelconque", true), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("liste_texte", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", true), ("dico_vide", false), ("liste_entier", false), ("liste_texte", true), ("liste_quelconque", true), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("liste_quelconque", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", true), ("dico_vide", false), ("liste_entier", true), ("liste_texte", true), ("liste_quelconque", true), ("liste_liste_entier", true), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("liste_liste_entier", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", true), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", true), ("liste_liste_entier", true), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("dico_texte_entier", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", true), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", true), ("dico_entier_texte", false), ("dico_quelconque", true), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("dico_entier_texte", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", true), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", true), ("dico_quelconque", true), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("dico_quelconque", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", true), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", true), ("dico_entier_texte", true), ("dico_quelconque", true), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("opt_entier", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", true), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("opt_liste_entier", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("opt_quelconque", &[("entier", true), ("reel", true), ("texte", true), ("booleen", true), ("rien", true), ("nul", true), ("quelconque", true), ("interrogation", true), ("liste_vide", true), ("dico_vide", true), ("liste_entier", true), ("liste_texte", true), ("liste_quelconque", true), ("liste_liste_entier", true), ("dico_texte_entier", true), ("dico_entier_texte", true), ("dico_quelconque", true), ("opt_entier", true), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", true), ("classe_Vehicule", true), ("classe_Personne", true), ("classe_Animal", true), ("enum_Couleur", true), ("module_maths", true), ("fonction_1x1", true), ("fonction_1x1_tous_opt", true), ("fonction_2x2", true), ("fonction_variadique", true), ("fonction_3x1", true), ("fonction_0x0", true), ("fonction_opt_entier", true)]),
        ("opt_nul", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", true), ("nul", true), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", true), ("opt_liste_entier", true), ("opt_quelconque", true), ("opt_nul", true), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("classe_Vehicule", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", true), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("classe_Personne", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", true), ("classe_Personne", true), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("classe_Animal", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", true), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("enum_Couleur", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", true), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("module_maths", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", true), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("fonction_1x1", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", true), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("fonction_1x1_tous_opt", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", true), ("fonction_1x1_tous_opt", true), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", true), ("fonction_opt_entier", false)]),
        ("fonction_2x2", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", true), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("fonction_variadique", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", true), ("fonction_1x1_tous_opt", true), ("fonction_2x2", true), ("fonction_variadique", true), ("fonction_3x1", true), ("fonction_0x0", true), ("fonction_opt_entier", true)]),
        ("fonction_3x1", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", true), ("fonction_0x0", false), ("fonction_opt_entier", false)]),
        ("fonction_0x0", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", true), ("fonction_opt_entier", false)]),
        ("fonction_opt_entier", &[("entier", false), ("reel", false), ("texte", false), ("booleen", false), ("rien", false), ("nul", false), ("quelconque", true), ("interrogation", false), ("liste_vide", false), ("dico_vide", false), ("liste_entier", false), ("liste_texte", false), ("liste_quelconque", false), ("liste_liste_entier", false), ("dico_texte_entier", false), ("dico_entier_texte", false), ("dico_quelconque", false), ("opt_entier", false), ("opt_liste_entier", false), ("opt_quelconque", true), ("opt_nul", false), ("classe_Vehicule", false), ("classe_Personne", false), ("classe_Animal", false), ("enum_Couleur", false), ("module_maths", false), ("fonction_1x1", false), ("fonction_1x1_tous_opt", false), ("fonction_2x2", false), ("fonction_variadique", false), ("fonction_3x1", false), ("fonction_0x0", false), ("fonction_opt_entier", true)]),
    ];

    #[test]
    fn ors_unification() {
        for (a, cas) in UNIFIER {
            for (b, attendu) in *cas {
                let obtenu = unifier(&construire(a), &construire(b));
                assert_eq!(obtenu.to_string(), *attendu, "unifier({}, {})", a, b);
            }
        }
    }

    const UNIFIER: &[(&str, &[(&str, &str)])] = &[
        ("entier", &[("entier", "entier"), ("reel", "reel"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("reel", &[("entier", "reel"), ("reel", "reel"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("texte", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "texte"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("booleen", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "booleen"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("rien", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "rien"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("nul", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "nul"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "nul"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("quelconque", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("interrogation", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "?"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("liste_vide", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "liste<?>"), ("dico_vide", "quelconque"), ("liste_entier", "liste<entier>"), ("liste_texte", "liste<texte>"), ("liste_quelconque", "liste<quelconque>"), ("liste_liste_entier", "liste<liste<entier>>"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("dico_vide", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "dico<?, ?>"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "dico<texte, entier>"), ("dico_entier_texte", "dico<entier, texte>"), ("dico_quelconque", "dico<quelconque, quelconque>"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("liste_entier", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "liste<entier>"), ("dico_vide", "quelconque"), ("liste_entier", "liste<entier>"), ("liste_texte", "liste<quelconque>"), ("liste_quelconque", "liste<quelconque>"), ("liste_liste_entier", "liste<quelconque>"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("liste_texte", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "liste<texte>"), ("dico_vide", "quelconque"), ("liste_entier", "liste<quelconque>"), ("liste_texte", "liste<texte>"), ("liste_quelconque", "liste<quelconque>"), ("liste_liste_entier", "liste<quelconque>"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("liste_quelconque", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "liste<quelconque>"), ("dico_vide", "quelconque"), ("liste_entier", "liste<quelconque>"), ("liste_texte", "liste<quelconque>"), ("liste_quelconque", "liste<quelconque>"), ("liste_liste_entier", "liste<quelconque>"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("liste_liste_entier", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "liste<liste<entier>>"), ("dico_vide", "quelconque"), ("liste_entier", "liste<quelconque>"), ("liste_texte", "liste<quelconque>"), ("liste_quelconque", "liste<quelconque>"), ("liste_liste_entier", "liste<liste<entier>>"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("dico_texte_entier", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "dico<texte, entier>"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "dico<texte, entier>"), ("dico_entier_texte", "dico<quelconque, quelconque>"), ("dico_quelconque", "dico<quelconque, quelconque>"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("dico_entier_texte", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "dico<entier, texte>"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "dico<quelconque, quelconque>"), ("dico_entier_texte", "dico<entier, texte>"), ("dico_quelconque", "dico<quelconque, quelconque>"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("dico_quelconque", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "dico<quelconque, quelconque>"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "dico<quelconque, quelconque>"), ("dico_entier_texte", "dico<quelconque, quelconque>"), ("dico_quelconque", "dico<quelconque, quelconque>"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("opt_entier", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "entier?"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("opt_liste_entier", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "liste<entier>?"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("opt_quelconque", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("opt_nul", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "nul"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "nul"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("classe_Vehicule", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "Vehicule"), ("classe_Personne", "Vehicule"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("classe_Personne", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "Vehicule"), ("classe_Personne", "Personne"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("classe_Animal", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "Animal"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("enum_Couleur", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "Couleur"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("module_maths", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "module(maths)"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_1x1", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "fonction(entier) -> reel"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_1x1_tous_opt", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "fonction(entier?) -> reel"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_2x2", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "fonction(entier, texte?) -> booleen"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_variadique", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "fonction(...texte) -> quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_3x1", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "fonction(entier, reel, texte?) -> nul"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_0x0", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "fonction() -> quelconque"), ("fonction_opt_entier", "quelconque")]),
        ("fonction_opt_entier", &[("entier", "quelconque"), ("reel", "quelconque"), ("texte", "quelconque"), ("booleen", "quelconque"), ("rien", "quelconque"), ("nul", "quelconque"), ("quelconque", "quelconque"), ("interrogation", "quelconque"), ("liste_vide", "quelconque"), ("dico_vide", "quelconque"), ("liste_entier", "quelconque"), ("liste_texte", "quelconque"), ("liste_quelconque", "quelconque"), ("liste_liste_entier", "quelconque"), ("dico_texte_entier", "quelconque"), ("dico_entier_texte", "quelconque"), ("dico_quelconque", "quelconque"), ("opt_entier", "quelconque"), ("opt_liste_entier", "quelconque"), ("opt_quelconque", "quelconque"), ("opt_nul", "quelconque"), ("classe_Vehicule", "quelconque"), ("classe_Personne", "quelconque"), ("classe_Animal", "quelconque"), ("enum_Couleur", "quelconque"), ("module_maths", "quelconque"), ("fonction_1x1", "quelconque"), ("fonction_1x1_tous_opt", "quelconque"), ("fonction_2x2", "quelconque"), ("fonction_variadique", "quelconque"), ("fonction_3x1", "quelconque"), ("fonction_0x0", "quelconque"), ("fonction_opt_entier", "fonction(entier?) -> texte")]),
    ];

    #[test]
    fn ors_types_simples() {
        for (nom, attendu) in TYPES_SIMPLES_OR {
            let obtenu = type_simple(nom).map(|t| t.to_string());
            assert_eq!(obtenu.as_deref(), Some(*attendu), "type_simple({:?})", nom);
        }
        for invalide in ["nul", "?", "liste", "dico", "fonction", "classe", "optionnel", "", "entier "] {
            assert!(type_simple(invalide).is_none(), "type_simple({:?}) devrait être None", invalide);
        }
    }

    const TYPES_SIMPLES_OR: &[(&str, &str)] = &[
        ("entier", "entier"),
        ("reel", "reel"),
        ("texte", "texte"),
        ("booleen", "booleen"),
        ("rien", "rien"),
        ("quelconque", "quelconque"),
    ];
}

// ---------------------------------------------------------------- runtime (P3)

#[cfg(test)]
mod tests_runtime {
    //! Ors **extraits du Python** (`nck/types_nck.py`) : chaque ligne ci-dessous
    //! a été produite par `type_runtime` / `valeur_compatible` sur le moteur de
    //! référence, avec les mêmes valeurs (voir `outils/` — la table est figée
    //! ici pour que `cargo test` suffise).

    use super::*;
    use crate::interpreteur::Env;
    use crate::natifs::{
        ClasseNck, Corps, EnumNck, FonctionNck, ModuleNck, ObjetNck, OrdMap, ParentNck, Valeur,
        ValeurEnum,
    };
    use std::collections::HashMap;
    use std::rc::Rc;

    fn classe(nom: &str, ancetres: &[&str]) -> Rc<ClasseNck> {
        Rc::new(ClasseNck {
            nom: nom.to_string(),
            ancetres: ancetres.iter().map(|a| a.to_string()).collect(),
            champs: Vec::new(),
            types_champs: HashMap::new(),
            defauts: HashMap::new(),
            methodes: HashMap::new(),
            statiques: HashMap::new(),
            constantes: HashMap::new(),
            abstraites: Vec::new(),
            parent: None,
        })
    }

    /// Les valeurs d'exécution du corpus, dans le même ordre des deux côtés.
    fn valeurs() -> Vec<(&'static str, Valeur)> {
        let personne = classe("Personne", &["Vivant"]);
        let objet = Rc::new(ObjetNck {
            classe: personne.clone(),
            champs: OrdMap::nouveau(),
        });
        let classe_personne = personne.clone();
        let enumeration = Rc::new(EnumNck::nouvelle(
            "Couleur",
            &["ROUGE".to_string(), "VERT".to_string()],
        ));
        let fonction = Rc::new(FonctionNck {
            nom: "ecrire".to_string(),
            arite: -1,
            arite_min: -1,
            corps: Corps::Native("ecrire"),
        });
        vec![
            ("None", Valeur::Nul),
            ("True", Valeur::Booleen(true)),
            ("False", Valeur::Booleen(false)),
            ("42", Valeur::Entier(crate::natifs::BigInt::de_i64(42))),
            ("3.14", Valeur::Reel(3.14)),
            ("texte", Valeur::Texte("x".to_string())),
            ("liste vide", Valeur::liste(vec![])),
            ("liste non vide", Valeur::liste(vec![Valeur::entier(1), Valeur::entier(2)])),
            ("dico vide", Valeur::Dico(Rc::new(std::cell::RefCell::new(OrdMap::nouveau())))),
            (
                "dico non vide",
                Valeur::dico(vec![(Valeur::Texte("a".into()), Valeur::entier(1))]),
            ),
            ("objet", Valeur::Objet(objet.clone())),
            // (le proxy `parent` porte la même classe que l'objet)
            ("classe", Valeur::Classe(classe_personne)),
            (
                "valeur d'enum",
                Valeur::ValeurEnum(Rc::new(ValeurEnum {
                    nom_enum: "Couleur".to_string(),
                    nom: "ROUGE".to_string(),
                    indice: 0,
                })),
            ),
            ("enum", Valeur::Enumeration(enumeration)),
            ("fonction", Valeur::Fonction(fonction)),
            (
                "module",
                Valeur::Module(Rc::new(ModuleNck {
                    nom: "maths".to_string(),
                    env: Env::racine(),
                })),
            ),
            (
                "parent",
                Valeur::Parent(Rc::new(ParentNck {
                    objet: objet.clone(),
                    classe: personne.clone(),
                })),
            ),
        ]
    }

    /// `type_runtime` : le type NCK de chaque valeur.
    #[test]
    fn type_runtime_comme_le_python() {
        let ors = [
            ("None", "nul"),
            ("True", "booleen"),
            ("False", "booleen"),
            ("42", "entier"),
            ("3.14", "reel"),
            ("texte", "texte"),
            ("liste vide", "liste<quelconque>"),
            ("liste non vide", "liste<quelconque>"),
            ("dico vide", "dico<quelconque, quelconque>"),
            ("dico non vide", "dico<quelconque, quelconque>"),
            ("objet", "quelconque"),
            ("classe", "quelconque"),
            ("valeur d'enum", "quelconque"),
            ("enum", "quelconque"),
            ("fonction", "quelconque"),
            ("module", "quelconque"),
            ("parent", "quelconque"),
        ];
        let valeurs = valeurs();
        assert_eq!(ors.len(), valeurs.len());
        for ((nom, valeur), (_, attente)) in valeurs.iter().zip(ors) {
            assert_eq!(
                type_runtime(valeur).to_string(),
                attente,
                "type_runtime({})",
                nom
            );
        }
    }

    /// `valeur_compatible` : la matrice type × valeur, produite par le Python.
    #[test]
    fn valeur_compatible_comme_le_python() {
        // (type, [(valeur, compatible), …]) — ordre des valeurs = `valeurs()`.
        let matrice: Vec<(&str, Type, &[bool])> = vec![
            ("entier", entier().clone(), &[false, false, false, true, false, false, false, false, false, false, false, false, false, false, false, false, false]),
            ("reel", reel().clone(), &[false, false, false, true, true, false, false, false, false, false, false, false, false, false, false, false, false]),
            ("texte", texte().clone(), &[false, false, false, false, false, true, false, false, false, false, false, false, false, false, false, false, false]),
            ("booleen", booleen().clone(), &[false, true, true, false, false, false, false, false, false, false, false, false, false, false, false, false, false]),
            ("rien", rien().clone(), &[true, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false]),
            ("nul", nul().clone(), &[true, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false]),
            ("quelconque", quelconque().clone(), &[true; 17]),
            ("liste<?>", liste_vide().clone(), &[false, false, false, false, false, false, true, true, false, false, false, false, false, false, false, false, false]),
            ("liste<entier>", liste_de(entier()), &[false, false, false, false, false, false, true, true, false, false, false, false, false, false, false, false, false]),
            ("liste<liste<entier>>", liste_de(&liste_de(entier())), &[false, false, false, false, false, false, true, false, false, false, false, false, false, false, false, false, false]),
            ("dico<?,?>", dico_vide().clone(), &[false, false, false, false, false, false, false, false, true, true, false, false, false, false, false, false, false]),
            ("dico<entier,texte>", dico_de(entier(), texte()), &[false, false, false, false, false, false, false, false, true, false, false, false, false, false, false, false, false]),
            ("entier?", optionnel_de(entier()), &[true, false, false, true, false, false, false, false, false, false, false, false, false, false, false, false, false]),
            ("classe Personne", Type::classe("Personne", vec!["Vivant".to_string()]), &[false, false, false, false, false, false, false, false, false, false, true, false, false, false, false, false, true]),
            ("classe Vivant", Type::classe("Vivant", vec![]), &[false, false, false, false, false, false, false, false, false, false, true, false, false, false, false, false, true]),
            ("enum Couleur", Type::enumeration("Couleur", vec!["ROUGE".to_string(), "VERT".to_string()]), &[false, false, false, false, false, false, false, false, false, false, false, false, true, false, false, false, false]),
            ("fonction", Type::fonction(vec![entier().clone()], reel().clone(), -1, false), &[false, false, false, false, false, false, false, false, false, false, false, false, false, false, true, false, false]),
        ];
        let valeurs = valeurs();
        for (nom_type, type_, ors) in matrice {
            assert_eq!(ors.len(), valeurs.len(), "ligne « {} »", nom_type);
            for ((nom_valeur, valeur), attendu) in valeurs.iter().zip(ors) {
                assert_eq!(
                    valeur_compatible(valeur, &type_),
                    *attendu,
                    "valeur_compatible({}, {})",
                    nom_valeur,
                    nom_type
                );
            }
        }
    }
}
