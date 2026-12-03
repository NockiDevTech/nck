//! Tests d'intégration du vérificateur P2 sur des AST construits sans parseur.

use nck_moteur::arbre::{
    Affectation, Appel, Binaire, Bloc, DeclVariable, Expr, ExprInstr,
    Identifiant, Instr, Litteral, Programme, Si, TypeAnnot, ValeurLitteral,
};
use nck_moteur::erreurs::EspeceErreur;
use nck_moteur::verificateur::verifier;

fn programme(instructions: Vec<Instr>) -> Programme {
    Programme { instructions, ligne: 1, colonne: 1 }
}

fn identifiant(nom: &str, ligne: usize, colonne: usize) -> Expr {
    Expr::Identifiant(Identifiant { nom: nom.into(), ligne, colonne })
}

fn entier(valeur: &str, ligne: usize, colonne: usize) -> Expr {
    Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier(valeur.into()), ligne, colonne })
}

#[test]
fn type_et_position_de_variable_inconnue_sont_preserves() {
    let prog = programme(vec![Instr::ExprInstr(ExprInstr {
        expr: Box::new(identifiant("fantome", 4, 9)), ligne: 4, colonne: 9,
    })]);
    let erreur = verifier(&prog, "corpus.nck").expect_err("le nom doit échouer");
    assert_eq!(erreur.espece, EspeceErreur::Type);
    assert_eq!(erreur.message, "variable 'fantome' inconnue");
    assert_eq!((erreur.ligne, erreur.colonne), (4, 9));
    assert_eq!(erreur.fichier, "corpus.nck");
}

#[test]
fn declaration_et_affectation_typées() {
    let prog = programme(vec![
        Instr::DeclVariable(DeclVariable {
            nom: "age".into(), type_annot: None, valeur: Some(Box::new(entier("37", 1, 21))),
            constante: false, ligne: 1, colonne: 1,
        }),
        Instr::Affectation(Affectation {
            cible: Box::new(identifiant("age", 2, 1)),
            valeur: Box::new(entier("38", 2, 7)), op: "=".into(), ligne: 2, colonne: 1,
        }),
    ]);
    assert!(verifier(&prog, "corpus.nck").is_ok());
}

#[test]
fn resultat_rien_ne_peut_etre_stocké() {
    let appel = Expr::Appel(Appel {
        cible: Box::new(identifiant("ecrire", 1, 24)), arguments: vec![], nommes: vec![], ligne: 1, colonne: 24,
    });
    let prog = programme(vec![Instr::DeclVariable(DeclVariable {
        nom: "x".into(), type_annot: None, valeur: Some(Box::new(appel)), constante: false, ligne: 1, colonne: 1,
    })]);
    let erreur = verifier(&prog, "corpus.nck").expect_err("ecrire renvoie rien");
    assert_eq!(erreur.message, "la variable 'x' reçoit le résultat d'une fonction qui ne retourne rien");
}

#[test]
fn test_nul_affine_un_optionnel_dans_la_branche_vraie() {
    let variable = Instr::DeclVariable(DeclVariable {
        nom: "nom".into(),
        type_annot: Some(TypeAnnot {
            nom: "optionnel".into(),
            params: vec![TypeAnnot { nom: "texte".into(), params: vec![], ligne: 1, colonne: 13 }],
            ligne: 1, colonne: 9,
        }),
        valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Nul, ligne: 1, colonne: 22 }))),
        constante: false, ligne: 1, colonne: 1,
    });
    let condition = Expr::Binaire(Binaire {
        op: "!=".into(), gauche: Box::new(identifiant("nom", 2, 4)),
        droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Nul, ligne: 2, colonne: 12 })),
        ligne: 2, colonne: 8,
    });
    let concat = Expr::Binaire(Binaire {
        op: "+".into(), gauche: Box::new(identifiant("nom", 3, 11)),
        droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("!".into()), ligne: 3, colonne: 17 })),
        ligne: 3, colonne: 15,
    });
    let appel = Expr::Appel(Appel { cible: Box::new(identifiant("ecrire", 3, 5)), arguments: vec![concat], nommes: vec![], ligne: 3, colonne: 5 });
    let branche = Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(appel), ligne: 3, colonne: 5 })], ligne: 2, colonne: 20 };
    let instruction_si = Instr::Si(Si { condition: Box::new(condition), alors: branche, sinon: None, ligne: 2, colonne: 1 });
    assert!(verifier(&programme(vec![variable, instruction_si]), "corpus.nck").is_ok());
}
