//! Chargement des modules : résolution des chemins, cache, paquets. —
//! **Paquet P5**, portage de `nck/modules.py`.
//!
//! Un [`ChargeurNck`] est partagé entre le **vérificateur** et l'**interpréteur**
//! d'un même programme (Python : le `Chargeur` passé au `Verificateur` et à
//! l'`Interpreteur`) : un module résolu une fois ne l'est plus.
//!
//! Trois familles de chemins, dans cet ordre (`Chargeur.resoudre`) :
//!
//! 1. les modules **intégrés** réservés — aujourd'hui `gui` (paquet P7), résolus
//!    avant les paquets portant le même nom ;
//! 2. les **paquets** (`crate::paquets::nom_valide`) : `nck_modules/<nom>` en remontant depuis
//!    le fichier qui importe, puis `~/.nck/paquets/<nom>` ;
//! 3. les **fichiers** `.nck`, relatifs au dossier de celui qui importe.
//!
//! La clé du cache est le **chemin absolu normalisé** (lexicalement, comme
//! `Path.resolve()` non strict du Python).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use crate::erreurs::ErreurNck;
use crate::verificateur::{ModuleCharge, ResolveurModules};

// ================================================ résolveur de modules (P3)

/// Le `Chargeur` de modules.py : cache des modules résolus, clé = chemin absolu.
pub struct ChargeurNck {
    modules: RefCell<HashMap<String, ModuleCharge>>,
}

impl ChargeurNck {
    pub fn nouveau() -> ChargeurNck {
        ChargeurNck {
            modules: RefCell::new(HashMap::new()),
        }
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
            let absolu = absolutiser(depuis_fichier);
            std::path::Path::new(&absolu)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_default()
        };

        if crate::paquets::nom_valide(chemin) {
            let mut candidats: Vec<std::path::PathBuf> = Vec::new();
            let mut courant = Some(base.clone());
            while let Some(d) = courant {
                candidats.push(d.join("nck_modules").join(chemin));
                courant = d.parent().map(|p| p.to_path_buf());
            }
            if let Some(accueil) = dossier_accueil() {
                candidats.push(accueil.join(".nck").join("paquets").join(chemin));
            }
            let dossier = candidats.iter().find(|d| d.exists());
            let Some(dossier) = dossier else {
                return Err(erreur(format!(
                    "paquet introuvable : \"{chemin}\" ; essayez `nck installer {chemin}`"
                )));
            };
            // `entree_paquet` valide le manifeste et vérifie que le point
            // d'entrée est bien **dans** le paquet : `ErreurPaquet` devient
            // l'`ErreurType` du Python, au nœud de l'`importer`.
            let cible = crate::paquets::entree_paquet(dossier).map_err(|exc| erreur(exc.message))?;
            let absolu = absolutiser(&cible.to_string_lossy());
            {
                let modules = self.modules.borrow();
                if let Some(m) = modules.get(&absolu) {
                    return Ok(m.clone());
                }
            }
            let source = std::fs::read_to_string(&cible).map_err(|exc| {
                erreur(format!(
                    "impossible de lire le module \"{chemin}\" : {exc}"
                ))
            })?;
            let mut module = ModuleCharge::nouveau(absolu.clone());
            // Le module porte le nom du paquet, tirets devenus soulignés :
            // `importer maths-plus` s'utilise `maths_plus.carre(3)`.
            module.nom = chemin.replace('-', "_");
            module.source = Some(source);
            self.modules.borrow_mut().insert(absolu, module.clone());
            return Ok(module);
        }

        if !chemin.ends_with(".nck") {
            return Err(erreur(format!(
                "un module doit être un fichier .nck ou un nom de paquet (reçu : \"{chemin}\")"
            )));
        }
        let cible = base.join(chemin);
        let absolu = absolutiser(&cible.to_string_lossy());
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


/// Chemin absolu, normalisé **lexicalement** (`Path.resolve()` non strict du
/// Python : les liens symboliques ne comptent pas dans le corpus).
pub fn absolutiser(chemin: &str) -> String {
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
pub fn dossier_accueil() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

