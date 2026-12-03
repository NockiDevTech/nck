//! Vérificateur JSON pour les tests de parité P2.
//!
//! Entrée : un objet JSON `{"programme": <AST>}` écrit par
//! `outils/parity_verificateur.py`. Aucun crate de sérialisation externe n'est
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
fn liste(j: &Json) -> Result<&[Json], String> { if let Json::Array(a) = j { Ok(a) } else { Err("tableau AST attendu".into()) } }
fn type_nom(j: &Json) -> Result<String, String> { texte(get(j, "type")?) }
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
        "TexteFormate" => Expr::TexteFormate(TexteFormate { parties: Vec::new(), ligne, colonne }),
        "Appel" => {
            let mut nommes = Vec::new();
            if let Some(n) = option(j, "nommes") { for paire in liste(n)? { let p = liste(paire)?; if p.len() != 2 { return Err("argument nommé invalide".into()); } nommes.push((texte(&p[0])?, decode_expr(&p[1])?)); } }
            Expr::Appel(Appel { cible: Box::new(decode_expr(get(j, "cible")?)?), arguments: liste(get(j, "arguments")?)?.iter().map(decode_expr).collect::<Result<Vec<_>, _>>()?, nommes, ligne, colonne })
        },
        "Membre" => Expr::Membre(Membre { objet: Box::new(decode_expr(get(j, "objet")?)?), nom: texte(get(j, "nom")?)?, ligne, colonne }),
        "Index" => Expr::Index(Index { cible: Box::new(decode_expr(get(j, "cible")?)?), index: Box::new(decode_expr(get(j, "index")?)?), ligne, colonne }),
        _ => return Err(format!("nœud d'expression non pris en charge par nck-verif : {typ}")),
    })
}
fn decode_instr(j: &Json) -> Result<Instr, String> {
    let (ligne, colonne) = champs_pos(j); let typ = type_nom(j)?;
    Ok(match typ.as_str() {
        "DeclVariable" => Instr::DeclVariable(DeclVariable { nom: texte(get(j, "nom")?)?, type_annot: option(j, "type_annot").map(decode_type).transpose()?, valeur: option(j, "valeur").map(decode_expr).transpose()?.map(Box::new), constante: matches!(get(j, "constante")?, Json::Bool(true)), ligne, colonne }),
        "ExprInstr" => Instr::ExprInstr(ExprInstr { expr: Box::new(decode_expr(get(j, "expr")?)?), ligne, colonne }),
        "Affectation" => Instr::Affectation(Affectation { cible: Box::new(decode_expr(get(j, "cible")?)?), valeur: Box::new(decode_expr(get(j, "valeur")?)?), op: texte(get(j, "op")?)?, ligne, colonne }),
        "DeclEnum" => Instr::DeclEnum(DeclEnum { nom: texte(get(j, "nom")?)?, valeurs: liste(get(j, "valeurs")?)?.iter().map(texte).collect::<Result<Vec<_>, _>>()?, positions: Vec::new(), ligne, colonne }),
        "Importer" => {
            let noms = option(j, "noms").map(|n| liste(n)?.iter().map(texte).collect::<Result<Vec<_>, _>>()).transpose()?;
            Instr::Importer(Importer { chemin: texte(get(j, "chemin")?)?, alias: option(j, "alias").map(texte).transpose()?, noms, ligne, colonne })
        },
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
