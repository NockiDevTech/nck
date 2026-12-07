//! CAS DU PARSEUR (paquet P1) — **fichier généré, ne pas éditer à la main**.
//!
//! Régénérer avec : `python3 `outils/fix_parseur.py` (supprimé en P8)`.
//!
//! Chaque entrée porte le source NCK **et l'attendu produit par le parseur de
//! référence** (`nck/parseur.py`) : l'AST complète (positions comprises) pour
//! les programmes valides, l'espèce/message/position pour les erreurs de
//! syntaxe. `tests/port_parseur.rs` soumet ces sources au parseur Rust
//! (`src/parseur.rs`) et compare.
//!
//! Le corpus complet (exemples + cas des autres paquets) est comparé en continu
//! par ``outils/parity_parseur.py` (supprimé en P8)` (AST au format JSON du binaire `nck-arbre`).
//!
//! Les attributs dynamiques posés par `parseur.py` (`position_nom`,
//! `position_nom2`, `ligne_fin`) n'existent pas dans l'AST gelé `arbre.rs`
//! (règle R4 de `moteur/PLAN.md`) : ils ne servent qu'aux annotations LSP (P6).
//! Ils n'affectent ni les messages d'erreur ni aucune position.

use nck_moteur::arbre::*;

/// Un programme valide : source et AST du parseur Python de référence.
pub struct CasValide {
    /// Nom du cas (= nom du fichier, sans extension).
    pub nom: &'static str,
    /// Source NCK d'origine (pour les messages d'échec lisibles).
    pub source: &'static str,
    /// AST attendue (positions réelles comprises).
    pub prog: Programme,
}

/// Une erreur de syntaxe attendue : message et position (1-based, en caractères).
pub struct CasInvalide {
    /// Nom du cas (= nom du fichier, sans extension).
    pub nom: &'static str,
    /// Source NCK d'origine.
    pub source: &'static str,
    pub ligne: usize,
    pub colonne: usize,
    pub message: &'static str,
}

