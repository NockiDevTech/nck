//! Serveur d'analyse pour les éditeurs (`nck serveur`) — **paquet P6**.
//!
//! Portage fidèle de `nck/serveur.py` : une requête JSON par ligne sur
//! l'entrée standard, une réponse JSON par ligne sur la sortie standard.
//!
//! ```text
//! -> {"id": 1, "methode": "analyser", "fichier": "...", "texte": "..."}
//! <- {"id": 1, "resultat": {"diagnostics": [...]}}
//! ```
//!
//! Méthodes : `analyser`, `completer`, `survoler`, `signature`, `definition`,
//! `fermer`. Positions en base 1 (le client VS Code convertit).
//!
//! ## Fidélités au Python
//!
//! - **Cache par fichier** ([`Cache`]) : une `Analyse` est réutilisée tant que
//!   le texte n'a pas changé. Une requête qui porte un `texte` met le cache à
//!   jour ; sans `texte`, on repart du dernier connu (`""` au premier appel).
//! - **Analyse tolérante en cours de frappe** : si l'analyse en cache porte une
//!   erreur et que la requête donne un curseur (`ligne`), on refait une
//!   `Analyse` avec `ligne_curseur` — c'est elle qui neutralise la ligne et
//!   récupère les symboles valides.
//! - **`fermer`** vide les deux tables (analyse et texte) du fichier.
//! - **Une erreur ne tue jamais le serveur** : la réponse porte
//!   `"erreur": "<Type>: <message>"` et `"trace"`, puis la boucle continue.
//!   Le type reproduit le nom Python : `ValueError` pour une méthode inconnue,
//!   `Erreur` pour une panne d'analyse.
//! - **JSON invalide = ligne ignorée** (pas de réponse), comme le `continue`
//!   du Python ; une ligne vide aussi.
//!
//! ## Écart documenté
//!
//! Le `trace` Python est la pile CPython (`traceback.format_exc()`). Ici c'est
//! une pile symbolique réduite (`Erreur: message`) — même rôle pour le
//! diagnostic, pas même texte. Le paquet `serveur` n'étant pas comparé au bit
//! près (seul le protocole l'est, par ``outils/parity_serveur.py` (supprimé en P8)`), cet écart
//! est sans effet sur les clients.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use crate::analyse::Analyse;
use crate::paquets::{analyser, ecrire_json_compact, Json};

/// Erreur d'exécution d'une requête : le `type` imite le nom Python.
pub struct ErreurRequete {
    pub type_: &'static str,
    pub message: String,
}

impl ErreurRequete {
    fn valeur(methode: Option<&Json>) -> ErreurRequete {
        let nom = match methode {
            Some(Json::Texte(t)) => t.clone(),
            Some(autre) => ecrire_json_compact(autre),
            None => "None".to_string(),
        };
        ErreurRequete {
            type_: "ValueError",
            message: format!("méthode inconnue : {nom}"),
        }
    }
}

/// Cache d'analyses, par fichier — l'état même du serveur.
#[derive(Default)]
pub struct Cache {
    analyses: BTreeMap<String, Analyse>,
    textes: BTreeMap<String, String>,
}

impl Cache {
    pub fn nouveau() -> Cache {
        Cache::default()
    }

    /// Tient le texte à jour et rend la source courante du fichier.
    fn source(&mut self, fichier: &str, texte: Option<&str>) -> String {
        if let Some(texte) = texte {
            self.textes.insert(fichier.to_string(), texte.to_string());
        }
        self.textes.get(fichier).cloned().unwrap_or_default()
    }

    /// `Serveur.analyse(fichier, texte, ligne_curseur)`.
    ///
    /// Rend l'analyse à utiliser : celle du cache quand elle est à jour et
    /// sans erreur, sinon une analyse fraîche (tolérante au curseur si une
    /// ligne est donnée). Le cache ne retient que l'analyse **complète** —
    /// l'analyse tolérante est jetée après la requête, comme en Python.
    pub fn pour_requete(
        &mut self,
        fichier: &str,
        texte: Option<&str>,
        ligne_curseur: Option<usize>,
    ) -> Analyse {
        let source = self.source(fichier, texte);
        let perimee = match self.analyses.get(fichier) {
            Some(a) => a.source != source,
            None => true,
        };
        if perimee {
            self.analyses
                .insert(fichier.to_string(), Analyse::nouveau(&source, fichier, None));
        }
        let completer_au_curseur = {
            let cachee = self.analyses.get(fichier).expect("analyse en cache");
            cachee.erreur.is_some() && ligne_curseur.is_some()
        };
        if completer_au_curseur {
            // En cours de frappe : une analyse tolérante centrée sur le
            // curseur donne de meilleurs symboles (P6 : `analyse.py`).
            return Analyse::nouveau(&source, fichier, ligne_curseur);
        }
        Analyse::nouveau(&source, fichier, None)
    }

    /// Diagnostics du fichier : la passe complète, sans analyse de curseur.
    pub fn diagnostics(&mut self, fichier: &str, texte: Option<&str>) -> Vec<Json> {
        self.pour_requete(fichier, texte, None).diagnostics()
    }

