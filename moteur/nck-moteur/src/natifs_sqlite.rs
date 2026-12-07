//! Natives SQLite — paquet **base de données**.
//!
//! Cinq natives, volontairement minimales : ouvrir, fermer, exécuter, lire,
//! message d'erreur. Le module NCK `base-donnees` les enveloppe dans une API
//! objet (`BaseDonnees`) avec des helpers (`une_ligne`, `compter`…).
//!
//! ```text
//! base_ouvrir(chemin: texte) -> entier            // identifiant de connexion
//! base_fermer(identifiant: entier) -> rien
//! base_executer(identifiant: entier, sql: texte, parametres: liste = []) -> entier
//! base_lire(identifiant: entier, sql: texte, parametres: liste = []) -> liste<dico<texte, quelconque>>
//! base_derniere_erreur() -> texte                  // dernier message, pour le diagnostic
//! ```
//!
//! # Pourquoi `base_executer` rend un entier
//!
//! C'est le nombre de lignes modifiées (`sqlite3_changes`). Pour un `INSERT`
//! sans `RETURNING`, c'est `1`. Le module expose `dernier_identifiant()` pour
//! récupérer la clé auto-incrémentée.
//!
//! # Paramètres liés
//!
//! `parametres` est une liste de valeurs NCK (`texte`, `entier`, `reel`,
//! `nul`). Chacune est **liée** par `sqlite3_bind_*` : le SQL n'est jamais
//! concaténé avec des données, donc l'injection est impossible.

use std::cell::RefCell;

use crate::natifs::{Contexte, ExecutionNck, Valeur};
use crate::sqlite::{self, Cellule, Parametre};

/// Les natives ajoutées après le portage Python. Elles ne figurent pas dans
/// `natifs::NOMS_NATIFS` (table figée à 80), mais doivent toutes être
/// déclarées dans le vérificateur et le dispatch.
pub const NOMS_NATIFS_SQLITE: &[&str] = &[
    "base_ouvrir",
    "base_fermer",
    "base_executer",
    "base_lire",
    "base_derniere_erreur",
    "base_dernier_identifiant",
    "base_version",
];

thread_local! {
    /// Dernier message d'erreur, pour un diagnostic sans exception.
    static DERNIERE: RefCell<String> = const { RefCell::new(String::new()) };
}

fn noter(message: impl Into<String>) -> String {
    let message = message.into();
    DERNIERE.with(|d| *d.borrow_mut() = message.clone());
    message
}

fn identifiant(args: &[Valeur], index: usize) -> Result<i64, String> {
    match args.get(index) {
        Some(Valeur::Entier(n)) => n
            .vers_texte()
            .parse::<i64>()
            .map_err(|_| "identifiant de base invalide".to_string()),
        _ => Err("identifiant de base attendu (entier rendu par base_ouvrir)".to_string()),
    }
}

fn texte(args: &[Valeur], index: usize) -> String {
    match args.get(index) {
        Some(Valeur::Texte(t)) => t.clone(),
        _ => String::new(),
    }
}

/// Convertit une valeur NCK en paramètre lié.
fn parametre(valeur: &Valeur, ex: &dyn ExecutionNck) -> Result<Parametre, String> {
    Ok(match valeur {
        Valeur::Nul => Parametre::Nul,
        Valeur::Booleen(b) => Parametre::Entier(i64::from(*b)),
        Valeur::Entier(n) => match n.vers_texte().parse::<i64>() {
            Ok(x) => Parametre::Entier(x),
            // Au-delà de i64 : on passe par le texte, SQLite le relira en
            // REAL ou TEXT selon la colonne. Mieux vaut cela qu'une perte
            // silencieuse.
            Err(_) => Parametre::Texte(n.vers_texte()),
        },
        Valeur::Reel(x) => Parametre::Reel(*x),
        Valeur::Texte(t) => Parametre::Texte(t.clone()),
        // Une liste ou un dico en paramètre : sa représentation NCK, que
        // SQLite stocke en TEXT. Ce n'est pas typé, mais c'est explicite.
        autre => Parametre::Texte(
            crate::natifs::vers_texte(autre, ex).map_err(|e| e.message.clone())?,
        ),
    })
}

/// Liste de paramètres : `[]`, `nul` (aucun) ou une liste de valeurs.
fn parametres(
    args: &[Valeur],
    index: usize,
    ex: &dyn ExecutionNck,
) -> Result<Vec<Parametre>, String> {
    match args.get(index) {
        Some(Valeur::Liste(elements)) => {
            let elements = elements.borrow();
            let mut lies = Vec::with_capacity(elements.len());
            for element in elements.iter() {
                lies.push(parametre(element, ex)?);
            }
            Ok(lies)
        }
        _ => Ok(Vec::new()),
    }
}