fn valide_0() -> Vec<CasValide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasValide {
        nom: "affectations",
        source: "// Toutes les formes d'affectation\nvariable a = 1\na += 2\na -= 1\na *= 3\na /= 2\necrire(a)\nvariable l = [1, 2, 3]\nl[0] += 10\nl[1] = 20\necrire(l)\nclasse Boite:\n    valeur: entier = 0\nfin\nvariable b = Boite(1)\nb.valeur += 5\nb.valeur = 7\necrire(b.valeur)\nvariable x, y = 1, 2\nx, y = y, x\necrire(x, y)\nvariable p, q, r = [1, 2, 3]\necrire(p, q, r)\nvariable s = 0\ns += s\necrire(s)\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "a".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 2, colonne: 14 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 3, colonne: 1 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 3, colonne: 6 })), op: "+=".to_string(), ligne: 3, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 4, colonne: 1 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 4, colonne: 6 })), op: "-=".to_string(), ligne: 4, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 5, colonne: 1 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 5, colonne: 6 })), op: "*=".to_string(), ligne: 5, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 6, colonne: 1 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 6, colonne: 6 })), op: "/=".to_string(), ligne: 6, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 7, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 7, colonne: 8 })], nommes: vec![], ligne: 7, colonne: 7 })), ligne: 7, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "l".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 8, colonne: 15 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 8, colonne: 18 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 8, colonne: 21 })], ligne: 8, colonne: 14 }))), constante: false, position_nom: Some((8, 10)), ligne: 8, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Index(Index { cible: Box::new(Expr::Identifiant(Identifiant { nom: "l".to_string(), ligne: 9, colonne: 1 })), index: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 9, colonne: 3 })), ligne: 9, colonne: 2 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("10".to_string()), ligne: 9, colonne: 9 })), op: "+=".to_string(), ligne: 9, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Index(Index { cible: Box::new(Expr::Identifiant(Identifiant { nom: "l".to_string(), ligne: 10, colonne: 1 })), index: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 10, colonne: 3 })), ligne: 10, colonne: 2 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("20".to_string()), ligne: 10, colonne: 8 })), op: "=".to_string(), ligne: 10, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 11, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "l".to_string(), ligne: 11, colonne: 8 })], nommes: vec![], ligne: 11, colonne: 7 })), ligne: 11, colonne: 1 }),
            Instr::DeclClasse(DeclClasse { nom: "Boite".to_string(), parent: None, champs: vec![Champ { nom: "valeur".to_string(), type_annot: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 13, colonne: 13 }, defaut: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 13, colonne: 22 }))), ligne: 13, colonne: 5 }], methodes: vec![], constantes: vec![], position_nom: Some((12, 8)), ligne: 12, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "b".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "Boite".to_string(), ligne: 15, colonne: 14 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 15, colonne: 20 })], nommes: vec![], ligne: 15, colonne: 19 }))), constante: false, position_nom: Some((15, 10)), ligne: 15, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 16, colonne: 1 })), nom: "valeur".to_string(), ligne: 16, colonne: 3 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("5".to_string()), ligne: 16, colonne: 13 })), op: "+=".to_string(), ligne: 16, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 17, colonne: 1 })), nom: "valeur".to_string(), ligne: 17, colonne: 3 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("7".to_string()), ligne: 17, colonne: 12 })), op: "=".to_string(), ligne: 17, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 18, colonne: 1 })), arguments: vec![Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 18, colonne: 8 })), nom: "valeur".to_string(), ligne: 18, colonne: 10 })], nommes: vec![], ligne: 18, colonne: 7 })), ligne: 18, colonne: 1 }),
            Instr::DeclMultiple(DeclMultiple { noms: vec!["x".to_string(), "y".to_string()], valeurs: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 19, colonne: 17 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 19, colonne: 20 })], constante: false, positions: vec![(19, 10), (19, 13)], position_nom: None, ligne: 19, colonne: 1 }),
            Instr::AffectationMultiple(AffectationMultiple { cibles: vec![Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 20, colonne: 1 }), Expr::Identifiant(Identifiant { nom: "y".to_string(), ligne: 20, colonne: 4 })], valeurs: vec![Expr::Identifiant(Identifiant { nom: "y".to_string(), ligne: 20, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 20, colonne: 11 })], ligne: 20, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 21, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 21, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "y".to_string(), ligne: 21, colonne: 11 })], nommes: vec![], ligne: 21, colonne: 7 })), ligne: 21, colonne: 1 }),
            Instr::DeclMultiple(DeclMultiple { noms: vec!["p".to_string(), "q".to_string(), "r".to_string()], valeurs: vec![Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 22, colonne: 21 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 22, colonne: 24 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 22, colonne: 27 })], ligne: 22, colonne: 20 })], constante: false, positions: vec![(22, 10), (22, 13), (22, 16)], position_nom: None, ligne: 22, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 23, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "p".to_string(), ligne: 23, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "q".to_string(), ligne: 23, colonne: 11 }), Expr::Identifiant(Identifiant { nom: "r".to_string(), ligne: 23, colonne: 14 })], nommes: vec![], ligne: 23, colonne: 7 })), ligne: 23, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "s".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 24, colonne: 14 }))), constante: false, position_nom: Some((24, 10)), ligne: 24, colonne: 1 }),
            Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "s".to_string(), ligne: 25, colonne: 1 })), valeur: Box::new(Expr::Identifiant(Identifiant { nom: "s".to_string(), ligne: 25, colonne: 6 })), op: "+=".to_string(), ligne: 25, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 26, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "s".to_string(), ligne: 26, colonne: 8 })], nommes: vec![], ligne: 26, colonne: 7 })), ligne: 26, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "appels_multilignes",
        source: "// Appels sur plusieurs lignes, arguments nommés, étalement, virgule finale\nfonction saluer(nom: texte, salutation: texte = \"Bonjour\", repeated: entier = 1) -> texte:\n    retourner salutation + \" \" + nom\nfin\n\nvariable l = [\"Awa\", \"Issa\"]\necrire(\n    saluer(\n        nom = \"Awa\",\n        salutation = \"Salut\",\n    ),\n    saluer(...l),\n)\necrire(saluer(\"X\", repeated = 3))\nvariable calcul = saluer(...[\"B\"], salutation = \"Hey\")\necrire(calcul)\n",
        prog: Programme { instructions: vec![Instr::DeclFonction(DeclFonction { nom: "saluer".to_string(), parametres: vec![Parametre { nom: "nom".to_string(), type_annot: Some(TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 2, colonne: 22 }), defaut: None, variadique: false, ligne: 2, colonne: 17 }, Parametre { nom: "salutation".to_string(), type_annot: Some(TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 2, colonne: 41 }), defaut: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Bonjour".to_string()), ligne: 2, colonne: 49 }))), variadique: false, ligne: 2, colonne: 29 }, Parametre { nom: "repeated".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 2, colonne: 70 }), defaut: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 2, colonne: 79 }))), variadique: false, ligne: 2, colonne: 60 }], type_retour: TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 2, colonne: 85 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "salutation".to_string(), ligne: 3, colonne: 15 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte(" ".to_string()), ligne: 3, colonne: 28 })), ligne: 3, colonne: 26 })), droite: Box::new(Expr::Identifiant(Identifiant { nom: "nom".to_string(), ligne: 3, colonne: 34 })), ligne: 3, colonne: 32 }))), ligne: 3, colonne: 5 })], ligne: 2, colonne: 91 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "l".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Awa".to_string()), ligne: 6, colonne: 15 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Issa".to_string()), ligne: 6, colonne: 22 })], ligne: 6, colonne: 14 }))), constante: false, position_nom: Some((6, 10)), ligne: 6, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 7, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "saluer".to_string(), ligne: 8, colonne: 5 })), arguments: vec![], nommes: vec![("nom".to_string(), Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Awa".to_string()), ligne: 9, colonne: 15 })), ("salutation".to_string(), Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Salut".to_string()), ligne: 10, colonne: 22 }))], ligne: 8, colonne: 11 }), Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "saluer".to_string(), ligne: 12, colonne: 5 })), arguments: vec![Expr::Etalement(Etalement { valeur: Box::new(Expr::Identifiant(Identifiant { nom: "l".to_string(), ligne: 12, colonne: 15 })), ligne: 12, colonne: 12 })], nommes: vec![], ligne: 12, colonne: 11 })], nommes: vec![], ligne: 7, colonne: 7 })), ligne: 7, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 14, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "saluer".to_string(), ligne: 14, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("X".to_string()), ligne: 14, colonne: 15 })], nommes: vec![("repeated".to_string(), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 14, colonne: 31 }))], ligne: 14, colonne: 14 })], nommes: vec![], ligne: 14, colonne: 7 })), ligne: 14, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "calcul".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "saluer".to_string(), ligne: 15, colonne: 19 })), arguments: vec![Expr::Etalement(Etalement { valeur: Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("B".to_string()), ligne: 15, colonne: 30 })], ligne: 15, colonne: 29 })), ligne: 15, colonne: 26 })], nommes: vec![("salutation".to_string(), Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Hey".to_string()), ligne: 15, colonne: 49 }))], ligne: 15, colonne: 25 }))), constante: false, position_nom: Some((15, 10)), ligne: 15, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 16, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "calcul".to_string(), ligne: 16, colonne: 8 })], nommes: vec![], ligne: 16, colonne: 7 })), ligne: 16, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "boucles",
        source: "// Boucles : pour simple, pour à deux variables, tantque, arreter, continuer\nvariable nombres = [1, 2, 3]\npour n dans nombres:\n    si n == 2: continuer\n    ecrire(n)\nfin\npour i, n dans nombres:\n    ecrire(i, n)\nfin\npour cle, valeur dans {\"a\": 1}:\n    ecrire(cle, valeur)\nfin\nvariable compteur = 0\ntantque vrai:\n    compteur += 1\n    si compteur > 3: arreter\nfin\necrire(compteur)\nvariable i = 0\ntantque i < 2:\n    i += 1\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "nombres".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 2, colonne: 21 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 2, colonne: 24 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 2, colonne: 27 })], ligne: 2, colonne: 20 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::Pour(Pour { variable: "n".to_string(), iterable: Box::new(Expr::Identifiant(Identifiant { nom: "nombres".to_string(), ligne: 3, colonne: 13 })), corps: Bloc { instructions: vec![Instr::Si(Si { condition: Box::new(Expr::Binaire(Binaire { op: "==".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "n".to_string(), ligne: 4, colonne: 8 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 4, colonne: 13 })), ligne: 4, colonne: 10 })), alors: Bloc { instructions: vec![Instr::Continuer(Continuer { ligne: 4, colonne: 16 })], ligne: 4, colonne: 16 }, sinon: None, ligne: 4, colonne: 5 }), Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 5, colonne: 5 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "n".to_string(), ligne: 5, colonne: 12 })], nommes: vec![], ligne: 5, colonne: 11 })), ligne: 5, colonne: 5 })], ligne: 3, colonne: 21 }, variable2: None, position_nom: Some((3, 6)), ligne: 3, colonne: 1, position_nom2: None }),
            Instr::Pour(Pour { variable: "i".to_string(), iterable: Box::new(Expr::Identifiant(Identifiant { nom: "nombres".to_string(), ligne: 7, colonne: 16 })), corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 8, colonne: 5 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "i".to_string(), ligne: 8, colonne: 12 }), Expr::Identifiant(Identifiant { nom: "n".to_string(), ligne: 8, colonne: 15 })], nommes: vec![], ligne: 8, colonne: 11 })), ligne: 8, colonne: 5 })], ligne: 7, colonne: 24 }, variable2: Some("n".to_string()), position_nom: Some((7, 6)), ligne: 7, colonne: 1, position_nom2: Some((7, 9)) }),
            Instr::Pour(Pour { variable: "cle".to_string(), iterable: Box::new(Expr::DicoLit(DicoLit { entrees: vec![(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("a".to_string()), ligne: 10, colonne: 24 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 10, colonne: 29 }))], ligne: 10, colonne: 23 })), corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 11, colonne: 5 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "cle".to_string(), ligne: 11, colonne: 12 }), Expr::Identifiant(Identifiant { nom: "valeur".to_string(), ligne: 11, colonne: 17 })], nommes: vec![], ligne: 11, colonne: 11 })), ligne: 11, colonne: 5 })], ligne: 10, colonne: 32 }, variable2: Some("valeur".to_string()), position_nom: Some((10, 6)), ligne: 10, colonne: 1, position_nom2: Some((10, 11)) }),
            Instr::DeclVariable(DeclVariable { nom: "compteur".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 13, colonne: 21 }))), constante: false, position_nom: Some((13, 10)), ligne: 13, colonne: 1 }),
            Instr::TantQue(TantQue { condition: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(true), ligne: 14, colonne: 9 })), corps: Bloc { instructions: vec![Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "compteur".to_string(), ligne: 15, colonne: 5 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 15, colonne: 17 })), op: "+=".to_string(), ligne: 15, colonne: 5 }), Instr::Si(Si { condition: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "compteur".to_string(), ligne: 16, colonne: 8 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 16, colonne: 19 })), ligne: 16, colonne: 17 })), alors: Bloc { instructions: vec![Instr::Arreter(Arreter { ligne: 16, colonne: 22 })], ligne: 16, colonne: 22 }, sinon: None, ligne: 16, colonne: 5 })], ligne: 14, colonne: 14 }, ligne: 14, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 18, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "compteur".to_string(), ligne: 18, colonne: 8 })], nommes: vec![], ligne: 18, colonne: 7 })), ligne: 18, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "i".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 19, colonne: 14 }))), constante: false, position_nom: Some((19, 10)), ligne: 19, colonne: 1 }),
            Instr::TantQue(TantQue { condition: Box::new(Expr::Binaire(Binaire { op: "<".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "i".to_string(), ligne: 20, colonne: 9 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 20, colonne: 13 })), ligne: 20, colonne: 11 })), corps: Bloc { instructions: vec![Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "i".to_string(), ligne: 21, colonne: 5 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 21, colonne: 10 })), op: "+=".to_string(), ligne: 21, colonne: 5 })], ligne: 20, colonne: 15 }, ligne: 20, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "classe_complet",
        source: "// Classe complète : champs, constantes, méthodes, statique, abstraite, décorée\nclasse Forme herite Base:\n    nom: texte\n    constante UNITE = \"cm\"\n    constante NOMBRES: liste<entier> = [1, 2]\n    abstraite fonction aire() -> reel\n    fonction decrire() -> texte:\n        retourner f\"{soi.nom} {soi.aire()} {Forme.UNITE}\"\n    fin\n    statique fonction aide() -> texte:\n        retourner \"aide\"\n    fin\n    @surveiller\n    fonction mesurer() -> entier:\n        retourner 0\n    fin\n    fonction sans_retour(...args: liste<quelconque>):\n        arreter\n    fin\nfin\n\nclasse Vide:\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclClasse(DeclClasse { nom: "Forme".to_string(), parent: Some("Base".to_string()), champs: vec![Champ { nom: "nom".to_string(), type_annot: TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 3, colonne: 10 }, defaut: None, ligne: 3, colonne: 5 }], methodes: vec![DeclFonction { nom: "aire".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "reel".to_string(), params: vec![], ligne: 6, colonne: 34 }, corps: None, decorateurs: vec![], statique: false, abstraite: true, position_nom: Some((6, 24)), ligne: 6, colonne: 15 }, DeclFonction { nom: "decrire".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 7, colonne: 27 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::TexteFormate(TexteFormate { parties: vec![PartieAst::Code(Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "soi".to_string(), ligne: 8, colonne: 22 })), nom: "nom".to_string(), ligne: 8, colonne: 26 }))), PartieAst::Texte(" ".to_string()), PartieAst::Code(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "soi".to_string(), ligne: 8, colonne: 32 })), nom: "aire".to_string(), ligne: 8, colonne: 36 })), arguments: vec![], nommes: vec![], ligne: 8, colonne: 40 }))), PartieAst::Texte(" ".to_string()), PartieAst::Code(Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "Forme".to_string(), ligne: 8, colonne: 45 })), nom: "UNITE".to_string(), ligne: 8, colonne: 51 })))], ligne: 8, colonne: 19 }))), ligne: 8, colonne: 9 })], ligne: 7, colonne: 33 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((7, 14)), ligne: 7, colonne: 5 }, DeclFonction { nom: "aide".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 10, colonne: 33 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("aide".to_string()), ligne: 11, colonne: 19 }))), ligne: 11, colonne: 9 })], ligne: 10, colonne: 39 }), decorateurs: vec![], statique: true, abstraite: false, position_nom: Some((10, 23)), ligne: 10, colonne: 14 }, DeclFonction { nom: "mesurer".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 14, colonne: 27 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 15, colonne: 19 }))), ligne: 15, colonne: 9 })], ligne: 14, colonne: 34 }), decorateurs: vec![Expr::Identifiant(Identifiant { nom: "surveiller".to_string(), ligne: 13, colonne: 6 })], statique: false, abstraite: false, position_nom: Some((14, 14)), ligne: 14, colonne: 5 }, DeclFonction { nom: "sans_retour".to_string(), parametres: vec![Parametre { nom: "args".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "quelconque".to_string(), params: vec![], ligne: 17, colonne: 41 }], ligne: 17, colonne: 35 }), defaut: None, variadique: true, ligne: 17, colonne: 29 }], type_retour: TypeAnnot { nom: "rien".to_string(), params: vec![], ligne: 17, colonne: 14 }, corps: Some(Bloc { instructions: vec![Instr::Arreter(Arreter { ligne: 18, colonne: 9 })], ligne: 17, colonne: 54 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((17, 14)), ligne: 17, colonne: 5 }], constantes: vec![DeclVariable { nom: "UNITE".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("cm".to_string()), ligne: 4, colonne: 23 }))), constante: true, position_nom: Some((4, 15)), ligne: 4, colonne: 5 }, DeclVariable { nom: "NOMBRES".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 30 }], ligne: 5, colonne: 24 }), valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 5, colonne: 41 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 5, colonne: 44 })], ligne: 5, colonne: 40 }))), constante: true, position_nom: Some((5, 15)), ligne: 5, colonne: 5 }], position_nom: Some((2, 8)), ligne: 2, colonne: 1 }),
            Instr::DeclClasse(DeclClasse { nom: "Vide".to_string(), parent: None, champs: vec![], methodes: vec![], constantes: vec![], position_nom: Some((22, 8)), ligne: 22, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "collections_multilignes",
        source: "// Listes et dictionnaires multilignes, virgules finales\nvariable liste = [\n    1,\n    2,\n    3,\n]\nvariable dico = {\n    \"a\": 1,\n    \"b\": 2,\n}\nvariable imbrique = [\n    [1, 2],\n    {\"cle\": [3, 4]},\n    [[5], {\"x\": 6}],\n]\nvariable vide = []\nvariable vide_dico = {}\necrire(liste, dico, imbrique, vide, vide_dico)\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "liste".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 3, colonne: 5 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 4, colonne: 5 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 5, colonne: 5 })], ligne: 2, colonne: 18 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "dico".to_string(), type_annot: None, valeur: Some(Box::new(Expr::DicoLit(DicoLit { entrees: vec![(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("a".to_string()), ligne: 8, colonne: 5 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 8, colonne: 10 })), (Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("b".to_string()), ligne: 9, colonne: 5 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 9, colonne: 10 }))], ligne: 7, colonne: 17 }))), constante: false, position_nom: Some((7, 10)), ligne: 7, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "imbrique".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 12, colonne: 6 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 12, colonne: 9 })], ligne: 12, colonne: 5 }), Expr::DicoLit(DicoLit { entrees: vec![(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("cle".to_string()), ligne: 13, colonne: 6 }), Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 13, colonne: 14 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("4".to_string()), ligne: 13, colonne: 17 })], ligne: 13, colonne: 13 }))], ligne: 13, colonne: 5 }), Expr::ListeLit(ListeLit { elements: vec![Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("5".to_string()), ligne: 14, colonne: 7 })], ligne: 14, colonne: 6 }), Expr::DicoLit(DicoLit { entrees: vec![(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("x".to_string()), ligne: 14, colonne: 12 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("6".to_string()), ligne: 14, colonne: 17 }))], ligne: 14, colonne: 11 })], ligne: 14, colonne: 5 })], ligne: 11, colonne: 21 }))), constante: false, position_nom: Some((11, 10)), ligne: 11, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "vide".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![], ligne: 16, colonne: 17 }))), constante: false, position_nom: Some((16, 10)), ligne: 16, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "vide_dico".to_string(), type_annot: None, valeur: Some(Box::new(Expr::DicoLit(DicoLit { entrees: vec![], ligne: 17, colonne: 22 }))), constante: false, position_nom: Some((17, 10)), ligne: 17, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 18, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "liste".to_string(), ligne: 18, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "dico".to_string(), ligne: 18, colonne: 15 }), Expr::Identifiant(Identifiant { nom: "imbrique".to_string(), ligne: 18, colonne: 21 }), Expr::Identifiant(Identifiant { nom: "vide".to_string(), ligne: 18, colonne: 31 }), Expr::Identifiant(Identifiant { nom: "vide_dico".to_string(), ligne: 18, colonne: 37 })], nommes: vec![], ligne: 18, colonne: 7 })), ligne: 18, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "commentaires_et_mots",
        source: "// Commentaires, mots-clés spéciaux\n// en première ligne, puis :\necrire(1)  // en fin de ligne\nclasse Enfant herite Parent:\n    fonction voir() -> texte:\n        retourner f\"{parent}\"\n    fin\nfin\necrire(vrai, faux, nul)\n",
        prog: Programme { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 3, colonne: 1 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 3, colonne: 8 })], nommes: vec![], ligne: 3, colonne: 7 })), ligne: 3, colonne: 1 }),
            Instr::DeclClasse(DeclClasse { nom: "Enfant".to_string(), parent: Some("Parent".to_string()), champs: vec![], methodes: vec![DeclFonction { nom: "voir".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 5, colonne: 24 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::TexteFormate(TexteFormate { parties: vec![PartieAst::Code(Box::new(Expr::Identifiant(Identifiant { nom: "parent".to_string(), ligne: 6, colonne: 22 })))], ligne: 6, colonne: 19 }))), ligne: 6, colonne: 9 })], ligne: 5, colonne: 30 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((5, 14)), ligne: 5, colonne: 5 }], constantes: vec![], position_nom: Some((4, 8)), ligne: 4, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 9, colonne: 1 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(true), ligne: 9, colonne: 8 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(false), ligne: 9, colonne: 14 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Nul, ligne: 9, colonne: 20 })], nommes: vec![], ligne: 9, colonne: 7 })), ligne: 9, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas
}

