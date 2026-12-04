//! Interpréteur : exécution de l'AST — **paquet P3, voir `moteur/PLAN.md`**.
//!
//! Portage de `nck/interpreteur.py`. Le Python compile chaque nœud en fermeture
//! `fn(env)` ; ici, l'équivalent est un **arbre parcouru** avec une chaîne de
//! portées [`Env`] et des signaux de contrôle ([`Signal`]) — approche équivalente,
//! au choix laissé par le plan, et sans crate externe.
//!
//! - Fichiers possédés (P3) : `src/interpreteur.rs`, `src/natifs.rs`,
//!   `src/bin/nck-exec.rs`, `tests/port_interpretation.rs`,
//!   `tests/cas_execution/**`, `outils/parity_execution.py`.
//! - Contrat gelé : `pub fn executer_source(source: &str, fichier: &str) -> Result<(), ErreurNck>`
//!   et `pub fn compiler_source(source: &str, fichier: &str) -> Result<Programme, ErreurNck>`
//!   (miroirs de `nck/__init__.py`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

/// Portée d'exécution (miroir de `Env` d'`interpreteur.py`).
///
/// Une chaîne de portées : chaque bloc, fonction ou module empile la sienne, et
/// la recherche remonte jusqu'à la racine.
#[derive(Default)]
pub struct Env {
    pub vars: HashMap<String, Valeur>,
    pub parent: Option<Rc<RefCell<Env>>>,
}

impl Env {
    /// Portée racine (pas de parent).
    pub fn racine() -> Rc<RefCell<Env>> {
        Rc::new(RefCell::new(Env::default()))
    }

    /// Portée enfant de `parent`.
    pub fn enfant(parent: &Rc<RefCell<Env>>) -> Rc<RefCell<Env>> {
        Rc::new(RefCell::new(Env {
            vars: HashMap::new(),
            parent: Some(parent.clone()),
        }))
    }

    /// `env.chercher(nom)` : remonte la chaîne ; `None` si le nom est inconnu
    /// (Python lève `KeyError`).
    pub fn chercher(env: &Rc<RefCell<Env>>, nom: &str) -> Option<Valeur> {
        let (trouve, parent) = {
            let courant = env.borrow();
            (courant.vars.get(nom).cloned(), courant.parent.clone())
        };
        match (trouve, parent) {
            (Some(valeur), _) => Some(valeur),
            (None, Some(parent)) => Env::chercher(&parent, nom),
            (None, None) => None,
        }
    }

    /// `env.affecter(nom, valeur)` : écrit dans la portée la plus proche où le
    /// nom existe déjà. `false` s'il n'existe nulle part — Python lève alors
    /// `KeyError`, et l'interpréteur le traduit en erreur d'exécution.
    pub fn affecter(env: &Rc<RefCell<Env>>, nom: &str, valeur: Valeur) -> bool {
        let (present, parent) = {
            let courant = env.borrow();
            (courant.vars.contains_key(nom), courant.parent.clone())
        };
        if present {
            env.borrow_mut().vars.insert(nom.to_string(), valeur);
            return true;
        }
        match parent {
            Some(parent) => Env::affecter(&parent, nom, valeur),
            None => false,
        }
    }

    /// Déclaration locale : toujours dans la portée courante.
    pub fn declarer(env: &Rc<RefCell<Env>>, nom: &str, valeur: Valeur) {
        env.borrow_mut().vars.insert(nom.to_string(), valeur);
    }

    /// Le nom est-il déclaré dans **cette** portée (sans remonter) ?
    pub fn contient_localement(env: &Rc<RefCell<Env>>, nom: &str) -> bool {
        env.borrow().vars.contains_key(nom)
    }
}

impl fmt::Debug for Env {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Env({} variable(s))", self.vars.len())
    }
}

// ================================================================= P3
//
// Portage de `nck/interpreteur.py`. Le Python compile chaque nœud en fermeture
// `fn(env)` ; ici c'est un arbre parcouru (méthodes `instruction` /
// `expression`), avec la même chaîne de portées [`Env`] et les mêmes signaux
// de contrôle qu'en exceptions Python.

use std::cell::Cell;

use crate::arbre::{
    Affectation, AffectationMultiple, Appel, Bloc, BrancheSinon, DeclClasse, DeclFonction,
    DeclMultiple, DeclVariable, Essayer, Expr, FonctionAnonyme, Importer, Index, Instr, Lever,
    Logique, Membre, PartieAst, Pour, Positionne, Programme, Retourner, Si, Selon, TantQue,
    TexteFormate, Unaire, ValeurLitteral,
};
use crate::erreurs::ErreurNck;
use crate::natifs::{
    appeler_native, egal_nck, erreur_methode_absente, nom_type_valeur, vers_texte, BigInt,
    ClasseNck, Contexte, Corps, DefautChamp, EnumNck, FonctionNck, ModuleNck, ObjetNck, OrdMap,
    ParentNck, Valeur, OPERATEURS_CLASSE,
};
use crate::parseur::parser;
use crate::types_nck::{booleen, entier, est_dico, nul, quelconque, reel, rien, texte, Type};
use crate::verificateur::{
    self, Annotations, EtatPartage, ModuleCharge, ParseurFonction, ResolveurModules, Verificateur,
};

/// Limite d'appels NCK imbriqués (`Interpreteur(limite_recursion=2000)`).
pub const LIMITE_RECURSION: usize = 2000;

// ------------------------------------------------------- signaux / échecs

/// Signal de contrôle — Python : `_Retour` / `_Arret` / `_Continue` / `Levee`
/// (exceptions internes) et `SystemExit` (`quitter`).
#[derive(Debug, Clone)]
pub enum Signal {
    /// `_Retour(valeur)` : traverse les appels de fonction, jamais les boucles.
    Retour(Valeur),
    /// `_Arret` : sort de la boucle la plus proche.
    Arret,
    /// `_Continue` : itération suivante.
    Continuer,
    /// `Levee(objet, ligne, colonne)` : `lever` — l'objet transporte le
    /// message ; la position est celle du nœud `lever`.
    Lever(Rc<ObjetNck>, usize, usize),
    /// `SystemExit(code)` : `quitter(code)` termine le programme.
    Quitter(i64),
}

/// Ce que rend une expression ou une instruction : une valeur/fin normale,
/// une erreur NCK, ou un signal qui traverse tout jusqu'à un gestionnaire.
#[derive(Debug, Clone)]
pub enum Echec {
    Erreur(ErreurNck),
    Signal(Signal),
}

impl From<ErreurNck> for Echec {
    fn from(erreur: ErreurNck) -> Echec {
        Echec::Erreur(erreur)
    }
}

impl Echec {
    /// Le signal transporté, s'il y en a un.
    pub fn signal(&self) -> Option<&Signal> {
        match self {
            Echec::Signal(s) => Some(s),
            Echec::Erreur(_) => None,
        }
    }
}

/// Une fonction ou méthode utilisateur : la déclaration AST **et** la portée de
/// définition (Python : la fermeture `appeler` construite par
/// `fabrique_fonction`, qui capture `env_def`, `defauts`, `a_retour`…).
pub struct FonctionUser {
    /// La déclaration (paramètres, corps, position pour les messages).
    pub decl: Rc<DeclFonction>,
    /// Portée de définition : les fonctions imbriquées et les valeurs par
    /// défaut des paramètres s'y évaluent.
    pub env_def: Rc<RefCell<Env>>,
    /// `True` pour une méthode : `soi` est le premier argument.
    pub methode: bool,
    /// Le dernier paramètre est `...args`.
    pub variadique: bool,
    /// Noms liés à la portée de la fonction (`soi` compris pour une méthode).
    pub noms: Vec<String>,
    /// Nombre de paramètres fixes (sans le variadique).
    pub n_fixes: usize,
    /// Nombre minimum d'arguments (fixes moins les défauts).
    pub minimum: usize,
    /// `(nom, expression du défaut)` — évaluée dans `env_def` à l'appel.
    pub defauts: Vec<(String, Expr)>,
    /// Le corps contient-il un `retourner` (hors fonctions imbriquées) ?
    pub a_retour: bool,
    /// `classe.parent` à la définition : lie `parent` dans les méthodes.
    pub classe_parent: Option<Rc<ClasseNck>>,
}

impl fmt::Debug for FonctionUser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FonctionUser({})", self.decl.nom)
    }
}

// ================================================================ interpréteur

/// `Interpreteur` (interpreteur.py) : exécute un programme déjà vérifié.
///
/// Un interpreteur par fichier : les sous-interpréteurs des modules partagent
/// `base_env` (natives + `Erreur`), l'état vérifié, les arguments, la sortie
/// signée et le compteur de récursion — comme le Python partage `chargeur` et
/// `base_env`.
pub struct Interpreteur {
    /// Fichier en cours : les erreurs d'exécution le portent.
    pub fichier: String,
    pub limite_recursion: usize,
    /// `ARGUMENTS` de natifs.py (les arguments après le fichier).
    arguments: Vec<String>,
    /// Annotations du vérificateur (`d.type`, `a.classe`, `cl.type`…).
    annotations: Annotations,
    /// État partagé (modules vérifiés, crochets de résolution).
    etat: Rc<RefCell<EtatPartage>>,
    /// Portée de base : les 80 natives + la classe `Erreur`.
    base_env: Rc<RefCell<Env>>,
    /// Portée globale du programme (enfant de `base_env`).
    pub global_env: Rc<RefCell<Env>>,
    /// La classe `Erreur` intégrée.
    classe_erreur: Rc<ClasseNck>,
    /// Chemin absolu → portée des modules déjà exécutés (`m.execute`/`m.env`).
    modules_executes: Rc<RefCell<HashMap<String, Rc<RefCell<Env>>>>>,
    /// Chemin écrit → module résolu (`m` de `imp.module`, Python) : le cache
    /// du `Chargeur`, relu par l'interpréteur.
    modules: RefCell<HashMap<String, ModuleCharge>>,
    /// Appels NCK imbriqués (toutes fonctions confondues, `profondeur[0]`).
    profondeur: Rc<Cell<usize>>,
    /// `quitter(code)` — `SystemExit` du Python.
    sortie: Rc<Cell<Option<i64>>>,
    /// Signal perdu à la frontière d'un appel venant d'une **native**
    /// (`appliquer(l, fonction(): lever …)`) : le trait `ExecutionNck` ne rend
    /// qu'une `ErreurNck`, le signal est rattrapé au bord de l'instruction.
    signal_attendu: RefCell<Option<Signal>>,
}

impl fmt::Debug for Interpreteur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Interpreteur({})", self.fichier)
    }
}

impl Interpreteur {
    /// `Interpreteur(fichier, limite_recursion, chargeur)` + annotations du
    /// vérificateur : le point d'entrée des tests et de la CLI (P4).
    pub fn nouveau(
        fichier: &str,
        arguments: Vec<String>,
        etat: Rc<RefCell<EtatPartage>>,
        annotations: Annotations,
    ) -> Interpreteur {
        let base_env = base_env();
        let classe_erreur = match base_env.borrow().vars.get("Erreur") {
            Some(Valeur::Classe(c)) => c.clone(),
            _ => unreachable!("base_env porte la classe Erreur"),
        };
        Interpreteur {
            fichier: fichier.to_string(),
            limite_recursion: LIMITE_RECURSION,
            arguments,
            annotations,
            etat,
            global_env: Env::enfant(&base_env),
            base_env,
            classe_erreur,
            modules_executes: Rc::new(RefCell::new(HashMap::new())),
            modules: RefCell::new(HashMap::new()),
            profondeur: Rc::new(Cell::new(0)),
            sortie: Rc::new(Cell::new(None)),
            signal_attendu: RefCell::new(None),
        }
    }

    /// Sous-interpréteur d'un module (Python : `Interpreteur(m.chemin,
    /// limite, chargeur, base_env)` dans `i_Importer`) : partage tout, garde
    /// son propre compteur de récursion et sa portée globale.
    fn sous(
        &self,
        fichier: &str,
        annotations: Annotations,
    ) -> Interpreteur {
        Interpreteur {
            fichier: fichier.to_string(),
            limite_recursion: self.limite_recursion,
            arguments: self.arguments.clone(),
            annotations,
            etat: self.etat.clone(),
            base_env: self.base_env.clone(),
            global_env: Env::enfant(&self.base_env),
            classe_erreur: self.classe_erreur.clone(),
            modules_executes: self.modules_executes.clone(),
            modules: RefCell::new(HashMap::new()),
            profondeur: Rc::new(Cell::new(0)),
            sortie: self.sortie.clone(),
            signal_attendu: RefCell::new(None),
        }
    }
}

/// La portée de base : les 80 natives (comme `FonctionNck` appelables) + la
/// classe `Erreur` (Python : `Interpreteur.__init__`).
fn base_env() -> Rc<RefCell<Env>> {
    let env = Env::racine();
    {
        let mut courant = env.borrow_mut();
        for nom in crate::verificateur::noms_natifs() {
            courant.vars.insert(
                nom.to_string(),
                Valeur::Fonction(Rc::new(FonctionNck {
                    nom: nom.to_string(),
                    arite: -1,
                    arite_min: -1,
                    corps: Corps::Native(nom),
                })),
            );
        }
        courant.vars.insert("Erreur".to_string(), Valeur::Classe(Rc::new(fabriquer_classe_erreur())));
    }
    env
}

/// `fabriquer_classe_erreur()` (interpreteur.py) : la classe `Erreur` intégrée,
/// champ obligatoire `message: texte`.
pub fn fabriquer_classe_erreur() -> ClasseNck {
    let mut classes = ClasseNck {
        nom: "Erreur".to_string(),
        ancetres: Vec::new(),
        champs: vec!["message".to_string()],
        types_champs: HashMap::new(),
        defauts: HashMap::new(),
        methodes: HashMap::new(),
        statiques: HashMap::new(),
        constantes: HashMap::new(),
        abstraites: Vec::new(),
        parent: None,
    };
    classes.types_champs.insert("message".to_string(), crate::types_nck::texte().clone());
    classes
}

// ------------------------------------------------------ point d'entrée gelé

/// `compiler_source(source, fichier)` (miroir de `nck/__init__.py`) : analyse
/// puis vérifie les types, sans exécuter. Les annotations du vérificateur
/// vivent dans la table latérale (R4 : l'AST est gelé) ; [`executer_source`]
/// les récupère pour l'exécution.
pub fn compiler_source(source: &str, fichier: &str) -> Result<Programme, ErreurNck> {
    let prog = parser(source, fichier)?;
    verifier_avec_annotations(&prog, fichier, etat_avec_crochets())?;
    Ok(prog)
}

/// `EtatPartage` avec les crochets du moteur : parseur (P1) et résolveur de
/// modules (le `Chargeur` de modules.py, allégé : fichiers `.nck` et `gui`).
///
/// Public pour le **REPL** (P4) : il vérifie ligne à ligne, donc avec le même
/// état partagé d'une ligne à l'autre — `cli.rs` n'a pas les crochets du
/// moteur à recréer.
pub fn etat_avec_crochets() -> Rc<RefCell<EtatPartage>> {
    let mut etat = EtatPartage::nouveau();
    etat.parseur = Some(Rc::new(ParseurFonction(parser)));
    etat.resolveur = Some(Rc::new(RefCell::new(ChargeurNck::nouveau())));
    Rc::new(RefCell::new(etat))
}

/// Vérifie un programme avec l'état donné et rend les **annotations** du
/// vérificateur (Python : les attributs posés sur les nœuds de l'AST).
pub fn verifier_avec_annotations(
    prog: &Programme,
    fichier: &str,
    etat: Rc<RefCell<EtatPartage>>,
) -> Result<Annotations, ErreurNck> {
    let mut verif = Verificateur::avec(fichier, false, etat);
    verif.verifier_programme(prog)?;
    Ok(verif.annotations().clone())
}

/// REPL (P4) : remplace les annotations du vérificateur.
///
/// Le mode interactif vérifie une ligne à la fois : la table latérale grossit
/// au fil des lignes, et l'interpréteur — qui vit tant que la session — doit
/// voir la table la plus récente. Python n'a pas besoin de cet accesseur : ses
/// annotations sont posées **sur les nœuds** de l'AST.
impl Interpreteur {
    /// `self.annotations = annotations`.
    pub fn mettre_annotations(&mut self, annotations: Annotations) {
        self.annotations = annotations;
    }

    /// Le code fixé par `quitter(code)` — ce que [`Interpreteur::executer`]
    /// rend en `Some(_)`. Le REPL s'en sert après avoir évalué une expression
    /// seule : `quitter()` est un **appel**, donc évalué par cette voie.
    pub fn code_sortie(&self) -> Option<i64> {
        self.sortie.get()
    }

