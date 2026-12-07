//! Utilitaire de développement : dump JSON de l'AST d'un fichier `.nck`.
//!
//! Format produit à l'identique par le dumper Python de ``outils/parity_parseur.py` (supprimé en P8)`
//! (mêmes clés, même ordre, mêmes échappements), pour comparer les deux
//! parseurs en live :
//!
//! ```text
//! {"arbre": {"type": "Programme", "ligne": 1, "colonne": 1, "instructions": [...]}}
//! {"err": {"type": "ErreurSyntaxe", "message": "...", "l": 1, "c": 14, "f": "<entrée>"}}
//! ```
//!
//! Chaque nœud est un objet `{"type": <classe>, "ligne": …, "colonne": …, …}`
//! suivi de ses champs **dans l'ordre de déclaration du `@dataclass` Python**
//! (cf. `nck/arbre.py`). Les valeurs particulières sont étiquetées :
//!
//! - `Litteral.valeur` → `{"type": "Entier"|"Reel"|"Texte"|"Booleen"|"Nul", …}` ;
//! - les réels et les entiers sont des **chaînes** (les entiers NCK sont
//!   illimités, et `repr_reel` suit la règle CPython — sinon les deux moteurs
//!   ne pourraient pas s'accorder sur `1e+20` ou `100000000000000000000`) ;
//! - les paires (`DicoLit.entrees`, `Appel.nommes`) → `{"type": "Entree"|"Nomme"}` ;
//! - les parties de texte formaté → `{"type": "Texte"|"Code"}` ;
//! - les `positions` (DeclMultiple, DeclEnum) → `[[ligne, colonne], …]`.
//!
//! Les attributs dynamiques posés par `nck/parseur.py` (`position_nom`,
//! `position_nom2`, `ligne_fin`) n'existent pas dans l'AST gelé de `arbre.rs`
//! (règle R4) : ils sont absents des deux dumps, par construction.
//!
//! Usage : `nck-arbre <fichier.nck>`

use nck_moteur::arbre::{
    Attraper, Bloc, BrancheSinon, Cas, Champ, DeclFonction, DeclVariable, Expr, Instr, Litteral,
    Parametre, PartieAst, Programme, Si, TypeAnnot, ValeurLitteral,
};
use nck_moteur::natifs::repr_reel;
use nck_moteur::parseur::parser;

fn main() {
    let chemin = match std::env::args().nth(1) {
        Some(c) => c,
        None => {
            eprintln!("usage : nck-arbre <fichier.nck>");
            std::process::exit(2);
        }
    };
    let source = match std::fs::read_to_string(&chemin) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("lecture impossible de {} : {}", chemin, e);
            std::process::exit(2);
        }
    };
    match parser(&source, "<entrée>") {
        Ok(prog) => println!("{{\"arbre\": {}}}", node_programme(&prog)),
        Err(e) => println!(
            "{{\"err\": {{\"type\": \"{}\", \"message\": {}, \"l\": {}, \"c\": {}, \"f\": {}}}}}",
            e.espece.nom_classe_python(),
            json_chaine(&e.message),
            e.ligne,
            e.colonne,
            json_chaine(&e.fichier),
        ),
    }
}

// ------------------------------------------------------------------ primitives

fn json_tableau(elements: &[String]) -> String {
    format!("[{}]", elements.join(", "))
}

/// Échappe une chaîne comme `json.dumps(..., ensure_ascii=False)` de Python.
fn json_chaine(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_booleen(b: bool) -> &'static str {
    if b {
        "true"
    } else {
        "false"
    }
}

/// Un réel : chaîne canonique (règle CPython), comme côté Python.
fn json_reel(f: f64) -> String {
    json_chaine(&repr_reel(f))
}

/// `"clé": valeur`
fn champ(cle: &str, valeur: &str) -> String {
    format!("{}: {}", json_chaine(cle), valeur)
}