fn valide_1() -> Vec<CasValide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasValide {
        nom: "decorateurs",
        source: "// Décorateurs : un ou plusieurs @devant une fonction\n@chrono\n@debug\nfonction somme(...nombres: liste<entier>) -> entier:\n    retourner 0\nfin\n\n@identite\nfonction id(x: quelconque) -> quelconque:\n    retourner x\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclFonction(DeclFonction { nom: "somme".to_string(), parametres: vec![Parametre { nom: "nombres".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 4, colonne: 34 }], ligne: 4, colonne: 28 }), defaut: None, variadique: true, ligne: 4, colonne: 19 }], type_retour: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 4, colonne: 46 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 5, colonne: 15 }))), ligne: 5, colonne: 5 })], ligne: 4, colonne: 53 }), decorateurs: vec![Expr::Identifiant(Identifiant { nom: "chrono".to_string(), ligne: 2, colonne: 2 }), Expr::Identifiant(Identifiant { nom: "debug".to_string(), ligne: 3, colonne: 2 })], statique: false, abstraite: false, position_nom: Some((4, 10)), ligne: 4, colonne: 1 }),
            Instr::DeclFonction(DeclFonction { nom: "id".to_string(), parametres: vec![Parametre { nom: "x".to_string(), type_annot: Some(TypeAnnot { nom: "quelconque".to_string(), params: vec![], ligne: 9, colonne: 16 }), defaut: None, variadique: false, ligne: 9, colonne: 13 }], type_retour: TypeAnnot { nom: "quelconque".to_string(), params: vec![], ligne: 9, colonne: 31 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 10, colonne: 15 }))), ligne: 10, colonne: 5 })], ligne: 9, colonne: 42 }), decorateurs: vec![Expr::Identifiant(Identifiant { nom: "identite".to_string(), ligne: 8, colonne: 2 })], statique: false, abstraite: false, position_nom: Some((9, 10)), ligne: 9, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "enumeration",
        source: "// Énumérations, sur une ou plusieurs lignes\nenumeration Petit: UN, DEUX fin\nenumeration Grand:\n    ROUGE,\n    VERT,\n    BLEU,\nfin\n\nvariable g = Grand.VERT\necrire(g, g.nom, g.indice, Grand.valeurs)\nselon g:\n    cas Grand.ROUGE:\n        ecrire(\"rouge\")\n    cas Grand.VERT, Grand.BLEU:\n        ecrire(\"froid\")\n    sinon:\n        ecrire(\"autre\")\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclEnum(DeclEnum { nom: "Petit".to_string(), valeurs: vec!["UN".to_string(), "DEUX".to_string()], positions: vec![(2, 20), (2, 24)], position_nom: Some((2, 13)), ligne: 2, colonne: 1 }),
            Instr::DeclEnum(DeclEnum { nom: "Grand".to_string(), valeurs: vec!["ROUGE".to_string(), "VERT".to_string(), "BLEU".to_string()], positions: vec![(4, 5), (5, 5), (6, 5)], position_nom: Some((3, 13)), ligne: 3, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "g".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "Grand".to_string(), ligne: 9, colonne: 14 })), nom: "VERT".to_string(), ligne: 9, colonne: 20 }))), constante: false, position_nom: Some((9, 10)), ligne: 9, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 10, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "g".to_string(), ligne: 10, colonne: 8 }), Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "g".to_string(), ligne: 10, colonne: 11 })), nom: "nom".to_string(), ligne: 10, colonne: 13 }), Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "g".to_string(), ligne: 10, colonne: 18 })), nom: "indice".to_string(), ligne: 10, colonne: 20 }), Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "Grand".to_string(), ligne: 10, colonne: 28 })), nom: "valeurs".to_string(), ligne: 10, colonne: 34 })], nommes: vec![], ligne: 10, colonne: 7 })), ligne: 10, colonne: 1 }),
            Instr::Selon(Selon { sujet: Box::new(Expr::Identifiant(Identifiant { nom: "g".to_string(), ligne: 11, colonne: 7 })), cas: vec![Cas { valeurs: vec![Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "Grand".to_string(), ligne: 12, colonne: 9 })), nom: "ROUGE".to_string(), ligne: 12, colonne: 15 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 13, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("rouge".to_string()), ligne: 13, colonne: 16 })], nommes: vec![], ligne: 13, colonne: 15 })), ligne: 13, colonne: 9 })], ligne: 12, colonne: 21 }, ligne: 12, colonne: 5 }, Cas { valeurs: vec![Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "Grand".to_string(), ligne: 14, colonne: 9 })), nom: "VERT".to_string(), ligne: 14, colonne: 15 }), Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "Grand".to_string(), ligne: 14, colonne: 21 })), nom: "BLEU".to_string(), ligne: 14, colonne: 27 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 15, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("froid".to_string()), ligne: 15, colonne: 16 })], nommes: vec![], ligne: 15, colonne: 15 })), ligne: 15, colonne: 9 })], ligne: 14, colonne: 32 }, ligne: 14, colonne: 5 }], sinon: Some(Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 17, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("autre".to_string()), ligne: 17, colonne: 16 })], nommes: vec![], ligne: 17, colonne: 15 })), ligne: 17, colonne: 9 })], ligne: 16, colonne: 11 }), ligne: 11, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "environnements",
        source: "// Les retours à la ligne sont ignorés à l'intérieur de ( ) [ ] { }\nvariable total = (\n    1 +\n    2 +\n    3\n)\nvariable liste = [\n    1,\n    2,\n]\necrire(\n    total,\n    liste[\n        0\n    ],\n)\nsi (\n    total > 0\n    et liste.longueur() > 0\n):\n    ecrire(\"oui\")\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "total".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 3, colonne: 5 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 4, colonne: 5 })), ligne: 3, colonne: 7 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 5, colonne: 5 })), ligne: 4, colonne: 7 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "liste".to_string(), type_annot: None, valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 8, colonne: 5 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 9, colonne: 5 })], ligne: 7, colonne: 18 }))), constante: false, position_nom: Some((7, 10)), ligne: 7, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 11, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "total".to_string(), ligne: 12, colonne: 5 }), Expr::Index(Index { cible: Box::new(Expr::Identifiant(Identifiant { nom: "liste".to_string(), ligne: 13, colonne: 5 })), index: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 14, colonne: 9 })), ligne: 13, colonne: 10 })], nommes: vec![], ligne: 11, colonne: 7 })), ligne: 11, colonne: 1 }),
            Instr::Si(Si { condition: Box::new(Expr::Logique(Logique { op: "et".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "total".to_string(), ligne: 18, colonne: 5 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 18, colonne: 13 })), ligne: 18, colonne: 11 })), droite: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "liste".to_string(), ligne: 19, colonne: 8 })), nom: "longueur".to_string(), ligne: 19, colonne: 14 })), arguments: vec![], nommes: vec![], ligne: 19, colonne: 22 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 19, colonne: 27 })), ligne: 19, colonne: 25 })), ligne: 19, colonne: 5 })), alors: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 21, colonne: 5 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("oui".to_string()), ligne: 21, colonne: 12 })], nommes: vec![], ligne: 21, colonne: 11 })), ligne: 21, colonne: 5 })], ligne: 20, colonne: 3 }, sinon: None, ligne: 17, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "essayer_complet",
        source: "// essayer : plusieurs clauses typées, enfin, lever\nclasse MonErreur herite Erreur:\n    code: entier\nfin\n\nfonction aller() -> entier:\n    essayer:\n        lever MonErreur(\"échec\", 7)\n    attraper MonErreur e:\n        ecrire(e.message, e.code)\n    attraper e:\n        ecrire(\"autre\", e.message)\n    enfin:\n        ecrire(\"fin\")\n    fin\n    retourner 0\nfin\n\nessayer:\n    ecrire(1)\nenfin:\n    ecrire(\"toujours\")\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclClasse(DeclClasse { nom: "MonErreur".to_string(), parent: Some("Erreur".to_string()), champs: vec![Champ { nom: "code".to_string(), type_annot: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 3, colonne: 11 }, defaut: None, ligne: 3, colonne: 5 }], methodes: vec![], constantes: vec![], position_nom: Some((2, 8)), ligne: 2, colonne: 1 }),
            Instr::DeclFonction(DeclFonction { nom: "aller".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 6, colonne: 21 }, corps: Some(Bloc { instructions: vec![Instr::Essayer(Essayer { corps: Bloc { instructions: vec![Instr::Lever(Lever { valeur: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "MonErreur".to_string(), ligne: 8, colonne: 15 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("échec".to_string()), ligne: 8, colonne: 25 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("7".to_string()), ligne: 8, colonne: 34 })], nommes: vec![], ligne: 8, colonne: 24 })), ligne: 8, colonne: 9 })], ligne: 7, colonne: 13 }, clauses: vec![Attraper { variable: "e".to_string(), type_annot: Some(TypeAnnot { nom: "MonErreur".to_string(), params: vec![], ligne: 9, colonne: 14 }), corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 10, colonne: 9 })), arguments: vec![Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "e".to_string(), ligne: 10, colonne: 16 })), nom: "message".to_string(), ligne: 10, colonne: 18 }), Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "e".to_string(), ligne: 10, colonne: 27 })), nom: "code".to_string(), ligne: 10, colonne: 29 })], nommes: vec![], ligne: 10, colonne: 15 })), ligne: 10, colonne: 9 })], ligne: 9, colonne: 26 }, position_nom: Some((9, 24)), ligne: 9, colonne: 5 }, Attraper { variable: "e".to_string(), type_annot: None, corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 12, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("autre".to_string()), ligne: 12, colonne: 16 }), Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "e".to_string(), ligne: 12, colonne: 25 })), nom: "message".to_string(), ligne: 12, colonne: 27 })], nommes: vec![], ligne: 12, colonne: 15 })), ligne: 12, colonne: 9 })], ligne: 11, colonne: 16 }, position_nom: Some((11, 14)), ligne: 11, colonne: 5 }], enfin: Some(Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 14, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("fin".to_string()), ligne: 14, colonne: 16 })], nommes: vec![], ligne: 14, colonne: 15 })), ligne: 14, colonne: 9 })], ligne: 13, colonne: 11 }), ligne: 7, colonne: 5 }), Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 16, colonne: 15 }))), ligne: 16, colonne: 5 })], ligne: 6, colonne: 28 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((6, 10)), ligne: 6, colonne: 1 }),
            Instr::Essayer(Essayer { corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 20, colonne: 5 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 20, colonne: 12 })], nommes: vec![], ligne: 20, colonne: 11 })), ligne: 20, colonne: 5 })], ligne: 19, colonne: 9 }, clauses: vec![], enfin: Some(Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 22, colonne: 5 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("toujours".to_string()), ligne: 22, colonne: 12 })], nommes: vec![], ligne: 22, colonne: 11 })), ligne: 22, colonne: 5 })], ligne: 21, colonne: 7 }), ligne: 19, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "expressions",
        source: "// Précérences et formes d'expressions\nvariable a = -3 + +4 * 2 - - -1\nvariable b = non vrai ou non faux et vrai\nvariable c = 1 + 2 * 3 % 4 / 5\nvariable d = 1 .. 10\nvariable e = nul ?? \"défaut\"\nvariable f = si a > 0 alors \"positif\" sinon \"négatif\"\nvariable g = (1 + 2) * (3 - 4)\necrire(a, b, c, d, e, f, g)\nvariable h = a > 1 et b < 2 ou non c\necrire(h, -(a + b) % 2 ?? 0)\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "a".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "-".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Unaire(Unaire { op: "-".to_string(), operande: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 2, colonne: 15 })), ligne: 2, colonne: 14 })), droite: Box::new(Expr::Binaire(Binaire { op: "*".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("4".to_string()), ligne: 2, colonne: 20 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 2, colonne: 24 })), ligne: 2, colonne: 22 })), ligne: 2, colonne: 17 })), droite: Box::new(Expr::Unaire(Unaire { op: "-".to_string(), operande: Box::new(Expr::Unaire(Unaire { op: "-".to_string(), operande: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 2, colonne: 31 })), ligne: 2, colonne: 30 })), ligne: 2, colonne: 28 })), ligne: 2, colonne: 26 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "b".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Logique(Logique { op: "ou".to_string(), gauche: Box::new(Expr::Unaire(Unaire { op: "non".to_string(), operande: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(true), ligne: 3, colonne: 18 })), ligne: 3, colonne: 14 })), droite: Box::new(Expr::Logique(Logique { op: "et".to_string(), gauche: Box::new(Expr::Unaire(Unaire { op: "non".to_string(), operande: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(false), ligne: 3, colonne: 30 })), ligne: 3, colonne: 26 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(true), ligne: 3, colonne: 38 })), ligne: 3, colonne: 35 })), ligne: 3, colonne: 23 }))), constante: false, position_nom: Some((3, 10)), ligne: 3, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "c".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 4, colonne: 14 })), droite: Box::new(Expr::Binaire(Binaire { op: "/".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "%".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "*".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 4, colonne: 18 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 4, colonne: 22 })), ligne: 4, colonne: 20 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("4".to_string()), ligne: 4, colonne: 26 })), ligne: 4, colonne: 24 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("5".to_string()), ligne: 4, colonne: 30 })), ligne: 4, colonne: 28 })), ligne: 4, colonne: 16 }))), constante: false, position_nom: Some((4, 10)), ligne: 4, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "d".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "..".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 5, colonne: 14 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("10".to_string()), ligne: 5, colonne: 19 })), ligne: 5, colonne: 16 }))), constante: false, position_nom: Some((5, 10)), ligne: 5, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "e".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "??".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Nul, ligne: 6, colonne: 14 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("défaut".to_string()), ligne: 6, colonne: 21 })), ligne: 6, colonne: 18 }))), constante: false, position_nom: Some((6, 10)), ligne: 6, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "f".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Conditionnelle(Conditionnelle { condition: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 7, colonne: 17 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 7, colonne: 21 })), ligne: 7, colonne: 19 })), alors: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("positif".to_string()), ligne: 7, colonne: 29 })), sinon: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("négatif".to_string()), ligne: 7, colonne: 45 })), ligne: 7, colonne: 14 }))), constante: false, position_nom: Some((7, 10)), ligne: 7, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "g".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "*".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 8, colonne: 15 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 8, colonne: 19 })), ligne: 8, colonne: 17 })), droite: Box::new(Expr::Binaire(Binaire { op: "-".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 8, colonne: 25 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("4".to_string()), ligne: 8, colonne: 29 })), ligne: 8, colonne: 27 })), ligne: 8, colonne: 22 }))), constante: false, position_nom: Some((8, 10)), ligne: 8, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 9, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 9, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 9, colonne: 11 }), Expr::Identifiant(Identifiant { nom: "c".to_string(), ligne: 9, colonne: 14 }), Expr::Identifiant(Identifiant { nom: "d".to_string(), ligne: 9, colonne: 17 }), Expr::Identifiant(Identifiant { nom: "e".to_string(), ligne: 9, colonne: 20 }), Expr::Identifiant(Identifiant { nom: "f".to_string(), ligne: 9, colonne: 23 }), Expr::Identifiant(Identifiant { nom: "g".to_string(), ligne: 9, colonne: 26 })], nommes: vec![], ligne: 9, colonne: 7 })), ligne: 9, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "h".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Logique(Logique { op: "ou".to_string(), gauche: Box::new(Expr::Logique(Logique { op: "et".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 10, colonne: 14 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 10, colonne: 18 })), ligne: 10, colonne: 16 })), droite: Box::new(Expr::Binaire(Binaire { op: "<".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 10, colonne: 23 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 10, colonne: 27 })), ligne: 10, colonne: 25 })), ligne: 10, colonne: 20 })), droite: Box::new(Expr::Unaire(Unaire { op: "non".to_string(), operande: Box::new(Expr::Identifiant(Identifiant { nom: "c".to_string(), ligne: 10, colonne: 36 })), ligne: 10, colonne: 32 })), ligne: 10, colonne: 29 }))), constante: false, position_nom: Some((10, 10)), ligne: 10, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 11, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "h".to_string(), ligne: 11, colonne: 8 }), Expr::Binaire(Binaire { op: "??".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "%".to_string(), gauche: Box::new(Expr::Unaire(Unaire { op: "-".to_string(), operande: Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 11, colonne: 13 })), droite: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 11, colonne: 17 })), ligne: 11, colonne: 15 })), ligne: 11, colonne: 11 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 11, colonne: 22 })), ligne: 11, colonne: 20 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 11, colonne: 27 })), ligne: 11, colonne: 24 })], nommes: vec![], ligne: 11, colonne: 7 })), ligne: 11, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "fonction_anonyme_formes",
        source: "// Les trois formes de fonction anonyme\nvariable double = fonction(x: entier) -> entier: retourner x * 2\necrire(double(2))\n\nvariable somme = fonction(a: entier, b: entier):\n    variable r = a + b\n    retourner r\nfin\necrire(somme(1, 2))\n\nvariable message = fonction(texte: texte): si longueur(texte) > 0: ecrire(texte)\nmessage(\"bonjour\")\n\nvariable sans_type = fonction(x): x\necrire(sans_type(3))\n\nvariable avec_defaut = fonction(a: entier, b: entier = 2) -> entier: retourner a + b\necrire(avec_defaut(1), avec_defaut(1, 5))\n\nvariable variadique = fonction(...args: liste<entier>) -> entier: retourner longueur(args)\necrire(variadique(1, 2, 3))\n\nvariable typage = fonction(a: entier) -> fonction<entier, texte>: retourner fonction(x: entier) -> texte: retourner texte(x)\necrire(typage(1)(2))\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "double".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "x".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 2, colonne: 31 }), defaut: None, variadique: false, ligne: 2, colonne: 28 }], type_retour: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 2, colonne: 42 }), corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Binaire(Binaire { op: "*".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 2, colonne: 60 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 2, colonne: 64 })), ligne: 2, colonne: 62 }))), ligne: 2, colonne: 50 })], ligne: 2, colonne: 50 }), expression: None, ligne: 2, colonne: 19 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 3, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "double".to_string(), ligne: 3, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 3, colonne: 15 })], nommes: vec![], ligne: 3, colonne: 14 })], nommes: vec![], ligne: 3, colonne: 7 })), ligne: 3, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "somme".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "a".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 30 }), defaut: None, variadique: false, ligne: 5, colonne: 27 }, Parametre { nom: "b".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 41 }), defaut: None, variadique: false, ligne: 5, colonne: 38 }], type_retour: None, corps: Some(Bloc { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "r".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 6, colonne: 18 })), droite: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 6, colonne: 22 })), ligne: 6, colonne: 20 }))), constante: false, position_nom: Some((6, 14)), ligne: 6, colonne: 5 }), Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Identifiant(Identifiant { nom: "r".to_string(), ligne: 7, colonne: 15 }))), ligne: 7, colonne: 5 })], ligne: 5, colonne: 49 }), expression: None, ligne: 5, colonne: 18 }))), constante: false, position_nom: Some((5, 10)), ligne: 5, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 9, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "somme".to_string(), ligne: 9, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 9, colonne: 14 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 9, colonne: 17 })], nommes: vec![], ligne: 9, colonne: 13 })], nommes: vec![], ligne: 9, colonne: 7 })), ligne: 9, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "message".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "texte".to_string(), type_annot: Some(TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 11, colonne: 36 }), defaut: None, variadique: false, ligne: 11, colonne: 29 }], type_retour: None, corps: Some(Bloc { instructions: vec![Instr::Si(Si { condition: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "longueur".to_string(), ligne: 11, colonne: 47 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "texte".to_string(), ligne: 11, colonne: 56 })], nommes: vec![], ligne: 11, colonne: 55 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 11, colonne: 65 })), ligne: 11, colonne: 63 })), alors: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 11, colonne: 68 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "texte".to_string(), ligne: 11, colonne: 75 })], nommes: vec![], ligne: 11, colonne: 74 })), ligne: 11, colonne: 68 })], ligne: 11, colonne: 68 }, sinon: None, ligne: 11, colonne: 44 })], ligne: 11, colonne: 44 }), expression: None, ligne: 11, colonne: 20 }))), constante: false, position_nom: Some((11, 10)), ligne: 11, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "message".to_string(), ligne: 12, colonne: 1 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("bonjour".to_string()), ligne: 12, colonne: 9 })], nommes: vec![], ligne: 12, colonne: 8 })), ligne: 12, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "sans_type".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "x".to_string(), type_annot: None, defaut: None, variadique: false, ligne: 14, colonne: 31 }], type_retour: None, corps: None, expression: Some(Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 14, colonne: 35 }))), ligne: 14, colonne: 22 }))), constante: false, position_nom: Some((14, 10)), ligne: 14, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 15, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "sans_type".to_string(), ligne: 15, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 15, colonne: 18 })], nommes: vec![], ligne: 15, colonne: 17 })], nommes: vec![], ligne: 15, colonne: 7 })), ligne: 15, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "avec_defaut".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "a".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 17, colonne: 36 }), defaut: None, variadique: false, ligne: 17, colonne: 33 }, Parametre { nom: "b".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 17, colonne: 47 }), defaut: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 17, colonne: 56 }))), variadique: false, ligne: 17, colonne: 44 }], type_retour: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 17, colonne: 62 }), corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 17, colonne: 80 })), droite: Box::new(Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 17, colonne: 84 })), ligne: 17, colonne: 82 }))), ligne: 17, colonne: 70 })], ligne: 17, colonne: 70 }), expression: None, ligne: 17, colonne: 24 }))), constante: false, position_nom: Some((17, 10)), ligne: 17, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 18, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "avec_defaut".to_string(), ligne: 18, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 18, colonne: 20 })], nommes: vec![], ligne: 18, colonne: 19 }), Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "avec_defaut".to_string(), ligne: 18, colonne: 24 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 18, colonne: 36 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("5".to_string()), ligne: 18, colonne: 39 })], nommes: vec![], ligne: 18, colonne: 35 })], nommes: vec![], ligne: 18, colonne: 7 })), ligne: 18, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "variadique".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "args".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 20, colonne: 47 }], ligne: 20, colonne: 41 }), defaut: None, variadique: true, ligne: 20, colonne: 35 }], type_retour: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 20, colonne: 59 }), corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "longueur".to_string(), ligne: 20, colonne: 77 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "args".to_string(), ligne: 20, colonne: 86 })], nommes: vec![], ligne: 20, colonne: 85 }))), ligne: 20, colonne: 67 })], ligne: 20, colonne: 67 }), expression: None, ligne: 20, colonne: 23 }))), constante: false, position_nom: Some((20, 10)), ligne: 20, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 21, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "variadique".to_string(), ligne: 21, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 21, colonne: 19 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 21, colonne: 22 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 21, colonne: 25 })], nommes: vec![], ligne: 21, colonne: 18 })], nommes: vec![], ligne: 21, colonne: 7 })), ligne: 21, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "typage".to_string(), type_annot: None, valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "a".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 23, colonne: 31 }), defaut: None, variadique: false, ligne: 23, colonne: 28 }], type_retour: Some(TypeAnnot { nom: "fonction".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 23, colonne: 51 }, TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 23, colonne: 59 }], ligne: 23, colonne: 42 }), corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "x".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 23, colonne: 89 }), defaut: None, variadique: false, ligne: 23, colonne: 86 }], type_retour: Some(TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 23, colonne: 100 }), corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "texte".to_string(), ligne: 23, colonne: 117 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 23, colonne: 123 })], nommes: vec![], ligne: 23, colonne: 122 }))), ligne: 23, colonne: 107 })], ligne: 23, colonne: 107 }), expression: None, ligne: 23, colonne: 77 }))), ligne: 23, colonne: 67 })], ligne: 23, colonne: 67 }), expression: None, ligne: 23, colonne: 19 }))), constante: false, position_nom: Some((23, 10)), ligne: 23, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 24, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "typage".to_string(), ligne: 24, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 24, colonne: 15 })], nommes: vec![], ligne: 24, colonne: 14 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 24, colonne: 18 })], nommes: vec![], ligne: 24, colonne: 17 })], nommes: vec![], ligne: 24, colonne: 7 })), ligne: 24, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas
}