    /// Évalue une expression dans `env` — le REPL affiche la valeur d'une
    /// expression seule (`x * 2` → `42`). Python :
    /// `interp.expression(expr)(interp.global_env)`.
    pub fn evaluer_expression(
        &self,
        expr: &Expr,
        env: &Rc<RefCell<Env>>,
    ) -> Result<Valeur, ErreurNck> {
        match self.expr(expr, env) {
            Ok(valeur) => Ok(valeur),
            Err(Echec::Erreur(erreur)) => Err(erreur),
            Err(Echec::Signal(signal)) => Err(self.erreur_sans_position(format!(
                "signal de contrôle interne échappé : {signal:?}"
            ))),
        }
    }
}

/// `executer_source(source, fichier)` : analyse, vérifie puis exécute.
///
/// `quitter(code)` termine le programme : le contrat gelé rend `Ok(())` — le
/// code est disponible via [`executer_source_avec_arguments`], utilisé par la
/// CLI (P4) et `nck-exec`.
pub fn executer_source(source: &str, fichier: &str) -> Result<(), ErreurNck> {
    executer_source_avec_arguments(source, fichier, &[]).map(|_| ())
}

/// Variante avec arguments (`nck fichier args`) : rend le code de
/// `quitter(code)`, `None` pour une fin normale. Un seul état partagé entre le
/// vérificateur et l'interpréteur (Python : le `chargeur` commun).
pub fn executer_source_avec_arguments(
    source: &str,
    fichier: &str,
    arguments: &[String],
) -> Result<Option<i64>, ErreurNck> {
    let prog = parser(source, fichier)?;
    let etat = etat_avec_crochets();
    let annotations = verifier_avec_annotations(&prog, fichier, etat.clone())?;
    let mut interp = Interpreteur::nouveau(fichier, arguments.to_vec(), etat, annotations);
    interp.executer(&prog)
}

// --------------------------------------------------- helpers de l'interpréteur

impl Interpreteur {
    /// `self.erreur(message, noeud)` : erreur d'exécution positionnée.
    fn erreur(&self, message: impl Into<String>, ligne: usize, colonne: usize) -> ErreurNck {
        ErreurNck::execution(message.into(), ligne, colonne, &self.fichier)
    }

    /// Erreur sans position (Python : `ligne=0, colonne=0`).
    fn erreur_sans_position(&self, message: impl Into<String>) -> ErreurNck {
        ErreurNck::execution(message.into(), 0, 0, &self.fichier)
    }

    /// Le `Contexte` des natives : fichier, arguments, sortie signée.
    fn contexte(&self) -> Contexte<'_> {
        Contexte {
            fichier: &self.fichier,
            arguments: &self.arguments,
            sortie: self.sortie.clone(),
        }
    }

    /// `quitter(code)` signé ou signal perdu : à sonder aux bords d'instruction.
    fn sonder(&self) -> Option<Echec> {
        if let Some(code) = self.sortie.get() {
            return Some(Echec::Signal(Signal::Quitter(code)));
        }
        self.signal_attendu.borrow_mut().take().map(Echec::Signal)
    }

    /// Franchit la frontière du trait [`crate::natifs::ExecutionNck`] : les
    /// natives ne rendent qu'une `ErreurNck`. Un signal perdu (lever/quitter
    /// dans une fonction appelée par `appliquer`, `trier`…) est **rangé** et
    /// relancé au bord de l'instruction suivante — l'effet observable est le
    /// même : en Python, `SystemExit`/`Levee` traversent la native.
    fn franchir(&self, resultat: Result<Valeur, Echec>) -> Result<Valeur, ErreurNck> {
        match resultat {
            Ok(valeur) => Ok(valeur),
            Err(Echec::Erreur(erreur)) => Err(erreur),
            Err(Echec::Signal(signal)) => {
                let mut attendu = self.signal_attendu.borrow_mut();
                if attendu.is_none() {
                    *attendu = Some(signal);
                }
                // Message jamais visible : le sonder du bord d'instruction le
                // remplace avant que l'erreur n'atteigne l'utilisateur.
                Err(self.erreur_sans_position("signal de contrôle en attente"))
            }
        }
    }

    /// `erreur non attrapée : …` / `{Classe} non attrapée : …` — Python :
    /// le `except Levee` de `Interpreteur.executer`.
    fn erreur_non_attrapee(
        &self,
        objet: &Rc<ObjetNck>,
        ligne: usize,
        colonne: usize,
    ) -> Result<ErreurNck, Echec> {
        let nom = objet.classe.nom.clone();
        let message = if objet.classe.methodes.contains_key("texte") {
            vers_texte(&Valeur::Objet(objet.clone()), self)?
        } else {
            match objet.champs.borrow().obtenir(&Valeur::texte("message")) {
                Some(Valeur::Texte(t)) => t.clone(),
                Some(autre) => vers_texte(autre, self)?,
                None => String::new(),
            }
        };
        let prefixe = if nom == "Erreur" {
            "erreur non attrapée".to_string()
        } else {
            format!("{nom} non attrapée")
        };
        Ok(self.erreur(format!("{prefixe} : {message}"), ligne, colonne))
    }

    /// Rang de hissage d'une instruction (`compiler_instructions.rang`) :
    /// imports, énumérations, classes, fonctions (décorées après), le reste.
    fn rang(instr: &Instr) -> u8 {
        match instr {
            Instr::Importer(_) => 0,
            Instr::DeclEnum(_) => 1,
            Instr::DeclClasse(_) => 2,
            Instr::DeclFonction(f) => {
                if f.decorateurs.is_empty() {
                    3
                } else {
                    4
                }
            }
            _ => 5,
        }
    }

    /// `compiler_instructions(instructions)(env)` : hissage (tri stable par
    /// rang) puis exécution dans l'ordre. Le sonder de chaque bord d'instruction
    /// relance les signals perdus dans les natives.
    fn executer_bloc(&self, instructions: &[Instr], env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let mut ordonnees: Vec<(u8, usize)> = instructions
            .iter()
            .enumerate()
            .map(|(index, instr)| (Self::rang(instr), index))
            .collect();
        ordonnees.sort_by_key(|(rang, index)| (*rang, *index));
        for (_, index) in ordonnees {
            match self.executer_instr(&instructions[index], env) {
                Err(echec @ Echec::Erreur(_)) => {
                    if let Some(signal) = self.sonder() {
                        return Err(signal);
                    }
                    return Err(echec);
                }
                Err(echec) => return Err(echec),
                Ok(()) => {
                    if let Some(signal) = self.sonder() {
                        return Err(signal);
                    }
                }
            }
        }
        Ok(())
    }

    /// `Interpreteur.executer(prog)` : le signal `Levee` non attrapé devient
    /// une `ErreurExecution` positionnée sur le `lever` ; `Quitter` rend son
    /// code. Les autres signaux ne peuvent pas fuir d'un programme vérifié.
    pub fn executer(&mut self, prog: &Programme) -> Result<Option<i64>, ErreurNck> {
        match self.executer_signaux(prog) {
            Ok(()) => Ok(self.sortie.get()),
            Err(Echec::Erreur(erreur)) => Err(erreur),
            Err(Echec::Signal(Signal::Lever(objet, ligne, colonne))) => match self
                .erreur_non_attrapee(&objet, ligne, colonne)
            {
                Ok(erreur) => Err(erreur),
                Err(autre) => Err(match autre {
                    Echec::Erreur(erreur) => erreur,
                    Echec::Signal(signal) => {
                        self.erreur_sans_position(format!("signal interne échappé : {signal:?}"))
                    }
                }),
            },
            Err(Echec::Signal(Signal::Quitter(code))) => Ok(Some(code)),
            Err(Echec::Signal(inattendu)) => Err(self.erreur_sans_position(format!(
                "signal de contrôle interne échappé : {inattendu:?}"
            ))),
        }
    }

    /// Exécution avec propagation des signaux (le `corps(self.global_env)` du
    /// Python, exceptions comprises).
    fn executer_signaux(&self, prog: &Programme) -> Result<(), Echec> {
        self.executer_bloc(&prog.instructions, &self.global_env)
    }
}

// ================================================= trait d'exécution (natifs)

impl crate::natifs::ExecutionNck for Interpreteur {
    /// `methode(objet, …args)` : la méthode reçoit l'objet en premier argument.
    fn appeler_methode(
        &self,
        objet: &Rc<ObjetNck>,
        methode: &str,
        args: &[Valeur],
    ) -> Result<Valeur, ErreurNck> {
        self.franchir(self.appeler_methode(objet, methode, args))
    }

    /// `_appeler(fonction, …args)` des natives : appel **direct** (Python :
    /// `f.appeler(*args)`) — pas de contrôle d'arité externe, celui de la
    /// fermeture suffit.
    fn appeler_valeur(
        &self,
        fonction: &Valeur,
        args: &[Valeur],
    ) -> Result<Valeur, ErreurNck> {
        self.franchir(self.appeler_direct(fonction, args))
    }
}

// ================================================ résolveur de modules (P3)

/// Le `Chargeur` de modules.py, dans la mesure du P3 : fichiers `.nck`
/// (relatifs à celui qui importe) et module natif `gui`. Les **paquets**
/// (`nck_modules/`, `~/.nck/paquets`) sont le paquet P5 : leur résolution
/// aboutit à un message dédié.
pub struct ChargeurNck {
    modules: RefCell<HashMap<String, ModuleCharge>>,
}

impl ChargeurNck {
    pub fn nouveau() -> ChargeurNck {
        ChargeurNck {
            modules: RefCell::new(HashMap::new()),
        }
    }

    /// `nom_valide` de paquets.py : `[a-z][a-z0-9]*(-[a-z0-9]+)*`, fullmatch.
    fn nom_de_paquet_valide(chemin: &str) -> bool {
        let mut morceaux = chemin.split('-');
        let Some(premier) = morceaux.next() else {
            return false;
        };
        let mut caractères = premier.chars();
        let Some(initiale) = caractères.next() else {
            return false;
        };
        if !initiale.is_ascii_lowercase() {
            return false;
        }
        if !caractères.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
            return false;
        }
        morceaux.all(|morceau| {
            let mut caractères = morceau.chars();
            match (caractères.next(), caractères.as_str().is_empty()) {
                (Some(c), false) => c.is_ascii_lowercase()
                    && caractères.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
                _ => false,
            }
        })
    }

    /// Chemin absolu, normalisé **lexicalement** (`Path.resolve()` non strict
    /// du Python : les liens symboliques ne comptent pas dans le corpus).
    fn absolutiser(chemin: &str) -> String {
        use std::path::{Component, PathBuf};
        let brut = std::path::Path::new(chemin);
        let absolu = if brut.is_absolute() {
            brut.to_path_buf()
        } else {
            match std::env::current_dir() {
                Ok(courant) => courant.join(brut),
                Err(_) => brut.to_path_buf(),
            }
        };
        let mut normalise = PathBuf::new();
        for composant in absolu.components() {
            match composant {
                Component::CurDir => {}
                Component::ParentDir => {
                    if !normalise.pop() {
                        normalise.push(composant.as_os_str());
                    }
                }
                autre => normalise.push(autre.as_os_str()),
            }
        }
        normalise.to_string_lossy().into_owned()
    }

    /// `Path.home()` du Python.
    fn dossier_accueil() -> Option<std::path::PathBuf> {
        std::env::var_os("HOME").map(std::path::PathBuf::from)
    }
}

impl ResolveurModules for ChargeurNck {
    /// `Chargeur.resoudre(chemin, depuis_fichier, noeud)` — mêmes messages,
    /// même ordre de recherche, même cache (clé = chemin absolu).
    fn resoudre(
        &mut self,
        chemin: &str,
        depuis_fichier: &str,
        ligne: usize,
        colonne: usize,
    ) -> Result<ModuleCharge, ErreurNck> {
        let erreur = |message: String| ErreurNck::nouvelle(
            crate::erreurs::EspeceErreur::Type,
            message,
            ligne,
            colonne,
            depuis_fichier,
        );

        // Modules intégrés réservés : résolus avant les paquets du même nom.
        if chemin == "gui" {
            let mut modules = self.modules.borrow_mut();
            if let Some(m) = modules.get("<natif:gui>") {
                return Ok(m.clone());
            }
            let mut module = ModuleCharge::nouveau("<natif:gui>".to_string());
            module.nom = "gui".to_string();
            module.natif = Some("gui".to_string());
            modules.insert("<natif:gui>".to_string(), module.clone());
            return Ok(module);
        }

        let base = if depuis_fichier.starts_with('<') {
            std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::new())
        } else {
            let absolu = Self::absolutiser(depuis_fichier);
            std::path::Path::new(&absolu)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_default()
        };

        if Self::nom_de_paquet_valide(chemin) {
            let mut candidats: Vec<std::path::PathBuf> = Vec::new();
            let mut courant = Some(base.clone());
            while let Some(d) = courant {
                candidats.push(d.join("nck_modules").join(chemin));
                courant = d.parent().map(|p| p.to_path_buf());
            }
            if let Some(accueil) = Self::dossier_accueil() {
                candidats.push(accueil.join(".nck").join("paquets").join(chemin));
            }
            let dossier = candidats.iter().find(|d| d.exists());
            let Some(dossier) = dossier else {
                return Err(erreur(format!(
                    "paquet introuvable : \"{chemin}\" ; essayez `nck installer {chemin}`"
                )));
            };
            // Le dossier existe : `entree_paquet` (paquets.py) est du P5.
            return Err(erreur(format!(
                "le paquet « {chemin} » (trouvé dans {}) demande le système de paquets — paquet P5, pas encore porté",
                dossier.display()
            )));
        }

        if !chemin.ends_with(".nck") {
            return Err(erreur(format!(
                "un module doit être un fichier .nck ou un nom de paquet (reçu : \"{chemin}\")"
            )));
        }
        let cible = base.join(chemin);
        let absolu = Self::absolutiser(&cible.to_string_lossy());
        {
            let modules = self.modules.borrow();
            if let Some(m) = modules.get(&absolu) {
                return Ok(m.clone());
            }
        }
        if !cible.is_file() {
            return Err(erreur(format!(
                "module introuvable : \"{chemin}\" (cherché dans {})",
                base.display()
            )));
        }
        let source = std::fs::read_to_string(&cible).map_err(|exc| {
            erreur(format!(
                "impossible de lire le module \"{chemin}\" : {exc}"
            ))
        })?;
        let mut module = ModuleCharge::nouveau(absolu.clone());
        module.source = Some(source);
        let mut modules = self.modules.borrow_mut();
        modules.insert(absolu, module.clone());
        Ok(module)
    }
}

impl fmt::Debug for ChargeurNck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ChargeurNck({} module(s))", self.modules.borrow().len())
    }
}

// ============================================================== instructions

impl Interpreteur {
    /// `Interpreteur.instruction(instr)` : dispatch sur la variante.
    fn executer_instr(&self, instr: &Instr, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        match instr {
            Instr::DeclVariable(d) => self.i_decl_variable(d, env),
            Instr::Affectation(a) => self.i_affectation(a, env),
            Instr::ExprInstr(e) => {
                self.expr(&e.expr, env)?;
                Ok(())
            }
            Instr::Bloc(b) => self.executer_bloc(&b.instructions, env),
            Instr::Si(s) => self.i_si(s, env),
            Instr::TantQue(t) => self.i_tantque(t, env),
            Instr::Pour(p) => self.i_pour(p, env),
            Instr::DeclFonction(f) => self.i_decl_fonction(f, env),
            Instr::DeclClasse(c) => self.i_decl_classe(c, env),
            Instr::Essayer(e) => self.i_essayer(e, env),
            Instr::Lever(l) => self.i_lever(l, env),
            Instr::Importer(i) => self.i_importer(i, env),
            Instr::Selon(s) => self.i_selon(s, env),
            Instr::Retourner(r) => self.i_retourner(r, env),
            Instr::Arreter(_) => Err(Echec::Signal(Signal::Arret)),
            Instr::Continuer(_) => Err(Echec::Signal(Signal::Continuer)),
            Instr::DeclMultiple(d) => self.i_decl_multiple(d, env),
            Instr::AffectationMultiple(a) => self.i_affectation_multiple(a, env),
            Instr::DeclEnum(e) => {
                Env::declarer(env, &e.nom, Valeur::Enumeration(Rc::new(EnumNck::nouvelle(&e.nom, &e.valeurs))));
                Ok(())
            }
        }
    }

    // ------------------------------------------------------------- conditions