/// Un objet JSON, clés déjà échappées.
fn objet(champs: &[String]) -> String {
    format!("{{{}}}", champs.join(", "))
}

/// `null` ou le dump d'une sous--expression optionnelle.
fn opt_expr(e: Option<&Expr>) -> String {
    match e {
        Some(e) => node_expr(e),
        None => "null".to_string(),
    }
}

fn opt_type(t: &Option<TypeAnnot>) -> String {
    match t {
        Some(t) => node_type(t),
        None => "null".to_string(),
    }
}

fn opt_bloc(b: &Option<Bloc>) -> String {
    match b {
        Some(b) => node_bloc(b),
        None => "null".to_string(),
    }
}

fn opt_chaine(s: &Option<String>) -> String {
    match s {
        Some(s) => json_chaine(s),
        None => "null".to_string(),
    }
}

fn liste_expr(es: &[Expr]) -> String {
    json_tableau(&es.iter().map(node_expr).collect::<Vec<_>>())
}

fn liste_instr(is: &[Instr]) -> String {
    json_tableau(&is.iter().map(node_instr).collect::<Vec<_>>())
}

fn liste_positions(positions: &[(usize, usize)]) -> String {
    json_tableau(
        &positions
            .iter()
            .map(|(l, c)| format!("[{}, {}]", l, c))
            .collect::<Vec<_>>(),
    )
}

// ------------------------------------------------------------------- Programme

fn node_programme(p: &Programme) -> String {
    objet(&[
        champ("type", &json_chaine("Programme")),
        champ("ligne", &p.ligne.to_string()),
        champ("colonne", &p.colonne.to_string()),
        champ("instructions", &liste_instr(&p.instructions)),
    ])
}

// --------------------------------------------------------------- instructions

fn node_bloc(b: &Bloc) -> String {
    objet(&[
        champ("type", &json_chaine("Bloc")),
        champ("ligne", &b.ligne.to_string()),
        champ("colonne", &b.colonne.to_string()),
        champ("instructions", &liste_instr(&b.instructions)),
    ])
}

fn node_branche(b: &BrancheSinon) -> String {
    match b {
        BrancheSinon::Bloc(bloc) => node_bloc(bloc),
        BrancheSinon::Si(si) => node_si(si),
    }
}