fn valide_2() -> Vec<CasValide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasValide {
        nom: "importer_formes",
        source: "// importer / depuis (le parseur ne résout pas les chemins)\nimporter \"maths.nck\"\nimporter \"outils.nck\" comme outils\ndepuis \"maths.nck\" importer Racine, PI\ndepuis \"boite.nck\" importer a\n",
        prog: Programme { instructions: vec![Instr::Importer(Importer { chemin: "maths.nck".to_string(), alias: None, noms: None, ligne: 2, colonne: 1 }),
            Instr::Importer(Importer { chemin: "outils.nck".to_string(), alias: Some("outils".to_string()), noms: None, ligne: 3, colonne: 1 }),
            Instr::Importer(Importer { chemin: "maths.nck".to_string(), alias: None, noms: Some(vec!["Racine".to_string(), "PI".to_string()]), ligne: 4, colonne: 1 }),
            Instr::Importer(Importer { chemin: "boite.nck".to_string(), alias: None, noms: Some(vec!["a".to_string()]), ligne: 5, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "nombres",
        source: "// Nombres : entiers illimités, séparateurs, réels, exponentielles\nvariable geant = 123456789012345678901234567890\nvariable separes = 1_000_000\nvariable reel = 3.14\nvariable expo = 1e10\nvariable petit = 0.0001\nvariable zero = 0.0\necrire(geant, separes, reel, expo, petit, zero)\necrire(-geant, -reel)\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "geant".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("123456789012345678901234567890".to_string()), ligne: 2, colonne: 18 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "separes".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1000000".to_string()), ligne: 3, colonne: 20 }))), constante: false, position_nom: Some((3, 10)), ligne: 3, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "reel".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Reel(3.14f64), ligne: 4, colonne: 17 }))), constante: false, position_nom: Some((4, 10)), ligne: 4, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "expo".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Reel(10000000000.0f64), ligne: 5, colonne: 17 }))), constante: false, position_nom: Some((5, 10)), ligne: 5, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "petit".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Reel(0.0001f64), ligne: 6, colonne: 18 }))), constante: false, position_nom: Some((6, 10)), ligne: 6, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "zero".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Reel(0.0f64), ligne: 7, colonne: 17 }))), constante: false, position_nom: Some((7, 10)), ligne: 7, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 8, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "geant".to_string(), ligne: 8, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "separes".to_string(), ligne: 8, colonne: 15 }), Expr::Identifiant(Identifiant { nom: "reel".to_string(), ligne: 8, colonne: 24 }), Expr::Identifiant(Identifiant { nom: "expo".to_string(), ligne: 8, colonne: 30 }), Expr::Identifiant(Identifiant { nom: "petit".to_string(), ligne: 8, colonne: 36 }), Expr::Identifiant(Identifiant { nom: "zero".to_string(), ligne: 8, colonne: 43 })], nommes: vec![], ligne: 8, colonne: 7 })), ligne: 8, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 9, colonne: 1 })), arguments: vec![Expr::Unaire(Unaire { op: "-".to_string(), operande: Box::new(Expr::Identifiant(Identifiant { nom: "geant".to_string(), ligne: 9, colonne: 9 })), ligne: 9, colonne: 8 }), Expr::Unaire(Unaire { op: "-".to_string(), operande: Box::new(Expr::Identifiant(Identifiant { nom: "reel".to_string(), ligne: 9, colonne: 17 })), ligne: 9, colonne: 16 })], nommes: vec![], ligne: 9, colonne: 7 })), ligne: 9, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "ponctuation",
        source: "// Points-virgules et instructions sur la même ligne\nvariable a = 1; variable b = 2; ecrire(a, b)\nsi vrai: ecrire(\"court\")\nsinon: ecrire(\"long\")\ntantque a < 3: a += 1; ecrire(a)\npour i dans 0..2: ecrire(i)\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "a".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 2, colonne: 14 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "b".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 2, colonne: 30 }))), constante: false, position_nom: Some((2, 26)), ligne: 2, colonne: 17 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 2, colonne: 33 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 2, colonne: 40 }), Expr::Identifiant(Identifiant { nom: "b".to_string(), ligne: 2, colonne: 43 })], nommes: vec![], ligne: 2, colonne: 39 })), ligne: 2, colonne: 33 }),
            Instr::Si(Si { condition: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(true), ligne: 3, colonne: 4 })), alors: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 3, colonne: 10 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("court".to_string()), ligne: 3, colonne: 17 })], nommes: vec![], ligne: 3, colonne: 16 })), ligne: 3, colonne: 10 })], ligne: 3, colonne: 10 }, sinon: Some(BrancheSinon::Bloc(Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 4, colonne: 8 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("long".to_string()), ligne: 4, colonne: 15 })], nommes: vec![], ligne: 4, colonne: 14 })), ligne: 4, colonne: 8 })], ligne: 4, colonne: 8 })), ligne: 3, colonne: 1 }),
            Instr::TantQue(TantQue { condition: Box::new(Expr::Binaire(Binaire { op: "<".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 5, colonne: 9 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 5, colonne: 13 })), ligne: 5, colonne: 11 })), corps: Bloc { instructions: vec![Instr::Affectation(Affectation { cible: Box::new(Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 5, colonne: 16 })), valeur: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 5, colonne: 21 })), op: "+=".to_string(), ligne: 5, colonne: 16 })], ligne: 5, colonne: 16 }, ligne: 5, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 5, colonne: 24 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "a".to_string(), ligne: 5, colonne: 31 })], nommes: vec![], ligne: 5, colonne: 30 })), ligne: 5, colonne: 24 }),
            Instr::Pour(Pour { variable: "i".to_string(), iterable: Box::new(Expr::Binaire(Binaire { op: "..".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 6, colonne: 13 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 6, colonne: 16 })), ligne: 6, colonne: 14 })), corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 6, colonne: 19 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "i".to_string(), ligne: 6, colonne: 26 })], nommes: vec![], ligne: 6, colonne: 25 })), ligne: 6, colonne: 19 })], ligne: 6, colonne: 19 }, variable2: None, position_nom: Some((6, 6)), ligne: 6, colonne: 1, position_nom2: None })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "retourner_formes",
        source: "// Formes de `retourner`\nfonction sans() -> rien:\n    retourner\nfin\nfonction un(x: entier) -> entier:\n    retourner x;\nfin\nfonction deux() -> liste<entier>:\n    retourner 1, 2\nfin\nfonction trois(x: entier) -> entier:\n    si x > 0: retourner 1\n    sinon: retourner 0\nfin\necrire(sans(), un(1), deux(), trois(2))\n",
        prog: Programme { instructions: vec![Instr::DeclFonction(DeclFonction { nom: "sans".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "rien".to_string(), params: vec![], ligne: 2, colonne: 20 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: None, ligne: 3, colonne: 5 })], ligne: 2, colonne: 25 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclFonction(DeclFonction { nom: "un".to_string(), parametres: vec![Parametre { nom: "x".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 16 }), defaut: None, variadique: false, ligne: 5, colonne: 13 }], type_retour: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 27 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 6, colonne: 15 }))), ligne: 6, colonne: 5 })], ligne: 5, colonne: 34 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((5, 10)), ligne: 5, colonne: 1 }),
            Instr::DeclFonction(DeclFonction { nom: "deux".to_string(), parametres: vec![], type_retour: TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 8, colonne: 26 }], ligne: 8, colonne: 20 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 9, colonne: 15 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 9, colonne: 18 })], ligne: 9, colonne: 15 }))), ligne: 9, colonne: 5 })], ligne: 8, colonne: 34 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((8, 10)), ligne: 8, colonne: 1 }),
            Instr::DeclFonction(DeclFonction { nom: "trois".to_string(), parametres: vec![Parametre { nom: "x".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 11, colonne: 19 }), defaut: None, variadique: false, ligne: 11, colonne: 16 }], type_retour: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 11, colonne: 30 }, corps: Some(Bloc { instructions: vec![Instr::Si(Si { condition: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 12, colonne: 8 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 12, colonne: 12 })), ligne: 12, colonne: 10 })), alors: Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 12, colonne: 25 }))), ligne: 12, colonne: 15 })], ligne: 12, colonne: 15 }, sinon: Some(BrancheSinon::Bloc(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("0".to_string()), ligne: 13, colonne: 22 }))), ligne: 13, colonne: 12 })], ligne: 13, colonne: 12 })), ligne: 12, colonne: 5 })], ligne: 11, colonne: 37 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((11, 10)), ligne: 11, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 15, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "sans".to_string(), ligne: 15, colonne: 8 })), arguments: vec![], nommes: vec![], ligne: 15, colonne: 12 }), Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "un".to_string(), ligne: 15, colonne: 16 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 15, colonne: 19 })], nommes: vec![], ligne: 15, colonne: 18 }), Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "deux".to_string(), ligne: 15, colonne: 23 })), arguments: vec![], nommes: vec![], ligne: 15, colonne: 27 }), Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "trois".to_string(), ligne: 15, colonne: 31 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 15, colonne: 37 })], nommes: vec![], ligne: 15, colonne: 36 })], nommes: vec![], ligne: 15, colonne: 7 })), ligne: 15, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "selon_complet",
        source: "// selon : plusieurs cas, forme courte, sinon\nvariable x = 2\nselon x:\n    cas 1: ecrire(\"un\")\n    cas 2:\n        ecrire(\"deux\")\n    cas 3, 4, 5: ecrire(\"beaucoup\")\n    sinon: ecrire(\"beaucoup plus\")\nfin\n\nselon x:\n    cas 1: ecrire(\"un\")\n    sinon: ecrire(\"sinon\")\nfin\n\nselon x:\n    cas 9:\n        ecrire(\"neuf\")\nfin\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "x".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 2, colonne: 14 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::Selon(Selon { sujet: Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 3, colonne: 7 })), cas: vec![Cas { valeurs: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 4, colonne: 9 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 4, colonne: 12 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("un".to_string()), ligne: 4, colonne: 19 })], nommes: vec![], ligne: 4, colonne: 18 })), ligne: 4, colonne: 12 })], ligne: 4, colonne: 12 }, ligne: 4, colonne: 5 }, Cas { valeurs: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 5, colonne: 9 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 6, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("deux".to_string()), ligne: 6, colonne: 16 })], nommes: vec![], ligne: 6, colonne: 15 })), ligne: 6, colonne: 9 })], ligne: 5, colonne: 11 }, ligne: 5, colonne: 5 }, Cas { valeurs: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 7, colonne: 9 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("4".to_string()), ligne: 7, colonne: 12 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("5".to_string()), ligne: 7, colonne: 15 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 7, colonne: 18 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("beaucoup".to_string()), ligne: 7, colonne: 25 })], nommes: vec![], ligne: 7, colonne: 24 })), ligne: 7, colonne: 18 })], ligne: 7, colonne: 18 }, ligne: 7, colonne: 5 }], sinon: Some(Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 8, colonne: 12 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("beaucoup plus".to_string()), ligne: 8, colonne: 19 })], nommes: vec![], ligne: 8, colonne: 18 })), ligne: 8, colonne: 12 })], ligne: 8, colonne: 12 }), ligne: 3, colonne: 1 }),
            Instr::Selon(Selon { sujet: Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 11, colonne: 7 })), cas: vec![Cas { valeurs: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 12, colonne: 9 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 12, colonne: 12 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("un".to_string()), ligne: 12, colonne: 19 })], nommes: vec![], ligne: 12, colonne: 18 })), ligne: 12, colonne: 12 })], ligne: 12, colonne: 12 }, ligne: 12, colonne: 5 }], sinon: Some(Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 13, colonne: 12 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("sinon".to_string()), ligne: 13, colonne: 19 })], nommes: vec![], ligne: 13, colonne: 18 })), ligne: 13, colonne: 12 })], ligne: 13, colonne: 12 }), ligne: 11, colonne: 1 }),
            Instr::Selon(Selon { sujet: Box::new(Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 16, colonne: 7 })), cas: vec![Cas { valeurs: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("9".to_string()), ligne: 17, colonne: 9 })], corps: Bloc { instructions: vec![Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 18, colonne: 9 })), arguments: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("neuf".to_string()), ligne: 18, colonne: 16 })], nommes: vec![], ligne: 18, colonne: 15 })), ligne: 18, colonne: 9 })], ligne: 17, colonne: 11 }, ligne: 17, colonne: 5 }], sinon: None, ligne: 16, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas.push(CasValide {
        nom: "textes_formates",
        source: "// Textes formatés : expressions, accolades doublées, échappements\nvariable nom = \"Awa\"\nvariable age = 30\necrire(f\"{nom} a {age} ans\")\necrire(f\"{{accolades}} et \\\\slash\")\necrire(f\"{nom.upper()} {age + 1} {(age > 18) ?? faux}\")\necrire(f\"{1 + 2 * 3 - 4 / 5 % 6} et {[1, 2].longueur()}\")\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "nom".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("Awa".to_string()), ligne: 2, colonne: 16 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "age".to_string(), type_annot: None, valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("30".to_string()), ligne: 3, colonne: 16 }))), constante: false, position_nom: Some((3, 10)), ligne: 3, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 4, colonne: 1 })), arguments: vec![Expr::TexteFormate(TexteFormate { parties: vec![PartieAst::Code(Box::new(Expr::Identifiant(Identifiant { nom: "nom".to_string(), ligne: 4, colonne: 11 }))), PartieAst::Texte(" a ".to_string()), PartieAst::Code(Box::new(Expr::Identifiant(Identifiant { nom: "age".to_string(), ligne: 4, colonne: 19 }))), PartieAst::Texte(" ans".to_string())], ligne: 4, colonne: 8 })], nommes: vec![], ligne: 4, colonne: 7 })), ligne: 4, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 5, colonne: 1 })), arguments: vec![Expr::TexteFormate(TexteFormate { parties: vec![PartieAst::Texte("{accolades} et \\slash".to_string())], ligne: 5, colonne: 8 })], nommes: vec![], ligne: 5, colonne: 7 })), ligne: 5, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 6, colonne: 1 })), arguments: vec![Expr::TexteFormate(TexteFormate { parties: vec![PartieAst::Code(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Membre(Membre { objet: Box::new(Expr::Identifiant(Identifiant { nom: "nom".to_string(), ligne: 6, colonne: 11 })), nom: "upper".to_string(), ligne: 6, colonne: 15 })), arguments: vec![], nommes: vec![], ligne: 6, colonne: 20 }))), PartieAst::Texte(" ".to_string()), PartieAst::Code(Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "age".to_string(), ligne: 6, colonne: 25 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 6, colonne: 31 })), ligne: 6, colonne: 29 }))), PartieAst::Texte(" ".to_string()), PartieAst::Code(Box::new(Expr::Binaire(Binaire { op: "??".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: ">".to_string(), gauche: Box::new(Expr::Identifiant(Identifiant { nom: "age".to_string(), ligne: 6, colonne: 36 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("18".to_string()), ligne: 6, colonne: 42 })), ligne: 6, colonne: 40 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Booleen(false), ligne: 6, colonne: 49 })), ligne: 6, colonne: 46 })))], ligne: 6, colonne: 8 })], nommes: vec![], ligne: 6, colonne: 7 })), ligne: 6, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 7, colonne: 1 })), arguments: vec![Expr::TexteFormate(TexteFormate { parties: vec![PartieAst::Code(Box::new(Expr::Binaire(Binaire { op: "-".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "+".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 7, colonne: 11 })), droite: Box::new(Expr::Binaire(Binaire { op: "*".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 7, colonne: 15 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 7, colonne: 19 })), ligne: 7, colonne: 17 })), ligne: 7, colonne: 13 })), droite: Box::new(Expr::Binaire(Binaire { op: "%".to_string(), gauche: Box::new(Expr::Binaire(Binaire { op: "/".to_string(), gauche: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("4".to_string()), ligne: 7, colonne: 23 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("5".to_string()), ligne: 7, colonne: 27 })), ligne: 7, colonne: 25 })), droite: Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("6".to_string()), ligne: 7, colonne: 31 })), ligne: 7, colonne: 29 })), ligne: 7, colonne: 21 }))), PartieAst::Texte(" et ".to_string()), PartieAst::Code(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Membre(Membre { objet: Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 7, colonne: 39 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 7, colonne: 42 })], ligne: 7, colonne: 38 })), nom: "longueur".to_string(), ligne: 7, colonne: 45 })), arguments: vec![], nommes: vec![], ligne: 7, colonne: 53 })))], ligne: 7, colonne: 8 })], nommes: vec![], ligne: 7, colonne: 7 })), ligne: 7, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas
}

fn valide_3() -> Vec<CasValide> {
    let mut cas = Vec::with_capacity(1);
    cas.push(CasValide {
        nom: "types_generiques",
        source: "// Annotations : génériques, optionnels, types de fonctions, `>=` collé (E8)\nvariable entiers: liste<entier> = [1, 2]\nvariable noms: liste<texte> = [\"a\"]\nvariable ages: dico<texte, entier> = {\"a\": 1}\nvariable fonction_type: fonction<entier, texte> = fonction(x: entier) -> texte: retourner texte(x)\nvariable optionnel: texte? = nul\nvariable optionnel_imbrique: liste<texte?>? = nul\nvariable colle: liste<entier>= [1, 2, 3]\nvariable indifferente: quelconque = 1\necrire(entiers, noms, ages, optionnel, optionnel_imbrique, colle, indifferente)\nfonction prendre(f: fonction<liste<entier>, entier>) -> entier:\n    retourner f([1])\nfin\necrire(prendre(fonction(l: liste<entier>) -> entier: longueur(l)))\n",
        prog: Programme { instructions: vec![Instr::DeclVariable(DeclVariable { nom: "entiers".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 2, colonne: 25 }], ligne: 2, colonne: 19 }), valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 2, colonne: 36 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 2, colonne: 39 })], ligne: 2, colonne: 35 }))), constante: false, position_nom: Some((2, 10)), ligne: 2, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "noms".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 3, colonne: 22 }], ligne: 3, colonne: 16 }), valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("a".to_string()), ligne: 3, colonne: 32 })], ligne: 3, colonne: 31 }))), constante: false, position_nom: Some((3, 10)), ligne: 3, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "ages".to_string(), type_annot: Some(TypeAnnot { nom: "dico".to_string(), params: vec![TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 4, colonne: 21 }, TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 4, colonne: 28 }], ligne: 4, colonne: 16 }), valeur: Some(Box::new(Expr::DicoLit(DicoLit { entrees: vec![(Expr::Litteral(Litteral { valeur: ValeurLitteral::Texte("a".to_string()), ligne: 4, colonne: 39 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 4, colonne: 44 }))], ligne: 4, colonne: 38 }))), constante: false, position_nom: Some((4, 10)), ligne: 4, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "fonction_type".to_string(), type_annot: Some(TypeAnnot { nom: "fonction".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 34 }, TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 5, colonne: 42 }], ligne: 5, colonne: 25 }), valeur: Some(Box::new(Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "x".to_string(), type_annot: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 5, colonne: 63 }), defaut: None, variadique: false, ligne: 5, colonne: 60 }], type_retour: Some(TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 5, colonne: 74 }), corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "texte".to_string(), ligne: 5, colonne: 91 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "x".to_string(), ligne: 5, colonne: 97 })], nommes: vec![], ligne: 5, colonne: 96 }))), ligne: 5, colonne: 81 })], ligne: 5, colonne: 81 }), expression: None, ligne: 5, colonne: 51 }))), constante: false, position_nom: Some((5, 10)), ligne: 5, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "optionnel".to_string(), type_annot: Some(TypeAnnot { nom: "optionnel".to_string(), params: vec![TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 6, colonne: 21 }], ligne: 6, colonne: 26 }), valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Nul, ligne: 6, colonne: 30 }))), constante: false, position_nom: Some((6, 10)), ligne: 6, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "optionnel_imbrique".to_string(), type_annot: Some(TypeAnnot { nom: "optionnel".to_string(), params: vec![TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "optionnel".to_string(), params: vec![TypeAnnot { nom: "texte".to_string(), params: vec![], ligne: 7, colonne: 36 }], ligne: 7, colonne: 41 }], ligne: 7, colonne: 30 }], ligne: 7, colonne: 43 }), valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Nul, ligne: 7, colonne: 47 }))), constante: false, position_nom: Some((7, 10)), ligne: 7, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "colle".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 8, colonne: 23 }], ligne: 8, colonne: 17 }), valeur: Some(Box::new(Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 8, colonne: 33 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("2".to_string()), ligne: 8, colonne: 36 }), Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("3".to_string()), ligne: 8, colonne: 39 })], ligne: 8, colonne: 32 }))), constante: false, position_nom: Some((8, 10)), ligne: 8, colonne: 1 }),
            Instr::DeclVariable(DeclVariable { nom: "indifferente".to_string(), type_annot: Some(TypeAnnot { nom: "quelconque".to_string(), params: vec![], ligne: 9, colonne: 24 }), valeur: Some(Box::new(Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 9, colonne: 37 }))), constante: false, position_nom: Some((9, 10)), ligne: 9, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 10, colonne: 1 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "entiers".to_string(), ligne: 10, colonne: 8 }), Expr::Identifiant(Identifiant { nom: "noms".to_string(), ligne: 10, colonne: 17 }), Expr::Identifiant(Identifiant { nom: "ages".to_string(), ligne: 10, colonne: 23 }), Expr::Identifiant(Identifiant { nom: "optionnel".to_string(), ligne: 10, colonne: 29 }), Expr::Identifiant(Identifiant { nom: "optionnel_imbrique".to_string(), ligne: 10, colonne: 40 }), Expr::Identifiant(Identifiant { nom: "colle".to_string(), ligne: 10, colonne: 60 }), Expr::Identifiant(Identifiant { nom: "indifferente".to_string(), ligne: 10, colonne: 67 })], nommes: vec![], ligne: 10, colonne: 7 })), ligne: 10, colonne: 1 }),
            Instr::DeclFonction(DeclFonction { nom: "prendre".to_string(), parametres: vec![Parametre { nom: "f".to_string(), type_annot: Some(TypeAnnot { nom: "fonction".to_string(), params: vec![TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 11, colonne: 36 }], ligne: 11, colonne: 30 }, TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 11, colonne: 45 }], ligne: 11, colonne: 21 }), defaut: None, variadique: false, ligne: 11, colonne: 18 }], type_retour: TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 11, colonne: 57 }, corps: Some(Bloc { instructions: vec![Instr::Retourner(Retourner { valeur: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "f".to_string(), ligne: 12, colonne: 15 })), arguments: vec![Expr::ListeLit(ListeLit { elements: vec![Expr::Litteral(Litteral { valeur: ValeurLitteral::Entier("1".to_string()), ligne: 12, colonne: 18 })], ligne: 12, colonne: 17 })], nommes: vec![], ligne: 12, colonne: 16 }))), ligne: 12, colonne: 5 })], ligne: 11, colonne: 64 }), decorateurs: vec![], statique: false, abstraite: false, position_nom: Some((11, 10)), ligne: 11, colonne: 1 }),
            Instr::ExprInstr(ExprInstr { expr: Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "ecrire".to_string(), ligne: 14, colonne: 1 })), arguments: vec![Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "prendre".to_string(), ligne: 14, colonne: 8 })), arguments: vec![Expr::FonctionAnonyme(FonctionAnonyme { parametres: vec![Parametre { nom: "l".to_string(), type_annot: Some(TypeAnnot { nom: "liste".to_string(), params: vec![TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 14, colonne: 34 }], ligne: 14, colonne: 28 }), defaut: None, variadique: false, ligne: 14, colonne: 25 }], type_retour: Some(TypeAnnot { nom: "entier".to_string(), params: vec![], ligne: 14, colonne: 46 }), corps: None, expression: Some(Box::new(Expr::Appel(Appel { cible: Box::new(Expr::Identifiant(Identifiant { nom: "longueur".to_string(), ligne: 14, colonne: 54 })), arguments: vec![Expr::Identifiant(Identifiant { nom: "l".to_string(), ligne: 14, colonne: 63 })], nommes: vec![], ligne: 14, colonne: 62 }))), ligne: 14, colonne: 16 })], nommes: vec![], ligne: 14, colonne: 15 })], nommes: vec![], ligne: 14, colonne: 7 })), ligne: 14, colonne: 1 })], ligne: 1, colonne: 1 },
    });
    cas
}