    /// Contrôle runtime d'une valeur : le vérificateur de P2 garantit les types
    /// statiques, ce test ne mord que sur les valeurs issues d'un `?`.
    fn verifier_valeur(
        &self,
        valeur: &Valeur,
        t: &Type,
        contexte: &str,
        ligne: usize,
        colonne: usize,
    ) -> Result<(), Echec> {
        if !crate::types_nck::valeur_compatible(valeur, t) {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "{contexte} : {t} attendu, mais {} reçu ({})",
                    nom_type_valeur(valeur),
                    vers_texte(valeur, self)?
                ),
                ligne,
                colonne,
            )));
        }
        Ok(())
    }

    /// Le type statique annoté d'un nœud expression (`e.type` du Python).
    fn type_noeud(&self, e: &Expr) -> Option<Type> {
        self.annotations.type_noeud(&verificateur::cle_expr(e))
    }

    /// `_condition(e, mot)` : la condition d'un `si`, d'un `tantque` ou d'une
    /// conditionnelle. Le Python n'exige un `booleen` à l'exécution que si le
    /// type statique du nœud est `?`.
    fn evaluer_condition(
        &self,
        e: &Expr,
        mot: &str,
        env: &Rc<RefCell<Env>>,
    ) -> Result<bool, Echec> {
        let (ligne, colonne) = e.position();
        let valeur = self.expr(e, env)?;
        let quelconque_statique =
            matches!(self.type_noeud(e), Some(t) if t == *quelconque());
        if quelconque_statique && !matches!(valeur, Valeur::Booleen(_)) {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "la condition de '{mot}' doit être un booleen, mais c'est un {}",
                    nom_type_valeur(&valeur)
                ),
                ligne,
                colonne,
            )));
        }
        Ok(valeur.est_vraie())
    }

    // ---------------------------------------------------------- DeclVariable

    /// `i_DeclVariable` (+ le contrôle `verif_runtime`).
    fn i_decl_variable(&self, d: &DeclVariable, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let Some(valeur_expr) = &d.valeur else {
            Env::declarer(env, &d.nom, Valeur::Nul);
            return Ok(());
        };
        let valeur = self.expr(valeur_expr, env)?;
        let ann = self.annotations.lire(&verificateur::cle_decl_variable(d));
        if ann.as_ref().and_then(|a| a.verif_runtime) == Some(true) {
            if let Some(t) = ann.and_then(|a| a.type_) {
                self.verifier_valeur(
                    &valeur,
                    &t,
                    &format!("variable '{}'", d.nom),
                    d.ligne,
                    d.colonne,
                )?;
            }
        }
        Env::declarer(env, &d.nom, valeur);
        Ok(())
    }

    // ----------------------------------------------------------- Affectation

    /// `i_Affectation` : `=`, `+=`, `-=`, `*=`, `/=` sur une variable, un champ
    /// ou un élément.
    fn i_affectation(&self, a: &Affectation, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let ann = self.annotations.lire(&verificateur::cle_affectation(a));
        let verifie = ann.as_ref().and_then(|x| x.verif_runtime) == Some(true);
        let type_annote = ann.and_then(|x| x.type_);
        let compose = a.op != "=";
        // Python : `operateur_binaire(op[0], …)` — le premier caractère suffit
        // (`+=` → `+`), et la voix **générique** est utilisée.
        let op = a.op.chars().next().unwrap_or('=').to_string();
        // Types statiques des opérandes (Python : `a.cible.type` / `a.valeur.type`).
        let type_cible = self.type_noeud(&a.cible);
        let type_valeur = self.type_noeud(&a.valeur);
        let evaluer_droite = |moi: &Interpreteur| -> Result<Valeur, Echec> {
            let valeur = moi.expr(&a.valeur, env)?;
            if verifie {
                if let Some(t) = &type_annote {
                    moi.verifier_valeur(&valeur, t, "affectation", a.ligne, a.colonne)?;
                }
            }
            Ok(valeur)
        };

        match &*a.cible {
            Expr::Identifiant(identifiant) => {
                let nom = identifiant.nom.clone();
                if !compose {
                    let valeur = evaluer_droite(self)?;
                    if !Env::affecter(env, &nom, valeur) {
                        // Python : `KeyError` — impossible après vérification.
                        return Err(Echec::Erreur(self.erreur(
                            format!("variable '{nom}' inconnue"),
                            a.ligne,
                            a.colonne,
                        )));
                    }
                    return Ok(());
                }
                let actuel = Env::chercher(env, &nom).ok_or_else(|| {
                    Echec::Erreur(self.erreur(
                        format!("variable '{nom}' inconnue"),
                        a.ligne,
                        a.colonne,
                    ))
                })?;
                let droite = evaluer_droite(self)?;
                let _ = (type_cible, type_valeur);
                let resultat =
                    self.operateur_generic(&op, (a.ligne, a.colonne), actuel, droite)?;
                Env::affecter(env, &nom, resultat);
                Ok(())
            }
            Expr::Membre(membre) => {
                let champ = Valeur::Texte(membre.nom.clone());
                let objet = self.objet_de_champ(&membre.objet, &membre.nom, env)?;
                if !compose {
                    let valeur = evaluer_droite(self)?;
                    objet.champs.borrow_mut().mettre(champ, valeur);
                    return Ok(());
                }
                let actuel = objet.champs.borrow().obtenir(&champ).cloned().unwrap_or(Valeur::Nul);
                let droite = evaluer_droite(self)?;
                let _ = (type_cible, type_valeur);
                let resultat = self.operateur_generic(&op, (a.ligne, a.colonne), actuel, droite)?;
                objet.champs.borrow_mut().mettre(champ, resultat);
                Ok(())
            }
            Expr::Index(index) => self.affectation_index(
                a,
                index,
                compose,
                &op,
                verifie,
                &type_annote,
                type_cible,
                type_valeur,
                env,
            ),
            autre => Err(Echec::Erreur(self.erreur(
                format!(
                    "cette cible d'affectation n'est pas supportée ({})",
                    crate::verificateur::disc_expr(autre)
                ),
                a.ligne,
                a.colonne,
            ))),
        }
    }

    /// `objet.champ` : l'objet doit porter le champ (Python : `AttributeError`
    /// traduite en erreur d'exécution).
    fn objet_de_champ(
        &self,
        objet: &Expr,
        nom: &str,
        env: &Rc<RefCell<Env>>,
    ) -> Result<Rc<ObjetNck>, Echec> {
        let (ligne, colonne) = objet.position();
        let valeur = self.expr(objet, env)?;
        match &valeur {
            Valeur::Objet(o) if o.champs.borrow().contient(&Valeur::Texte(nom.to_string())) => Ok(o.clone()),
            _ => Err(Echec::Erreur(self.erreur(
                format!("un {} n'a pas de champ '{nom}'", nom_type_valeur(&valeur)),
                ligne,
                colonne,
            ))),
        }
    }

    /// La cible `Index` d'une affectation : dico (statique ou runtime) ou liste.
    #[allow(clippy::too_many_arguments)]
    fn affectation_index(
        &self,
        a: &Affectation,
        index: &Index,
        compose: bool,
        op: &str,
        verifie: bool,
        type_annote: &Option<Type>,
        type_cible: Option<Type>,
        type_valeur: Option<Type>,
        env: &Rc<RefCell<Env>>,
    ) -> Result<(), Echec> {
        // Python teste le type **statique** du conteneur (`est_dico(a.cible.type)`).
        let dico_statique = self
            .type_noeud(&index.cible)
            .map(|t| est_dico(&t))
            .unwrap_or(false);
        let evaluer_droite = || -> Result<Valeur, Echec> {
            let valeur = self.expr(&a.valeur, env)?;
            if verifie {
                if let Some(t) = type_annote {
                    self.verifier_valeur(&valeur, t, "affectation", a.ligne, a.colonne)?;
                }
            }
            Ok(valeur)
        };
        let cle_introuvable = |cle: &Valeur| -> Echec {
            Echec::Erreur(self.erreur(
                format!(
                    "clé {} introuvable dans le dictionnaire",
                    crate::natifs::repr_cle(cle, self)
                ),
                (index.index).position().0,
                (index.index).position().1,
            ))
        };

        if dico_statique {
            let conteneur = self.expr(&index.cible, env)?;
            let Valeur::Dico(dico) = conteneur else {
                return Err(Echec::Erreur(self.erreur(
                    format!("impossible de modifier un élément d'un {}", nom_type_valeur(&conteneur)),
                    index.ligne,
                    index.colonne,
                )));
            };
            let cle = self.expr(&index.index, env)?;
            if compose {
                let actuel = {
                    if !dico.borrow().contient(&cle) {
                        return Err(cle_introuvable(&cle));
                    }
                    dico.borrow().obtenir(&cle).cloned().unwrap_or(Valeur::Nul)
                };
                let droite = evaluer_droite()?;
                let _ = (type_cible, type_valeur);
                let resultat =
                    self.operateur_generic(op, (a.ligne, a.colonne), actuel, droite)?;
                dico.borrow_mut().mettre(cle, resultat);
            } else {
                let droite = evaluer_droite()?;
                dico.borrow_mut().mettre(cle, droite);
            }
            return Ok(());
        }

        // Chemin runtime : conteneur puis index.
        let conteneur = self.expr(&index.cible, env)?;
        let brut = self.expr(&index.index, env)?;
        match (&conteneur, &brut) {
            (Valeur::Dico(dico), _) => {
                if compose {
                    let actuel = {
                        if !dico.borrow().contient(&brut) {
                            return Err(cle_introuvable(&brut));
                        }
                        dico.borrow().obtenir(&brut).cloned().unwrap_or(Valeur::Nul)
                    };
                    let droite = evaluer_droite()?;
                    let resultat = self.operateur_binaire(
                        op,
                        (a.ligne, a.colonne),
                        actuel,
                        droite,
                        type_cible,
                        type_valeur,
                    )?;
                    dico.borrow_mut().mettre(brut, resultat);
                } else {
                    let droite = evaluer_droite()?;
                    dico.borrow_mut().mettre(brut, droite);
                }
                Ok(())
            }
            (Valeur::Liste(liste), Valeur::Entier(indice)) => {
                let longueur = liste.borrow().len() as i64;
                let Some(position) = position_python(indice, longueur) else {
                    return Err(Echec::Erreur(self.erreur(
                        format!(
                            "index {indice} hors limites (la liste a {} élément(s))",
                            liste.borrow().len()
                        ),
                        (index.index).position().0,
                        (index.index).position().1,
                    )));
                };
                if compose {
                    let actuel = liste.borrow()[position].clone();
                    let droite = evaluer_droite()?;
                    let resultat = self.operateur_binaire(
                        op,
                        (a.ligne, a.colonne),
                        actuel,
                        droite,
                        type_cible,
                        type_valeur,
                    )?;
                    liste.borrow_mut()[position] = resultat;
                } else {
                    let droite = evaluer_droite()?;
                    liste.borrow_mut()[position] = droite;
                }
                Ok(())
            }
            (Valeur::Liste(_), autre) => Err(Echec::Erreur(self.erreur(
                format!("l'index doit être un entier, mais c'est un {}", nom_type_valeur(autre)),
                (index.index).position().0,
                (index.index).position().1,
            ))),
            _ => Err(Echec::Erreur(self.erreur(
                format!(
                    "impossible de modifier un élément d'un {}",
                    nom_type_valeur(&conteneur)
                ),
                index.ligne,
                index.colonne,
            ))),
        }
    }
}

/// Position Python d'un indice (les négatifs comptent depuis la fin), en
/// `usize` — `None` hors limites.
fn position_python(indice: &BigInt, longueur: i64) -> Option<usize> {
    let n = BigInt::de_i64(longueur);
    let position = if indice.signe() < 0 {
        n.additioner(indice)
    } else {
        indice.clone()
    };
    if position.signe() < 0 || position.compare(&n) != std::cmp::Ordering::Less {
        return None;
    }
    Some(position.vers_texte().parse().ok()?)
}

// ------------------------------------------------------- si / boucles / selon

impl Interpreteur {
    /// `i_Si` (+ les `elif` : une branche `sinon` qui est un `si`).
    fn i_si(&self, s: &Si, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let condition = self.evaluer_condition(&s.condition, "si", env)?;
        if condition {
            return self.executer_bloc(&s.alors.instructions, env);
        }
        match &s.sinon {
            None => Ok(()),
            Some(BrancheSinon::Bloc(bloc)) => self.executer_bloc(&bloc.instructions, env),
            Some(BrancheSinon::Si(sibre)) => self.i_si(sibre, env),
        }
    }

    /// `i_TantQue` : un environnement par itération si le corps pourrait
    /// capturer ses variables ; `arreter`/`continuer` sont des signaux.
    fn i_tantque(&self, t: &TantQue, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let par_iteration = contient_fermeture(&t.corps);
        loop {
            if !self.evaluer_condition(&t.condition, "tantque", env)? {
                return Ok(());
            }
            let tour = if par_iteration { Env::enfant(env) } else { env.clone() };
            match self.executer_bloc(&t.corps.instructions, &tour) {
                Ok(()) => {}
                Err(Echec::Signal(Signal::Continuer)) => continue,
                Err(Echec::Signal(Signal::Arret)) => return Ok(()),
                Err(autre) => return Err(autre),
            }
        }
    }

    /// `i_Pour` : itérable évalué une fois (copie pour les dicos), une variable
    /// ou deux, environnement par itération si nécessaire.
    fn i_pour(&self, p: &Pour, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let elements = self.obtenir_iterable(p, env)?;
        let par_iteration = contient_fermeture(&p.corps);
        for element in elements {
            let tour = if par_iteration { Env::enfant(env) } else { env.clone() };
            match element {
                Iteration::Un(valeur) => Env::declarer(&tour, &p.variable, valeur),
                Iteration::Deux(premier, second) => {
                    Env::declarer(&tour, &p.variable, premier);
                    if let Some(seconde) = &p.variable2 {
                        Env::declarer(&tour, seconde, second);
                    }
                }
            }
            match self.executer_bloc(&p.corps.instructions, &tour) {
                Ok(()) => {}
                Err(Echec::Signal(Signal::Continuer)) => continue,
                Err(Echec::Signal(Signal::Arret)) => return Ok(()),
                Err(autre) => return Err(autre),
            }
        }
        Ok(())
    }

    /// `i_Selon` : table de correspondance quand tous les cas sont des
    /// littéraux non flottants, sinon comparaison nœud par nœud.
    fn i_selon(&self, s: &Selon, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let sujet = self.expr(&s.sujet, env)?;
        let tous_litteraux = s
            .cas
            .iter()
            .all(|cas| cas.valeurs.iter().all(|v| matches!(v, Expr::Litteral(l) if !matches!(l.valeur, ValeurLitteral::Reel(_)))));
        if tous_litteraux {
            let mut table: HashMap<(char, String), usize> = HashMap::new();
            for (indice, cas) in s.cas.iter().enumerate() {
                for valeur in &cas.valeurs {
                    let Expr::Litteral(litteral) = valeur else { continue };
                    if let Some(cle) = cle_selon(&litteral.valeur) {
                        table.entry(cle).or_insert(indice);
                    }
                }
            }
            if let Some(cle) = cle_selon_valeur(&sujet) {
                if let Some(indice) = table.get(&cle).copied() {
                    return self.executer_bloc(&s.cas[indice].corps.instructions, env);
                }
            }
        } else {
            for cas in &s.cas {
                for valeur in &cas.valeurs {
                    let comparee = self.expr(valeur, env)?;
                    if egal_nck(&comparee, &sujet, self)? {
                        return self.executer_bloc(&cas.corps.instructions, env);
                    }
                }
            }
        }
        match &s.sinon {
            Some(bloc) => self.executer_bloc(&bloc.instructions, env),
            None => Ok(()),
        }
    }
}

/// Un élément parcouru par `pour` (une valeur, ou la paire `(i, x)`).
enum Iteration {
    Un(Valeur),
    Deux(Valeur, Valeur),
}