/// Une instruction, quelle que soit sa forme.
fn node_instr(i: &Instr) -> String {
    match i {
        Instr::DeclVariable(d) => node_decl_variable(d),
        Instr::Affectation(a) => objet(&[
            champ("type", &json_chaine("Affectation")),
            champ("ligne", &a.ligne.to_string()),
            champ("colonne", &a.colonne.to_string()),
            champ("cible", &node_expr(&a.cible)),
            champ("valeur", &node_expr(&a.valeur)),
            champ("op", &json_chaine(&a.op)),
        ]),
        Instr::ExprInstr(e) => objet(&[
            champ("type", &json_chaine("ExprInstr")),
            champ("ligne", &e.ligne.to_string()),
            champ("colonne", &e.colonne.to_string()),
            champ("expr", &node_expr(&e.expr)),
        ]),
        Instr::Bloc(b) => node_bloc(b),
        Instr::Si(s) => node_si(s),
        Instr::TantQue(t) => objet(&[
            champ("type", &json_chaine("TantQue")),
            champ("ligne", &t.ligne.to_string()),
            champ("colonne", &t.colonne.to_string()),
            champ("condition", &node_expr(&t.condition)),
            champ("corps", &node_bloc(&t.corps)),
        ]),
        Instr::Pour(p) => objet(&[
            champ("type", &json_chaine("Pour")),
            champ("ligne", &p.ligne.to_string()),
            champ("colonne", &p.colonne.to_string()),
            champ("variable", &json_chaine(&p.variable)),
            champ("iterable", &node_expr(&p.iterable)),
            champ("corps", &node_bloc(&p.corps)),
            champ("variable2", &opt_chaine(&p.variable2)),
        ]),
        Instr::DeclFonction(f) => node_decl_fonction(f),
        Instr::DeclClasse(c) => objet(&[
            champ("type", &json_chaine("DeclClasse")),
            champ("ligne", &c.ligne.to_string()),
            champ("colonne", &c.colonne.to_string()),
            champ("nom", &json_chaine(&c.nom)),
            champ("parent", &opt_chaine(&c.parent)),
            champ(
                "champs",
                &json_tableau(&c.champs.iter().map(node_champ).collect::<Vec<_>>()),
            ),
            champ(
                "methodes",
                &json_tableau(&c.methodes.iter().map(node_decl_fonction).collect::<Vec<_>>()),
            ),
            champ(
                "constantes",
                &json_tableau(&c.constantes.iter().map(node_decl_variable).collect::<Vec<_>>()),
            ),
        ]),
        Instr::Essayer(e) => objet(&[
            champ("type", &json_chaine("Essayer")),
            champ("ligne", &e.ligne.to_string()),
            champ("colonne", &e.colonne.to_string()),
            champ("corps", &node_bloc(&e.corps)),
            champ(
                "clauses",
                &json_tableau(&e.clauses.iter().map(node_attraper).collect::<Vec<_>>()),
            ),
            champ("enfin", &opt_bloc(&e.enfin)),
        ]),
        Instr::Lever(l) => objet(&[
            champ("type", &json_chaine("Lever")),
            champ("ligne", &l.ligne.to_string()),
            champ("colonne", &l.colonne.to_string()),
            champ("valeur", &node_expr(&l.valeur)),
        ]),
        Instr::Importer(i) => objet(&[
            champ("type", &json_chaine("Importer")),
            champ("ligne", &i.ligne.to_string()),
            champ("colonne", &i.colonne.to_string()),
            champ("chemin", &json_chaine(&i.chemin)),
            champ("alias", &opt_chaine(&i.alias)),
            champ(
                "noms",
                &match &i.noms {
                    Some(noms) => json_tableau(&noms.iter().map(|n| json_chaine(n)).collect::<Vec<_>>()),
                    None => "null".to_string(),
                },
            ),
        ]),
        Instr::Selon(s) => objet(&[
            champ("type", &json_chaine("Selon")),
            champ("ligne", &s.ligne.to_string()),
            champ("colonne", &s.colonne.to_string()),
            champ("sujet", &node_expr(&s.sujet)),
            champ("cas", &json_tableau(&s.cas.iter().map(node_cas).collect::<Vec<_>>())),
            champ("sinon", &opt_bloc(&s.sinon)),
        ]),
        Instr::Retourner(r) => objet(&[
            champ("type", &json_chaine("Retourner")),
            champ("ligne", &r.ligne.to_string()),
            champ("colonne", &r.colonne.to_string()),
            champ("valeur", &opt_expr(r.valeur.as_deref())),
        ]),
        Instr::Arreter(a) => objet(&[
            champ("type", &json_chaine("Arreter")),
            champ("ligne", &a.ligne.to_string()),
            champ("colonne", &a.colonne.to_string()),
        ]),
        Instr::Continuer(c) => objet(&[
            champ("type", &json_chaine("Continuer")),
            champ("ligne", &c.ligne.to_string()),
            champ("colonne", &c.colonne.to_string()),
        ]),
        Instr::DeclMultiple(d) => objet(&[
            champ("type", &json_chaine("DeclMultiple")),
            champ("ligne", &d.ligne.to_string()),
            champ("colonne", &d.colonne.to_string()),
            champ(
                "noms",
                &json_tableau(&d.noms.iter().map(|n| json_chaine(n)).collect::<Vec<_>>()),
            ),
            champ("valeurs", &liste_expr(&d.valeurs)),
            champ("constante", &json_booleen(d.constante).to_string()),
            champ("positions", &liste_positions(&d.positions)),
        ]),
        Instr::AffectationMultiple(a) => objet(&[
            champ("type", &json_chaine("AffectationMultiple")),
            champ("ligne", &a.ligne.to_string()),
            champ("colonne", &a.colonne.to_string()),
            champ("cibles", &liste_expr(&a.cibles)),
            champ("valeurs", &liste_expr(&a.valeurs)),
        ]),
        Instr::DeclEnum(e) => objet(&[
            champ("type", &json_chaine("DeclEnum")),
            champ("ligne", &e.ligne.to_string()),
            champ("colonne", &e.colonne.to_string()),
            champ("nom", &json_chaine(&e.nom)),
            champ(
                "valeurs",
                &json_tableau(&e.valeurs.iter().map(|v| json_chaine(v)).collect::<Vec<_>>()),
            ),
            champ("positions", &liste_positions(&e.positions)),
        ]),
    }
}