fn invalide_0() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "affectation_cible_invalide",
        source: "1 += 2\n",
        ligne: 1,
        colonne: 3,
        message: "on ne peut affecter qu'à une variable, un élément de liste ou un champ",
    });
    cas.push(CasInvalide {
        nom: "affectation_multiple_invalide",
        source: "a, 1 = 2, 3\n",
        ligne: 1,
        colonne: 4,
        message: "on ne peut affecter qu'à des variables, éléments de liste ou champs",
    });
    cas.push(CasInvalide {
        nom: "alors_seul",
        source: "alors\n",
        ligne: 1,
        colonne: 1,
        message: "'alors' inattendu : il s'utilise dans une expression 'si condition alors a sinon b'",
    });
    cas.push(CasInvalide {
        nom: "attendre_ident",
        source: "variable 1 = 2\n",
        ligne: 1,
        colonne: 10,
        message: "nom de variable attendu, mais '1' trouvé",
    });
    cas.push(CasInvalide {
        nom: "attendre_op",
        source: "variable a 1\n",
        ligne: 1,
        colonne: 12,
        message: "la variable 'a' doit avoir un type (': entier') ou une valeur ('= ...')",
    });
    cas.push(CasInvalide {
        nom: "attraper_hors_essayer",
        source: "attraper e:\n    ecrire(1)\n",
        ligne: 1,
        colonne: 1,
        message: "'attraper' inattendu : il doit suivre un bloc 'essayer:'",
    });
    cas
}