impl Interpreteur {
    /// `i_Pour.obtenir(env)` : l'itérable évalué — dicos (paires ou clés),
    /// listes, textes (caractères) et entiers (`pour i dans 3:`).
    fn obtenir_iterable(&self, p: &Pour, env: &Rc<RefCell<Env>>) -> Result<Vec<Iteration>, Echec> {
        let it = self.expr(&p.iterable, env)?;
        let avec_deux = p.variable2.is_some();
        let positions = |vals: Vec<Valeur>| -> Vec<Iteration> {
            if avec_deux {
                vals.into_iter()
                    .enumerate()
                    .map(|(i, v)| Iteration::Deux(Valeur::entier(i as i64), v))
                    .collect()
            } else {
                vals.into_iter().map(Iteration::Un).collect()
            }
        };
        match &it {
            Valeur::Dico(dico) => {
                let entrees: Vec<(Valeur, Valeur)> = dico.borrow().iter().cloned().collect();
                Ok(if avec_deux {
                    entrees
                        .into_iter()
                        .map(|(cle, valeur)| Iteration::Deux(cle, valeur))
                        .collect()
                } else {
                    entrees.into_iter().map(|(cle, _)| Iteration::Un(cle)).collect()
                })
            }
            Valeur::Liste(liste) => Ok(positions(liste.borrow().clone())),
            Valeur::Texte(t) => Ok(positions(t.chars().map(|c| Valeur::Texte(c.to_string())).collect())),
            Valeur::Entier(n) => {
                let un = BigInt::de_i64(1);
                let mut i = BigInt::nul();
                let mut vals = Vec::new();
                while i.compare(n) == std::cmp::Ordering::Less {
                    vals.push(Valeur::Entier(i.clone()));
                    i = i.additioner(&un);
                }
                Ok(positions(vals))
            }
            _ => Err(Echec::Erreur(self.erreur(
                format!("impossible de parcourir un {}", nom_type_valeur(&it)),
                (p.iterable).position().0,
                (p.iterable).position().1,
            ))),
        }
    }
}

/// Clé de la table `selon` d'un littéral (le type prime : `vrai` et `1`
/// distincts, comme les clés Python).
fn cle_selon(valeur: &ValeurLitteral) -> Option<(char, String)> {
    match valeur {
        ValeurLitteral::Booleen(b) => Some(('b', if *b { "1" } else { "0" }.to_string())),
        ValeurLitteral::Entier(n) => Some(('i', n.clone())),
        ValeurLitteral::Texte(t) => Some(('s', t.clone())),
        ValeurLitteral::Nul => Some(('n', String::new())),
        ValeurLitteral::Reel(_) => None, // les flottants sortent de la table
    }
}

/// Clé de la table `selon` pour une valeur à l'exécution.
fn cle_selon_valeur(valeur: &Valeur) -> Option<(char, String)> {
    match valeur {
        Valeur::Booleen(b) => Some(('b', if *b { "1" } else { "0" }.to_string())),
        Valeur::Entier(n) => Some(('i', n.vers_texte())),
        Valeur::Texte(t) => Some(('s', t.clone())),
        Valeur::Nul => Some(('n', String::new())),
        _ => None,
    }
}

// ------------------------------------------- déclarations (fonctions, classes)

/// `fabrique_fonction` : `(noms liés, nombre de paramètres fixes, minimum)` —
/// `soi` compte pour une méthode, le paramètre variadique ne compte pas dans
/// les fixes, et les défauts retirent au minimum.
fn arity_de(f: &DeclFonction, methode: bool) -> (Vec<String>, usize, usize) {
    let variadique = f.parametres.last().map(|p| p.variadique).unwrap_or(false);
    let mut noms: Vec<String> = Vec::new();
    if methode {
        noms.push("soi".to_string());
    }
    for parametre in &f.parametres {
        noms.push(parametre.nom.clone());
    }
    let n_fixes = noms.len() - usize::from(variadique);
    let n_defauts = f.parametres.iter().filter(|p| p.defaut.is_some()).count();
    let minimum = n_fixes.saturating_sub(n_defauts);
    (noms, n_fixes, minimum)
}

/// Le corps du Python contient-il un `retourner` (hors fonctions imbriquées) ?
fn contient_retour(bloc: &Bloc) -> bool {
    bloc.instructions.iter().any(instruction_contient_retour)
}

fn instruction_contient_retour(instr: &Instr) -> bool {
    match instr {
        Instr::Retourner(_) => true,
        Instr::Bloc(b) => b.instructions.iter().any(instruction_contient_retour),
        Instr::DeclFonction(_) | Instr::DeclClasse(_) | Instr::DeclEnum(_) => false,
        Instr::DeclVariable(d) => d
            .valeur
            .as_ref()
            .map(|v| expr_contient_fonction(v))
            .unwrap_or(false),
        Instr::DeclMultiple(d) => d.valeurs.iter().any(|v| expr_contient_fonction(v)),
        Instr::AffectationMultiple(a) => a.valeurs.iter().any(|v| expr_contient_fonction(v)),
        Instr::Affectation(a) => expr_contient_fonction(&a.valeur),
        Instr::ExprInstr(e) => expr_contient_fonction(&e.expr),
        Instr::Si(s) => {
            expr_contient_fonction(&s.condition)
                || contient_retour(&s.alors)
                || match &s.sinon {
                    Some(BrancheSinon::Bloc(b)) => contient_retour(b),
                    Some(BrancheSinon::Si(sibre)) => contient_retour(&sibre.alors),
                    None => false,
                }
        }
        Instr::TantQue(t) => expr_contient_fonction(&t.condition) || contient_retour(&t.corps),
        Instr::Pour(p) => expr_contient_fonction(&p.iterable) || contient_retour(&p.corps),
        Instr::Selon(s) => {
            expr_contient_fonction(&s.sujet)
                || s.cas.iter().any(|cas| contient_retour(&cas.corps))
                || s.sinon.as_ref().map(|b| contient_retour(b)).unwrap_or(false)
        }
        Instr::Essayer(e) => {
            contient_retour(&e.corps)
                || e.clauses.iter().any(|c| contient_retour(&c.corps))
                || e.enfin.as_ref().map(|b| contient_retour(b)).unwrap_or(false)
        }
        Instr::Lever(l) => expr_contient_fonction(&l.valeur),
        Instr::Importer(_) | Instr::Arreter(_) | Instr::Continuer(_) => false,
    }
}

/// `expr_contient_lambda` : le nœud (ou un de ses enfants) crée une portée de
/// fonction — les boucles et `si` doivent alors empiler une portée par tour.
fn expr_contient_fonction(e: &Expr) -> bool {
    match e {
        Expr::FonctionAnonyme(fa) => {
            fa.expression.as_ref().map(|x| expr_contient_fonction(x)).unwrap_or(false)
                || fa.corps.as_ref().map(|b| contient_retour(b)).unwrap_or(false)
        }
        Expr::Appel(a) => {
            expr_contient_fonction(&a.cible)
                || a.arguments.iter().any(|x| expr_contient_fonction(x))
                || a.nommes.iter().any(|(_, x)| expr_contient_fonction(x))
        }
        Expr::Unaire(u) => expr_contient_fonction(&u.operande),
        Expr::Binaire(b) => expr_contient_fonction(&b.gauche) || expr_contient_fonction(&b.droite),
        Expr::Logique(b) => expr_contient_fonction(&b.gauche) || expr_contient_fonction(&b.droite),
        Expr::Conditionnelle(c) => {
            expr_contient_fonction(&c.condition)
                || expr_contient_fonction(&c.alors)
                || expr_contient_fonction(&c.sinon)
        }
        Expr::Membre(m) => expr_contient_fonction(&m.objet),
        Expr::Index(i) => expr_contient_fonction(&i.cible) || expr_contient_fonction(&i.index),
        Expr::ListeLit(l) => l.elements.iter().any(|x| expr_contient_fonction(x)),
        Expr::DicoLit(d) => d
            .entrees
            .iter()
            .any(|(c, v)| expr_contient_fonction(c) || expr_contient_fonction(v)),
        Expr::TexteFormate(t) => t.parties.iter().any(|p| match p {
            PartieAst::Texte(_) => false,
            PartieAst::Code(x) => expr_contient_fonction(x),
        }),
        Expr::Etalement(e) => expr_contient_fonction(&e.valeur),
        Expr::Litteral(_) | Expr::Identifiant(_) => false,
    }
}

/// Alias lisible : un corps qui crée une portée par itération.
fn contient_fermeture(bloc: &Bloc) -> bool {
    bloc.instructions.iter().any(|instr| match instr {
        Instr::ExprInstr(e) => expr_contient_fonction(&e.expr),
        Instr::DeclVariable(d) => d
            .valeur
            .as_ref()
            .map(|v| expr_contient_fonction(v))
            .unwrap_or(false),
        Instr::DeclFonction(_) | Instr::DeclClasse(_) | Instr::DeclEnum(_) => true,
        Instr::DeclMultiple(d) => d.valeurs.iter().any(|v| expr_contient_fonction(v)),
        Instr::AffectationMultiple(a) => a.valeurs.iter().any(|v| expr_contient_fonction(v)),
        Instr::Affectation(a) => expr_contient_fonction(&a.valeur),
        Instr::Bloc(b) => contient_fermeture(b),
        Instr::Si(s) => {
            expr_contient_fonction(&s.condition)
                || contient_fermeture(&s.alors)
                || match &s.sinon {
                    Some(BrancheSinon::Bloc(b)) => contient_fermeture(b),
                    Some(BrancheSinon::Si(sibre)) => contient_fermeture(&sibre.alors),
                    None => false,
                }
        }
        Instr::TantQue(t) => expr_contient_fonction(&t.condition) || contient_fermeture(&t.corps),
        Instr::Pour(p) => expr_contient_fonction(&p.iterable) || contient_fermeture(&p.corps),
        Instr::Selon(s) => {
            expr_contient_fonction(&s.sujet)
                || s.cas.iter().any(|cas| contient_fermeture(&cas.corps))
                || s.sinon.as_ref().map(contient_fermeture).unwrap_or(false)
        }
        Instr::Essayer(e) => {
            contient_fermeture(&e.corps)
                || e.clauses.iter().any(|c| contient_fermeture(&c.corps))
                || e.enfin.as_ref().map(contient_fermeture).unwrap_or(false)
        }
        Instr::Lever(l) => expr_contient_fonction(&l.valeur),
        Instr::Importer(_) | Instr::Arreter(_) | Instr::Continuer(_) | Instr::Retourner(_) => false,
    })
}

impl Interpreteur {
    /// `i_DeclFonction` : la fermeture est construite dans la portée courante,
    /// les décorateurs y sont appliqués (`f = deco(f)`).
    fn i_decl_fonction(&self, f: &DeclFonction, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let fonction = self.fabriquer(f, env, false, None)?;
        let resultat = self.appliquer_decorateurs(f, env, fonction)?;
        Env::declarer(env, &f.nom, resultat);
        Ok(())
    }

    /// `fabrique_fonction(f, methode, classe)` : la [`FonctionNck`] appelable.
    fn fabriquer(
        &self,
        f: &DeclFonction,
        env_def: &Rc<RefCell<Env>>,
        methode: bool,
        classe: Option<&Rc<ClasseNck>>,
    ) -> Result<Valeur, Echec> {
        if f.abstraite || f.corps.is_none() {
            // Méthode abstraite : appelable mais vide (Python : `Corps::Vide`).
            let (noms, _n_fixes, minimum) = arity_de(f, methode);
            return Ok(Valeur::Fonction(Rc::new(FonctionNck {
                nom: f.nom.clone(),
                arite: if f.parametres.last().map(|p| p.variadique).unwrap_or(false) {
                    -1
                } else {
                    noms.len() as i32
                },
                arite_min: minimum as i32,
                corps: Corps::Vide,
            })));
        }
        let corps = f.corps.clone().expect("corps vérifié ci-dessus");
        let (noms, n_fixes, minimum) = arity_de(f, methode);
        let variadique = f.parametres.last().map(|p| p.variadique).unwrap_or(false);
        let mut defauts: Vec<(String, Expr)> = Vec::new();
        for parametre in &f.parametres {
            if let Some(defaut) = &parametre.defaut {
                defauts.push((parametre.nom.clone(), (**defaut).clone()));
            }
        }
        // Python : `a_parent = methode and classe.parent is not None`, puis
        // `env.vars["parent"] = ParentNck(args[0], classe.parent)` — donc
        // `classe_parent` est le parent **déclaré** de la classe en cours.
        let classe_parent = if methode { classe.cloned() } else { None };
        let utilisateur = Rc::new(FonctionUser {
            decl: Rc::new(DeclFonction {
                nom: f.nom.clone(),
                parametres: f.parametres.clone(),
                type_retour: f.type_retour.clone(),
                corps: Some(corps.clone()),
                decorateurs: Vec::new(),
                statique: false,
                abstraite: false,
                ligne: f.ligne,
                colonne: f.colonne,
            }),
            env_def: env_def.clone(),
            methode,
            variadique,
            noms,
            n_fixes,
            minimum,
            defauts,
            a_retour: contient_retour(&corps),
            classe_parent,
        });
        let fonction = Valeur::Fonction(Rc::new(FonctionNck {
            nom: f.nom.clone(),
            arite: if variadique { -1 } else { utilisateur.noms.len() as i32 },
            arite_min: minimum as i32,
            corps: Corps::User(utilisateur),
        }));
        Ok(fonction)
    }

    /// Les décorateurs d'une déclaration, appliqués dans l'ordre du Python
    /// (`reversed` à la compilation, donc ordre source à l'exécution).
    fn appliquer_decorateurs(
        &self,
        f: &DeclFonction,
        env: &Rc<RefCell<Env>>,
        fonction: Valeur,
    ) -> Result<Valeur, Echec> {
        if f.decorateurs.is_empty() {
            return Ok(fonction);
        }
        let mut resultat = fonction;
        for decorateur in f.decorateurs.iter().rev() {
            let (ligne, colonne) = decorateur.position();
            let applicative = Env::chercher(env, &nom_de_decorateur(decorateur)).ok_or_else(|| {
                Echec::Erreur(self.erreur(
                    format!("décorateur inconnu '{}'", nom_de_decorateur(decorateur)),
                    ligne,
                    colonne,
                ))
            })?;
            let transformee = self.appeler_decorateur(&applicative, &[resultat], (ligne, colonne))?;
            if !matches!(transformee, Valeur::Fonction(_)) {
                return Err(Echec::Erreur(self.erreur(
                    format!(
                        "le décorateur de '{}' doit retourner une fonction, mais a retourné un {}",
                        f.nom,
                        nom_type_valeur(&transformee)
                    ),
                    ligne,
                    colonne,
                )));
            }
            resultat = transformee;
        }
        Ok(resultat)
    }

    /// `i_DeclClasse` : la classe et ses membres, dans la portée courante.
    fn i_decl_classe(&self, c: &DeclClasse, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let ann = self.annotations.lire(&verificateur::cle_decl_classe(c));
        let ancetres = ann.as_ref().and_then(|a| a.ancetres.clone()).unwrap_or_default();
        let abstraites = ann.as_ref().and_then(|a| a.abstraites.clone()).unwrap_or_default();

        // Portée du parent : ses membres sont hérités (copie, comme Python).
        let mut parent: Option<Rc<ClasseNck>> = None;
        if let Some(nom_parent) = &c.parent {
            let trouve = Env::chercher(env, nom_parent).ok_or_else(|| {
                Echec::Erreur(self.erreur(format!("classe '{nom_parent}' inconnue"), c.ligne, c.colonne))
            })?;
            match trouve {
                Valeur::Classe(classe) => parent = Some(classe),
                _ => {
                    return Err(Echec::Erreur(self.erreur(
                        format!("'{nom_parent}' n'est pas une classe"),
                        c.ligne,
                        c.colonne,
                    )))
                }
            }
        }
        let mut champs: Vec<String> = Vec::new();
        let mut types_champs: HashMap<String, Type> = HashMap::new();
        let mut defauts: HashMap<String, Rc<DefautChamp>> = HashMap::new();
        let mut methodes: HashMap<String, Rc<FonctionNck>> = HashMap::new();
        let mut statiques: HashMap<String, Rc<FonctionNck>> = HashMap::new();
        let mut constantes: HashMap<String, Valeur> = HashMap::new();
        if let Some(p) = &parent {
            champs = p.champs.clone();
            types_champs = p.types_champs.clone();
            defauts = p.defauts.clone();
            methodes = p.methodes.clone();
            statiques = p.statiques.clone();
            constantes = p.constantes.clone();
        }
        for champ in &c.champs {
            let type_champ = self
                .annotations
                .lire(&verificateur::cle_champ(champ))
                .and_then(|a| a.type_)
                .unwrap_or_else(|| type_depuis_annot(&champ.type_annot));
            types_champs.insert(champ.nom.clone(), type_champ);
            champs.push(champ.nom.clone());
            if let Some(defaut) = &champ.defaut {
                defauts.insert(
                    champ.nom.clone(),
                    Rc::new(DefautChamp {
                        expr: (**defaut).clone(),
                        env: env.clone(),
                    }),
                );
            }
        }
        for constante in &c.constantes {
            let valeur = match &constante.valeur {
                Some(e) => self.expr(e, env)?,
                None => Valeur::Nul,
            };
            constantes.insert(constante.nom.clone(), valeur);
        }
        for methode in &c.methodes {
            if methode.statique {
                let fonction = self.fabriquer(methode, env, false, None)?;
                if let Valeur::Fonction(f) = fonction {
                    statiques.insert(methode.nom.clone(), f);
                }
                continue;
            }
            let fonction = self.fabriquer(methode, env, true, parent.as_ref())?;
            if let Valeur::Fonction(f) = fonction {
                methodes.insert(methode.nom.clone(), f);
            }
        }
        let classe = Rc::new(ClasseNck {
            nom: c.nom.clone(),
            ancetres,
            champs,
            types_champs,
            defauts,
            methodes,
            statiques,
            constantes,
            abstraites,
            parent,
        });
        Env::declarer(env, &c.nom, Valeur::Classe(classe));
        Ok(())
    }
}

