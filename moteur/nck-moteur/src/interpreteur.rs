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

use crate::natifs::Valeur;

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