fn invalide_1() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "bloc_non_ferme",
        source: "si vrai:\n    ecrire(1)\n",
        ligne: 3,
        colonne: 1,
        message: "'fin' attendu pour fermer le bloc commencé ligne 1",
    });
    cas.push(CasInvalide {
        nom: "cas_seul",
        source: "cas 1: ecrire(1)\n",
        ligne: 1,
        colonne: 1,
        message: "'cas' inattendu : il doit se trouver dans un bloc 'selon'",
    });
    cas.push(CasInvalide {
        nom: "cibles_trop_de_valeurs",
        source: "a, b = 1, 2, 3\n",
        ligne: 1,
        colonne: 1,
        message: "2 cibles mais 3 valeurs",
    });
    cas.push(CasInvalide {
        nom: "classe_avec_variable",
        source: "classe A:\n    variable x: entier\nfin\n",
        ligne: 2,
        colonne: 5,
        message: "dans une classe, un champ s'écrit 'nom: type' (sans 'variable') ; utilisez 'constante' pour une constante de classe",
    });
    cas.push(CasInvalide {
        nom: "classe_contenu_inattendu",
        source: "classe A:\n    1\nfin\n",
        ligne: 2,
        colonne: 5,
        message: "dans une classe, seuls des champs ('nom: type'), des méthodes ('fonction ...'), 'statique', 'abstraite' et 'constante' sont autorisés, mais '1' trouvé",
    });
    cas.push(CasInvalide {
        nom: "classe_non_ferme",
        source: "classe A:\n    x: entier\n",
        ligne: 3,
        colonne: 1,
        message: "'fin' attendu pour fermer la classe 'A' (ligne 1)",
    });
    cas
}