/// [`TypeAnnot`] → [`Type`], pour les champs dont P2 n'a pas laissé
/// d'annotation (`ch.type`) : repli sur le nom, avec les paramètres.
fn type_depuis_annot(annot: &crate::arbre::TypeAnnot) -> Type {
    let nom = annot.nom.as_str();
    let statique: Option<&Type> = match nom {
        "entier" => Some(entier()),
        "reel" => Some(reel()),
        "texte" => Some(texte()),
        "booleen" => Some(booleen()),
        "rien" => Some(rien()),
        "nul" => Some(nul()),
        "quelconque" | "?" => Some(quelconque()),
        _ => None,
    };
    if let Some(t) = statique {
        return (*t).clone();
    }
    let params: Vec<Type> = annot.params.iter().map(type_depuis_annot).collect();
    if params.is_empty() {
        Type::nouveau(nom)
    } else {
        Type::avec_params(nom, params)
    }
}

/// Le nom d'un décorateur (`@nom` : un [`Expr::Identifiant`]).
fn nom_de_decorateur(e: &Expr) -> String {
    match e {
        Expr::Identifiant(identifiant) => identifiant.nom.clone(),
        Expr::Membre(membre) => membre.nom.clone(),
        _ => String::new(),
    }
}


// --------------------------------------------- essayer / lever / retour / import

impl Interpreteur {
    /// `i_Essayer` : `attraper` par clause (nom de classe, parent compris),
    /// puis `enfin` **toujours** exécuté (Python : `finally`).
    fn i_essayer(&self, e: &Essayer, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        // Le bloc est exécuté avec propagation des signaux ; les signaux de
        // boucle et `quitter` traversent l'`essayer` (Python : `_Arret`,
        // `_Continue`, `SystemExit` ne sont pas des `Levee`).
        let resultat = self.executer_signaux_bloc(&e.corps, env);
        let capt = match resultat {
            Ok(()) => None,
            Err(Echec::Signal(Signal::Lever(objet, _, _))) => Some(Ok(objet)),
            Err(Echec::Erreur(erreur)) => Some(self.objet_erreur(&erreur)),
            Err(Echec::Signal(autre)) => {
                self.executer_enfin(e, env)?;
                return Err(Echec::Signal(autre));
            }
        };
        if let Some(Ok(objet)) = &capt {
            let nom = objet.classe.nom.clone();
            let ancetres = objet.classe.ancetres.clone();
            for clause in &e.clauses {
                let type_classe = self
                    .annotations
                    .lire(&verificateur::cle_attraper(clause))
                    .and_then(|a| a.type_)
                    .map(|t| t.nom().to_string())
                    .unwrap_or_else(|| nom.clone());
                if nom == type_classe || ancetres.iter().any(|a| *a == type_classe) {
                    Env::declarer(env, &clause.variable, Valeur::Objet(objet.clone()));
                    // Le corps de la clause s'exécute dans la portée courante ;
                    // une erreur y étant levée, elle remonte (Python : `raise`).
                    let corps = self.executer_bloc(&clause.corps.instructions, env);
                    self.executer_enfin(e, env)?;
                    return corps;
                }
            }
            // Aucune clause : l'erreur remonte (Python : `raise exc`).
            self.executer_enfin(e, env)?;
            return Err(Echec::Signal(Signal::Lever(
                objet.clone(),
                ligne_de_l_erreur(objet),
                0,
            )));
        }
        self.executer_enfin(e, env)?;
        Ok(())
    }

    /// Le `enfin:` d'un `essayer`, toujours exécuté (son erreur remplace la
    /// précédente, comme en Python).
    fn executer_enfin(&self, e: &Essayer, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        match &e.enfin {
            Some(bloc) => self.executer_signaux_bloc(&bloc, env),
            None => Ok(()),
        }
    }

    /// Exécution d'un bloc **sans** que les erreurs y soient transformées :
    /// simple appel à [`Interpreteur::executer_bloc`].
    fn executer_signaux_bloc(&self, bloc: &Bloc, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        self.executer_bloc(&bloc.instructions, env)
    }

    /// L'objet `Erreur` correspondant à une [`ErreurNck`] (Python :
    /// `ObjetNck(classe_erreur, {"message": ex.message})`).
    fn objet_erreur(&self, erreur: &ErreurNck) -> Result<Rc<ObjetNck>, Echec> {
        let mut champs = OrdMap::nouveau();
        champs.mettre(Valeur::Texte("message".into()), Valeur::Texte(erreur.message.clone()));
        Ok(Rc::new(ObjetNck {
            classe: self.classe_erreur.clone(),
            champs: Rc::new(RefCell::new(champs)),
        }))
    }

    /// `i_Lever` : un texte est emballé dans une `Erreur`, tout le reste est
    /// refusé (`'lever' attend un texte ou une Erreur`).
    fn i_lever(&self, l: &Lever, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let valeur = self.expr(&l.valeur, env)?;
        let objet = match &valeur {
            Valeur::Texte(message) => {
                let mut champs = OrdMap::nouveau();
                champs.mettre(Valeur::Texte("message".into()), Valeur::Texte(message.clone()));
                Rc::new(ObjetNck {
                    classe: self.classe_erreur.clone(),
                    champs: Rc::new(RefCell::new(champs)),
                })
            }
            Valeur::Objet(o) if o.classe.est("Erreur") => o.clone(),
            autre => {
                return Err(Echec::Erreur(self.erreur(
                    format!(
                        "'lever' attend un texte ou une Erreur, mais {} fourni",
                        nom_type_valeur(autre)
                    ),
                    l.ligne,
                    l.colonne,
                )))
            }
        };
        Err(Echec::Signal(Signal::Lever(objet, l.ligne, l.colonne)))
    }

    /// `i_Retourner` (+ le contrôle `verif_runtime` du type attendu).
    fn i_retourner(&self, r: &Retourner, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let Some(valeur_expr) = &r.valeur else {
            return Err(Echec::Signal(Signal::Retour(Valeur::Nul)));
        };
        let valeur = self.expr(valeur_expr, env)?;
        let ann = self.annotations.lire(&verificateur::cle_retourner(r));
        if ann.as_ref().and_then(|a| a.verif_runtime) == Some(true) {
            if let Some(t) = ann
                .as_ref()
                .and_then(|a| a.type_attendu.clone())
                .or_else(|| ann.as_ref().and_then(|a| a.type_.clone()))
            {
                self.verifier_valeur(
                    &valeur,
                    &t,
                    "valeur de retour",
                    r.ligne,
                    r.colonne,
                )?;
            }
        }
        Err(Echec::Signal(Signal::Retour(valeur)))
    }

    /// `i_Importer` : résolution par le crochet [`ResolveurModules`] (même
    /// cache, mêmes messages que le vérificateur), exécution du fichier `.nck`
    /// dans sa propre portée, puis liaison des noms demandés ou du module.
    fn i_importer(&self, i: &Importer, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let charge = self.resoudre_module(i)?;
        if charge.natif.is_some() {
            // `gui` est le paquet P7 : ses natives ne sont pas portées.
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "le module natif '{}' n'est pas disponible dans ce moteur (paquet P7, non porté)",
                    charge.nom
                ),
                i.ligne,
                i.colonne,
            )));
        }
        // La recherche est **liée avant** le `match` : dans un `if let`, le
        // temporaire `Ref` survivrait jusqu'au `else`, où `borrow_mut()`
        // paniquerait (« RefCell already borrowed »).
        let deja = self
            .modules_executes
            .borrow()
            .get(&charge.chemin)
            .cloned();
        let module_env = match deja {
            Some(deja) => deja,
            None => {
            let verifie = self.etat.borrow().modules.get(&charge.chemin).cloned();
            let programme = verifie
                .as_ref()
                .and_then(|m| m.programme.clone())
                .ok_or_else(|| {
                    Echec::Erreur(self.erreur(
                        format!("module '{}' non vérifié", charge.nom),
                        i.ligne,
                        i.colonne,
                    ))
                })?;
            let annotations = verifie.and_then(|m| m.annotations).unwrap_or_default();
            let sous = self.sous(&charge.chemin, annotations);
            sous.executer_signaux(&programme)?;
            let env_module = sous.global_env.clone();
            self.modules_executes
                .borrow_mut()
                .insert(charge.chemin.clone(), env_module.clone());
            env_module
            }
        };
        match &i.noms {
            Some(noms) => {
                for nom in noms {
                    let valeur = Env::chercher(&module_env, nom).ok_or_else(|| {
                        Echec::Erreur(self.erreur(
                            format!("le module '{}' n'exporte pas '{nom}'", charge.nom),
                            i.ligne,
                            i.colonne,
                        ))
                    })?;
                    Env::declarer(env, nom, valeur);
                }
                Ok(())
            }
            None => {
                let alias = i.alias.clone().unwrap_or_else(|| charge.nom.clone());
                Env::declarer(
                    env,
                    &alias,
                    Valeur::Module(Rc::new(ModuleNck {
                        nom: charge.nom.clone(),
                        env: module_env,
                    })),
                );
                Ok(())
            }
        }
    }

    /// `imp.module` : le module résolu par le crochet du vérificateur (cache
    /// partagé), sans refaire la recherche sur disque.
    fn resoudre_module(&self, i: &Importer) -> Result<ModuleCharge, Echec> {
        let deja = self.modules.borrow().get(&i.chemin).cloned();
        if let Some(deja) = deja {
            return Ok(deja);
        }
        let resolu = {
            let etat = self.etat.borrow();
            let Some(crochet) = &etat.resolveur else {
                return Err(Echec::Erreur(self.erreur(
                    format!("module '{}' introuvable", i.chemin),
                    i.ligne,
                    i.colonne,
                )));
            };
            let mut crochet = crochet
                .try_borrow_mut()
                .map_err(|_| {
                    Echec::Erreur(self.erreur(
                        format!("module '{}' en cours de résolution", i.chemin),
                        i.ligne,
                        i.colonne,
                    ))
                })?;
            crochet
                .resoudre(&i.chemin, &self.fichier, i.ligne, i.colonne)
                .map_err(Echec::Erreur)?
        };
        self.modules.borrow_mut().insert(i.chemin.clone(), resolu.clone());
        Ok(resolu)
    }

    /// `_valeurs_multiples` : autant de valeurs que de cibles, ou **une** liste
    /// à déstructurer.
    fn valeurs_multiples(
        &self,
        valeurs: &[Expr],
        n: usize,
        noeud: (usize, usize),
        env: &Rc<RefCell<Env>>,
    ) -> Result<Vec<Valeur>, Echec> {
        if valeurs.len() == n {
            let mut elements = Vec::with_capacity(n);
            for valeur in valeurs {
                elements.push(self.expr(valeur, env)?);
            }
            return Ok(elements);
        }
        let Some(premiere) = valeurs.first() else {
            return Err(Echec::Erreur(self.erreur(
                "déstructuration impossible : aucune valeur fournie".to_string(),
                noeud.0,
                noeud.1,
            )));
        };
        let valeur = self.expr(premiere, env)?;
        match valeur {
            Valeur::Liste(liste) => {
                let contenu = liste.borrow().clone();
                if contenu.len() != n {
                    return Err(Echec::Erreur(self.erreur(
                        format!(
                            "déstructuration impossible : {n} variable(s) mais la liste contient {} élément(s)",
                            contenu.len()
                        ),
                        noeud.0,
                        noeud.1,
                    )));
                }
                Ok(contenu)
            }
            autre => Err(Echec::Erreur(self.erreur(
                format!(
                    "pour déstructurer, la valeur doit être une liste, mais c'est un {}",
                    nom_type_valeur(&autre)
                ),
                noeud.0,
                noeud.1,
            ))),
        }
    }

    /// `i_DeclMultiple` : `variable a, b = 1, 2` ou déstructuration.
    fn i_decl_multiple(&self, d: &DeclMultiple, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let n = d.noms.len();
        let valeurs = self.valeurs_multiples(&d.valeurs, n, (d.ligne, d.colonne), env)?;
        let types = self
            .annotations
            .lire(&verificateur::cle_decl_multiple(d))
            .and_then(|a| a.types)
            .unwrap_or_default();
        for (indice, nom) in d.noms.iter().enumerate() {
            let valeur = valeurs.get(indice).cloned().unwrap_or(Valeur::Nul);
            let (ligne, colonne) = d.positions.get(indice).copied().unwrap_or((d.ligne, d.colonne));
            if let Some(t) = types.get(indice) {
                if *t != *quelconque() && !crate::types_nck::valeur_compatible(&valeur, t) {
                    return Err(Echec::Erreur(self.erreur(
                        format!(
                            "'{nom}' est de type {t}, mais reçoit un {} ({})",
                            nom_type_valeur(&valeur),
                            vers_texte(&valeur, self)?
                        ),
                        ligne,
                        colonne,
                    )));
                }
            }
            Env::declarer(env, nom, valeur);
        }
        Ok(())
    }

    /// `i_AffectationMultiple` : `a, b = b, a` (les valeurs sont toutes
    /// évaluées avant la première affectation).
    fn i_affectation_multiple(&self, a: &AffectationMultiple, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        let n = a.cibles.len();
        let valeurs = self.valeurs_multiples(&a.valeurs, n, (a.ligne, a.colonne), env)?;
        let types = self
            .annotations
            .lire(&verificateur::cle_affectation_multiple(a))
            .and_then(|x| x.types)
            .unwrap_or_default();
        for (indice, cible) in a.cibles.iter().enumerate() {
            let valeur = valeurs.get(indice).cloned().unwrap_or(Valeur::Nul);
            if let Some(t) = types.get(indice) {
                if *t != *quelconque() && !crate::types_nck::valeur_compatible(&valeur, t) {
                    return Err(Echec::Erreur(self.erreur(
                        format!(
                            "impossible d'affecter un {} ({}) à une cible de type {t}",
                            nom_type_valeur(&valeur),
                            vers_texte(&valeur, self)?
                        ),
                        a.ligne,
                        a.colonne,
                    )));
                }
            }
            self.affecter_cible(cible, valeur, env)?;
        }
        Ok(())
    }

    /// `_affecteur(cible)` : range une valeur dans une variable, un champ ou un
    /// élément de liste/dico.
    fn affecter_cible(&self, cible: &Expr, valeur: Valeur, env: &Rc<RefCell<Env>>) -> Result<(), Echec> {
        match cible {
            Expr::Identifiant(identifiant) => {
                if !Env::affecter(env, &identifiant.nom, valeur) {
                    return Err(Echec::Erreur(self.erreur(
                        format!("variable '{}' inconnue", identifiant.nom),
                        identifiant.ligne,
                        identifiant.colonne,
                    )));
                }
                Ok(())
            }
            Expr::Membre(membre) => {
                let objet = self.objet_de_champ(&membre.objet, &membre.nom, env)?;
                objet.champs.borrow_mut().mettre(Valeur::Texte(membre.nom.clone()), valeur);
                Ok(())
            }
            Expr::Index(index) => {
                let conteneur = self.expr(&index.cible, env)?;
                let cle = self.expr(&index.index, env)?;
                match (&conteneur, &cle) {
                    (Valeur::Dico(dico), _) => {
                        dico.borrow_mut().mettre(cle, valeur);
                        Ok(())
                    }
                    (Valeur::Liste(liste), Valeur::Entier(indice)) => {
                        let longueur = liste.borrow().len() as i64;
                        let Some(position) = position_python(indice, longueur) else {
                            return Err(Echec::Erreur(self.erreur(
                                format!(
                                    "index {indice} hors limites (la liste a {} élément(s))",
                                    liste.borrow().len()
                                ),
                                (index.index).position().0,
                                (index.index).position().1,
                            )));
                        };
                        liste.borrow_mut()[position] = valeur;
                        Ok(())
                    }
                    (Valeur::Liste(_), autre) => Err(Echec::Erreur(self.erreur(
                        format!("l'index doit être un entier, mais c'est un {}", nom_type_valeur(autre)),
                        (index.index).position().0,
                        (index.index).position().1,
                    ))),
                    _ => Err(Echec::Erreur(self.erreur(
                        format!(
                            "impossible de modifier un élément d'un {}",
                            nom_type_valeur(&conteneur)
                        ),
                        index.ligne,
                        index.colonne,
                    ))),
                }
            }
            autre => Err(Echec::Erreur(self.erreur(
                format!(
                    "cette cible d'affectation n'est pas supportée ({})",
                    crate::verificateur::disc_expr(autre)
                ),
                cible.position().0,
                cible.position().1,
            ))),
        }
    }
}

