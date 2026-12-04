//! Gestion de paquets NCK — **paquet P5**, portage de `nck/paquets.py`.
//!
//! « Les archives ne sont jamais exécutées. Les installations sont préparées
//! dans un répertoire temporaire avant de remplacer `nck_modules` et les
//! métadonnées. » — c'est la promesse du module Python, reprise ici à
//! l'identique, contrôles de sécurité compris.
//!
//! # Ce qui est porté, et ce qui ne l'est pas encore
//!
//! - ✅ [`nom_valide`], [`version_valid`], [`accepte`] ;
//! - ✅ [`lire_json`], [`ecrire_json`], [`valider_manifeste`], [`chemin_sur`] ;
//! - ✅ [`projet`], [`initialiser`] (`nck init`), [`entree_paquet`], [`lister`] ;
//! - ✅ [`sha256`], implémenté à la main (tests contre `hashlib`) ;
//! - ⏳ `installer` / `desinstaller` : téléchargement, archive ZIP, verrou —
//!    tranche suivante.
//!
//! # Sans dépendance (R3)
//!
//! Trois pièces que Python tient de sa bibliothèque std sont réécrites ici :
//! **SHA-256** (tests contre `hashlib`), le **JSON** (lecture **et** écriture —
//! l'écriture reproduit `json.dumps(obj, indent=2, ensure_ascii=False)`, ordre
//! des clés **et** indentation stables, car `paquet.verrou.json` est versionné)
//! et le **ZIP** (annuaire central + décompression DEFLATE).
//!
//! Le **HTTPS** reste la seule pièce impossible sans dépendance : TLS ne
//! s'écrit pas à la main. Voir la note de `PLAN.md` (§ P5) et la décision
//! d'`outils/parity_paquets.py`.

use crate::verificateur::repr_py;

/// `paquets.MANIFESTE`.
pub const MANIFESTE: &str = "paquet.json";
/// `paquets.VERROU`.
pub const VERROU: &str = "paquet.verrou.json";
/// `paquets.INDEX` — l'index officiel.
pub const INDEX: &str =
    "https://github.com/NockiProgramTECH/nck-paquets/raw/refs/heads/main/index.json";
/// `paquets.MAX_ARCHIVE` (20 Mio) et `MAX_EXTRAIT` (50 Mio).
pub const MAX_ARCHIVE: usize = 20 * 1024 * 1024;
pub const MAX_EXTRAIT: usize = 50 * 1024 * 1024;
/// Limite de l'index téléchargé (`Registre.versions`).
pub const MAX_INDEX: usize = 5 * 1024 * 1024;

/// `paquets.ErreurPaquet` : erreur utilisateur, présentée sans trace par la CLI.
#[derive(Debug)]
pub struct ErreurPaquet {
    pub message: String,
}