fn invalide_2() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "cle_sans_deux_points",
        source: "variable d = {\"a\" 1}\n",
        ligne: 1,
        colonne: 19,
        message: "':' attendu entre la clé et la valeur du dictionnaire",
    });
    cas.push(CasInvalide {
        nom: "comme_seul",
        source: "comme x\n",
        ligne: 1,
        colonne: 1,
        message: "'comme' inattendu : il s'utilise après importer \"fichier.nck\"",
    });
    cas.push(CasInvalide {
        nom: "constante_sans_valeur",
        source: "constante PI: reel\n",
        ligne: 1,
        colonne: 19,
        message: "la constante 'PI' doit recevoir une valeur avec '='",
    });
    cas.push(CasInvalide {
        nom: "dans_inattendu",
        source: "dans x\n",
        ligne: 1,
        colonne: 1,
        message: "'dans' inattendu",
    });
    cas.push(CasInvalide {
        nom: "decorateur_apres_fonction",
        source: "fonction f() -> entier:\n    retourner 1\nfin\n@nom\n",
        ligne: 5,
        colonne: 1,
        message: "un décorateur (@nom) doit être suivi d'une déclaration 'fonction'",
    });
    cas.push(CasInvalide {
        nom: "decorateur_sans_fonction",
        source: "@nom\nvariable a = 1\n",
        ligne: 2,
        colonne: 1,
        message: "un décorateur (@nom) doit être suivi d'une déclaration 'fonction'",
    });
    cas
}