fn node_decl_variable(d: &DeclVariable) -> String {
    objet(&[
        champ("type", &json_chaine("DeclVariable")),
        champ("ligne", &d.ligne.to_string()),
        champ("colonne", &d.colonne.to_string()),
        champ("nom", &json_chaine(&d.nom)),
        champ("type_annot", &opt_type(&d.type_annot)),
        champ("valeur", &opt_expr(d.valeur.as_deref())),
        champ("constante", &json_booleen(d.constante).to_string()),
    ])
}

fn node_si(s: &Si) -> String {
    objet(&[
        champ("type", &json_chaine("Si")),
        champ("ligne", &s.ligne.to_string()),
        champ("colonne", &s.colonne.to_string()),
        champ("condition", &node_expr(&s.condition)),
        champ("alors", &node_bloc(&s.alors)),
        champ(
            "sinon",
            &match &s.sinon {
                Some(b) => node_branche(b),
                None => "null".to_string(),
            },
        ),
    ])
}

fn node_decl_fonction(f: &DeclFonction) -> String {
    objet(&[
        champ("type", &json_chaine("DeclFonction")),
        champ("ligne", &f.ligne.to_string()),
        champ("colonne", &f.colonne.to_string()),
        champ("nom", &json_chaine(&f.nom)),
        champ(
            "parametres",
            &json_tableau(&f.parametres.iter().map(node_parametre).collect::<Vec<_>>()),
        ),
        champ("type_retour", &node_type(&f.type_retour)),
        champ("corps", &opt_bloc(&f.corps)),
        champ(
            "decorateurs",
            &liste_expr(&f.decorateurs.iter().cloned().collect::<Vec<Expr>>()),
        ),
        champ("statique", &json_booleen(f.statique).to_string()),
        champ("abstraite", &json_booleen(f.abstraite).to_string()),
    ])
}

fn node_parametre(p: &Parametre) -> String {
    objet(&[
        champ("type", &json_chaine("Parametre")),
        champ("ligne", &p.ligne.to_string()),
        champ("colonne", &p.colonne.to_string()),
        champ("nom", &json_chaine(&p.nom)),
        champ("type_annot", &opt_type(&p.type_annot)),
        champ("defaut", &opt_expr(p.defaut.as_deref())),
        champ("variadique", &json_booleen(p.variadique).to_string()),
    ])
}

fn node_champ(c: &Champ) -> String {
    objet(&[
        champ("type", &json_chaine("Champ")),
        champ("ligne", &c.ligne.to_string()),
        champ("colonne", &c.colonne.to_string()),
        champ("nom", &json_chaine(&c.nom)),
        champ("type_annot", &node_type(&c.type_annot)),
        champ("defaut", &opt_expr(c.defaut.as_deref())),
    ])
}

fn node_attraper(a: &Attraper) -> String {
    objet(&[
        champ("type", &json_chaine("Attraper")),
        champ("ligne", &a.ligne.to_string()),
        champ("colonne", &a.colonne.to_string()),
        champ("variable", &json_chaine(&a.variable)),
        champ("type_annot", &opt_type(&a.type_annot)),
        champ("corps", &node_bloc(&a.corps)),
    ])
}