    /// `fermer` : oublie le fichier (analyse et texte).
    pub fn fermer(&mut self, fichier: &str) {
        self.analyses.remove(fichier);
        self.textes.remove(fichier);
    }
}

/// Le serveur : un cache par fichier, et le traitement des requêtes.
#[derive(Default)]
pub struct Serveur {
    pub cache: Cache,
}

impl Serveur {
    pub fn nouveau() -> Serveur {
        Serveur::default()
    }

    /// `Serveur.traiter(req)` — le `resultat` de la réponse.
    pub fn traiter(&mut self, req: &Json) -> Result<Json, ErreurRequete> {
        let methode = req.obtenir("methode");
        let fichier = match req.obtenir("fichier") {
            Some(Json::Texte(t)) => t.as_str(),
            // Python : `req.get("fichier", "<éditeur>")`, puis une clé de
            // dictionnaire — un non-texte y lèverait `TypeError` ; on retombe
            // sur le défaut, plus utile pour un client.
            _ => "<éditeur>",
        };
        let texte = match req.obtenir("texte") {
            Some(Json::Texte(t)) => Some(t.as_str()),
            _ => None,
        };
        let ligne = entier_ou_rien(req.obtenir("ligne"));
        let colonne = entier_ou_rien(req.obtenir("colonne")).unwrap_or(0);

        let nom = match methode {
            Some(Json::Texte(t)) => t.as_str(),
            Some(autre) => return Err(ErreurRequete::valeur(Some(autre))),
            None => return Err(ErreurRequete::valeur(None)),
        };
        let mut reponse: Vec<(String, Json)> = Vec::new();
        match nom {
            "analyser" => {
                let diagnostics = self.cache.diagnostics(fichier, texte);
                reponse.push(("diagnostics".to_string(), Json::Liste(diagnostics)));
            }
            "completer" => {
                let items = self
                    .cache
                    .pour_requete(fichier, texte, ligne)
                    .completions(ligne.unwrap_or(0), colonne);
                reponse.push(("items".to_string(), Json::Liste(items)));
            }
            "survoler" => {
                let survol = self
                    .cache
                    .pour_requete(fichier, texte, ligne)
                    .survol(ligne.unwrap_or(0), colonne)
                    .unwrap_or(Json::Nul);
                reponse.push(("survol".to_string(), survol));
            }
            "signature" => {
                let signature = self
                    .cache
                    .pour_requete(fichier, texte, ligne)
                    .signature(ligne.unwrap_or(0), colonne)
                    .unwrap_or(Json::Nul);
                reponse.push(("signature".to_string(), signature));
            }
            "definition" => {
                let definition = self
                    .cache
                    .pour_requete(fichier, texte, ligne)
                    .definition(ligne.unwrap_or(0), colonne)
                    .unwrap_or(Json::Nul);
                reponse.push(("definition".to_string(), definition));
            }
            "fermer" => self.cache.fermer(fichier),
            autre => {
                return Err(ErreurRequete {
                    type_: "ValueError",
                    message: format!("méthode inconnue : {autre}"),
                })
            }
        }
        Ok(Json::Objet(reponse))
    }

    /// Une ligne de requête → une ligne de réponse (`None` = ligne ignorée).
    ///
    /// Le JSON invalide est ignoré, comme le `except JSONDecodeError:
    /// continue` du Python.
    pub fn ligne(&mut self, ligne: &str) -> Option<String> {
        let brut = ligne.trim();
        if brut.is_empty() {
            return None;
        }
        let req = analyser(brut).ok()?;
        if !matches!(req, Json::Objet(_)) {
            // `req.get(...)` sur un non-objet lèverait en Python ; la boucle
            // l'attrape et répond une erreur. On fait de même.
            let reponse = Json::Objet(vec![
                ("id".to_string(), Json::Nul),
                (
                    "erreur".to_string(),
                    Json::Texte("AttributeError: la requête doit être un objet JSON".to_string()),
                ),
                (
                    "trace".to_string(),
                    Json::Texte("AttributeError: la requête doit être un objet JSON".to_string()),
                ),
            ]);
            return Some(ecrire_json_compact(&reponse));
        }
        let id = req.obtenir("id").cloned().unwrap_or(Json::Nul);
        let mut reponse: Vec<(String, Json)> = vec![("id".to_string(), id)];
        match self.traiter(&req) {
            Ok(resultat) => reponse.push(("resultat".to_string(), resultat)),
            Err(erreur) => {
                let texte = format!("{}: {}", erreur.type_, erreur.message);
                reponse.push(("erreur".to_string(), Json::Texte(texte.clone())));
                reponse.push(("trace".to_string(), Json::Texte(texte)));
            }
        }
        Some(ecrire_json_compact(&Json::Objet(reponse)))
    }

