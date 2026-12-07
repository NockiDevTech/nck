//! Parité du parseur — paquet **P1** (`moteur/PLAN.md`).
//!
//! `src/parseur.rs` doit reproduire `nck/parseur.py` **exactement** : même
//! arbre syntaxique (nœuds, champs, positions), même espèce d'erreur, même
//! message (octet pour octet), même position.
//!
//! Les attendus ne sont pas écrits à la main : ``outils/fix_parseur.py` (supprimé en P8)` les
//! extrait du parseur de référence et les sérialise dans
//! `cas_parseur/attendus.rs` (19 programmes valides, 47 erreurs de syntaxe).
//! Ce test soumet ces sources au parseur Rust et compare.
//!
//! Le corpus **complet** (exemples, cas des autres paquets) est comparé en
//! continu par ``outils/parity_parseur.py` (supprimé en P8)`, qui passe par le binaire
//! `nck-arbre` (dump JSON de l'AST) :
//!
//! ```text
//! cargo test --test port_parseur
//! python3 `outils/parity_parseur.py` (supprimé en P8)
//! ```

#[path = "cas_parseur/attendus.rs"]
mod attendus;

use attendus::{invalides, valides};
use nck_moteur::arbre::{Expr, Instr, Programme};
use nck_moteur::erreurs::EspeceErreur;
use nck_moteur::parseur::parser;

/// Le fichier utilisé par le moteur Python de référence pour ces cas.
const FICHIER: &str = "<test>";

/// Tous les programmes valides du corpus donnent l'AST du Python.
#[test]
fn arbres_identiques_au_python() {
    let cas = valides();
    assert!(!cas.is_empty(), "corpus de programmes valides vide");
    for cas in &cas {
        let obtenu = parser(cas.source, FICHIER);
        match obtenu {
            Ok(prog) => assert_eq!(
                &prog, &cas.prog,
                "arbre différent pour le cas « {} »\n{}\nattendu : {:?}\nobtenu  : {:?}",
                cas.nom, cas.source, cas.prog, prog
            ),
            Err(e) => panic!(
                "le cas « {} » devrait se parser, mais rejette : {} (ligne {}, colonne {})",
                cas.nom, e.message, e.ligne, e.colonne
            ),
        }
    }
}

/// Toutes les erreurs de syntaxe du corpus sont identiques au Python.
#[test]
fn erreurs_identiques_au_python() {
    let cas = invalides();
    assert!(!cas.is_empty(), "corpus d'erreurs vide");
    for cas in &cas {
        let erreur = parser(cas.source, FICHIER)
            .expect_err(&format!("le cas « {} » devrait être refusé", cas.nom));
        assert_eq!(erreur.message, cas.message, "message pour « {} »", cas.nom);
        assert_eq!(erreur.ligne, cas.ligne, "ligne pour « {} »", cas.nom);
        assert_eq!(erreur.colonne, cas.colonne, "colonne pour « {} »", cas.nom);
        assert_eq!(
            erreur.espece,
            EspeceErreur::Syntaxe,
            "espèce pour « {} »",
            cas.nom
        );
        assert_eq!(erreur.espece.nom(), "Erreur de syntaxe");
        assert_eq!(erreur.fichier, FICHIER, "fichier pour « {} »", cas.nom);
    }
}

/// Le corpus couvre bien les construits propres au parseur (sinon un refactor
/// du Python pourrait les rendre invisibles sans que rien ne sire).
#[test]
fn le_corpus_couvre_les_construits_cles() {
    let noms: Vec<&str> = valides().iter().map(|c| c.nom).collect();
    for attendu in [
        "decorateurs",
        "fonction_anonyme_formes",
        "enumeration",
        "classe_complet",
        "selon_complet",
        "essayer_complet",
        "importer_formes",
        "expressions",
        "appels_multilignes",
        "collections_multilignes",
        "types_generiques",
        "affectations",
        "textes_formates",
        "retourner_formes",
        "environnements",
        "ponctuation",
        "boucles",
        "nombres",
        "commentaires_et_mots",
    ] {
        assert!(noms.contains(&attendu), "cas « {} » manquant du corpus", attendu);
    }
    // Chaque famille d'erreurs a son cas : bloc, affectation, paramètres,
    // énumération, classe, essayer, selon, imports, décorateurs, f-texte.
    let erreurs: Vec<&str> = invalides().iter().map(|c| c.nom).collect();
    for attendu in [
        "bloc_non_ferme",
        "affectation_cible_invalide",
        "parametre_sans_type",
        "enum_vide",
        "classe_avec_variable",
        "essayer_sans_clause",
        "selon_sans_cas",
        "depuis_sans_importer",
        "decorateur_sans_fonction",
        "ftexte_invalide",
    ] {
        assert!(erreurs.contains(&attendu), "cas d'erreur « {} » manquant", attendu);
    }
}