/// La ligne portée par l'erreur (les objets `Erreur` n'ont pas de position :
/// le Python garde celle du `lever`, ici 0).
fn ligne_de_l_erreur(_objet: &ObjetNck) -> usize {
    0
}

// ================================================================= expressions

impl Interpreteur {
    /// `Interpreteur.expression(e)` : dispatch sur la variante.
    fn expr(&self, e: &Expr, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        match e {
            Expr::Litteral(l) => Ok(litteral_valeur(&l.valeur)),
            Expr::Identifiant(identifiant) => {
                Env::chercher(env, &identifiant.nom).ok_or_else(|| {
                    Echec::Erreur(self.erreur(
                        format!("variable '{}' inconnue", identifiant.nom),
                        identifiant.ligne,
                        identifiant.colonne,
                    ))
                })
            }
            Expr::ListeLit(l) => {
                let mut elements = Vec::with_capacity(l.elements.len());
                for element in &l.elements {
                    if let Expr::Etalement(etalement) = element {
                        let valeur = self.expr(&etalement.valeur, env)?;
                        match valeur {
                            Valeur::Liste(liste) => elements.extend(liste.borrow().clone()),
                            autre => {
                                return Err(Echec::Erreur(self.erreur(
                                    format!(
                                        "impossible d'étaler un {}",
                                        nom_type_valeur(&autre)
                                    ),
                                    etalement.ligne,
                                    etalement.colonne,
                                )))
                            }
                        }
                        continue;
                    }
                    elements.push(self.expr(element, env)?);
                }
                Ok(Valeur::Liste(Rc::new(RefCell::new(elements))))
            }
            Expr::DicoLit(d) => {
                let mut dico = OrdMap::nouveau();
                for (cle_expr, valeur_expr) in &d.entrees {
                    let cle = self.expr(cle_expr, env)?;
                    let valeur = self.expr(valeur_expr, env)?;
                    if dico.contient(&cle) {
                        return Err(Echec::Erreur(self.erreur(
                            format!("clé {} en double dans le dictionnaire", crate::natifs::repr_cle(&cle, self)),
                            cle_expr.position().0,
                            cle_expr.position().1,
                        )));
                    }
                    dico.mettre(cle, valeur);
                }
                Ok(Valeur::Dico(Rc::new(RefCell::new(dico))))
            }
            Expr::TexteFormate(t) => self.e_texte_formate(t, env),
            Expr::Unaire(u) => self.e_unaire(u, env),
            Expr::Binaire(b) => {
                let (ligne, colonne) = e.position();
                let gauche = self.expr(&b.gauche, env)?;
                let droite = self.expr(&b.droite, env)?;
                let type_gauche = self.type_noeud(&b.gauche);
                let type_droite = self.type_noeud(&b.droite);
                self.operateur_binaire(&b.op, (ligne, colonne), gauche, droite, type_gauche, type_droite)
            }
            Expr::Logique(l) => self.e_logique(l, env),
            Expr::Index(i) => self.e_index(i, env),
            Expr::Membre(m) => self.e_membre(m, env),
            Expr::Appel(a) => self.e_appel(a, env),
            Expr::Conditionnelle(c) => {
                let condition = self.evaluer_condition(&c.condition, "conditionnelle", env)?;
                if condition {
                    self.expr(&c.alors, env)
                } else {
                    self.expr(&c.sinon, env)
                }
            }
            Expr::FonctionAnonyme(fa) => {
                let decl = decl_de_fonction_anonyme(fa);
                self.fabriquer(&decl, env, false, None)
            }
            Expr::Etalement(etalement) => Err(Echec::Erreur(self.erreur(
                "un étallement n'est attendu que dans un appel ou une liste".to_string(),
                etalement.ligne,
                etalement.colonne,
            ))),
        }
    }

    /// `e_TexteFormate` : les textes sont concaténés aux `vers_texte` des
    /// expressions interpolées.
    fn e_texte_formate(&self, t: &TexteFormate, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let mut texte = String::new();
        for partie in &t.parties {
            match partie {
                PartieAst::Texte(brut) => texte.push_str(brut),
                PartieAst::Code(expr) => {
                    let valeur = self.expr(expr, env)?;
                    texte.push_str(&vers_texte(&valeur, self)?);
                }
            }
        }
        Ok(Valeur::Texte(texte))
    }

    /// `e_Unaire` : `-x` (négation numérique) et `non b`.
    fn e_unaire(&self, u: &Unaire, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let (ligne, colonne) = (u.ligne, u.colonne);
        let valeur = self.expr(&u.operande, env)?;
        if u.op == "non" {
            return Ok(Valeur::Booleen(!valeur.est_vraie()));
        }
        match valeur {
            Valeur::Entier(n) => Ok(Valeur::Entier(n.negatif())),
            Valeur::Reel(x) => Ok(Valeur::Reel(-x)),
            _ => Err(Echec::Erreur(self.erreur(
                format!("impossible d'appliquer '{}' à un {}", u.op, nom_type_valeur(&valeur)),
                ligne,
                colonne,
            ))),
        }
    }

    /// `e_Logique` : `et` / `ou` **court-circuités**, et le résultat est le
    /// booleen de la condition (Python renvoie un booleen).
    fn e_logique(&self, l: &Logique, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let gauche = self.expr(&l.gauche, env)?;
        let verite_gauche = gauche.est_vraie();
        if l.op == "et" && !verite_gauche {
            return Ok(Valeur::Booleen(false));
        }
        if l.op == "ou" && verite_gauche {
            return Ok(Valeur::Booleen(true));
        }
        let droite = self.expr(&l.droite, env)?;
        Ok(Valeur::Booleen(droite.est_vraie()))
    }

    /// `e_Index` : `liste[i]` (négatif depuis la fin), `dico[cle]`,
    /// `texte[i]`.
    fn e_index(&self, i: &Index, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let conteneur = self.expr(&i.cible, env)?;
        let cle = self.expr(&i.index, env)?;
        match (&conteneur, &cle) {
            (Valeur::Liste(liste), Valeur::Entier(indice)) => {
                let longueur = liste.borrow().len() as i64;
                let Some(position) = position_python(indice, longueur) else {
                    return Err(Echec::Erreur(self.erreur(
                        format!(
                            "index {indice} hors limites (la liste a {} élément(s))",
                            liste.borrow().len()
                        ),
                        (i.index).position().0,
                        (i.index).position().1,
                    )));
                };
                Ok(liste.borrow()[position].clone())
            }
            (Valeur::Liste(_), autre) => Err(Echec::Erreur(self.erreur(
                format!("l'index doit être un entier, mais c'est un {}", nom_type_valeur(autre)),
                (i.index).position().0,
                (i.index).position().1,
            ))),
            (Valeur::Texte(t), Valeur::Entier(indice)) => {
                let caracteres: Vec<char> = t.chars().collect();
                let longueur = caracteres.len() as i64;
                let Some(position) = position_python(indice, longueur) else {
                    return Err(Echec::Erreur(self.erreur(
                        format!("index {indice} hors limites (le texte a {} caractères)", caracteres.len()),
                        (i.index).position().0,
                        (i.index).position().1,
                    )));
                };
                Ok(Valeur::Texte(caracteres[position].to_string()))
            }
            (Valeur::Texte(_), autre) => Err(Echec::Erreur(self.erreur(
                format!("l'index doit être un entier, mais c'est un {}", nom_type_valeur(autre)),
                (i.index).position().0,
                (i.index).position().1,
            ))),
            (Valeur::Dico(dico), _) => {
                let trouve = dico.borrow().obtenir(&cle).cloned();
                match trouve {
                    Some(valeur) => Ok(valeur),
                    None => Err(Echec::Erreur(self.erreur(
                        format!(
                            "clé {} introuvable dans le dictionnaire",
                            crate::natifs::repr_cle(&cle, self)
                        ),
                        (i.index).position().0,
                        (i.index).position().1,
                    ))),
                }
            }
            _ => Err(Echec::Erreur(self.erreur(
                format!(
                    "un {} n'est pas indexable",
                    nom_type_valeur(&conteneur)
                ),
                i.ligne,
                i.colonne,
            ))),
        }
    }

    /// `e_Membre` : champ puis méthode d'un objet, export d'un module, valeur
    /// d'une énumération, membre statique d'une classe, champ du `parent`.
    fn e_membre(&self, m: &Membre, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let valeur = self.expr(&m.objet, env)?;
        let (ligne, colonne) = (m.ligne, m.colonne);
        let erreur_absente = |moi: &Interpreteur, message: String| Echec::Erreur(moi.erreur(message, ligne, colonne));
        match &valeur {
            Valeur::Objet(objet) => {
                let cle = Valeur::Texte(m.nom.clone());
                if objet.champs.borrow().contient(&cle) {
                    return Ok(objet.champs.borrow().obtenir(&cle).cloned().unwrap_or(Valeur::Nul));
                }
                if objet.classe.methodes.contains_key(&m.nom) {
                    return Ok(Valeur::Fonction(Rc::new(FonctionNck {
                        nom: format!("{}.{}", objet.classe.nom, m.nom),
                        arite: -1,
                        arite_min: 0,
                        corps: Corps::Liee {
                            objet: objet.clone(),
                            nom: m.nom.clone(),
                        },
                    })));
                }
                Err(erreur_absente(
                    self,
                    format!(
                        "la classe '{}' n'a pas de champ ni de méthode '{}'",
                        objet.classe.nom, m.nom
                    ),
                ))
            }
            Valeur::Module(module) => Env::chercher(&module.env, &m.nom).ok_or_else(|| {
                erreur_absente(self, format!("le module '{}' ne définit '{}'", module.nom, m.nom))
            }),
            Valeur::Enumeration(enumeration) => {
                if let Some(valeur_enum) = enumeration
                    .valeurs
                    .iter()
                    .find(|valeur_enum| valeur_enum.nom == m.nom)
                {
                    return Ok(Valeur::ValeurEnum(valeur_enum.clone()));
                }
                if m.nom == "valeurs" {
                    return Ok(Valeur::Liste(Rc::new(RefCell::new(
                        enumeration
                            .valeurs
                            .iter()
                            .cloned()
                            .map(Valeur::ValeurEnum)
                            .collect(),
                    ))));
                }
                Err(erreur_absente(
                    self,
                    format!("l'énumération '{}' n'a pas de valeur '{}'", enumeration.nom, m.nom),
                ))
            }
            Valeur::ValeurEnum(valeur_enum) => match m.nom.as_str() {
                "nom" => Ok(Valeur::Texte(valeur_enum.nom.clone())),
                "indice" => Ok(Valeur::entier(valeur_enum.indice as i64)),
                _ => Err(erreur_absente(
                    self,
                    format!("une valeur de '{}' n'a pas de champ '{}'", valeur_enum.nom_enum, m.nom),
                )),
            },
            Valeur::Classe(classe) => {
                let (statique, constante, nom) = {
                    let borrowee = classe;
                    (
                        borrowee.statiques.get(&m.nom).cloned(),
                        borrowee.constantes.get(&m.nom).cloned(),
                        borrowee.nom.clone(),
                    )
                };
                if let Some(fonction) = statique {
                    return Ok(Valeur::Fonction(fonction));
                }
                if let Some(valeur) = constante {
                    return Ok(valeur);
                }
                Err(erreur_absente(
                    self,
                    format!("la classe '{nom}' n'a pas de méthode statique ni de constante '{}'", m.nom),
                ))
            }
            Valeur::Parent(proxy) => {
                // La méthode cherchée est celle du **parent** (pas celle de la
                // classe dérivée, qui la redéfinit peut-être).
                if let Some(methode) = proxy.classe.methodes.get(&m.nom) {
                    return Ok(Valeur::Fonction(Rc::new(FonctionNck {
                        nom: format!("{}.{}", proxy.classe.nom, m.nom),
                        arite: -1,
                        arite_min: 0,
                        corps: Corps::Heritee {
                            methode: methode.clone(),
                            objet: proxy.objet.clone(),
                        },
                    })));
                }
                let cle = Valeur::Texte(m.nom.clone());
                if proxy.objet.champs.borrow().contient(&cle) {
                    return Ok(proxy.objet.champs.borrow().obtenir(&cle).cloned().unwrap_or(Valeur::Nul));
                }
                Err(erreur_absente(
                    self,
                    format!(
                        "la classe parente '{}' n'a pas de champ ni de méthode '{}'",
                        proxy.classe.nom, m.nom
                    ),
                ))
            }
            _ => Err(erreur_absente(
                self,
                format!(
                    "un {} n'a pas de champ ni de méthode '{}'",
                    nom_type_valeur(&valeur),
                    m.nom
                ),
            )),
        }
    }
}

/// `Litteral.valeur` → [`Valeur`] (les entiers illimités passent par
/// [`BigInt::de_texte`]).
fn litteral_valeur(litteral: &ValeurLitteral) -> Valeur {
    match litteral {
        ValeurLitteral::Entier(brut) => Valeur::Entier(BigInt::de_texte(brut).unwrap_or_else(BigInt::nul)),
        ValeurLitteral::Reel(x) => Valeur::Reel(*x),
        ValeurLitteral::Texte(t) => Valeur::Texte(t.clone()),
        ValeurLitteral::Booleen(b) => Valeur::Booleen(*b),
        ValeurLitteral::Nul => Valeur::Nul,
    }
}

/// `e_FonctionAnonyme` : la forme courte (`fonction(x): x * 2`) devient un
/// `retourner` — sauf si P2 a posé `corps_est_instruction` (corps de type
/// `rien`).
fn decl_de_fonction_anonyme(fa: &FonctionAnonyme) -> DeclFonction {
    let corps = match (&fa.expression, &fa.corps) {
        (Some(expression), _) => Some(Bloc {
            instructions: vec![Instr::Retourner(Retourner {
                valeur: Some(expression.clone()),
                ligne: fa.ligne,
                colonne: fa.colonne,
            })],
            ligne: fa.ligne,
            colonne: fa.colonne,
        }),
        (None, Some(bloc)) => Some(bloc.clone()),
        (None, None) => Some(Bloc {
            instructions: Vec::new(),
            ligne: fa.ligne,
            colonne: fa.colonne,
        }),
    };
    DeclFonction {
        nom: "fonction anonyme".to_string(),
        parametres: fa.parametres.clone(),
        type_retour: fa.type_retour.clone().unwrap_or_else(|| crate::arbre::TypeAnnot {
            nom: "quelconque".to_string(),
            params: Vec::new(),
            ligne: fa.ligne,
            colonne: fa.colonne,
        }),
        corps,
        decorateurs: Vec::new(),
        statique: false,
        abstraite: false,
        ligne: fa.ligne,
        colonne: fa.colonne,
    }
}

// ================================================================== appels

impl Interpreteur {
    /// `enrichir(exc)` de `e_Appel` : une native lève ses erreurs **sans**
    /// nœud (`ligne = 0`) ; elles prennent la position de l'appel, sinon
    /// l'utilisateur voit `--> fichier:0:0` sans ligne de source.
    fn enrichir(&self, erreur: ErreurNck, a: &Appel) -> ErreurNck {
        if erreur.ligne != 0 {
            return erreur;
        }
        ErreurNck::nouvelle(
            erreur.espece,
            erreur.message,
            a.ligne,
            a.colonne,
            &erreur.fichier,
        )
    }