    /// `Serveur.boucle` : lit les lignes, répond, ne meurt jamais.
    pub fn boucle(&mut self, entree: &mut dyn BufRead, sortie: &mut dyn Write) {
        for ligne in entree.lines() {
            let Ok(ligne) = ligne else { break };
            if let Some(reponse) = self.ligne(&ligne) {
                let _ = writeln!(sortie, "{reponse}");
                let _ = sortie.flush();
            }
        }
    }
}

/// `req.get("ligne")` en Python : entier, réel entier, ou `None`.
fn entier_ou_rien(valeur: Option<&Json>) -> Option<usize> {
    match valeur {
        Some(Json::Entier(n)) if *n >= 0 => Some(*n as usize),
        Some(Json::Reel(x)) if *x >= 0.0 && x.fract() == 0.0 => Some(*x as usize),
        _ => None,
    }
}

/// `serveur.main()` : la boucle sur l'entrée/sortie standard. Rend 0.
pub fn main() -> i32 {
    let entree = std::io::stdin();
    let sortie = std::io::stdout();
    let mut serveur = Serveur::nouveau();
    serveur.boucle(&mut entree.lock(), &mut sortie.lock());
    0
}

#[cfg(test)]
mod tests_serveur {
    use super::*;

    /// Le serveur répond une ligne JSON par requête, ignore le bruit, et son
    /// cache suit les changements de texte — c'est le contrat du protocole.
    #[test]
    fn protocole_et_cache() {
        let mut serveur = Serveur::nouveau();
        let source = "variable x: entier = 1\nvariable y: entier = 2";

        // 1. analyse : aucun diagnostic.
        let reponse = serveur
            .ligne(&format!(
                r#"{{"id":1,"methode":"analyser","fichier":"t.nck","texte":{}}}"#,
                ecrire_json_compact(&Json::Texte(source.to_string()))
            ))
            .expect("une réponse");
        let valeur = analyser(&reponse).expect("JSON valide");
        assert_eq!(valeur.obtenir("id"), Some(&Json::Entier(1)));
        let diagnostics = valeur
            .obtenir("resultat")
            .and_then(|r| r.obtenir("diagnostics"))
            .expect("diagnostics");
        assert_eq!(diagnostics, &Json::Liste(Vec::new()));

        // 2. complétion sur la variable déclarée.
        let reponse = serveur
            .ligne(r#"{"id":2,"methode":"completer","fichier":"t.nck","ligne":1,"colonne":1}"#)
            .expect("une réponse");
        let valeur = analyser(&reponse).expect("JSON valide");
        let items = valeur
            .obtenir("resultat")
            .and_then(|r| r.obtenir("items"))
            .expect("items");
        let Json::Liste(items) = items else {
            panic!("une liste d'items");
        };
        let noms: Vec<String> = items
            .iter()
            .filter_map(|i| match i.obtenir("nom") {
                Some(Json::Texte(t)) => Some(t.clone()),
                _ => None,
            })
            .collect();
        assert!(noms.contains(&"x".to_string()), "x proposé : {noms:?}");
        // `y` est déclaré **après** le curseur : il n'est pas encore visible.
        assert!(!noms.contains(&"y".to_string()), "y pas encore visible");

        // 3. Le bruit ne produit pas de réponse.
        assert_eq!(serveur.ligne(""), None);
        assert_eq!(serveur.ligne("   "), None);
        assert_eq!(serveur.ligne("{pas du json"), None);

        // 4. Méthode inconnue : `ValueError`, jamais de panique.
        let reponse = serveur
            .ligne(r#"{"id":9,"methode":"zzz"}"#)
            .expect("une réponse d'erreur");
        let valeur = analyser(&reponse).expect("JSON valide");
        assert_eq!(
            valeur.obtenir("erreur"),
            Some(&Json::Texte("ValueError: méthode inconnue : zzz".to_string()))
        );

        // 5. `fermer` vide le cache : le fichier repart du texte vide.
        let reponse = serveur
            .ligne(r#"{"id":10,"methode":"fermer","fichier":"t.nck"}"#)
            .expect("une réponse");
        let valeur = analyser(&reponse).expect("JSON valide");
        assert_eq!(valeur.obtenir("resultat"), Some(&Json::Objet(Vec::new())));
        let reponse = serveur
            .ligne(r#"{"id":11,"methode":"analyser","fichier":"t.nck"}"#)
            .expect("une réponse");
        let valeur = analyser(&reponse).expect("JSON valide");
        assert_eq!(
            valeur.obtenir("resultat").and_then(|r| r.obtenir("diagnostics")),
            Some(&Json::Liste(Vec::new()))
        );
    }

    /// Une réponse tient sur **une** ligne : c'est tout le protocole.
    #[test]
    fn une_reponse_une_ligne() {
        let mut serveur = Serveur::nouveau();
        let reponse = serveur
            .ligne(r#"{"id":1,"methode":"completer","fichier":"t.nck","texte":"variable a = 1","ligne":1,"colonne":1}"#)
            .expect("une réponse");
        assert!(!reponse.contains('\n'), "réponse multi-ligne : {reponse}");
        assert!(analyser(&reponse).is_ok());
    }
}