fn cellule(valeur: Cellule) -> Valeur {
    match valeur {
        Cellule::Nul => Valeur::Nul,
        Cellule::Entier(n) => Valeur::entier(n),
        Cellule::Reel(x) => Valeur::Reel(x),
        Cellule::Texte(t) => Valeur::texte(t),
        // Un BLOB n'a pas de représentation NCK ; on rend sa taille plutôt
        // qu'une valeur trompeuse.
        Cellule::Blob(taille) => Valeur::texte(format!("<blob {taille} octets>")),
    }
}

// ---------------------------------------------------------------- ouvertures

pub fn base_ouvrir(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    let chemin = texte(args, 0);
    match sqlite::ouvrir(&chemin) {
        Ok(identifiant) => Ok(Valeur::entier(identifiant)),
        Err(message) => Err(ctx.erreur(noter(format!(
            "ouverture de « {chemin} » impossible : {message}"
        )))),
    }
}

pub fn base_fermer(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    let id = identifiant(args, 0).map_err(|m| ctx.erreur(noter(m)))?;
    sqlite::fermer(id).map_err(|m| ctx.erreur(noter(m)))?;
    Ok(Valeur::Nul)
}

pub fn base_executer(
    ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    let id = identifiant(args, 0).map_err(|m| ctx.erreur(noter(m)))?;
    let sql = texte(args, 1);
    let lies = parametres(args, 2, ex).map_err(|m| ctx.erreur(noter(m)))?;
    let resultat = sqlite::avec(id, |base| {
        if lies.is_empty() {
            base.executer(&sql)?;
            Ok(base.lignes_modifiees())
        } else {
            // `sqlite3_exec` n'accepte pas de paramètres liés : on passe par
            // une instruction préparée, et on consomme les éventuelles lignes
            // d'un `INSERT … RETURNING`.
            let (_, lignes) = base.interroger(&sql, &lies)?;
            let modifiees = base.lignes_modifiees();
            Ok(if lignes.is_empty() {
                modifiees
            } else if modifiees == 0 {
                // `INSERT … RETURNING` : `sqlite3_changes` vaut 0 une fois la
                // requête entièrement consommée, seule la cardinalité reste.
                lignes.len() as i64
            } else {
                modifiees
            })
        }
    });
    match resultat {
        Ok(modifiees) => Ok(Valeur::entier(modifiees)),
        Err(message) => Err(ctx.erreur(noter(message))),
    }
}

pub fn base_lire(
    ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    let id = identifiant(args, 0).map_err(|m| ctx.erreur(noter(m)))?;
    let sql = texte(args, 1);
    let lies = parametres(args, 2, ex).map_err(|m| ctx.erreur(noter(m)))?;
    let resultat = sqlite::avec(id, |base| base.interroger(&sql, &lies));
    match resultat {
        Ok((colonnes, lignes)) => {
            let mut resultat = Vec::with_capacity(lignes.len());
            for ligne in lignes {
                let mut entrees = Vec::with_capacity(colonnes.len());
                for (nom, valeur) in colonnes.iter().zip(ligne.into_iter()) {
                    entrees.push((Valeur::texte(nom.clone()), cellule(valeur)));
                }
                resultat.push(Valeur::dico(entrees));
            }
            Ok(Valeur::liste(resultat))
        }
        Err(message) => Err(ctx.erreur(noter(message))),
    }
}

pub fn base_derniere_erreur(
    _ex: &dyn ExecutionNck,
    _ctx: &Contexte,
    _args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    Ok(Valeur::texte(DERNIERE.with(|d| d.borrow().clone())))
}

/// Identifiant auto-incrémenté de la dernière insertion (diagnostic).
pub fn base_dernier_identifiant(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    let id = identifiant(args, 0).map_err(|m| ctx.erreur(noter(m)))?;
    match sqlite::avec(id, |base| Ok(base.dernier_identifiant())) {
        Ok(identifiant) => Ok(Valeur::entier(identifiant)),
        Err(message) => Err(ctx.erreur(noter(message))),
    }
}

/// Version de SQLite chargée (diagnostic, et sert de test de disponibilité).
pub fn base_version(
    _ex: &dyn ExecutionNck,
    ctx: &Contexte,
    _args: &[Valeur],
) -> Result<Valeur, crate::erreurs::ErreurNck> {
    match sqlite::bibliotheque() {
        Ok(bibliotheque) => Ok(Valeur::texte(bibliotheque.version())),
        Err(message) => Err(ctx.erreur(noter(format!(
            "SQLite indisponible : {message}"
        )))),
    }
}