fn node_cas(c: &Cas) -> String {
    objet(&[
        champ("type", &json_chaine("Cas")),
        champ("ligne", &c.ligne.to_string()),
        champ("colonne", &c.colonne.to_string()),
        champ("valeurs", &liste_expr(&c.valeurs)),
        champ("corps", &node_bloc(&c.corps)),
    ])
}

// ----------------------------------------------------------------- expressions

/// Une expression, quelle que soit sa forme.
fn node_expr(e: &Expr) -> String {
    match e {
        Expr::Litteral(l) => node_litteral(l),
        Expr::TexteFormate(t) => objet(&[
            champ("type", &json_chaine("TexteFormate")),
            champ("ligne", &t.ligne.to_string()),
            champ("colonne", &t.colonne.to_string()),
            champ(
                "parties",
                &json_tableau(&t.parties.iter().map(node_partie).collect::<Vec<_>>()),
            ),
        ]),
        Expr::ListeLit(l) => objet(&[
            champ("type", &json_chaine("ListeLit")),
            champ("ligne", &l.ligne.to_string()),
            champ("colonne", &l.colonne.to_string()),
            champ("elements", &liste_expr(&l.elements)),
        ]),
        Expr::DicoLit(d) => objet(&[
            champ("type", &json_chaine("DicoLit")),
            champ("ligne", &d.ligne.to_string()),
            champ("colonne", &d.colonne.to_string()),
            champ(
                "entrees",
                &json_tableau(
                    &d.entrees
                        .iter()
                        .map(|(cle, valeur)| {
                            objet(&[
                                champ("type", &json_chaine("Entree")),
                                champ("cle", &node_expr(cle)),
                                champ("valeur", &node_expr(valeur)),
                            ])
                        })
                        .collect::<Vec<_>>(),
                ),
            ),
        ]),
        Expr::Identifiant(i) => objet(&[
            champ("type", &json_chaine("Identifiant")),
            champ("ligne", &i.ligne.to_string()),
            champ("colonne", &i.colonne.to_string()),
            champ("nom", &json_chaine(&i.nom)),
        ]),
        Expr::Unaire(u) => objet(&[
            champ("type", &json_chaine("Unaire")),
            champ("ligne", &u.ligne.to_string()),
            champ("colonne", &u.colonne.to_string()),
            champ("op", &json_chaine(&u.op)),
            champ("operande", &node_expr(&u.operande)),
        ]),
        Expr::Binaire(b) => objet(&[
            champ("type", &json_chaine("Binaire")),
            champ("ligne", &b.ligne.to_string()),
            champ("colonne", &b.colonne.to_string()),
            champ("op", &json_chaine(&b.op)),
            champ("gauche", &node_expr(&b.gauche)),
            champ("droite", &node_expr(&b.droite)),
        ]),
        Expr::Logique(l) => objet(&[
            champ("type", &json_chaine("Logique")),
            champ("ligne", &l.ligne.to_string()),
            champ("colonne", &l.colonne.to_string()),
            champ("op", &json_chaine(&l.op)),
            champ("gauche", &node_expr(&l.gauche)),
            champ("droite", &node_expr(&l.droite)),
        ]),
        Expr::Appel(a) => objet(&[
            champ("type", &json_chaine("Appel")),
            champ("ligne", &a.ligne.to_string()),
            champ("colonne", &a.colonne.to_string()),
            champ("cible", &node_expr(&a.cible)),
            champ("arguments", &liste_expr(&a.arguments)),
            champ(
                "nommes",
                &json_tableau(
                    &a.nommes
                        .iter()
                        .map(|(nom, expr)| {
                            objet(&[
                                champ("type", &json_chaine("Nomme")),
                                champ("nom", &json_chaine(nom)),
                                champ("expr", &node_expr(expr)),
                            ])
                        })
                        .collect::<Vec<_>>(),
                ),
            ),
        ]),
        Expr::Index(i) => objet(&[
            champ("type", &json_chaine("Index")),
            champ("ligne", &i.ligne.to_string()),
            champ("colonne", &i.colonne.to_string()),
            champ("cible", &node_expr(&i.cible)),
            champ("index", &node_expr(&i.index)),
        ]),
        Expr::Membre(m) => objet(&[
            champ("type", &json_chaine("Membre")),
            champ("ligne", &m.ligne.to_string()),
            champ("colonne", &m.colonne.to_string()),
            champ("objet", &node_expr(&m.objet)),
            champ("nom", &json_chaine(&m.nom)),
        ]),
        Expr::FonctionAnonyme(f) => objet(&[
            champ("type", &json_chaine("FonctionAnonyme")),
            champ("ligne", &f.ligne.to_string()),
            champ("colonne", &f.colonne.to_string()),
            champ(
                "parametres",
                &json_tableau(&f.parametres.iter().map(node_parametre).collect::<Vec<_>>()),
            ),
            champ("type_retour", &opt_type(&f.type_retour)),
            champ("corps", &opt_bloc(&f.corps)),
            champ("expression", &opt_expr(f.expression.as_deref())),
        ]),
        Expr::Conditionnelle(c) => objet(&[
            champ("type", &json_chaine("Conditionnelle")),
            champ("ligne", &c.ligne.to_string()),
            champ("colonne", &c.colonne.to_string()),
            champ("condition", &node_expr(&c.condition)),
            champ("alors", &node_expr(&c.alors)),
            champ("sinon", &node_expr(&c.sinon)),
        ]),
        Expr::Etalement(e) => objet(&[
            champ("type", &json_chaine("Etalement")),
            champ("ligne", &e.ligne.to_string()),
            champ("colonne", &e.colonne.to_string()),
            champ("valeur", &node_expr(&e.valeur)),
        ]),
    }
}

