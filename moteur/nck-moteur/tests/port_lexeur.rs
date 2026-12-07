//! Tests d'intégration : les fichiers de `tests/cas/` passent par l'API publique.
//!
//! Les or (messages, positions, jetons) proviennent du lexer Python de référence
//! (`nck/lexeur.py`) ; la parité est re-vérifiée en continu contre Rust par
//! ``outils/parity_lexeur.py` (supprimé en P8)`.

use std::path::PathBuf;

use nck_moteur::erreurs::{ErreurNck, FICHIER_DEFAUT};
use nck_moteur::lexeur::{lexer, Genre, Jeton, PartieFTexte};

fn chemin(fichier: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("cas")
        .join(fichier)
}

fn source(fichier: &str) -> String {
    std::fs::read_to_string(chemin(fichier)).expect("fixture lisible")
}

fn lexer_valide(fichier: &str) -> Vec<Jeton> {
    lexer(&source(fichier)).expect("fixture valide")
}

fn erreur_attendue(fichier: &str) -> ErreurNck {
    lexer(&source(fichier)).expect_err("fixture invalide")
}

fn verifier_erreur(fichier: &str, message: &str, ligne: usize, colonne: usize) {
    let e = erreur_attendue(fichier);
    assert_eq!(e.message, message, "message pour {}", fichier);
    assert_eq!(e.ligne, ligne, "ligne pour {}", fichier);
    assert_eq!(e.colonne, colonne, "colonne pour {}", fichier);
    assert_eq!(e.espece.nom(), "Erreur lexicale");
    assert_eq!(e.fichier, FICHIER_DEFAUT);
}

// ---------- cas invalides : erreurs exactes (or Python) ----------

#[test]
fn invalide_echappement_inconnu() {
    verifier_erreur(
        "invalides/echappement_inconnu.nck",
        "échappement inconnu '\\q' (connus : \\n \\t \\r \\\\ \\\" \\' \\0 \\uXXXX ; pour un '\\' seul écrivez '\\\\')",
        1,
        16,
    );
}

#[test]
fn invalide_unicode_invalide() {
    verifier_erreur(
        "invalides/unicode_invalide.nck",
        "'\\u' doit être suivi de 4 chiffres hexadécimaux (ex : \\u00e9 pour é)",
        1,
        18,
    );
}

#[test]
fn invalide_chaine_non_fermee() {
    verifier_erreur(
        "invalides/chaine_non_fermee.nck",
        "chaîne de caractères non fermée",
        1,
        14,
    );
}

#[test]
fn invalide_chaine_saut_de_ligne() {
    verifier_erreur(
        "invalides/chaine_saut_de_ligne.nck",
        "chaîne de caractères non fermée",
        1,
        14,
    );
}

#[test]
fn invalide_multi_lignes_non_ferme() {
    verifier_erreur(
        "invalides/multi_lignes_non_ferme.nck",
        "texte multi-lignes non fermé (il manque \"\"\")",
        1,
        14,
    );
}

#[test]
fn invalide_commentaire_non_ferme() {
    verifier_erreur("invalides/commentaire_non_ferme.nck", "commentaire /* non fermé", 1, 7);
}

#[test]
fn invalide_ftexte_non_ferme() {
    verifier_erreur("invalides/ftexte_non_ferme.nck", "texte formaté non fermé", 1, 8);
}

#[test]
fn invalide_ftexte_saut_de_ligne() {
    verifier_erreur("invalides/ftexte_saut_de_ligne.nck", "texte formaté non fermé", 1, 8);
}

#[test]
fn invalide_expression_vide() {
    verifier_erreur(
        "invalides/expression_vide.nck",
        "expression vide entre { } dans le texte formaté",
        1,
        14,
    );
}

#[test]
fn invalide_accolade_seule() {
    verifier_erreur(
        "invalides/accolade_seule.nck",
        "'}' seul dans un texte formaté : écrivez '}}' pour un '}' littéral",
        1,
        14,
    );
}

#[test]
fn invalide_accolade_manquante() {
    verifier_erreur(
        "invalides/accolade_manquante.nck",
        "'}' manquant dans le texte formaté",
        1,
        14,
    );
}

#[test]
fn invalide_caractere_inattendu() {
    verifier_erreur("invalides/caractere_inattendu.nck", "caractère inattendu '$'", 1, 14);
}

// ---------- cas valides : or Python ----------

#[test]
fn valide_nombres() {
    let j = lexer_valide("valides/nombres.nck");
    assert_eq!(j.last().unwrap().genre, Genre::FinDeFichier);
    let entiers: Vec<&str> = j
        .iter()
        .filter_map(|t| match &t.genre {
            Genre::Entier(s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        entiers,
        vec!["7", "1000", "3", "1", "5", "123456789012345678901234567890"]
    );
    let reels: Vec<f64> = j
        .iter()
        .filter_map(|t| match &t.genre {
            Genre::Reel(f) => Some(*f),
            _ => None,
        })
        .collect();
    assert_eq!(reels, vec![1050.0, 3.5, 0.01]);
    // « 3. » : entier puis point opérateur.
    let positions: Vec<(usize, usize)> = j.iter().map(|t| (t.ligne, t.colonne)).collect();
    assert!(positions.contains(&(7, 14)));
}

#[test]
fn valide_textes() {
    let j = lexer_valide("valides/textes.nck");
    let textes: Vec<&str> = j
        .iter()
        .filter_map(|t| match &t.genre {
            Genre::Texte(s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        textes,
        vec![
            "",
            "",
            "it's",
            "déjà là — Ouagadougou !",
            "\n\t\\\"' \0 { } é",
            "ligne1\n  ligne2\n\nligne4\n",
        ]
    );
    // Textes formatés : parties exactes.
    let ftextes: Vec<&Vec<PartieFTexte>> = j
        .iter()
        .filter_map(|t| match &t.genre {
            Genre::TexteFormate(p) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(ftextes.len(), 2);
    assert_eq!(
        ftextes[0],
        &vec![
            PartieFTexte::Texte("salut ".into()),
            PartieFTexte::Code {
                code: "nom".into(),
                ligne: 13,
                colonne: 29
            },
            PartieFTexte::Texte(" ! {littéral} é".into()),
        ]
    );
    assert_eq!(
        ftextes[1],
        &vec![
            PartieFTexte::Code {
                code: "dico['cle']".into(),
                ligne: 14,
                colonne: 24
            },
            PartieFTexte::Texte(" et ".into()),
            PartieFTexte::Code {
                code: "a{b}c".into(),
                ligne: 14,
                colonne: 41
            },
        ]
    );
}

#[test]
fn valide_commentaires() {
    let j = lexer_valide("valides/commentaires.nck");
    assert_eq!(j.len(), 8);
    assert!(j.iter().all(|t| !matches!(t.genre, Genre::Texte(_))));
    // nl, nl, ecrire, (, 1, ), nl, fin_fichier
    assert!(matches!(&j[4].genre, Genre::Entier(s) if s == "1"));
    assert_eq!((j[4].ligne, j[4].colonne), (4, 35));
}

// ---------- API publique ----------

#[test]
fn api_publique_lette() {
    use nck_moteur::{lexer as l2, lexer_dans};
    let j = l2("ecrire(1)").unwrap();
    assert!(matches!(&j[0].genre, Genre::Ident(s) if s == "ecrire"));
    let e = lexer_dans("$", "x.nck").unwrap_err();
    assert_eq!(e.fichier, "x.nck");
}