    /// `e_Appel` : un natif (`a.natif`), une méthode native (`a.methode_native`),
    /// une classe (`a.classe`), sinon une valeur appelable.
    fn e_appel(&self, a: &Appel, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let ann = self.annotations.lire(&verificateur::cle_appel(a));
        // `methode_native` **avant** `natif` : les deux annotations sont posées
        // ensemble, et `liste.ajouter(x)` doit passer l'objet en premier argument.
        if ann.as_ref().and_then(|x| x.methode_native) == Some(true) {
            return self.e_methode_native(a, env);
        }
        if let Some(natif) = ann.as_ref().and_then(|x| x.natif.clone()) {
            let arguments = self.arguments_positionnels(&a.arguments, &a.nommes, env)?;
            let contexte = self.contexte();
            let resultat = appeler_native(&natif, self, &contexte, &arguments)
                .map_err(|erreur| Echec::Erreur(self.enrichir(erreur, a)))?;
            return Ok(resultat);
        }
        if ann.as_ref().is_some_and(|x| x.classe.is_some()) {
            // Python : `cible_classe = self.expression(a.cible)` — la cible est
            // **évaluée**, ce qui couvre `Persone(…)`, `module.Classe(…)` et une
            // variable de classe.
            let cible = self.expr(&a.cible, env)?;
            let Valeur::Classe(classe) = cible else {
                return Err(Echec::Erreur(self.erreur(
                    format!("un {} n'est pas une classe", nom_type_valeur(&cible)),
                    a.ligne,
                    a.colonne,
                )));
            };
            // Les arguments positionnels puis les nommés, dans cet ordre.
            let positionnels = self.arguments_positionnels(&a.arguments, &[], env)?;
            let mut nommes = Vec::with_capacity(a.nommes.len());
            for (nom, expr) in &a.nommes {
                nommes.push((nom.clone(), self.expr(expr, env)?));
            }
            return self.construire(&classe, positionnels, nommes, (a.ligne, a.colonne));
        }
        let (ligne, colonne) = (a.ligne, a.colonne);
        let fonction = self.expr(&a.cible, env)?;
        let arguments = self.arguments_positionnels(&a.arguments, &a.nommes, env)?;
        self.appeler_valeur_positionnee(&fonction, &arguments, (ligne, colonne))
    }

    /// Les arguments d'un appel : positionnels (avec `...liste` étalé) puis
    /// nommés, dans l'ordre du Python.
    fn arguments_positionnels(
        &self,
        arguments: &[Expr],
        nommes: &[(String, Expr)],
        env: &Rc<RefCell<Env>>,
    ) -> Result<Vec<Valeur>, Echec> {
        let mut valeurs: Vec<Valeur> = Vec::new();
        for argument in arguments {
            if let Expr::Etalement(etalement) = argument {
                let valeur = self.expr(&etalement.valeur, env)?;
                match valeur {
                    Valeur::Liste(liste) => valeurs.extend(liste.borrow().clone()),
                    autre => {
                        return Err(Echec::Erreur(self.erreur(
                            format!("impossible d'étaler un {}", nom_type_valeur(&autre)),
                            etalement.ligne,
                            etalement.colonne,
                        )))
                    }
                }
                continue;
            }
            valeurs.push(self.expr(argument, env)?);
        }
        for (_, expr) in nommes {
            valeurs.push(self.expr(expr, env)?);
        }
        Ok(valeurs)
    }

    /// `e_methode_native` : `liste.ajouter(x)` ≡ `ajouter(liste, x)`.
    fn e_methode_native(&self, a: &Appel, env: &Rc<RefCell<Env>>) -> Result<Valeur, Echec> {
        let Expr::Membre(membre) = &*a.cible else {
            return Err(Echec::Erreur(self.erreur(
                "appel de méthode native impossible".to_string(),
                a.ligne,
                a.colonne,
            )));
        };
        let mut arguments = vec![self.expr(&membre.objet, env)?];
        arguments.extend(self.arguments_positionnels(&a.arguments, &a.nommes, env)?);
        let nom = membre.nom.clone();
        let contexte = self.contexte();
        appeler_native(&nom, self, &contexte, &arguments)
            .map_err(|erreur| Echec::Erreur(self.enrichir(erreur, a)))
    }

    /// Le constructeur d'une classe : champs obligatoires, défauts (évalués à
    /// chaque construction), contrôle de type, puis méthode `valider`.
    fn construire(
        &self,
        classe: &Rc<ClasseNck>,
        positionnels: Vec<Valeur>,
        nommes: Vec<(String, Valeur)>,
        noeud: (usize, usize),
    ) -> Result<Valeur, Echec> {
        let (ligne, colonne) = noeud;
        let abstraites = classe.abstraites.clone();
        if !abstraites.is_empty() {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'{}' est abstraite (méthodes non implémentées : {})",
                    classe.nom,
                    abstraites.join(", ")
                ),
                ligne,
                colonne,
            )));
        }
        // `dict(zip(champs, args))` puis `update(nommes)` : les arguments
        // nommés priment sur les positionnels, qui priment sur les défauts.
        let (champs, types_champs, defauts, methodes) = {
            (
                classe.champs.clone(),
                classe.types_champs.clone(),
                classe.defauts.clone(),
                classe.methodes.clone(),
            )
        };
        let mut fournis: OrdMap = OrdMap::nouveau();
        for (indice, champ) in champs.iter().enumerate() {
            if let Some(valeur) = positionnels.get(indice) {
                fournis.mettre(Valeur::Texte(champ.clone()), valeur.clone());
            }
        }
        for (nom, valeur) in nommes {
            fournis.mettre(Valeur::Texte(nom), valeur);
        }
        let mut valeurs: OrdMap = OrdMap::nouveau();
        for champ in &champs {
            let type_champ = types_champs.get(champ).cloned().unwrap_or_else(|| texte().clone());
            let cle = Valeur::Texte(champ.clone());
            let valeur = if let Some(valeur) = fournis.obtenir(&cle).cloned() {
                valeur
            } else if let Some(defaut) = defauts.get(champ) {
                self.expr(&defaut.expr, &defaut.env.clone())?
            } else {
                return Err(Echec::Erreur(self.erreur(
                    format!("il manque le champ obligatoire '{champ}' pour créer un '{}'", classe.nom),
                    ligne,
                    colonne,
                )));
            };
            if !crate::types_nck::valeur_compatible(&valeur, &type_champ) {
                return Err(Echec::Erreur(self.erreur(
                    format!(
                        "champ '{champ}' de '{}': {type_champ} attendu, mais {} reçu ({})",
                        classe.nom,
                        nom_type_valeur(&valeur),
                        vers_texte(&valeur, self)?
                    ),
                    ligne,
                    colonne,
                )));
            }
            valeurs.mettre(Valeur::Texte(champ.clone()), valeur);
        }
        let objet = Rc::new(ObjetNck {
            classe: classe.clone(),
            champs: Rc::new(RefCell::new(valeurs)),
        });
        if let Some(valider) = methodes.get("valider") {
            self.appeler_fonction_nck(valider, &[Valeur::Objet(objet.clone())])?;
        }
        Ok(Valeur::Objet(objet))
    }
}


// ============================================================ opérateurs

/// Un nombre au sens de `est_nombre` de Python : entier ou réel, **booleen
/// exclu**.
fn est_nombre(valeur: &Valeur) -> bool {
    matches!(valeur, Valeur::Entier(_) | Valeur::Reel(_))
}

/// La plus grande valeur finie d'un `f64` (`sys.float_info.max`) : au-delà,
/// Python lève `OverflowError`.
const MAX_FLOTTANT: f64 = 1.7976931348623157e308;

impl Interpreteur {
    /// `e_Binaire` : `??` (coalescence) et `..` (plage) d'abord, puis les
    /// opérateurs des classes, puis l'arithmétique générique.
    fn operateur_binaire(
        &self,
        op: &str,
        noeud: (usize, usize),
        gauche: Valeur,
        droite: Valeur,
        type_gauche: Option<Type>,
        type_droite: Option<Type>,
    ) -> Result<Valeur, Echec> {
        let (ligne, colonne) = noeud;
        if op == "??" {
            return Ok(if matches!(gauche, Valeur::Nul) { droite } else { gauche });
        }
        if op == ".." {
            return self.plage(gauche, droite, ligne, colonne);
        }
        // Types **statiques** : une classe d'un côté suffit à déclencher la voie
        // objet (`operateur_objet`), y compris sans valeur d'objet.
        let classe_statique = [type_gauche.as_ref(), type_droite.as_ref()]
            .iter()
            .any(|t| matches!(t, Some(t) if t.est_classe()));
        if classe_statique {
            return self.operateur_classe(op, gauche, droite, (ligne, colonne));
        }
        self.operateur_generic(op, (ligne, colonne), gauche, droite)
    }

    /// `plage(a, b)` : `a..b` vaut la liste des entiers de `a` (inclus) à `b`
    /// (exclu).
    fn plage(
        &self,
        gauche: Valeur,
        droite: Valeur,
        ligne: usize,
        colonne: usize,
    ) -> Result<Valeur, Echec> {
        let entier = |valeur: &Valeur| -> Result<BigInt, Echec> {
            match valeur {
                Valeur::Entier(n) => Ok(n.clone()),
                _ => Err(Echec::Erreur(self.erreur(
                    format!(
                        "'..' attend deux entiers, mais reçoit un {} et un {}",
                        nom_type_valeur(&gauche),
                        nom_type_valeur(&droite)
                    ),
                    ligne,
                    colonne,
                ))),
            }
        };
        let borne_basse = entier(&gauche)?;
        let borne_haute = entier(&droite)?;
        let un = BigInt::de_i64(1);
        let mut elements = Vec::new();
        let mut courant = borne_basse;
        while courant.compare(&borne_haute) == std::cmp::Ordering::Less {
            elements.push(Valeur::Entier(courant.clone()));
            courant = courant.additioner(&un);
        }
        Ok(Valeur::Liste(Rc::new(RefCell::new(elements))))
    }

    /// `operateur_binaire(op, noeud, tg, td)` du Python : **voix générique**,
    /// utilisée aussi bien par `e_Binaire` (quand aucun opérande n'est une
    /// classe) que par les affectations composées (`+=`…), qui n'invoquent
    /// jamais la méthode de classe.
    #[allow(clippy::unused_self)]
    fn operateur_generic(
        &self,
        op: &str,
        noeud: (usize, usize),
        gauche: Valeur,
        droite: Valeur,
    ) -> Result<Valeur, Echec> {
        let (ligne, colonne) = noeud;
        if op == "+" {
            return self.plus(gauche, droite, ligne, colonne);
        }
        if op == "*" {
            return self.fois(gauche, droite, ligne, colonne);
        }
        if op == "-" {
            return match (est_nombre(&gauche), est_nombre(&droite)) {
                (true, true) => Ok(self.moins_nombres(&gauche, &droite)),
                _ => Err(Echec::Erreur(self.erreur(
                    format!(
                        "'-' attend deux nombres, mais reçoit un {} et un {}",
                        nom_type_valeur(&gauche),
                        nom_type_valeur(&droite)
                    ),
                    ligne,
                    colonne,
                ))),
            };
        }
        if op == "/" {
            return self.divise(gauche, droite, ligne, colonne);
        }
        if op == "%" {
            return self.modulo(gauche, droite, ligne, colonne);
        }
        if matches!(op, "<" | ">" | "<=" | ">=") {
            return self.comparer_valeurs(op, &gauche, &droite, ligne, colonne);
        }
        if op == "==" {
            return Ok(Valeur::Booleen(egal_nck(&gauche, &droite, self)?));
        }
        if op == "!=" {
            return Ok(Valeur::Booleen(!egal_nck(&gauche, &droite, self)?));
        }
        Err(Echec::Erreur(self.erreur(format!("opérateur inconnu '{op}'"), ligne, colonne)))
    }

    /// `operateur_objet(op, b)` : la méthode de classe porte l'opération.
    fn operateur_classe(
        &self,
        op: &str,
        gauche: Valeur,
        droite: Valeur,
        noeud: (usize, usize),
    ) -> Result<Valeur, Echec> {
        let (ligne, colonne) = noeud;
        let methode = |moi: &Interpreteur, objet: &Rc<ObjetNck>, nom: &str| -> Result<(), Echec> {
            if objet.classe.methodes.contains_key(nom) {
                Ok(())
            } else {
                Err(Echec::Erreur(moi.erreur(
                    format!(
                        "'{op}' n'est pas défini pour un {} : ajoutez une méthode '{nom}' à la classe",
                        nom_type_valeur(&Valeur::Objet(objet.clone()))
                    ),
                    ligne,
                    colonne,
                )))
            }
        };
        if op == "==" {
            return Ok(Valeur::Booleen(egal_nck(&gauche, &droite, self)?));
        }
        if op == "!=" {
            return Ok(Valeur::Booleen(!egal_nck(&gauche, &droite, self)?));
        }
        if op == "<" || op == ">" || op == "<=" || op == ">=" {
            // Python : `a < b` → `a.inferieur(b)` ; `a > b` → `b.inferieur(a)` —
            // c'est donc l'objet de **gauche** qui porte `<`/`<=` et celui de
            // **droite** qui porte `>`/`>=`.
            let sens_inverse = op == ">" || op == ">=";
            let (objet, autre) = if sens_inverse {
                match &droite {
                    Valeur::Objet(o) => (o.clone(), gauche.clone()),
                    _ => {
                        return Err(Echec::Erreur(self.erreur(
                            format!(
                                "'{op}' n'est pas défini pour un {} : ajoutez une méthode 'inferieur' à la classe",
                                nom_type_valeur(&droite)
                            ),
                            ligne,
                            colonne,
                        )))
                    }
                }
            } else {
                match &gauche {
                    Valeur::Objet(o) => (o.clone(), droite.clone()),
                    _ => {
                        return Err(Echec::Erreur(self.erreur(
                            format!(
                                "'{op}' n'est pas défini pour un {} : ajoutez une méthode 'inferieur' à la classe",
                                nom_type_valeur(&gauche)
                            ),
                            ligne,
                            colonne,
                        )))
                    }
                }
            };
            methode(self, &objet, "inferieur")?;
            let resultat = self.appeler_methode(&objet, "inferieur", &[autre.clone()])?;
            let verite = resultat.est_vraie();
            if op == "<=" || op == ">=" {
                let egal = egal_nck(&gauche, &droite, self)?;
                return Ok(Valeur::Booleen(verite || egal));
            }
            return Ok(Valeur::Booleen(verite));
        }
        let nom = OPERATEURS_CLASSE
            .iter()
            .find(|(symbole, _)| *symbole == op)
            .map(|(_, nom)| *nom);
        let Some(nom) = nom else {
            return Err(Echec::Erreur(self.erreur(format!("opérateur inconnu '{op}'"), ligne, colonne)));
        };
        match &gauche {
            Valeur::Objet(objet) => {
                methode(self, objet, nom)?;
                self.appeler_methode(objet, nom, &[droite.clone()])
            }
            _ => {
                // Python : l'opérande **gauche** n'est pas un objet → l'opération
                // générique s'applique, donc l'arithmétique usuelle.
                Err(Echec::Erreur(self.erreur(
                    format!(
                        "impossible d'appliquer '{op}' à un {} et un {}",
                        nom_type_valeur(&gauche),
                        nom_type_valeur(&droite)
                    ),
                    ligne,
                    colonne,
                )))
            }
        }
    }

    /// `plus(a, b)` : nombres, textes, listes (booleen exclu des nombres).
    fn plus(&self, gauche: Valeur, droite: Valeur, ligne: usize, colonne: usize) -> Result<Valeur, Echec> {
        if est_nombre(&gauche) && est_nombre(&droite) {
            return Ok(additionner_nombres(&gauche, &droite));
        }
        match (&gauche, &droite) {
            (Valeur::Texte(a), Valeur::Texte(b)) => Ok(Valeur::Texte(format!("{a}{b}"))),
            (Valeur::Liste(a), Valeur::Liste(b)) => {
                let mut elements = a.borrow().clone();
                elements.extend(b.borrow().clone());
                Ok(Valeur::Liste(Rc::new(RefCell::new(elements))))
            }
            _ => Err(Echec::Erreur(self.erreur(
                format!(
                    "impossible d'additionner un {} et un {}",
                    nom_type_valeur(&gauche),
                    nom_type_valeur(&droite)
                ),
                ligne,
                colonne,
            ))),
        }
    }

    /// `fois(a, b)` : nombres, puis `texte * entier` et `liste * entier` (dans
    /// les deux sens — Python autorise `2 * "ab"`).
    fn fois(&self, gauche: Valeur, droite: Valeur, ligne: usize, colonne: usize) -> Result<Valeur, Echec> {
        if est_nombre(&gauche) && est_nombre(&droite) {
            return Ok(multiplier_nombres(&gauche, &droite));
        }
        let message = || {
            Echec::Erreur(self.erreur(
                format!(
                    "impossible de multiplier un {} et un {}",
                    nom_type_valeur(&gauche),
                    nom_type_valeur(&droite)
                ),
                ligne,
                colonne,
            ))
        };
        for (repetable, multiplicateur) in [(&gauche, &droite), (&droite, &gauche)] {
            let Valeur::Entier(n) = multiplicateur else {
                continue;
            };
            let nombre = if n.signe() <= 0 {
                0
            } else {
                n.vers_texte().parse::<usize>().unwrap_or(0)
            };
            match repetable {
                Valeur::Texte(t) => return Ok(Valeur::Texte(t.repeat(nombre))),
                Valeur::Liste(l) => {
                    let mut elements = Vec::with_capacity(l.borrow().len() * nombre);
                    for _ in 0..nombre {
                        elements.extend(l.borrow().clone());
                    }
                    return Ok(Valeur::Liste(Rc::new(RefCell::new(elements))));
                }
                _ => continue,
            }
        }
        Err(message())
    }