fn node_partie(p: &PartieAst) -> String {
    match p {
        PartieAst::Texte(texte) => objet(&[
            champ("type", &json_chaine("Texte")),
            champ("valeur", &json_chaine(texte)),
        ]),
        PartieAst::Code(expr) => objet(&[
            champ("type", &json_chaine("Code")),
            champ("expr", &node_expr(expr)),
        ]),
    }
}

fn node_type(t: &TypeAnnot) -> String {
    objet(&[
        champ("type", &json_chaine("TypeAnnot")),
        champ("ligne", &t.ligne.to_string()),
        champ("colonne", &t.colonne.to_string()),
        champ("nom", &json_chaine(&t.nom)),
        champ("params", &liste_type(&t.params)),
    ])
}

fn liste_type(ts: &[TypeAnnot]) -> String {
    json_tableau(&ts.iter().map(node_type).collect::<Vec<_>>())
}

fn node_litteral(l: &Litteral) -> String {
    let valeur = match &l.valeur {
        ValeurLitteral::Entier(texte) => objet(&[
            champ("type", &json_chaine("Entier")),
            champ("valeur", &json_chaine(texte)),
        ]),
        ValeurLitteral::Reel(f) => objet(&[
            champ("type", &json_chaine("Reel")),
            champ("valeur", &json_reel(*f)),
        ]),
        ValeurLitteral::Texte(texte) => objet(&[
            champ("type", &json_chaine("Texte")),
            champ("valeur", &json_chaine(texte)),
        ]),
        ValeurLitteral::Booleen(b) => objet(&[
            champ("type", &json_chaine("Booleen")),
            champ("valeur", &json_booleen(*b).to_string()),
        ]),
        ValeurLitteral::Nul => objet(&[champ("type", &json_chaine("Nul"))]),
    };
    objet(&[
        champ("type", &json_chaine("Litteral")),
        champ("ligne", &l.ligne.to_string()),
        champ("colonne", &l.colonne.to_string()),
        champ("valeur", &valeur),
    ])
}