fn invalide_3() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "defaut_avant_requis",
        source: "fonction f(a: entier = 1, b: entier) -> entier:\n    retourner a\nfin\n",
        ligne: 1,
        colonne: 27,
        message: "le paramètre 'b' doit avoir une valeur par défaut car il suit un paramètre qui en a une",
    });
    cas.push(CasInvalide {
        nom: "depuis_sans_importer",
        source: "depuis \"x.nck\" a\n",
        ligne: 1,
        colonne: 16,
        message: "mot-clé 'importer' attendu, mais 'a' trouvé",
    });
    cas.push(CasInvalide {
        nom: "deux_instructions_collées",
        source: "ecrire(1) ecrire(2)\n",
        ligne: 1,
        colonne: 11,
        message: "fin d'instruction attendue, mais 'ecrire' trouvé",
    });
    cas.push(CasInvalide {
        nom: "dico_non_ferme",
        source: "variable d = {\"a\": 1\n",
        ligne: 2,
        colonne: 1,
        message: "'}' attendu pour fermer le dictionnaire",
    });
    cas.push(CasInvalide {
        nom: "enum_non_ferme",
        source: "enumeration Couleur:\n    ROUGE\n",
        ligne: 3,
        colonne: 1,
        message: "'fin' attendu pour fermer l'énumération 'Couleur' (ligne 1)",
    });
    cas.push(CasInvalide {
        nom: "enum_valeur_double",
        source: "enumeration Couleur: ROUGE, ROUGE fin\n",
        ligne: 1,
        colonne: 29,
        message: "la valeur 'ROUGE' est en double dans l'énumération 'Couleur'",
    });
    cas
}

fn invalide_4() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "enum_vide",
        source: "enumeration Couleur: fin\n",
        ligne: 1,
        colonne: 13,
        message: "l'énumération 'Couleur' doit contenir au moins une valeur",
    });
    cas.push(CasInvalide {
        nom: "essayer_sans_clause",
        source: "essayer:\n    ecrire(1)\nfin\n",
        ligne: 1,
        colonne: 1,
        message: "un bloc 'essayer' doit avoir au moins un 'attraper' ou un 'enfin'",
    });
    cas.push(CasInvalide {
        nom: "expression_manquante",
        source: "variable a =\n",
        ligne: 1,
        colonne: 13,
        message: "expression attendue, mais une fin de ligne trouvé",
    });
    cas.push(CasInvalide {
        nom: "fin_inattendue",
        source: "fin\n",
        ligne: 1,
        colonne: 1,
        message: "'fin' inattendu : aucun bloc n'est ouvert ici",
    });
    cas.push(CasInvalide {
        nom: "ftexte_invalide",
        source: "ecrire(f\"{1 +}\")\n",
        ligne: 1,
        colonne: 14,
        message: "expression attendue, mais la fin du fichier trouvé",
    });
    cas.push(CasInvalide {
        nom: "importer_sans_chemin",
        source: "importer maths\n",
        ligne: 1,
        colonne: 10,
        message: "chemin du fichier attendu entre guillemets après 'importer' (ex : importer \"maths.nck\"), mais 'maths' trouvé",
    });
    cas
}

fn invalide_5() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "liste_non_fermee",
        source: "variable l = [1, 2\n",
        ligne: 2,
        colonne: 1,
        message: "']' attendu pour fermer la liste",
    });
    cas.push(CasInvalide {
        nom: "motcle_dans_expression",
        source: "variable a = pour\n",
        ligne: 1,
        colonne: 14,
        message: "le mot-clé 'pour' ne peut pas être utilisé ici",
    });
    cas.push(CasInvalide {
        nom: "multiple_avec_annotation",
        source: "variable a, b: entier = 1, 2\n",
        ligne: 1,
        colonne: 14,
        message: "pas d'annotation de type dans une déclaration multiple : les types sont déduits des valeurs",
    });
    cas.push(CasInvalide {
        nom: "multiple_sans_valeur",
        source: "variable a, b\n",
        ligne: 1,
        colonne: 14,
        message: "'=' attendu : une déclaration multiple doit recevoir des valeurs (ex : variable a, b = …)",
    });
    cas.push(CasInvalide {
        nom: "multiple_trop_de_valeurs",
        source: "variable a, b = 1, 2, 3\n",
        ligne: 1,
        colonne: 1,
        message: "2 variables mais 3 valeurs",
    });
    cas.push(CasInvalide {
        nom: "parametre_sans_type",
        source: "fonction f(x) -> entier:\n    retourner x\nfin\n",
        ligne: 1,
        colonne: 13,
        message: "':' attendu après le paramètre 'x' pour indiquer son type",
    });
    cas
}

fn invalide_6() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(6);
    cas.push(CasInvalide {
        nom: "parenthese_non_fermee",
        source: "ecrire((1)\n",
        ligne: 2,
        colonne: 1,
        message: "')' attendu pour fermer l'appel",
    });
    cas.push(CasInvalide {
        nom: "positionnel_apres_nomme",
        source: "ecrire(a = 1, 2)\n",
        ligne: 1,
        colonne: 15,
        message: "un argument positionnel ne peut pas suivre un argument nommé",
    });
    cas.push(CasInvalide {
        nom: "selon_deux_sinon",
        source: "selon 1:\n    cas 1: ecrire(1)\n    sinon: ecrire(2)\n    sinon: ecrire(3)\nfin\n",
        ligne: 4,
        colonne: 5,
        message: "un seul 'sinon' est autorisé dans un 'selon'",
    });
    cas.push(CasInvalide {
        nom: "selon_non_ferme",
        source: "selon 1:\n    cas 1: ecrire(1)\n",
        ligne: 3,
        colonne: 1,
        message: "'fin' attendu pour fermer le 'selon' de la ligne 1",
    });
    cas.push(CasInvalide {
        nom: "selon_sans_cas",
        source: "selon 1:\nfin\n",
        ligne: 1,
        colonne: 1,
        message: "un 'selon' doit avoir au moins un 'cas'",
    });
    cas.push(CasInvalide {
        nom: "selon_sinon_pas_dernier",
        source: "selon 1:\n    cas 1: ecrire(1)\n    sinon:\n        ecrire(2)\n    cas 2: ecrire(3)\nfin\n",
        ligne: 5,
        colonne: 5,
        message: "'sinon' doit être le dernier cas du 'selon'",
    });
    cas
}

fn invalide_7() -> Vec<CasInvalide> {
    let mut cas = Vec::with_capacity(5);
    cas.push(CasInvalide {
        nom: "sinon_non_ferme",
        source: "si vrai:\n    ecrire(1)\nsinon:\n    ecrire(2)\n",
        ligne: 5,
        colonne: 1,
        message: "'fin' attendu pour fermer le bloc commencé ligne 3",
    });
    cas.push(CasInvalide {
        nom: "statique_hors_classe",
        source: "statique fonction f() -> entier:\n    retourner 1\nfin\n",
        ligne: 1,
        colonne: 1,
        message: "'statique' ne s'utilise que devant une méthode, à l'intérieur d'une classe",
    });
    cas.push(CasInvalide {
        nom: "type_incomplet",
        source: "variable a: liste<entier\n",
        ligne: 1,
        colonne: 25,
        message: "'>' attendu, mais une fin de ligne trouvé",
    });
    cas.push(CasInvalide {
        nom: "variable_sans_type_ni_valeur",
        source: "variable a\n",
        ligne: 1,
        colonne: 11,
        message: "la variable 'a' doit avoir un type (': entier') ou une valeur ('= ...')",
    });
    cas.push(CasInvalide {
        nom: "variadique_pas_en_dernier",
        source: "fonction f(...a: liste<entier>, b: entier) -> entier:\n    retourner 0\nfin\n",
        ligne: 1,
        colonne: 31,
        message: "le paramètre variadique '...a' doit être le dernier",
    });
    cas
}

/// Programmes valides du corpus, dans l'ordre du corpus.
pub fn valides() -> Vec<CasValide> {
    let mut tous = Vec::with_capacity(19);
    tous.extend(valide_0());
    tous.extend(valide_1());
    tous.extend(valide_2());
    tous.extend(valide_3());
    tous
}

/// Erreurs de syntaxe attendues, dans l'ordre du corpus.
pub fn invalides() -> Vec<CasInvalide> {
    let mut tous = Vec::with_capacity(47);
    tous.extend(invalide_0());
    tous.extend(invalide_1());
    tous.extend(invalide_2());
    tous.extend(invalide_3());
    tous.extend(invalide_4());
    tous.extend(invalide_5());
    tous.extend(invalide_6());
    tous.extend(invalide_7());
    tous
}