    /// `moins(a, b)`.
    fn moins_nombres(&self, gauche: &Valeur, droite: &Valeur) -> Valeur {
        match (gauche, droite) {
            (Valeur::Entier(a), Valeur::Entier(b)) => Valeur::Entier(a.soustraire(b)),
            (Valeur::Entier(a), Valeur::Reel(b)) => Valeur::Reel(reel_de(a) - *b),
            (Valeur::Reel(a), Valeur::Entier(b)) => Valeur::Reel(*a - reel_de(b)),
            (Valeur::Reel(a), Valeur::Reel(b)) => Valeur::Reel(*a - *b),
            _ => Valeur::Nul,
        }
    }

    /// `div(a, b)` : **division réelle** (Python 3), donc `7 / 2` vaut `3.5`.
    /// Un entier trop grand pour un flottant lève `OverflowError` côté Python :
    /// message dédié ici.
    fn divise(&self, gauche: Valeur, droite: Valeur, ligne: usize, colonne: usize) -> Result<Valeur, Echec> {
        if !(est_nombre(&gauche) && est_nombre(&droite)) {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'/' attend deux nombres, mais reçoit un {} et un {}",
                    nom_type_valeur(&gauche),
                    nom_type_valeur(&droite)
                ),
                ligne,
                colonne,
            )));
        }
        let (a, b) = match (&gauche, &droite) {
            (Valeur::Entier(a), Valeur::Entier(b)) => (reel_de(a), reel_de(b)),
            (Valeur::Entier(a), Valeur::Reel(b)) => (reel_de(a), *b),
            (Valeur::Reel(a), Valeur::Entier(b)) => (*a, reel_de(b)),
            (Valeur::Reel(a), Valeur::Reel(b)) => (*a, *b),
            _ => unreachable!("est_nombre vérifié"),
        };
        if b == 0.0 {
            return Err(Echec::Erreur(self.erreur("division par zéro".to_string(), ligne, colonne)));
        }
        let resultat = a / b;
        if resultat.is_infinite() {
            return Err(Echec::Erreur(self.erreur(
                "integer division result too large for a float".to_string(),
                ligne,
                colonne,
            )));
        }
        Ok(Valeur::Reel(resultat))
    }

    /// `mod(a, b)` : le **signe du diviseur** (modulo Python), y compris pour
    /// les flottants.
    fn modulo(&self, gauche: Valeur, droite: Valeur, ligne: usize, colonne: usize) -> Result<Valeur, Echec> {
        if !(est_nombre(&gauche) && est_nombre(&droite)) {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'%' attend deux nombres, mais reçoit un {} et un {}",
                    nom_type_valeur(&gauche),
                    nom_type_valeur(&droite)
                ),
                ligne,
                colonne,
            )));
        }
        match (&gauche, &droite) {
            (Valeur::Entier(a), Valeur::Entier(b)) => {
                if b.est_nul() {
                    return Err(Echec::Erreur(self.erreur("modulo par zéro".to_string(), ligne, colonne)));
                }
                Ok(Valeur::Entier(a.modulo(b)))
            }
            (a, b) => {
                let x = match a {
                    Valeur::Entier(n) => reel_de(n),
                    Valeur::Reel(x) => *x,
                    _ => unreachable!("est_nombre vérifié"),
                };
                let y = match b {
                    Valeur::Entier(n) => reel_de(n),
                    Valeur::Reel(y) => *y,
                    _ => unreachable!("est_nombre vérifié"),
                };
                if y == 0.0 {
                    return Err(Echec::Erreur(self.erreur("modulo par zéro".to_string(), ligne, colonne)));
                }
                Ok(Valeur::Reel(modulo_flottant(x, y)))
            }
        }
    }

    /// Comparaisons : nombres et textes, puis les énumérations (par indice).
    fn comparer_valeurs(
        &self,
        op: &str,
        gauche: &Valeur,
        droite: &Valeur,
        ligne: usize,
        colonne: usize,
    ) -> Result<Valeur, Echec> {
        let ordre = if (est_nombre(gauche) && est_nombre(droite))
            || (matches!(gauche, Valeur::Texte(_)) && matches!(droite, Valeur::Texte(_)))
        {
            crate::natifs::comparer(gauche, droite, self).map_err(Echec::Erreur)
        } else if let (Valeur::ValeurEnum(a), Valeur::ValeurEnum(b)) = (gauche, droite) {
            if a.nom_enum == b.nom_enum {
                Ok(if a.indice < b.indice {
                    std::cmp::Ordering::Less
                } else if a.indice > b.indice {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                })
            } else {
                Err(Echec::Erreur(self.erreur(
                    format!(
                        "'{op}' ne peut pas comparer un {} et un {}",
                        nom_type_valeur(gauche),
                        nom_type_valeur(droite)
                    ),
                    ligne,
                    colonne,
                )))
            }
        } else {
            Err(Echec::Erreur(self.erreur(
                format!(
                    "'{op}' ne peut pas comparer un {} et un {}",
                    nom_type_valeur(gauche),
                    nom_type_valeur(droite)
                ),
                ligne,
                colonne,
            )))
        }?;
        let verite = match op {
            "<" => ordre == std::cmp::Ordering::Less,
            ">" => ordre == std::cmp::Ordering::Greater,
            "<=" => ordre != std::cmp::Ordering::Greater,
            _ => ordre != std::cmp::Ordering::Less,
        };
        Ok(Valeur::Booleen(verite))
    }
}

/// `a + b` de Python, sur des nombres NCK (booleen exclu).
fn additionner_nombres(gauche: &Valeur, droite: &Valeur) -> Valeur {
    match (gauche, droite) {
        (Valeur::Entier(a), Valeur::Entier(b)) => Valeur::Entier(a.additioner(b)),
        (Valeur::Entier(a), Valeur::Reel(b)) => Valeur::Reel(reel_de(a) + *b),
        (Valeur::Reel(a), Valeur::Entier(b)) => Valeur::Reel(*a + reel_de(b)),
        (Valeur::Reel(a), Valeur::Reel(b)) => Valeur::Reel(*a + *b),
        _ => Valeur::Nul,
    }
}

/// `a * b` de Python, sur des nombres NCK.
fn multiplier_nombres(gauche: &Valeur, droite: &Valeur) -> Valeur {
    match (gauche, droite) {
        (Valeur::Entier(a), Valeur::Entier(b)) => Valeur::Entier(a.multiplier(b)),
        (Valeur::Entier(a), Valeur::Reel(b)) => Valeur::Reel(reel_de(a) * *b),
        (Valeur::Reel(a), Valeur::Entier(b)) => Valeur::Reel(*a * reel_de(b)),
        (Valeur::Reel(a), Valeur::Reel(b)) => Valeur::Reel(*a * *b),
        _ => Valeur::Nul,
    }
}

/// `float(n)` d'un entier NCK (l'entier est illimité : le texte fait foi).
fn reel_de(n: &BigInt) -> f64 {
    n.vers_texte().parse::<f64>().unwrap_or(f64::INFINITY)
}

/// `x % y` de Python sur deux flottants (signe du diviseur).
fn modulo_flottant(x: f64, y: f64) -> f64 {
    let reste = x % y;
    if reste != 0.0 && (reste < 0.0) != (y < 0.0) {
        reste + y
    } else {
        reste
    }
}

/// Le maximum flottant, réexporté pour les tests de débordement.
pub const PLAFOND_FLOTTANT: f64 = MAX_FLOTTANT;

// ================================================================ appels

impl Interpreteur {
    /// `_appeler_valeur(f, valeurs, noeud, nom)` : contrôle d'arité **externe**
    /// (`f.arite` / `f.arite_min`), puis appel — c'est la voie des appels
    /// écrits dans le code (`f(x)`), y compris via une variable de type
    /// `fonction`.
    fn appeler_valeur_positionnee(
        &self,
        fonction: &Valeur,
        arguments: &[Valeur],
        noeud: (usize, usize),
    ) -> Result<Valeur, Echec> {
        let Valeur::Fonction(fonction) = fonction else {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'inconnu' n'est pas une fonction (c'est un {})",
                    nom_type_valeur(fonction)
                ),
                noeud.0,
                noeud.1,
            )));
        };
        if fonction.arite >= 0
            && !(fonction.arite_min <= arguments.len() as i32 && arguments.len() as i32 <= fonction.arite)
        {
            let attendu = if fonction.arite_min == fonction.arite {
                format!("{}", fonction.arite)
            } else {
                format!("entre {} et {}", fonction.arite_min, fonction.arite)
            };
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'{}' attend {attendu} argument(s), mais {} fourni(s)",
                    fonction.nom,
                    arguments.len()
                ),
                noeud.0,
                noeud.1,
            )));
        }
        self.appeler_fonction_nck(fonction, arguments)
    }

    /// `_appeler(fonction, …args)` du trait : appel direct, sans contrôle
    /// externe (la fermeture vérifie elle-même son arité).
    fn appeler_direct(&self, fonction: &Valeur, arguments: &[Valeur]) -> Result<Valeur, Echec> {
        let Valeur::Fonction(fonction) = fonction else {
            return Err(Echec::Erreur(self.erreur(
                format!("un {} n'est pas appelable", nom_type_valeur(fonction)),
                0,
                0,
            )));
        };
        self.appeler_fonction_nck(fonction, arguments)
    }

    /// Variantes de [`Interpreteur::appeler_valeur_positionnee`] pour les
    /// décorateurs, où le Python nomme l'argument (« décorateur »).
    fn appeler_decorateur(
        &self,
        fonction: &Valeur,
        arguments: &[Valeur],
        noeud: (usize, usize),
    ) -> Result<Valeur, Echec> {
        let Valeur::Fonction(_) = fonction else {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'décorateur' n'est pas une fonction (c'est un {})",
                    nom_type_valeur(fonction)
                ),
                noeud.0,
                noeud.1,
            )));
        };
        self.appeler_direct(fonction, arguments)
    }

    /// `FonctionNck.appeler(*args)` : dispatch sur le [`Corps`].
    fn appeler_fonction_nck(&self, fonction: &Rc<FonctionNck>, arguments: &[Valeur]) -> Result<Valeur, Echec> {
        match &fonction.corps {
            Corps::Native(nom) => {
                let contexte = self.contexte();
                appeler_native(nom, self, &contexte, arguments).map_err(Echec::Erreur)
            }
            Corps::User(utilisateur) => self.appeler_utilisateur(utilisateur, arguments),
            Corps::Anonyme(_) | Corps::Decl(_) | Corps::Vide => Err(Echec::Erreur(self.erreur(
                format!("la fonction '{}' n'a pas de corps", fonction.nom),
                0,
                0,
            ))),
            Corps::Liee { objet, nom } => self.appeler_methode(objet, nom, arguments),
            Corps::Heritee { methode, objet } => {
                let mut avec_soi = Vec::with_capacity(arguments.len() + 1);
                avec_soi.push(Valeur::Objet(objet.clone()));
                avec_soi.extend_from_slice(arguments);
                self.appeler_fonction_nck(methode, &avec_soi)
            }
        }
    }

    /// Méthode d'un objet : la méthode est liée à `soi`, et `parent` au parent
    /// de sa classe (Python : `fabrique_fonction(..., methode=True)`).
    fn appeler_methode(
        &self,
        objet: &Rc<ObjetNck>,
        methode: &str,
        arguments: &[Valeur],
    ) -> Result<Valeur, Echec> {
        let fonction = {
            let trouvee = objet.classe.methodes.get(methode).cloned();
            match trouvee {
                Some(fonction) => fonction,
                None => {
                    return Err(Echec::Erreur(self.erreur(
                        erreur_methode_absente(&objet.classe.nom, methode),
                        0,
                        0,
                    )))
                }
            }
        };
        let mut avec_soi = Vec::with_capacity(arguments.len() + 1);
        avec_soi.push(Valeur::Objet(objet.clone()));
        avec_soi.extend_from_slice(arguments);
        self.appeler_fonction_nck(&fonction, &avec_soi)
    }

    /// L'appel d'une fonction utilisateur : nouvelle portée, liaisons des
    /// paramètres (défauts évalués dans la portée de définition), `parent`,
    /// plafond de récursion, puis le corps.
    fn appeler_utilisateur(
        &self,
        utilisateur: &Rc<FonctionUser>,
        arguments: &[Valeur],
    ) -> Result<Valeur, Echec> {
        let decl = utilisateur.decl.clone();
        let (ligne, colonne) = (decl.ligne, decl.colonne);
        let methode = utilisateur.methode;
        let noms = utilisateur.noms.clone();
        let n_fixes = utilisateur.n_fixes;
        let minimum = utilisateur.minimum;
        let nombre_attendu = noms.len().saturating_sub(usize::from(methode));
        let fournies = arguments.len().saturating_sub(usize::from(methode));

        if utilisateur.variadique {
            if arguments.len() < minimum {
                return Err(Echec::Erreur(self.erreur(
                    format!(
                        "'{}' attend au moins {} argument(s), mais {} fourni(s)",
                        decl.nom,
                        minimum.saturating_sub(usize::from(methode)),
                        fournies
                    ),
                    ligne,
                    colonne,
                )));
            }
        } else if arguments.len() > noms.len() {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "'{}' attend au plus {} argument(s), mais {} fourni(s)",
                    decl.nom, nombre_attendu, fournies
                ),
                ligne,
                colonne,
            )));
        } else if arguments.len() < n_fixes {
            if arguments.len() < minimum {
                return Err(Echec::Erreur(self.erreur(
                    format!(
                        "'{}' attend au moins {} argument(s), mais {} fourni(s)",
                        decl.nom,
                        minimum.saturating_sub(usize::from(methode)),
                        fournies
                    ),
                    ligne,
                    colonne,
                )));
            }
        }

        let env = Env::enfant(&utilisateur.env_def);
        // Liaisons positionnelles.
        for (indice, nom) in noms.iter().enumerate() {
            let valeur = arguments.get(indice).cloned().unwrap_or(Valeur::Nul);
            Env::declarer(&env, nom, valeur);
        }
        if utilisateur.variadique {
            let surplus: Vec<Valeur> = arguments
                .get(n_fixes..)
                .map(<[Valeur]>::to_vec)
                .unwrap_or_default();
            if let Some(dernier) = noms.last() {
                Env::declarer(&env, dernier, Valeur::Liste(Rc::new(RefCell::new(surplus))));
            }
        } else if arguments.len() < n_fixes {
            // Valeurs par défaut (Python : `defauts[len(args) - minimum:]`) :
            // les paramètres **sans** argument sont les derniers de la liste des
            // défauts.
            let depart = arguments.len().saturating_sub(minimum);
            for (indice, (nom, expr)) in utilisateur.defauts.iter().enumerate() {
                if indice >= depart {
                    let valeur = self.expr(expr, &utilisateur.env_def)?;
                    Env::declarer(&env, nom, valeur);
                }
            }
        }
        if methode {
            if let Some(parent) = &utilisateur.classe_parent {
                if let Some(Valeur::Objet(objet)) = arguments.first() {
                    Env::declarer(
                        &env,
                        "parent",
                        Valeur::Parent(Rc::new(ParentNck {
                            objet: objet.clone(),
                            classe: parent.clone(),
                        })),
                    );
                }
            }
        }

        // Plafond de récursion (Python : `profondeur[0]`, compteur partagé).
        if self.profondeur.get() >= self.limite_recursion {
            return Err(Echec::Erreur(self.erreur(
                format!(
                    "récursion trop profonde dans '{}' (plus de {} appels imbriqués)",
                    decl.nom, self.limite_recursion
                ),
                ligne,
                colonne,
            )));
        }
        self.profondeur.set(self.profondeur.get() + 1);
        let corps = decl.corps.clone();
        let resultat = match corps {
            Some(bloc) => match self.executer_bloc(&bloc.instructions, &env) {
                Ok(()) => Valeur::Nul,
                Err(Echec::Signal(Signal::Retour(valeur))) => valeur,
                Err(autre) => {
                    self.profondeur.set(self.profondeur.get() - 1);
                    return Err(autre);
                }
            },
            None => Valeur::Nul,
        };
        self.profondeur.set(self.profondeur.get() - 1);
        match resultat {
            Valeur::Nul if utilisateur.a_retour => Ok(Valeur::Nul),
            autre => Ok(autre),
        }
    }
}

