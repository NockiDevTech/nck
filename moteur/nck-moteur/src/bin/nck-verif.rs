//! Vérificateur JSON pour les tests de parité P2.
//!
//! Entrée : un objet JSON `{"programme": <AST>}` écrit par
//! ``outils/parity_verificateur.py` (supprimé en P8)`. Aucun crate de sérialisation externe n'est
//! requis. Le format AST utilise `type` (nom Rust/Python du nœud), les champs
//! dataclass et les positions `ligne` / `colonne`.

use std::collections::HashMap;
use std::cell::RefCell;
use std::io::{self, Read};
use std::rc::Rc;
use nck_moteur::arbre::*;
use nck_moteur::erreurs::{ErreurNck, EspeceErreur};
use nck_moteur::verificateur::{self, EtatPartage, ModuleCharge, ParseurNck, ResolveurModules};

#[derive(Debug, Clone)]
enum Json { Null, Bool(bool), Number(String), String(String), Array(Vec<Json>), Object(Vec<(String, Json)>) }

struct Lecteur { chars: Vec<char>, index: usize }
impl Lecteur {
    fn nouveau(source: &str) -> Self { Self { chars: source.chars().collect(), index: 0 } }
    fn espaces(&mut self) { while self.chars.get(self.index).is_some_and(|c| c.is_whitespace()) { self.index += 1; } }
    fn prendre(&mut self) -> Result<Json, String> {
        self.espaces();
        match self.chars.get(self.index).copied() {
            Some('n') => { self.mot("null")?; Ok(Json::Null) }
            Some('t') => { self.mot("true")?; Ok(Json::Bool(true)) }
            Some('f') => { self.mot("false")?; Ok(Json::Bool(false)) }
            Some('"') => Ok(Json::String(self.chaine()?)),
            Some('[') => self.tableau(), Some('{') => self.objet(),
            Some('-' | '0'..='9') => self.nombre(),
            _ => Err(format!("JSON invalide près de la position {}", self.index)),
        }
    }
    fn mot(&mut self, attendu: &str) -> Result<(), String> {
        for c in attendu.chars() { if self.chars.get(self.index) != Some(&c) { return Err("JSON invalide".into()); } self.index += 1; }
        Ok(())
    }
    fn chaine(&mut self) -> Result<String, String> {
        self.index += 1; let mut sortie = String::new();
        while let Some(c) = self.chars.get(self.index).copied() {
            self.index += 1;
            match c {
                '"' => return Ok(sortie),
                '\\' => {
                    let e = *self.chars.get(self.index).ok_or("échappement JSON incomplet")?; self.index += 1;
                    match e { '"' => sortie.push('"'), '\\' => sortie.push('\\'), '/' => sortie.push('/'), 'b' => sortie.push('\u{8}'), 'f' => sortie.push('\u{c}'), 'n' => sortie.push('\n'), 'r' => sortie.push('\r'), 't' => sortie.push('\t'), 'u' => {
                        let fin = self.index + 4; let hex: String = self.chars.get(self.index..fin).ok_or("échappement unicode invalide")?.iter().collect();
                        let val = u32::from_str_radix(&hex, 16).map_err(|_| "échappement unicode invalide")?; self.index = fin;
                        sortie.push(char::from_u32(val).ok_or("caractère unicode invalide")?);
                    }, _ => return Err("échappement JSON invalide".into()) }
                }
                c => sortie.push(c),
            }
        }
        Err("chaîne JSON non terminée".into())
    }
    fn nombre(&mut self) -> Result<Json, String> {
        let debut = self.index;
        while self.chars.get(self.index).is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E')) { self.index += 1; }
        Ok(Json::Number(self.chars[debut..self.index].iter().collect()))
    }
    fn tableau(&mut self) -> Result<Json, String> {
        self.index += 1; self.espaces(); let mut vals = Vec::new();
        if self.chars.get(self.index) == Some(&']') { self.index += 1; return Ok(Json::Array(vals)); }
        loop { vals.push(self.prendre()?); self.espaces(); match self.chars.get(self.index) { Some(',') => self.index += 1, Some(']') => { self.index += 1; break; }, _ => return Err("tableau JSON invalide".into()) } }
        Ok(Json::Array(vals))
    }
    fn objet(&mut self) -> Result<Json, String> {
        self.index += 1; self.espaces(); let mut champs = Vec::new();
        if self.chars.get(self.index) == Some(&'}') { self.index += 1; return Ok(Json::Object(champs)); }
        loop { self.espaces(); if self.chars.get(self.index) != Some(&'"') { return Err("clé JSON invalide".into()); }
            let cle = self.chaine()?; self.espaces(); if self.chars.get(self.index) != Some(&':') { return Err("objet JSON invalide".into()); } self.index += 1;
            champs.push((cle, self.prendre()?)); self.espaces(); match self.chars.get(self.index) { Some(',') => self.index += 1, Some('}') => { self.index += 1; break; }, _ => return Err("objet JSON invalide".into()) }
        }
        Ok(Json::Object(champs))
    }
}

