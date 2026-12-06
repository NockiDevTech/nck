//! Arbre syntaxique abstrait (AST) du langage NCK.
//!
//! Portage fidèle de `nck/arbre.py` — **socle partagé gelé (paquet P0)** :
//! le parseur (P1), le vérificateur (P2) et l'interpréteur (P3) construisent
//! tous sur ces types. Personne d'autre que le responsable du paquet P0 ne
//! modifie ce fichier (règle R4 de `moteur/PLAN.md`) ; un besoin d'évolution
//! s'expose d'abord à l'utilisateur.
//!
//! ## Correspondance avec Python
//!
//! - chaque `@dataclass` devient une struct aux **mêmes champs** (mêmes noms,
//!   même ordre), plus `ligne`/`colonne` hérités de `Noeud` (0 si non renseigné) ;
//! - les champs récursifs sont **boîtés** (`Box<Expr>`) : Rust l'exige là où
//!   Python se passe d'indirection ;
//! - `Litteral.valeur` (`object` en Python) devient l'énumérateur
//!   [`ValeurLitteral`] : le parseur produit des `int`, `float`, `str`,
//!   `True`, `False`, `None` (vérifié dans `nck/parseur.py`) ;
//! - **extension P6 (accord utilisateur, 2026-12-06)** : `position_nom` et
//!   `position_nom2` — attributs **dynamiques** posés par `parseur.py` — sont
//!   devenus des champs `Option<(usize, usize)>` sur les sept structures
//!   concernées (`DeclVariable`, `DeclMultiple`, `Pour`, `DeclEnum`,
//!   `DeclClasse`, `Attraper`, `DeclFonction`). Ils portent la position du
//!   **nom** déclaré, celle que l'éditeur utilise ; sans eux, les
//!   enregistrements de P6 divergeaient du Python. Les champs sont
//!   `Option` : `None` = « le Python ne le pose pas » (`DeclMultiple`), et
//!   aucune structure existante n'est réordonnée ;
//! - les unions `Expr` et `Instr` deviennent des énumérateurs **exhaustifs**.
//!   Les annotations Python sont incomplètes (elles omettent des classes
//!   réellement produites) ; le portage les complète :
//!   - `Expr` += `FonctionAnonyme`, `Conditionnelle`, `Etalement` ;
//!   - `Instr` += `DeclMultiple`, `AffectationMultiple`, `DeclEnum` ;
//! - `Si.sinon : Optional[Bloc | Si]` devient [`BrancheSinon`].
//!
//! Le trait [`Positionne`] donne un accès uniforme à `(ligne, colonne)` sur
//! les énumérateurs — pur ajout Rust, sans équivalent Python.

// ---------- Types (annotations) ----------

/// Annotation de type : `entier`, `liste<texte>`, `dico<texte, entier>`…
#[derive(Debug, Clone, PartialEq)]
pub struct TypeAnnot {
    /// `entier`, `reel`, `texte`, `booleen`, `liste`, `dico`, `fonction`,
    /// `rien`, `quelconque`, `texte?`…
    pub nom: String,
    /// Paramètres : `params` de `liste<entier>`, `dico<K, V>`…
    pub params: Vec<TypeAnnot>,
    pub ligne: usize,
    pub colonne: usize,
}

// ---------- Expressions ----------

/// Valeur d'un littéral — l'`object` de `Litteral.valeur` en Python.
///
/// Comme le lexer, les entiers sont **illimités** : stockés en texte décimal
/// normalisé (`ValeurLitteral::Entier`). L'arithmétique arbitrairement grande
/// viendra au paquet P3 (interpréteur).
#[derive(Debug, Clone, PartialEq)]
pub enum ValeurLitteral {
    /// `entier` — chiffres normalisés (`"007"` → `"7"`), même convention que
    /// [`crate::lexeur::Genre::Entier`].
    Entier(String),
    /// `reel` — le `float(brut)` de Python (f64).
    Reel(f64),
    /// `texte` — échappements décodés.
    Texte(String),
    /// `vrai` / `faux`.
    Booleen(bool),
    /// `nul`.
    Nul,
}