// ---------- quelques relectures directes de l'arbre produit ----------

/// `parser` appelle le lexer en interne : une erreur lexicale remonte telle
/// quelle (espèce `Lexicale`, pas `Syntaxe`).
#[test]
fn erreur_lexicale_remontee_telle_quelle() {
    let erreur = parser("variable a = \"non fermé\n", FICHIER).expect_err("devrait être refusé");
    assert_eq!(erreur.espece, EspeceErreur::Lexicale);
    assert_eq!(erreur.message, "chaîne de caractères non fermée");
}

/// Les retours à la ligne sont ignorés à l'intérieur de `(` `)` et `[ ]`,
/// mais pas ailleurs : c'est tout le rôle du compteur `profondeur`.
#[test]
fn profondeur_des_parentheses() {
    let programme = parser("ecrire(\n    1,\n    2,\n)\n", FICHIER).expect("valide");
    assert_eq!(programme.instructions.len(), 1);

    // Hors parenthèses, la fin de ligne ferme l'instruction : `* 2` n'est pas
    // une expression (le `+` unaire, lui, est ignoré par `expr_unaire`).
    let erreur = parser("ecrire(1)\n* 2\n", FICHIER).expect_err("devrait être refusé");
    assert_eq!(erreur.message, "expression attendue, mais '*' trouvé");
}

/// Un `f"…"` est re-lexé **et** re-parsé avec les positions réelles du fichier.
#[test]
fn texte_formate_re_parse() {
    let programme = parser("ecrire(f\"{1 + 2}\")\n", FICHIER).expect("valide");
    let Instr::ExprInstr(instr) = &programme.instructions[0] else {
        panic!("une expression attendue en haut niveau");
    };
    let Expr::Appel(appel) = &*instr.expr else {
        panic!("un appel attendue");
    };
    let Expr::TexteFormate(formate) = &appel.arguments[0] else {
        panic!("un texte formaté attendu en argument");
    };
    assert_eq!(formate.parties.len(), 1);
    let nck_moteur::arbre::PartieAst::Code(interpolee) = &formate.parties[0] else {
        panic!("une expression interpolée attendue");
    };
    let Expr::Binaire(binaire) = &**interpolee else {
        panic!("une addition attendue dans l'interpolation");
    };
    assert_eq!(binaire.op, "+");
    // Position réelle dans le fichier : le `+` de `ecrire(f"{1 + 2}")` est en
    // colonne 13 (le sous-parseur re-lexe le morceau et décale ses colonnes).
    assert_eq!((binaire.ligne, binaire.colonne), (1, 13));
}

/// Le mot-clé `parent` devient un identifiant ; `vrai`/`faux`/`nul` des
/// littéraux typés.
#[test]
fn mots_cles_dans_les_expressions() {
    let programme = parser(
        "classe A:\n    fonction voir() -> texte:\n        retourner f\"{parent}\"\n    fin\nfin\n",
        FICHIER,
    )
    .expect("valide");
    let Instr::DeclClasse(classe) = &programme.instructions[0] else {
        panic!("une classe attendue");
    };
    assert_eq!(classe.methodes[0].corps.as_ref().expect("corps").instructions.len(), 1);
}

/// Le `>=` collé (`liste<entier>= [1]`) est scindé en `>` puis `=` : le jeton
/// est modifié sur place, colonne décalée d'un.
#[test]
fn type_avec_egal_colle() {
    let programme = parser("variable a: liste<entier>= [1]\n", FICHIER).expect("valide");
    let Instr::DeclVariable(decl) = &programme.instructions[0] else {
        panic!("une déclaration attendue");
    };
    let annotation = decl.type_annot.as_ref().expect("annotation");
    assert_eq!(annotation.nom, "liste");
    assert_eq!(annotation.params[0].nom, "entier");
    assert!(decl.valeur.is_some());
}

/// `parser` sur une source vide : un programme vide, pas d'erreur.
#[test]
fn programme_vide() {
    let programme: Programme = parser("", FICHIER).expect("valide");
    assert!(programme.instructions.is_empty());
    assert_eq!((programme.ligne, programme.colonne), (1, 1));
}