struct ResolveurAst(Rc<RefCell<HashMap<String, Programme>>>);

impl ResolveurModules for ResolveurAst {
    fn resoudre(
        &mut self,
        chemin: &str,
        depuis_fichier: &str,
        ligne: usize,
        colonne: usize,
    ) -> Result<ModuleCharge, ErreurNck> {
        let programme = self.0.borrow().get(chemin).cloned().ok_or_else(|| {
            ErreurNck::nouvelle(
                EspeceErreur::Type,
                format!("module introuvable : \"{chemin}\""),
                ligne,
                colonne,
                depuis_fichier,
            )
        })?;
        let mut module = ModuleCharge::nouveau(chemin.to_string());
        module.programme = Some(programme);
        Ok(module)
    }
}

struct ParseurAst(Rc<RefCell<HashMap<String, Programme>>>);

impl ParseurNck for ParseurAst {
    fn parser(&self, _source: &str, fichier: &str) -> Result<Programme, ErreurNck> {
        self.0.borrow().get(fichier).cloned().ok_or_else(|| {
            ErreurNck::nouvelle(
                EspeceErreur::Type,
                format!("module introuvable : \"{fichier}\""),
                0,
                0,
                fichier,
            )
        })
    }
}

fn get<'a>(j: &'a Json, cle: &str) -> Result<&'a Json, String> {
    if let Json::Object(o) = j { o.iter().find(|(k, _)| k == cle).map(|(_, v)| v).ok_or_else(|| format!("champ AST manquant: {cle}")) }
    else { Err("objet AST attendu".into()) }
}
fn option<'a>(j: &'a Json, cle: &str) -> Option<&'a Json> { get(j, cle).ok().filter(|v| !matches!(v, Json::Null)) }
fn texte(j: &Json) -> Result<String, String> { if let Json::String(s) = j { Ok(s.clone()) } else { Err("texte AST attendu".into()) } }
fn usize_json(j: &Json) -> usize { match j { Json::Number(n) => n.parse().unwrap_or(0), _ => 0 } }
fn champs_pos(j: &Json) -> (usize, usize) { (option(j, "ligne").map(usize_json).unwrap_or(0), option(j, "colonne").map(usize_json).unwrap_or(0)) }
/// `position_nom` / `position_nom2` exportés par ``outils/arbre_vers_json.py` (supprimé en P8)`.
fn position_ici(j: &Json, cle: &str) -> Option<(usize, usize)> {
    match option(j, cle)? {
        Json::Array(a) if a.len() == 2 => Some((usize_json(&a[0]), usize_json(&a[1]))),
        _ => None,
    }
}
fn pos_nom(j: &Json) -> Option<(usize, usize)> { position_ici(j, "position_nom") }
fn pos_nom2(j: &Json) -> Option<(usize, usize)> { position_ici(j, "position_nom2") }
fn liste(j: &Json) -> Result<&[Json], String> { if let Json::Array(a) = j { Ok(a) } else { Err("tableau AST attendu".into()) } }
fn type_nom(j: &Json) -> Result<String, String> { texte(get(j, "type")?) }
fn booleen(j: &Json) -> Result<bool, String> { match j { Json::Bool(b) => Ok(*b), _ => Err("booléen AST attendu".into()) } }
fn partie(j: &Json) -> Result<PartieAst, String> {
    if let Json::String(t) = j { return Ok(PartieAst::Texte(t.clone())); }
    Ok(PartieAst::Code(Box::new(decode_expr(j)?)))
}
/// `Option<TypeAnnot>` : `null` (ou champ absent) = annotation absente.
fn annot_optionnelle(j: &Json, cle: &str) -> Result<Option<TypeAnnot>, String> {
    match option(j, cle) {
        Some(a) => Ok(Some(decode_type(a)?)),
        None => Ok(None),
    }
}
fn decode_parametres(j: &Json) -> Result<Vec<Parametre>, String> {
    liste(j)?.iter().map(|p| {
        let (ligne, colonne) = champs_pos(p);
        Ok(Parametre {
            nom: texte(get(p, "nom")?)?,
            type_annot: annot_optionnelle(p, "type_annot")?,
            defaut: option(p, "defaut").map(decode_expr).transpose()?.map(Box::new),
            variadique: option(p, "variadique").map(booleen).transpose()?.unwrap_or(false),
            ligne, colonne,
        })
    }).collect()
}
fn decode_bloc(j: &Json) -> Result<Bloc, String> {
    let (ligne, colonne) = champs_pos(j);
    Ok(Bloc { instructions: liste(get(j, "instructions")?)?.iter().map(decode_instr).collect::<Result<Vec<_>, _>>()?, ligne, colonne })
}
fn decode_branche(j: &Json) -> Result<Option<BrancheSinon>, String> {
    match option(j, "sinon") {
        None => Ok(None),
        Some(b) => Ok(Some(match type_nom(b)?.as_str() {
            "Si" => BrancheSinon::Si(Box::new(decode_si(b)?)),
            _ => BrancheSinon::Bloc(decode_bloc(b)?),
        })),
    }
}
fn decode_si(j: &Json) -> Result<Si, String> {
    let (ligne, colonne) = champs_pos(j);
    Ok(Si { condition: Box::new(decode_expr(get(j, "condition")?)?), alors: decode_bloc(get(j, "alors")?)?, sinon: decode_branche(j)?, ligne, colonne })
}
fn decode_type(j: &Json) -> Result<TypeAnnot, String> {
    let (ligne, colonne) = champs_pos(j);
    let params = option(j, "params").map(liste).transpose()?.unwrap_or(&[]).iter().map(decode_type).collect::<Result<Vec<_>, _>>()?;
    Ok(TypeAnnot { nom: texte(get(j, "nom")?)?, params, ligne, colonne })
}
fn decode_programme(j: &Json) -> Result<Programme, String> {
    let (ligne, colonne) = champs_pos(j);
    let instructions = liste(get(j, "instructions")?)?.iter().map(decode_instr).collect::<Result<Vec<_>, _>>()?;
    Ok(Programme { instructions, ligne, colonne })
}
fn decode_expr(j: &Json) -> Result<Expr, String> {
    let (ligne, colonne) = champs_pos(j); let typ = type_nom(j)?;
    Ok(match typ.as_str() {
        "Litteral" => {
            let v = get(j, "valeur")?;
            let valeur = match v { Json::Null => ValeurLitteral::Nul, Json::Bool(b) => ValeurLitteral::Booleen(*b), Json::String(s) => ValeurLitteral::Texte(s.clone()), Json::Number(n) if n.contains(['.', 'e', 'E']) => ValeurLitteral::Reel(n.parse().map_err(|_| "réel AST invalide")?), Json::Number(n) => ValeurLitteral::Entier(n.clone()), _ => return Err("littéral AST invalide".into()) };
            Expr::Litteral(Litteral { valeur, ligne, colonne })
        }
        "Identifiant" => Expr::Identifiant(Identifiant { nom: texte(get(j, "nom")?)?, ligne, colonne }),
        "Binaire" => Expr::Binaire(Binaire { op: texte(get(j, "op")?)?, gauche: Box::new(decode_expr(get(j, "gauche")?)?), droite: Box::new(decode_expr(get(j, "droite")?)?), ligne, colonne }),
        "Logique" => Expr::Logique(Logique { op: texte(get(j, "op")?)?, gauche: Box::new(decode_expr(get(j, "gauche")?)?), droite: Box::new(decode_expr(get(j, "droite")?)?), ligne, colonne }),
        "Unaire" => Expr::Unaire(Unaire { op: texte(get(j, "op")?)?, operande: Box::new(decode_expr(get(j, "operande")?)?), ligne, colonne }),
        "ListeLit" => Expr::ListeLit(ListeLit { elements: liste(get(j, "elements")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, ligne, colonne }),
        "DicoLit" => {
            let mut entrees = Vec::new(); for e in liste(get(j, "entrees")?)? { let p = liste(e)?; if p.len() != 2 { return Err("paire dictionnaire invalide".into()); } entrees.push((decode_expr(&p[0])?, decode_expr(&p[1])?)); }
            Expr::DicoLit(DicoLit { entrees, ligne, colonne })
        }
        "TexteFormate" => Expr::TexteFormate(TexteFormate { parties: liste(get(j, "parties")?)?.iter().map(partie).collect::<Result<Vec<_>, _>>()?, ligne, colonne }),
        "Appel" => {
            let mut nommes = Vec::new();
            if let Some(n) = option(j, "nommes") { for paire in liste(n)? { let p = liste(paire)?; if p.len() != 2 { return Err("argument nommé invalide".into()); } nommes.push((texte(&p[0])?, decode_expr(&p[1])?)); } }
            Expr::Appel(Appel { cible: Box::new(decode_expr(get(j, "cible")?)?), arguments: liste(get(j, "arguments")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, nommes, ligne, colonne })
        },
        "Membre" => Expr::Membre(Membre { objet: Box::new(decode_expr(get(j, "objet")?)?), nom: texte(get(j, "nom")?)?, ligne, colonne }),
        "Index" => Expr::Index(Index { cible: Box::new(decode_expr(get(j, "cible")?)?), index: Box::new(decode_expr(get(j, "index")?)?), ligne, colonne }),
        "FonctionAnonyme" => Expr::FonctionAnonyme(decode_fonction_anonyme(j)?),
        "Conditionnelle" => {
            let c = Conditionnelle { condition: Box::new(decode_expr(get(j, "condition")?)?), alors: Box::new(decode_expr(get(j, "alors")?)?), sinon: Box::new(decode_expr(get(j, "sinon")?)?), ligne, colonne };
            Expr::Conditionnelle(c)
        },
        "Etalement" => Expr::Etalement(Etalement { valeur: Box::new(decode_expr(get(j, "valeur")?)?), ligne, colonne }),
        _ => return Err(format!("nœud d'expression non pris en charge par nck-verif : {typ}")),
    })
}
fn decode_decl_variable(j: &Json) -> Result<DeclVariable, String> {
    let (ligne, colonne) = champs_pos(j);
    Ok(DeclVariable { nom: texte(get(j, "nom")?)?, type_annot: annot_optionnelle(j, "type_annot")?, valeur: option(j, "valeur").map(decode_expr).transpose()?.map(Box::new), constante: option(j, "constante").map(booleen).transpose()?.unwrap_or(false), position_nom: pos_nom(j), ligne, colonne })
}
/// `DeclFonction` (méthodes de classe comprises) : `statique` et `abstraite`
/// viennent des champs JSON, comme côté Python.
fn decode_fonction(j: &Json) -> Result<DeclFonction, String> {
    let (ligne, colonne) = champs_pos(j);
    let decorateurs = option(j, "decorateurs").map(liste).transpose()?.map(|l| l.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()).transpose()?.unwrap_or_default();
    Ok(DeclFonction {
        nom: texte(get(j, "nom")?)?,
        parametres: decode_parametres(get(j, "parametres")?)?,
        type_retour: decode_type(get(j, "type_retour")?)?,
        corps: option(j, "corps").map(decode_bloc).transpose()?,
        decorateurs,
        statique: option(j, "statique").map(booleen).transpose()?.unwrap_or(false),
        abstraite: option(j, "abstraite").map(booleen).transpose()?.unwrap_or(false),
        position_nom: pos_nom(j),
        ligne, colonne,
    })
}
fn decode_fonction_anonyme(j: &Json) -> Result<FonctionAnonyme, String> {
    let (ligne, colonne) = champs_pos(j);
    Ok(FonctionAnonyme {
        parametres: option(j, "parametres").map(decode_parametres).transpose()?.unwrap_or_default(),
        type_retour: annot_optionnelle(j, "type_retour")?,
        corps: option(j, "corps").map(decode_bloc).transpose().unwrap_or(None),
        expression: option(j, "expression").map(decode_expr).transpose()?.map(Box::new),
        ligne, colonne,
    })
}
fn decode_instr(j: &Json) -> Result<Instr, String> {
    let (ligne, colonne) = champs_pos(j); let typ = type_nom(j)?;
    Ok(match typ.as_str() {
        "DeclVariable" => Instr::DeclVariable(decode_decl_variable(j)?),
        "ExprInstr" => Instr::ExprInstr(ExprInstr { expr: Box::new(decode_expr(get(j, "expr")?)?), ligne, colonne }),
        "Affectation" => Instr::Affectation(Affectation { cible: Box::new(decode_expr(get(j, "cible")?)?), valeur: Box::new(decode_expr(get(j, "valeur")?)?), op: texte(get(j, "op")?)?, ligne, colonne }),
        "DeclEnum" => Instr::DeclEnum(DeclEnum { nom: texte(get(j, "nom")?)?, valeurs: liste(get(j, "valeurs")?)?.iter().map(texte).collect::<Result<Vec<_>, _>>()?, positions: Vec::new(), position_nom: pos_nom(j), ligne, colonne }),
        "Importer" => {
            let noms = option(j, "noms").map(|n| liste(n)?.iter().map(texte).collect::<Result<Vec<_>, _>>()).transpose()?;
            Instr::Importer(Importer { chemin: texte(get(j, "chemin")?)?, alias: option(j, "alias").map(texte).transpose()?, noms, ligne, colonne })
        },
        "Bloc" => Instr::Bloc(decode_bloc(j)?),
        "Si" => Instr::Si(decode_si(j)?),
        "TantQue" => Instr::TantQue(TantQue { condition: Box::new(decode_expr(get(j, "condition")?)?), corps: decode_bloc(get(j, "corps")?)?, ligne, colonne }),
        "Pour" => Instr::Pour(Pour { variable: texte(get(j, "variable")?)?, iterable: Box::new(decode_expr(get(j, "iterable")?)?), corps: decode_bloc(get(j, "corps")?)?, variable2: option(j, "variable2").map(texte).transpose()?, position_nom: pos_nom(j), position_nom2: pos_nom2(j), ligne, colonne }),
        "Selon" => Instr::Selon(Selon { sujet: Box::new(decode_expr(get(j, "sujet")?)?), cas: liste(get(j, "cas")?)?.iter().map(|c| { let (l, co) = champs_pos(c); Ok(Cas { valeurs: liste(get(c, "valeurs")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, corps: decode_bloc(get(c, "corps")?)?, ligne: l, colonne: co }) }).collect::<Result<Vec<_>, String>>()?, sinon: option(j, "sinon").map(decode_bloc).transpose()?, ligne, colonne }),
        "Retourner" => Instr::Retourner(Retourner { valeur: option(j, "valeur").map(decode_expr).transpose()?.map(Box::new), ligne, colonne }),
        "Arreter" => Instr::Arreter(Arreter { ligne, colonne }),
        "Continuer" => Instr::Continuer(Continuer { ligne, colonne }),
        "Lever" => Instr::Lever(Lever { valeur: Box::new(decode_expr(get(j, "valeur")?)?), ligne, colonne }),
        "DeclFonction" => Instr::DeclFonction(decode_fonction(j)?),
        "DeclClasse" => {
            let constantes = liste(get(j, "constantes")?)?.iter().map(decode_decl_variable).collect::<Result<Vec<_>, _>>()?;
            let methodes = liste(get(j, "methodes")?)?.iter().map(decode_fonction).collect::<Result<Vec<_>, String>>()?;
            let champs = liste(get(j, "champs")?)?.iter().map(|c| {
                let (l, co) = champs_pos(c);
                Ok(Champ { nom: texte(get(c, "nom")?)?, type_annot: decode_type(get(c, "type_annot")?)?, defaut: option(c, "defaut").map(decode_expr).transpose()?.map(Box::new), ligne: l, colonne: co })
            }).collect::<Result<Vec<_>, String>>()?;
            Instr::DeclClasse(DeclClasse { nom: texte(get(j, "nom")?)?, parent: option(j, "parent").map(texte).transpose()?, champs, methodes, constantes, position_nom: pos_nom(j), ligne, colonne })
        },
        "Essayer" => Instr::Essayer(Essayer { corps: decode_bloc(get(j, "corps")?)?, clauses: liste(get(j, "clauses")?)?.iter().map(|c| { let (l, co) = champs_pos(c); Ok(Attraper { variable: texte(get(c, "variable")?)?, type_annot: option(c, "type_annot").map(decode_type).transpose()?, corps: decode_bloc(get(c, "corps")?)?, position_nom: pos_nom(c), ligne: l, colonne: co }) }).collect::<Result<Vec<_>, String>>()?, enfin: option(j, "enfin").map(decode_bloc).transpose()?, ligne, colonne }),
        "DeclMultiple" => {
            let positions = liste(get(j, "positions")?)?.iter().map(|p| { let t = liste(p)?; Ok((usize_json(&t[0]), usize_json(&t[1]))) }).collect::<Result<Vec<(usize, usize)>, String>>()?;
            Instr::DeclMultiple(DeclMultiple { noms: liste(get(j, "noms")?)?.iter().map(texte).collect::<Result<Vec<_>, _>>()?, valeurs: liste(get(j, "valeurs")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, constante: option(j, "constante").map(booleen).transpose()?.unwrap_or(false), positions, position_nom: pos_nom(j), ligne, colonne })
        },
        "AffectationMultiple" => Instr::AffectationMultiple(AffectationMultiple { cibles: liste(get(j, "cibles")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, valeurs: liste(get(j, "valeurs")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, ligne, colonne }),
        _ => return Err(format!("nœud d'instruction non pris en charge par nck-verif : {typ}")),
    })
}
fn json_str(s: &str) -> String { let mut r=String::from("\""); for c in s.chars() { match c { '"'=>r.push_str("\\\""),'\\'=>r.push_str("\\\\"),'\n'=>r.push_str("\\n"),'\r'=>r.push_str("\\r"),'\t'=>r.push_str("\\t"), c=>r.push(c) } } r.push('"'); r }

fn main() {
    let mut source = String::new(); if io::stdin().read_to_string(&mut source).is_err() { println!("{{\"ok\":false,\"message\":\"entrée impossible à lire\"}}"); std::process::exit(2); }
    let result = (|| -> Result<(), String> {
        let mut lecteur = Lecteur::nouveau(&source); let json = lecteur.prendre()?;
        let programme = decode_programme(get(&json, "programme")?)?;
        let fichier = option(&json, "fichier").map(texte).transpose()?.unwrap_or_else(|| "<entrée>".to_string());
        let mut modules = HashMap::new();
        if let Some(Json::Object(entrees)) = option(&json, "modules") {
            for (chemin, ast) in entrees { modules.insert(chemin.clone(), decode_programme(ast)?); }
        }
        let modules = Rc::new(RefCell::new(modules));
        let mut etat = EtatPartage::nouveau();
        etat.resolveur = Some(Rc::new(RefCell::new(ResolveurAst(modules.clone()))));
        etat.parseur = Some(Rc::new(ParseurAst(modules)));
        verificateur::verifier_avec(&programme, &fichier, Rc::new(RefCell::new(etat)))
            .map_err(|e| format!("{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}", e.espece.nom_classe_python(), e.message, e.ligne, e.colonne, e.fichier))
    })();
    match result {
        Ok(()) => println!("{{\"ok\":true}}"),
        Err(e) if e.contains('\u{1f}') => {
            let p = e.split('\u{1f}').collect::<Vec<_>>();
            println!("{{\"ok\":false,\"type\":{},\"message\":{},\"l\":{},\"c\":{},\"f\":{}}}", json_str(p[0]), json_str(p[1]), p[2], p[3], json_str(p[4]));
        }
        Err(e) => println!("{{\"ok\":false,\"erreur\":{}}}", json_str(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Décode un `Programme` écrit à la main (l'objet interne, sans l'enveloppe
    /// `{"programme": …}` que pose ``outils/arbre_vers_json.py` (supprimé en P8)`).
    fn programme(brut: &str) -> Result<Programme, String> {
        decode_programme(&Lecteur::nouveau(brut).prendre()?)
    }

    fn expr(brut: &str) -> Result<Expr, String> {
        let json = Lecteur::nouveau(brut).prendre()?;
        decode_expr(&json)
    }

    #[test]
    fn litteraux_normales_comme_le_lexer() {
        // `007` est déjà normalisé côté Python ; le décodeur garde le texte.
        match expr(r#"{"type":"Litteral","valeur":7}"#).unwrap() {
            Expr::Litteral(l) => assert_eq!(l.valeur, ValeurLitteral::Entier("7".into())),
            autre => panic!("attendu un littéral, reçu {autre:?}"),
        }
        match expr(r#"{"type":"Litteral","valeur":2.5}"#).unwrap() {
            Expr::Litteral(l) => assert_eq!(l.valeur, ValeurLitteral::Reel(2.5)),
            autre => panic!("attendu un littéral, reçu {autre:?}"),
        }
        // Un réel entier garde sa forme : `2.0` ne doit pas devenir un entier.
        match expr(r#"{"type":"Litteral","valeur":2.0}"#).unwrap() {
            Expr::Litteral(l) => assert_eq!(l.valeur, ValeurLitteral::Reel(2.0)),
            autre => panic!("attendu un littéral, reçu {autre:?}"),
        }
        match expr(r#"{"type":"Litteral","valeur":null}"#).unwrap() {
            Expr::Litteral(l) => assert_eq!(l.valeur, ValeurLitteral::Nul),
            autre => panic!("attendu un littéral, reçu {autre:?}"),
        }
    }

    #[test]
    fn texte_formate_conserve_ses_parties() {
        // Régression : les parties étaient perdues (`parties: Vec::new()`).
        let brut = r#"{"type":"TexteFormate","parties":["a",{"type":"Identifiant","nom":"x"}],"ligne":3,"colonne":1}"#;
        match expr(brut).unwrap() {
            Expr::TexteFormate(t) => {
                assert_eq!(t.parties.len(), 2);
                assert_eq!(t.parties[0], PartieAst::Texte("a".into()));
                match &t.parties[1] {
                    PartieAst::Code(e) => assert!(matches!(**e, Expr::Identifiant(_))),
                    autre => panic!("attendu une expression, reçu {autre:?}"),
                }
            }
            autre => panic!("attendu un texte formaté, reçu {autre:?}"),
        }
    }

    #[test]
    fn annotation_de_retour_obligatoire() {
        // `TypeAnnot` n'a pas d'`Option` côté Rust : sans ce champ, une méthode
        // sans `-> type` se voyait imposer `quelconque` au lieu de `rien`.
        let brut = r#"{"type":"Programme","instructions":[{"type":"DeclFonction","nom":"f","parametres":[],"corps":null,"ligne":1,"colonne":1}]}"#;
        let erreur = programme(brut).unwrap_err();
        assert!(erreur.contains("type_retour"), "message inattendu : {erreur}");
    }

    #[test]
    fn drapeaux_de_methode_lus_depuis_le_json() {
        // Régression : `statique`/`abstraite` étaient passés en `false` en dur.
        let brut = r#"{"type":"Programme","instructions":[
            {"type":"DeclClasse","nom":"A","parent":null,"champs":[],
             "methodes":[
               {"type":"DeclFonction","nom":"aide","parametres":[],
                "type_retour":{"nom":"texte","params":[]},"corps":null,
                "statique":true,"abstraite":false,"ligne":2,"colonne":5},
               {"type":"DeclFonction","nom":"aire","parametres":[],
                "type_retour":{"nom":"reel","params":[]},"corps":null,
                "statique":false,"abstraite":true,"ligne":3,"colonne":5}],
             "constantes":[],"ligne":1,"colonne":1}],
            "ligne":1,"colonne":1}"#;
        let prog = programme(brut).unwrap();
        let Instr::DeclClasse(c) = &prog.instructions[0] else {
            panic!("attendu une classe")
        };
        assert!(c.methodes[0].statique && !c.methodes[0].abstraite);
        assert!(!c.methodes[1].statique && c.methodes[1].abstraite);
        assert!(c.methodes[1].corps.is_none());
    }

    #[test]
    fn positions_en_nombres() {
        // `DeclMultiple.positions` : paires de nombres (et non de chaînes).
        let brut = r#"{"type":"Programme","instructions":[{"type":"DeclMultiple","noms":["a","b"],"valeurs":[{"type":"Litteral","valeur":1},{"type":"Litteral","valeur":2}],"constante":false,"positions":[[1,10],[1,13]],"ligne":1,"colonne":1}],"ligne":1,"colonne":1}"#;
        let prog = programme(brut).unwrap();
        let Instr::DeclMultiple(d) = &prog.instructions[0] else {
            panic!("attendu une déclaration multiple")
        };
        assert_eq!(d.positions, vec![(1, 10), (1, 13)]);
    }
}