/// `Litteral` : nombre, texte, booléen ou `nul`.
#[derive(Debug, Clone, PartialEq)]
pub struct Litteral {
    pub valeur: ValeurLitteral,
    pub ligne: usize,
    pub colonne: usize,
}

/// Une partie d'un texte formaté : texte brut ou expression (le code entre
/// `{` et `}`, re-lexé avec ses positions réelles par le parseur — voir
/// `nck/parseur.py`, genre `ftexte`).
#[derive(Debug, Clone, PartialEq)]
pub enum PartieAst {
    /// Texte brut.
    Texte(String),
    /// Expression interpolée ; sa position est portée par l'`Expr` elle-même.
    Code(Box<Expr>),
}

/// `TexteFormate` : `f"Bonjour {nom}"`.
#[derive(Debug, Clone, PartialEq)]
pub struct TexteFormate {
    pub parties: Vec<PartieAst>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `ListeLit` : `["mangue", "banane"]`.
#[derive(Debug, Clone, PartialEq)]
pub struct ListeLit {
    pub elements: Vec<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `DicoLit` : `{"Awa": 20}` (paires clé/valeur).
#[derive(Debug, Clone, PartialEq)]
pub struct DicoLit {
    pub entrees: Vec<(Expr, Expr)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Identifiant` : nom de variable, de fonction, de classe…
#[derive(Debug, Clone, PartialEq)]
pub struct Identifiant {
    pub nom: String,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Unaire` : `-x`, `non vrai` (op : `'-'`, `'non'`).
#[derive(Debug, Clone, PartialEq)]
pub struct Unaire {
    pub op: String,
    pub operande: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Binaire` : `a + b`, `a % 2`… (op : `+ - * / %`…).
#[derive(Debug, Clone, PartialEq)]
pub struct Binaire {
    pub op: String,
    pub gauche: Box<Expr>,
    pub droite: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Logique` : `a et b`, `a ou b` (op : `'et'`, `'ou'`).
#[derive(Debug, Clone, PartialEq)]
pub struct Logique {
    pub op: String,
    pub gauche: Box<Expr>,
    pub droite: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Appel` : `f(a, b)` avec arguments nommés `Personne(nom = "Awa")`
/// (champ `nommes`) et étallement `...liste` (variant [`Expr::Etalement`]
/// dans `arguments`).
#[derive(Debug, Clone, PartialEq)]
pub struct Appel {
    pub cible: Box<Expr>,
    pub arguments: Vec<Expr>,
    pub nommes: Vec<(String, Expr)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Membre` : `objet.champ` ou `module.fonction`.
#[derive(Debug, Clone, PartialEq)]
pub struct Membre {
    pub objet: Box<Expr>,
    pub nom: String,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Index` : `liste[0]`, `dico["cle"]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Index {
    pub cible: Box<Expr>,
    pub index: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `FonctionAnonyme` : `fonction(x): x * 2` ou forme bloc.
#[derive(Debug, Clone, PartialEq)]
pub struct FonctionAnonyme {
    pub parametres: Vec<Parametre>,
    /// `None` : type déduit.
    pub type_retour: Option<TypeAnnot>,
    /// Forme bloc / instruction courte ; `None` pour la forme expression.
    pub corps: Option<Bloc>,
    /// Forme courte `fonction(x): x * 2`.
    pub expression: Option<Box<Expr>>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Conditionnelle` : expression `si condition alors a sinon b`.
#[derive(Debug, Clone, PartialEq)]
pub struct Conditionnelle {
    pub condition: Box<Expr>,
    pub alors: Box<Expr>,
    pub sinon: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Etalement` : `...liste` dans un appel.
#[derive(Debug, Clone, PartialEq)]
pub struct Etalement {
    pub valeur: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// Union exhaustive des expressions (Python : `Expr = Litteral | …`, hints
/// complétés — voir la documentation du module).
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Litteral(Litteral),
    TexteFormate(TexteFormate),
    ListeLit(ListeLit),
    DicoLit(DicoLit),
    Identifiant(Identifiant),
    Unaire(Unaire),
    Binaire(Binaire),
    Logique(Logique),
    Appel(Appel),
    Index(Index),
    Membre(Membre),
    FonctionAnonyme(FonctionAnonyme),
    Conditionnelle(Conditionnelle),
    Etalement(Etalement),
}

// ---------- Instructions ----------

/// `DeclVariable` : `variable a: entier = 1`, `constante PI = 3.14`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclVariable {
    pub nom: String,
    pub type_annot: Option<TypeAnnot>,
    pub valeur: Option<Box<Expr>>,
    pub constante: bool,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `DeclMultiple` : `variable a, b = 1, 2` ou déstructuration d'une liste.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclMultiple {
    pub noms: Vec<String>,
    /// Autant que de noms, ou une seule valeur (liste à déstructurer).
    pub valeurs: Vec<Expr>,
    pub constante: bool,
    /// Position (ligne, colonne) de chaque nom.
    pub positions: Vec<(usize, usize)>,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `AffectationMultiple` : `a, b = b, a`.
#[derive(Debug, Clone, PartialEq)]
pub struct AffectationMultiple {
    pub cibles: Vec<Expr>,
    pub valeurs: Vec<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `DeclEnum` : `enumeration Couleur: ROUGE, VERT fin`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclEnum {
    pub nom: String,
    pub valeurs: Vec<String>,
    /// Position (ligne, colonne) de chaque valeur.
    pub positions: Vec<(usize, usize)>,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Affectation` : `x = 1`, `x += 1` (op : `= += -= *= /=`).
#[derive(Debug, Clone, PartialEq)]
pub struct Affectation {
    /// [`Expr::Identifiant`] ou [`Expr::Index`].
    pub cible: Box<Expr>,
    pub valeur: Box<Expr>,
    pub op: String,
    pub ligne: usize,
    pub colonne: usize,
}

/// `ExprInstr` : expression évaluée pour son effet (`ecrire(1)`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExprInstr {
    pub expr: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Bloc` : liste d'instructions (corps de `si`, `tantque`,…).
#[derive(Debug, Clone, PartialEq)]
pub struct Bloc {
    pub instructions: Vec<Instr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// Branche `sinon` d'un `si` : un bloc ou un autre `si` (`elif`).
#[derive(Debug, Clone, PartialEq)]
pub enum BrancheSinon {
    Bloc(Bloc),
    Si(Box<Si>),
}

/// `Si` : `si condition:` … `sinon:` … `fin`.
#[derive(Debug, Clone, PartialEq)]
pub struct Si {
    pub condition: Box<Expr>,
    pub alors: Bloc,
    pub sinon: Option<BrancheSinon>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `TantQue` : boucle `tantque (condition):` … `fin`.
#[derive(Debug, Clone, PartialEq)]
pub struct TantQue {
    pub condition: Box<Expr>,
    pub corps: Bloc,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Pour` : `pour x dans liste:` / `pour i, x dans liste:` / `pour cle, valeur dans dico:`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pour {
    pub variable: String,
    pub iterable: Box<Expr>,
    pub corps: Bloc,
    /// Seconde variable (`pour i, x dans` / `pour cle, valeur dans`).
    pub variable2: Option<String>,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    /// **Additif (P6)** : position du nom de la **seconde** variable —
    /// Python : `noeud.position_nom2` (`pour i, x dans`).
    pub position_nom2: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Cas` : un cas de `selon`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cas {
    pub valeurs: Vec<Expr>,
    pub corps: Bloc,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Selon` : `selon sujet:` … `cas v:` … `sinon:` … `fin`.
#[derive(Debug, Clone, PartialEq)]
pub struct Selon {
    pub sujet: Box<Expr>,
    pub cas: Vec<Cas>,
    pub sinon: Option<Bloc>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Parametre` : paramètre de fonction (type, défaut, variadique `...args`).
#[derive(Debug, Clone, PartialEq)]
pub struct Parametre {
    pub nom: String,
    /// `None` : type déduit du contexte (fonction anonyme).
    pub type_annot: Option<TypeAnnot>,
    pub defaut: Option<Box<Expr>>,
    /// `...args` (variadique).
    pub variadique: bool,
    pub ligne: usize,
    pub colonne: usize,
}

/// `DeclFonction` : `fonction nom(a: entier) -> entier:` … `fin`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclFonction {
    pub nom: String,
    pub parametres: Vec<Parametre>,
    pub type_retour: TypeAnnot,
    /// `None` pour une méthode abstraite.
    pub corps: Option<Bloc>,
    pub decorateurs: Vec<Expr>,
    pub statique: bool,
    pub abstraite: bool,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Champ` : champ de classe (avec type et défaut optionnel).
#[derive(Debug, Clone, PartialEq)]
pub struct Champ {
    pub nom: String,
    pub type_annot: TypeAnnot,
    pub defaut: Option<Box<Expr>>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `DeclClasse` : `classe Personne:` … `fin` (champs, méthodes, constantes,
/// parent, `statique`, `abstraite` portés par les méthodes).
#[derive(Debug, Clone, PartialEq)]
pub struct DeclClasse {
    pub nom: String,
    pub parent: Option<String>,
    pub champs: Vec<Champ>,
    pub methodes: Vec<DeclFonction>,
    pub constantes: Vec<DeclVariable>,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Attraper` : clause `attraper e:` d'un `essayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct Attraper {
    pub variable: String,
    /// Par défaut : `Erreur`.
    pub type_annot: Option<TypeAnnot>,
    pub corps: Bloc,
    /// **Additif (P6)** : position du **nom** — Python : `noeud.position_nom`,
    /// posé par `parseur.py`. `None` quand le nom n'a pas de jeton propre
    /// (`variable a, b` : voir `positions`).
    pub position_nom: Option<(usize, usize)>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Essayer` : `essayer:` … `attraper e:` … `enfin:` … `fin`.
#[derive(Debug, Clone, PartialEq)]
pub struct Essayer {
    pub corps: Bloc,
    pub clauses: Vec<Attraper>,
    pub enfin: Option<Bloc>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Lever` : `lever Erreur("message")`.
#[derive(Debug, Clone, PartialEq)]
pub struct Lever {
    pub valeur: Box<Expr>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Importer` : `importer "x.nck" comme m` / `depuis "x.nck" importer a, b`.
#[derive(Debug, Clone, PartialEq)]
pub struct Importer {
    pub chemin: String,
    pub alias: Option<String>,
    pub noms: Option<Vec<String>>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Retourner` : `retourner x` (valeur optionnelle).
#[derive(Debug, Clone, PartialEq)]
pub struct Retourner {
    pub valeur: Option<Box<Expr>>,
    pub ligne: usize,
    pub colonne: usize,
}

/// `Arreter` : `arreter` (sort de la boucle).
#[derive(Debug, Clone, PartialEq)]
pub struct Arreter {
    pub ligne: usize,
    pub colonne: usize,
}

/// `Continuer` : `continuer` (passe à l'itération suivante).
#[derive(Debug, Clone, PartialEq)]
pub struct Continuer {
    pub ligne: usize,
    pub colonne: usize,
}

/// Union exhaustive des instructions (Python : `Instr = DeclVariable | …`,
/// hints complétés — voir la documentation du module).
#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    DeclVariable(DeclVariable),
    Affectation(Affectation),
    ExprInstr(ExprInstr),
    Bloc(Bloc),
    Si(Si),
    TantQue(TantQue),
    Pour(Pour),
    DeclFonction(DeclFonction),
    DeclClasse(DeclClasse),
    Essayer(Essayer),
    Lever(Lever),
    Importer(Importer),
    Selon(Selon),
    Retourner(Retourner),
    Arreter(Arreter),
    Continuer(Continuer),
    DeclMultiple(DeclMultiple),
    AffectationMultiple(AffectationMultiple),
    DeclEnum(DeclEnum),
}

/// `Programme` : racine de l'AST.
#[derive(Debug, Clone, PartialEq)]
pub struct Programme {
    pub instructions: Vec<Instr>,
    pub ligne: usize,
    pub colonne: usize,
}

// ---------- Accès uniforme à la position ----------

/// Position (ligne, colonne) d'un nœud — accesseur uniforme sur les enums
/// (pur ajout Rust : en Python les attributs sont accessibles directement).
pub trait Positionne {
    fn position(&self) -> (usize, usize);
}

impl Positionne for Expr {
    fn position(&self) -> (usize, usize) {
        match self {
            Expr::Litteral(n) => (n.ligne, n.colonne),
            Expr::TexteFormate(n) => (n.ligne, n.colonne),
            Expr::ListeLit(n) => (n.ligne, n.colonne),
            Expr::DicoLit(n) => (n.ligne, n.colonne),
            Expr::Identifiant(n) => (n.ligne, n.colonne),
            Expr::Unaire(n) => (n.ligne, n.colonne),
            Expr::Binaire(n) => (n.ligne, n.colonne),
            Expr::Logique(n) => (n.ligne, n.colonne),
            Expr::Appel(n) => (n.ligne, n.colonne),
            Expr::Index(n) => (n.ligne, n.colonne),
            Expr::Membre(n) => (n.ligne, n.colonne),
            Expr::FonctionAnonyme(n) => (n.ligne, n.colonne),
            Expr::Conditionnelle(n) => (n.ligne, n.colonne),
            Expr::Etalement(n) => (n.ligne, n.colonne),
        }
    }
}

impl Positionne for Instr {
    fn position(&self) -> (usize, usize) {
        match self {
            Instr::DeclVariable(n) => (n.ligne, n.colonne),
            Instr::Affectation(n) => (n.ligne, n.colonne),
            Instr::ExprInstr(n) => (n.ligne, n.colonne),
            Instr::Bloc(n) => (n.ligne, n.colonne),
            Instr::Si(n) => (n.ligne, n.colonne),
            Instr::TantQue(n) => (n.ligne, n.colonne),
            Instr::Pour(n) => (n.ligne, n.colonne),
            Instr::DeclFonction(n) => (n.ligne, n.colonne),
            Instr::DeclClasse(n) => (n.ligne, n.colonne),
            Instr::Essayer(n) => (n.ligne, n.colonne),
            Instr::Lever(n) => (n.ligne, n.colonne),
            Instr::Importer(n) => (n.ligne, n.colonne),
            Instr::Selon(n) => (n.ligne, n.colonne),
            Instr::Retourner(n) => (n.ligne, n.colonne),
            Instr::Arreter(n) => (n.ligne, n.colonne),
            Instr::Continuer(n) => (n.ligne, n.colonne),
            Instr::DeclMultiple(n) => (n.ligne, n.colonne),
            Instr::AffectationMultiple(n) => (n.ligne, n.colonne),
            Instr::DeclEnum(n) => (n.ligne, n.colonne),
        }
    }
}

impl Positionne for Programme {
    fn position(&self) -> (usize, usize) {
        (self.ligne, self.colonne)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construit `ecrire("salut")` sous forme d'AST, et vérifie la structure.
    #[test]
    fn construire_un_mini_programme() {
        let programme = Programme {
            instructions: vec![Instr::ExprInstr(ExprInstr {
                expr: Box::new(Expr::Appel(Appel {
                    cible: Box::new(Expr::Identifiant(Identifiant {
                        nom: "ecrire".into(),
                        ligne: 1,
                        colonne: 1,
                    })),
                    arguments: vec![Expr::Litteral(Litteral {
                        valeur: ValeurLitteral::Texte("salut".into()),
                        ligne: 1,
                        colonne: 8,
                    })],
                    nommes: vec![],
                    ligne: 1,
                    colonne: 1,
                })),
                ligne: 1,
                colonne: 1,
            })],
            ligne: 1,
            colonne: 1,
        };
        // Égalité structurelle.
        assert_eq!(programme.instructions.len(), 1);
        assert_eq!(programme.instructions[0].position(), (1, 1));
        let attendu = programme.clone();
        assert_eq!(programme, attendu);
        // Positionne sur les expressions imbriquées.
        match &programme.instructions[0] {
            Instr::ExprInstr(ei) => match &*ei.expr {
                Expr::Appel(appel) => {
                    assert_eq!(appel.cible.position(), (1, 1));
                    assert_eq!(appel.arguments[0].position(), (1, 8));
                    assert!(matches!(
                        &appel.arguments[0],
                        Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte(t), .. }) if t == "salut"
                    ));
                }
                autre => panic!("Appel attendu, reçu {:?}", autre),
            },
            autre => panic!("ExprInstr attendu, reçu {:?}", autre),
        }
    }

    /// La liste exhaustive des variantes prouve que les enums sont fermés :
    /// si P1 ajoute un variant sans mettre à jour ce test, la compilation échoue.
    #[test]
    fn variants_expr_exhaustifs() {
        fn nom(e: &Expr) -> &'static str {
            match e {
                Expr::Litteral(_) => "Litteral",
                Expr::TexteFormate(_) => "TexteFormate",
                Expr::ListeLit(_) => "ListeLit",
                Expr::DicoLit(_) => "DicoLit",
                Expr::Identifiant(_) => "Identifiant",
                Expr::Unaire(_) => "Unaire",
                Expr::Binaire(_) => "Binaire",
                Expr::Logique(_) => "Logique",
                Expr::Appel(_) => "Appel",
                Expr::Index(_) => "Index",
                Expr::Membre(_) => "Membre",
                Expr::FonctionAnonyme(_) => "FonctionAnonyme",
                Expr::Conditionnelle(_) => "Conditionnelle",
                Expr::Etalement(_) => "Etalement",
            }
        }
        let e = Expr::Identifiant(Identifiant {
            nom: "x".into(),
            ligne: 0,
            colonne: 0,
        });
        assert_eq!(nom(&e), "Identifiant");
    }

    #[test]
    fn variants_instr_exhaustifs() {
        fn nom(i: &Instr) -> &'static str {
            match i {
                Instr::DeclVariable(_) => "DeclVariable",
                Instr::Affectation(_) => "Affectation",
                Instr::ExprInstr(_) => "ExprInstr",
                Instr::Bloc(_) => "Bloc",
                Instr::Si(_) => "Si",
                Instr::TantQue(_) => "TantQue",
                Instr::Pour(_) => "Pour",
                Instr::DeclFonction(_) => "DeclFonction",
                Instr::DeclClasse(_) => "DeclClasse",
                Instr::Essayer(_) => "Essayer",
                Instr::Lever(_) => "Lever",
                Instr::Importer(_) => "Importer",
                Instr::Selon(_) => "Selon",
                Instr::Retourner(_) => "Retourner",
                Instr::Arreter(_) => "Arreter",
                Instr::Continuer(_) => "Continuer",
                Instr::DeclMultiple(_) => "DeclMultiple",
                Instr::AffectationMultiple(_) => "AffectationMultiple",
                Instr::DeclEnum(_) => "DeclEnum",
            }
        }
        let i = Instr::Arreter(Arreter {
            ligne: 3,
            colonne: 5,
        });
        assert_eq!(nom(&i), "Arreter");
        assert_eq!(i.position(), (3, 5));
    }

    #[test]
    fn types_annot_et_branches() {
        let liste_entier = TypeAnnot {
            nom: "liste".into(),
            params: vec![TypeAnnot {
                nom: "entier".into(),
                params: vec![],
                ligne: 0,
                colonne: 0,
            }],
            ligne: 1,
            colonne: 9,
        };
        assert_eq!(liste_entier.params[0].nom, "entier");
        let si = Si {
            condition: Box::new(Expr::Litteral(Litteral {
                valeur: ValeurLitteral::Booleen(true),
                ligne: 0,
                colonne: 0,
            })),
            alors: Bloc {
                instructions: vec![],
                ligne: 1,
                colonne: 1,
            },
            sinon: Some(BrancheSinon::Si(Box::new(Si {
                condition: Box::new(Expr::Litteral(Litteral {
                    valeur: ValeurLitteral::Nul,
                    ligne: 0,
                    colonne: 0,
                })),
                alors: Bloc {
                    instructions: vec![],
                    ligne: 0,
                    colonne: 0,
                },
                sinon: None,
                ligne: 2,
                colonne: 1,
            }))),
            ligne: 1,
            colonne: 1,
        };
        match &si.sinon {
            Some(BrancheSinon::Si(interne)) => {
                assert_eq!((interne.ligne, interne.colonne), (2, 1))
            }
            autre => panic!("BrancheSinon::Si attendu, reçu {:?}", autre),
        }
    }
}