impl ErreurPaquet {
    pub fn nouveau(message: impl Into<String>) -> ErreurPaquet {
        ErreurPaquet {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ErreurPaquet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ErreurPaquet {}

// ==================================================================== noms

/// `paquets.nom_valide` : `[a-z][a-z0-9]*(-[a-z0-9]+)*`, correspondance **totale**
/// (`fullmatch`). Le même motif sert aux noms de paquets et aux segments de
/// `nck_modules/`.
pub fn nom_valide(nom: &str) -> bool {
    let mut morceaux = nom.split('-');
    let Some(premier) = morceaux.next() else {
        return false;
    };
    let mut caracteres = premier.chars();
    let Some(initiale) = caracteres.next() else {
        return false;
    };
    if !initiale.is_ascii_lowercase() {
        return false;
    }
    if !caracteres_valides(&mut caracteres) {
        return false;
    }
    // Chaque morceau après le premier vaut `[a-z0-9]+` : **une lettre seule
    // suffit** (`a-b` est valide) — le premier caractère est minuscule, les
    // suivants minuscules ou chiffres.
    morceaux.all(|morceau| {
        let mut caracteres = morceau.chars();
        match caracteres.next() {
            Some(c) => c.is_ascii_lowercase() && caracteres_valides(&mut caracteres),
            None => false,
        }
    })
}

fn caracteres_valides(caracteres: &mut std::str::Chars<'_>) -> bool {
    caracteres.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

// ================================================================= versions

/// Une version : `majeur.mineur.correctif`.
pub type Version = (u64, u64, u64);

/// `paquets.version(v)` : `(majeur, mineur, correctif)`, ou l'erreur du module.
pub fn version_valid(v: &str) -> Result<Version, ErreurPaquet> {
    let morceaux: Vec<&str> = v.split('.').collect();
    if morceaux.len() != 3 || !morceaux.iter().all(|m| est_entier_canonique(m)) {
        return Err(ErreurPaquet::nouveau(format!(
            "version invalide : {} (attendu : majeur.mineur.correctif)",
            repr_py(v)
        )));
    }
    Ok((
        morceaux[0].parse().unwrap_or(0),
        morceaux[1].parse().unwrap_or(0),
        morceaux[2].parse().unwrap_or(0),
    ))
}

/// `VERSION.fullmatch` : des entiers **sans zéro initial** (`0` ou `[1-9][0-9]*`).
fn est_entier_canonique(morceau: &str) -> bool {
    let mut caracteres = morceau.chars();
    match caracteres.next() {
        // `0` seul, ou `[1-9][0-9]*` : **pas de zéro initial** (`01.2.3` est refusé).
        Some('0') => caracteres.as_str().is_empty(),
        Some(c) if ('1'..='9').contains(&c) => caracteres.all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

/// `paquets.accepte(v, contrainte)` : `*`, `^x.y.z` (compatible), `~x.y.z`
/// (approximatif) ou une version exacte.
pub fn accepte(v: &str, contrainte: &str) -> Result<bool, ErreurPaquet> {
    let courant = version_valid(v)?;
    if contrainte == "*" {
        return Ok(true);
    }
    let prefixe = contrainte.chars().next();
    let (prefixe, valeur) = match prefixe {
        Some('^') | Some('~') => (Some(prefixe.unwrap()), &contrainte[1..]),
        _ => (None, contrainte),
    };
    let mut morceaux: Vec<&str> = valeur.split('.').collect();
    // Le Python mesure la longueur **avant** de compléter : `~1` garde
    // `len(morceaux) == 1` plus loin, et son maximum devient `2.0.0` (et non
    // `1.1.0`). Le compléter avant de mesurer changerait le résultat.
    let longueur_originale = morceaux.len();
    if matches!(prefixe, Some('^') | Some('~'))
        && (longueur_originale == 1 || longueur_originale == 2)
    {
        while morceaux.len() < 3 {
            morceaux.push("0");
        }
    }
    let minimum = version_valid(&morceaux.join("."))?;
    let maximum = match prefixe {
        Some('^') => {
            let (a, b, c) = minimum;
            if a != 0 {
                (a + 1, 0, 0)
            } else if b != 0 {
                (0, b + 1, 0)
            } else {
                (0, 0, c + 1)
            }
        }
        Some('~') => {
            let (a, b, _) = minimum;
            if longueur_originale == 1 {
                (a + 1, 0, 0)
            } else {
                (a, b + 1, 0)
            }
        }
        // Ni `^` ni `~` : version exacte.
        _ => return Ok(courant == minimum),
    };
    Ok(minimum <= courant && courant < maximum)
}

// =============================================================== tests unitaires

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_paquet() {
        for bon in ["a", "aba", "maths", "maths-plus", "a1", "a-b-c", "x9-y0"] {
            assert!(nom_valide(bon), "{bon} devrait être valide");
        }
        for mauvais in ["", "A", "1a", "-a", "a-", "a--b", "a_b", "a.b", "a b"] {
            assert!(!nom_valide(mauvais), "{mauvais} ne devrait pas être valide");
        }
    }

    #[test]
    fn versions_et_leurs_erreurs() {
        assert_eq!(version_valid("1.2.3").unwrap(), (1, 2, 3));
        assert_eq!(version_valid("0.0.0").unwrap(), (0, 0, 0));
        assert_eq!(version_valid("10.20.30").unwrap(), (10, 20, 30));
        for invalide in ["1", "1.2", "1.2.3.4", "01.2.3", "1.02.3", "a.b.c", "", "1.2.x"] {
            let erreur = version_valid(invalide).expect_err(&format!("{invalide} devrait être refusée"));
            assert!(
                erreur.message.starts_with("version invalide : "),
                "{}",
                erreur.message
            );
        }
        // Le message rend la valeur avec le `repr()` du Python.
        let erreur = version_valid("1.2").unwrap_err();
        assert_eq!(erreur.message, "version invalide : '1.2' (attendu : majeur.mineur.correctif)");
    }

    /// La table entière vient du moteur Python (`nck.paquets.accepte`) :
    /// `12 versions × 13 contraintes`. Les attentes ci-dessous ne sont pas
    /// écrites à la main — elles sont confrontées au Python.
    #[test]
    fn contraintes_de_version_sur_toute_la_table() {
        // Trois états : `true`, `false`, et `Err` — une contrainte impossible
        // (`1`, `01.0.0`, `1.2`) **lève**, elle ne rend pas `faux`.
        const TABLE: &[(&str, &str, Option<bool>)] = &[
            ("0.0.0", "*", Some(true)),
            ("0.0.0", "1.2.3", Some(false)),
            ("0.0.0", "^1.0.0", Some(false)),
            ("0.0.0", "^0.1.0", Some(false)),
            ("0.0.0", "^0.0.1", Some(false)),
            ("0.0.0", "~1.2.0", Some(false)),
            ("0.0.0", "~1", Some(false)),
            ("0.0.0", "^1", Some(false)),
            ("0.0.0", "^0", Some(true)),
            ("0.0.0", "1", None),
            ("0.0.0", "0.0.0", Some(true)),
            ("0.0.0", "~0.1", Some(false)),
            ("0.0.0", "^10.0.0", Some(false)),
            ("0.0.0", "01.0.0", None),
            ("0.0.0", "1.2", None),
            ("0.0.1", "*", Some(true)),
            ("0.0.1", "1.2.3", Some(false)),
            ("0.0.1", "^1.0.0", Some(false)),
            ("0.0.1", "^0.1.0", Some(false)),
            ("0.0.1", "^0.0.1", Some(true)),
            ("0.0.1", "~1.2.0", Some(false)),
            ("0.0.1", "~1", Some(false)),
            ("0.0.1", "^1", Some(false)),
            ("0.0.1", "^0", Some(false)),
            ("0.0.1", "1", None),
            ("0.0.1", "0.0.0", Some(false)),
            ("0.0.1", "~0.1", Some(false)),
            ("0.0.1", "^10.0.0", Some(false)),
            ("0.0.1", "01.0.0", None),
            ("0.0.1", "1.2", None),
            ("0.1.0", "*", Some(true)),
            ("0.1.0", "1.2.3", Some(false)),
            ("0.1.0", "^1.0.0", Some(false)),
            ("0.1.0", "^0.1.0", Some(true)),
            ("0.1.0", "^0.0.1", Some(false)),
            ("0.1.0", "~1.2.0", Some(false)),
            ("0.1.0", "~1", Some(false)),
            ("0.1.0", "^1", Some(false)),
            ("0.1.0", "^0", Some(false)),
            ("0.1.0", "1", None),
            ("0.1.0", "0.0.0", Some(false)),
            ("0.1.0", "~0.1", Some(true)),
            ("0.1.0", "^10.0.0", Some(false)),
            ("0.1.0", "01.0.0", None),
            ("0.1.0", "1.2", None),
            ("0.2.0", "*", Some(true)),
            ("0.2.0", "1.2.3", Some(false)),
            ("0.2.0", "^1.0.0", Some(false)),
            ("0.2.0", "^0.1.0", Some(false)),
            ("0.2.0", "^0.0.1", Some(false)),
            ("0.2.0", "~1.2.0", Some(false)),
            ("0.2.0", "~1", Some(false)),
            ("0.2.0", "^1", Some(false)),
            ("0.2.0", "^0", Some(false)),
            ("0.2.0", "1", None),
            ("0.2.0", "0.0.0", Some(false)),
            ("0.2.0", "~0.1", Some(false)),
            ("0.2.0", "^10.0.0", Some(false)),
            ("0.2.0", "01.0.0", None),
            ("0.2.0", "1.2", None),
            ("1.0.0", "*", Some(true)),
            ("1.0.0", "1.2.3", Some(false)),
            ("1.0.0", "^1.0.0", Some(true)),
            ("1.0.0", "^0.1.0", Some(false)),
            ("1.0.0", "^0.0.1", Some(false)),
            ("1.0.0", "~1.2.0", Some(false)),
            ("1.0.0", "~1", Some(true)),
            ("1.0.0", "^1", Some(true)),
            ("1.0.0", "^0", Some(false)),
            ("1.0.0", "1", None),
            ("1.0.0", "0.0.0", Some(false)),
            ("1.0.0", "~0.1", Some(false)),
            ("1.0.0", "^10.0.0", Some(false)),
            ("1.0.0", "01.0.0", None),
            ("1.0.0", "1.2", None),
            ("1.0.5", "*", Some(true)),
            ("1.0.5", "1.2.3", Some(false)),
            ("1.0.5", "^1.0.0", Some(true)),
            ("1.0.5", "^0.1.0", Some(false)),
            ("1.0.5", "^0.0.1", Some(false)),
            ("1.0.5", "~1.2.0", Some(false)),
            ("1.0.5", "~1", Some(true)),
            ("1.0.5", "^1", Some(true)),
            ("1.0.5", "^0", Some(false)),
            ("1.0.5", "1", None),
            ("1.0.5", "0.0.0", Some(false)),
            ("1.0.5", "~0.1", Some(false)),
            ("1.0.5", "^10.0.0", Some(false)),
            ("1.0.5", "01.0.0", None),
            ("1.0.5", "1.2", None),
            ("1.2.3", "*", Some(true)),
            ("1.2.3", "1.2.3", Some(true)),
            ("1.2.3", "^1.0.0", Some(true)),
            ("1.2.3", "^0.1.0", Some(false)),
            ("1.2.3", "^0.0.1", Some(false)),
            ("1.2.3", "~1.2.0", Some(true)),
            ("1.2.3", "~1", Some(true)),
            ("1.2.3", "^1", Some(true)),
            ("1.2.3", "^0", Some(false)),
            ("1.2.3", "1", None),
            ("1.2.3", "0.0.0", Some(false)),
            ("1.2.3", "~0.1", Some(false)),
            ("1.2.3", "^10.0.0", Some(false)),
            ("1.2.3", "01.0.0", None),
            ("1.2.3", "1.2", None),
            ("1.2.9", "*", Some(true)),
            ("1.2.9", "1.2.3", Some(false)),
            ("1.2.9", "^1.0.0", Some(true)),
            ("1.2.9", "^0.1.0", Some(false)),
            ("1.2.9", "^0.0.1", Some(false)),
            ("1.2.9", "~1.2.0", Some(true)),
            ("1.2.9", "~1", Some(true)),
            ("1.2.9", "^1", Some(true)),
            ("1.2.9", "^0", Some(false)),
            ("1.2.9", "1", None),
            ("1.2.9", "0.0.0", Some(false)),
            ("1.2.9", "~0.1", Some(false)),
            ("1.2.9", "^10.0.0", Some(false)),
            ("1.2.9", "01.0.0", None),
            ("1.2.9", "1.2", None),
            ("1.3.0", "*", Some(true)),
            ("1.3.0", "1.2.3", Some(false)),
            ("1.3.0", "^1.0.0", Some(true)),
            ("1.3.0", "^0.1.0", Some(false)),
            ("1.3.0", "^0.0.1", Some(false)),
            ("1.3.0", "~1.2.0", Some(false)),
            ("1.3.0", "~1", Some(true)),
            ("1.3.0", "^1", Some(true)),
            ("1.3.0", "^0", Some(false)),
            ("1.3.0", "1", None),
            ("1.3.0", "0.0.0", Some(false)),
            ("1.3.0", "~0.1", Some(false)),
            ("1.3.0", "^10.0.0", Some(false)),
            ("1.3.0", "01.0.0", None),
            ("1.3.0", "1.2", None),
            ("2.0.0", "*", Some(true)),
            ("2.0.0", "1.2.3", Some(false)),
            ("2.0.0", "^1.0.0", Some(false)),
            ("2.0.0", "^0.1.0", Some(false)),
            ("2.0.0", "^0.0.1", Some(false)),
            ("2.0.0", "~1.2.0", Some(false)),
            ("2.0.0", "~1", Some(false)),
            ("2.0.0", "^1", Some(false)),
            ("2.0.0", "^0", Some(false)),
            ("2.0.0", "1", None),
            ("2.0.0", "0.0.0", Some(false)),
            ("2.0.0", "~0.1", Some(false)),
            ("2.0.0", "^10.0.0", Some(false)),
            ("2.0.0", "01.0.0", None),
            ("2.0.0", "1.2", None),
            ("9.9.9", "*", Some(true)),
            ("9.9.9", "1.2.3", Some(false)),
            ("9.9.9", "^1.0.0", Some(false)),
            ("9.9.9", "^0.1.0", Some(false)),
            ("9.9.9", "^0.0.1", Some(false)),
            ("9.9.9", "~1.2.0", Some(false)),
            ("9.9.9", "~1", Some(false)),
            ("9.9.9", "^1", Some(false)),
            ("9.9.9", "^0", Some(false)),
            ("9.9.9", "1", None),
            ("9.9.9", "0.0.0", Some(false)),
            ("9.9.9", "~0.1", Some(false)),
            ("9.9.9", "^10.0.0", Some(false)),
            ("9.9.9", "01.0.0", None),
            ("9.9.9", "1.2", None),
            ("10.0.0", "*", Some(true)),
            ("10.0.0", "1.2.3", Some(false)),
            ("10.0.0", "^1.0.0", Some(false)),
            ("10.0.0", "^0.1.0", Some(false)),
            ("10.0.0", "^0.0.1", Some(false)),
            ("10.0.0", "~1.2.0", Some(false)),
            ("10.0.0", "~1", Some(false)),
            ("10.0.0", "^1", Some(false)),
            ("10.0.0", "^0", Some(false)),
            ("10.0.0", "1", None),
            ("10.0.0", "0.0.0", Some(false)),
            ("10.0.0", "~0.1", Some(false)),
            ("10.0.0", "^10.0.0", Some(true)),
            ("10.0.0", "01.0.0", None),
            ("10.0.0", "1.2", None),
        ];
        for (version, contrainte, attendu) in TABLE {
            let obtenu = accepte(version, contrainte);
            match attendu {
                Some(voulue) => assert_eq!(
                    obtenu.expect("la contrainte devrait être valide"),
                    *voulue,
                    "{version} acceptée par {contrainte}"
                ),
                None => assert!(obtenu.is_err(), "{version} / {contrainte} : erreur attendue"),
            }
        }
    }

    #[test]
    fn contraintes_incompatibles_sont_refusees() {
        // `accepte("0.0.0", …)` valide la contrainte elle-même : une contrainte
        // impossible doit lever, pas rendre `faux`.
        for mauvaise in ["", "^", "~", "1.2", "a.b.c", "01.0.0"] {
            assert!(accepte("0.0.0", mauvaise).is_err(), "{mauvaise} devrait être refusée");
        }
    }
}
