#!/usr/bin/env python3
"""Génère `moteur/nck-moteur/tests/cas_verificateur/fixtures.rs` (paquet P2).

Le parseur Rust (`src/parseur.rs`) est la propriété du paquet P1 et n'existe
pas encore : les tests du vérificateur construisent donc leur AST **à la main**.
Pour ne pas avoir 128 programmes écrits à la main (et pour que les attendus
soient exactement ceux du moteur de référence), ce script :

1. lit le corpus `moteur/nck-moteur/tests/cas_verificateur/cas/*.nck`
   (+ `exemples/**/*.nck`, tous valides) ;
2. le parse avec `nck.parseur` et le vérifie avec `nck.verificateur`
   → l'attendu est **ce que produit le Python** (`OK` ou `ERR l:c message`) ;
3. sérialise l'AST Python en littéraux Rust (`arbre::*`) ;
4. écrit `fixtures.rs` : une table `CAS` que `tests/port_verificateur.rs`
   soumet au vérificateur Rust.

Ainsi « le Rust doit produire la même erreur, à la même position, avec le même
message » est vérifié automatiquement, sans parseur Rust.

Usage :
    python3 outils/fix_verificateur.py            # régénère fixtures.rs
    python3 outils/fix_verificateur.py --verbeux  # idem + résumé par cas

Ce fichier est un outil de développement (comme `parity_lexeur.py`) : il ne fait
pas partie du moteur et n'est pas exécutable par l'utilisateur final.
"""

from __future__ import annotations

import argparse
import pathlib
import sys
from dataclasses import fields, is_dataclass

RACINE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE))

from nck.erreurs import ErreurType  # noqa: E402
from nck.parseur import parser  # noqa: E402
from nck.verificateur import verifier as verifier_py  # noqa: E402

MOTEUR = RACINE / "moteur" / "nck-moteur"
CAS = MOTEUR / "tests" / "cas_verificateur" / "cas"
SORTIE = MOTEUR / "tests" / "cas_verificateur" / "fixtures.rs"
FICHIER_TEST = "<test>"

# ---------------------------------------------------------------- sérialisation

BOOL_EN_TETE = {"True", "False", "None"}


def chaine_rust(s: str) -> str:
    """Littéral de chaîne Rust, échappements identiques à ceux de `repr_py`."""
    out = ['"']
    for c in s:
        if c == '"':
            out.append('\\"')
        elif c == "\\":
            out.append("\\\\")
        elif c == "\n":
            out.append("\\n")
        elif c == "\r":
            out.append("\\r")
        elif c == "\t":
            out.append("\\t")
        else:
            out.append(c)
    out.append('"')
    return "".join(out)


def texte_rust(s: str) -> str:
    return f"{chaine_rust(s)}.to_string()"


def nombre_rust(v) -> str:
    """`Litteral.valeur` Python → `ValeurLitteral` Rust.

    `booleen` **avant** `entier` : en Python `isinstance(True, int)` est vrai.
    Les entiers sont stockés en texte décimal normalisé (cf. `arbre.rs`).
    """
    if v is True:
        return "ValeurLitteral::Booleen(true)"
    if v is False:
        return "ValeurLitteral::Booleen(false)"
    if v is None:
        return "ValeurLitteral::Nul"
    if isinstance(v, int):
        return f"ValeurLitteral::Entier({chaine_rust(str(v))}.to_string())"
    if isinstance(v, float):
        return f"ValeurLitteral::Reel({repr(v)}f64)"
    if isinstance(v, str):
        return f"ValeurLitteral::Texte({chaine_rust(v)}.to_string())"
    raise TypeError(f"littéral non géré : {type(v).__name__} ({v!r})")


def option_pos(noeud, attribut: str) -> str:
    """`position_nom` / `position_nom2` (P6) en littéral Rust `Option`."""
    valeur = getattr(noeud, attribut, None)
    if valeur is None:
        return "None"
    return f"Some(({valeur[0]}, {valeur[1]}))"


# Nœuds de `arbre.rs` qui portent `position_nom` (extension additive P6).
PORTENT_POSITION_NOM = {
    "DeclVariable",
    "DeclMultiple",
    "Pour",
    "DeclEnum",
    "DeclClasse",
    "Attraper",
    "DeclFonction",
}


def pos(noeud) -> str:
    """Position du nœud, **puis** `position_nom`/`position_nom2` (P6).

    Seules les structures listées dans `PORTENT_POSITION_NOM` ont le champ
    côté Rust ; pour les autres, seul `ligne`/`colonne` est émis.
    """
    base = f"ligne: {noeud.ligne}, colonne: {noeud.colonne}"
    if type(noeud).__name__ not in PORTENT_POSITION_NOM:
        return base
    sortie = f"position_nom: {option_pos(noeud, 'position_nom')}, {base}"
    if hasattr(noeud, "position_nom2"):
        sortie += f", position_nom2: {option_pos(noeud, 'position_nom2')}"
    return sortie


def e_type_annot(t) -> str:
    """`TypeAnnot` nu (champs non optionnels : `Champ.type_annot`, …)."""
    params = ", ".join(e_type_annot(p) for p in t.params)
    return (
        f"TypeAnnot {{ nom: {texte_rust(t.nom)}, params: vec![{params}], "
        f"{pos(t)} }}"
    )


def e_type_annot_opt(t) -> str:
    """`Option<TypeAnnot>` (champs optionnels : `Parametre.type_annot`, …)."""
    if t is None:
        return "None"
    return f"Some({e_type_annot(t)})"


def e_expr(e) -> str:
    nom = type(e).__name__
    if nom == "Litteral":
        return (
            f"Expr::Litteral(Litteral {{ valeur: {nombre_rust(e.valeur)}, {pos(e)} }})"
        )
    if nom == "TexteFormate":
        parties = []
        for p in e.parties:
            if isinstance(p, str):
                parties.append(f"PartieAst::Texte({chaine_rust(p)}.to_string())")
            else:
                parties.append(f"PartieAst::Code(Box::new({e_expr(p)}))")
        return (
            f"Expr::TexteFormate(TexteFormate {{ parties: vec![{', '.join(parties)}], "
            f"{pos(e)} }})"
        )
    if nom == "ListeLit":
        elements = ", ".join(e_expr(x) for x in e.elements)
        return f"Expr::ListeLit(ListeLit {{ elements: vec![{elements}], {pos(e)} }})"
    if nom == "DicoLit":
        entrees = ", ".join(f"({e_expr(k)}, {e_expr(v)})" for k, v in e.entrees)
        return f"Expr::DicoLit(DicoLit {{ entrees: vec![{entrees}], {pos(e)} }})"
    if nom == "Identifiant":
        return f"Expr::Identifiant(Identifiant {{ nom: {texte_rust(e.nom)}, {pos(e)} }})"
    if nom == "Unaire":
        return (
            f"Expr::Unaire(Unaire {{ op: {texte_rust(e.op)}, "
            f"operande: Box::new({e_expr(e.operande)}), {pos(e)} }})"
        )
    if nom == "Binaire":
        return (
            f"Expr::Binaire(Binaire {{ op: {texte_rust(e.op)}, "
            f"gauche: Box::new({e_expr(e.gauche)}), "
            f"droite: Box::new({e_expr(e.droite)}), {pos(e)} }})"
        )
    if nom == "Logique":
        return (
            f"Expr::Logique(Logique {{ op: {texte_rust(e.op)}, "
            f"gauche: Box::new({e_expr(e.gauche)}), "
            f"droite: Box::new({e_expr(e.droite)}), {pos(e)} }})"
        )
    if nom == "Appel":
        arguments = ", ".join(e_expr(a) for a in e.arguments)
        nommes = ", ".join(f"({texte_rust(n)}, {e_expr(v)})" for n, v in e.nommes)
        return (
            f"Expr::Appel(Appel {{ cible: Box::new({e_expr(e.cible)}), "
            f"arguments: vec![{arguments}], nommes: vec![{nommes}], {pos(e)} }})"
        )
    if nom == "Membre":
        return (
            f"Expr::Membre(Membre {{ objet: Box::new({e_expr(e.objet)}), "
            f"nom: {texte_rust(e.nom)}, {pos(e)} }})"
        )
    if nom == "Index":
        return (
            f"Expr::Index(Index {{ cible: Box::new({e_expr(e.cible)}), "
            f"index: Box::new({e_expr(e.index)}), {pos(e)} }})"
        )
    if nom == "FonctionAnonyme":
        parametres = ", ".join(e_parametre(p) for p in e.parametres)
        corps = "None" if e.corps is None else f"Some({e_bloc(e.corps)})"
        expression = (
            "None" if e.expression is None else f"Some(Box::new({e_expr(e.expression)}))"
        )
        return (
            f"Expr::FonctionAnonyme(FonctionAnonyme {{ parametres: vec![{parametres}], "
            f"type_retour: {e_type_annot_opt(e.type_retour)}, corps: {corps}, "
            f"expression: {expression}, {pos(e)} }})"
        )
    if nom == "Conditionnelle":
        return (
            f"Expr::Conditionnelle(Conditionnelle {{ "
            f"condition: Box::new({e_expr(e.condition)}), "
            f"alors: Box::new({e_expr(e.alors)}), "
            f"sinon: Box::new({e_expr(e.sinon)}), {pos(e)} }})"
        )
    if nom == "Etalement":
        return (
            f"Expr::Etalement(Etalement {{ valeur: Box::new({e_expr(e.valeur)}), "
            f"{pos(e)} }})"
        )
    raise TypeError(f"expression non gérée : {nom}")


def e_parametre(p) -> str:
    defaut = "None" if p.defaut is None else f"Some(Box::new({e_expr(p.defaut)}))"
    return (
        f"Parametre {{ nom: {texte_rust(p.nom)}, "
        f"type_annot: {e_type_annot_opt(p.type_annot)}, defaut: {defaut}, "
        f"variadique: {'true' if p.variadique else 'false'}, {pos(p)} }}"
    )


def e_si(i) -> str:
    """`Si` nu — sert aussi de branche `sinon` (`elif`), qui n'est pas un `Instr`."""
    return (
        f"Si {{ condition: Box::new({e_expr(i.condition)}), "
        f"alors: {e_bloc(i.alors)}, sinon: {e_branche_sinon(i.sinon)}, {pos(i)} }}"
    )


def e_branche_sinon(b) -> str:
    if b is None:
        return "None"
    from nck.arbre import Bloc as BlocPy
    from nck.arbre import Si as SiPy

    if isinstance(b, SiPy):
        return f"Some(BrancheSinon::Si(Box::new({e_si(b)})))"
    if isinstance(b, BlocPy):
        return f"Some(BrancheSinon::Bloc({e_bloc(b)}))"
    raise TypeError(f"branche 'sinon' non gérée : {type(b).__name__}")


def e_bloc(b) -> str:
    instructions = ", ".join(e_instr(i) for i in b.instructions)
    return f"Bloc {{ instructions: vec![{instructions}], {pos(b)} }}"


# ------------------------------------------------- structures « nues »
#
# Certaines listes de l'AST Rust ne contiennent pas des `Instr` mais des
# structures directement : `DeclClasse.champs` (`Champ`), `.methodes`
# (`DeclFonction`), `.constantes` (`DeclVariable`), `Essayer.clauses`
# (`Attraper`) et `Selon.cas` (`Cas`). D'où ces émetteurs nus, dont se sert
# `e_instr` pour les envelopper dans la bonne variante.


def e_decl_variable(i) -> str:
    valeur = "None" if i.valeur is None else f"Some(Box::new({e_expr(i.valeur)}))"
    return (
        f"DeclVariable {{ nom: {texte_rust(i.nom)}, "
        f"type_annot: {e_type_annot_opt(i.type_annot)}, valeur: {valeur}, "
        f"constante: {'true' if i.constante else 'false'}, {pos(i)} }}"
    )


def e_champ(i) -> str:
    defaut = "None" if i.defaut is None else f"Some(Box::new({e_expr(i.defaut)}))"
    return (
        f"Champ {{ nom: {texte_rust(i.nom)}, "
        f"type_annot: {e_type_annot(i.type_annot)}, defaut: {defaut}, {pos(i)} }}"
    )


def e_decl_fonction(i) -> str:
    parametres = ", ".join(e_parametre(p) for p in i.parametres)
    corps = "None" if i.corps is None else f"Some({e_bloc(i.corps)})"
    decorateurs = ", ".join(e_expr(d) for d in i.decorateurs)
    return (
        f"DeclFonction {{ nom: {texte_rust(i.nom)}, "
        f"parametres: vec![{parametres}], type_retour: {e_type_annot(i.type_retour)}, "
        f"corps: {corps}, decorateurs: vec![{decorateurs}], "
        f"statique: {'true' if i.statique else 'false'}, "
        f"abstraite: {'true' if i.abstraite else 'false'}, {pos(i)} }}"
    )


def e_attraper(i) -> str:
    return (
        f"Attraper {{ variable: {texte_rust(i.variable)}, "
        f"type_annot: {e_type_annot_opt(i.type_annot)}, corps: {e_bloc(i.corps)}, "
        f"{pos(i)} }}"
    )


def e_cas(i) -> str:
    valeurs = ", ".join(e_expr(v) for v in i.valeurs)
    return f"Cas {{ valeurs: vec![{valeurs}], corps: {e_bloc(i.corps)}, {pos(i)} }}"


def e_instr(i) -> str:
    nom = type(i).__name__
    if nom == "DeclVariable":
        return f"Instr::DeclVariable({e_decl_variable(i)})"
    if nom == "Champ":
        return e_champ(i)
    if nom == "DeclFonction":
        return f"Instr::DeclFonction({e_decl_fonction(i)})"
    if nom == "Attraper":
        return e_attraper(i)
    if nom == "Cas":
        return e_cas(i)
    if nom == "DeclMultiple":
        valeurs = ", ".join(e_expr(v) for v in i.valeurs)
        positions = ", ".join(f"({l}, {c})" for l, c in i.positions)
        return (
            f"Instr::DeclMultiple(DeclMultiple {{ noms: vec!["
            f"{', '.join(texte_rust(n) for n in i.noms)}], valeurs: vec![{valeurs}], "
            f"constante: {'true' if i.constante else 'false'}, "
            f"positions: vec![{positions}], {pos(i)} }})"
        )
    if nom == "AffectationMultiple":
        cibles = ", ".join(e_expr(c) for c in i.cibles)
        valeurs = ", ".join(e_expr(v) for v in i.valeurs)
        return (
            f"Instr::AffectationMultiple(AffectationMultiple {{ cibles: vec![{cibles}], "
            f"valeurs: vec![{valeurs}], {pos(i)} }})"
        )
    if nom == "DeclEnum":
        positions = ", ".join(f"({l}, {c})" for l, c in i.positions)
        return (
            f"Instr::DeclEnum(DeclEnum {{ nom: {texte_rust(i.nom)}, valeurs: vec!["
            f"{', '.join(texte_rust(v) for v in i.valeurs)}], "
            f"positions: vec![{positions}], {pos(i)} }})"
        )
    if nom == "Affectation":
        return (
            f"Instr::Affectation(Affectation {{ cible: Box::new({e_expr(i.cible)}), "
            f"valeur: Box::new({e_expr(i.valeur)}), op: {texte_rust(i.op)}, {pos(i)} }})"
        )
    if nom == "ExprInstr":
        return f"Instr::ExprInstr(ExprInstr {{ expr: Box::new({e_expr(i.expr)}), {pos(i)} }})"
    if nom == "Bloc":
        return f"Instr::Bloc({e_bloc(i)})"
    if nom == "Si":
        return f"Instr::Si({e_si(i)})"
    if nom == "TantQue":
        return (
            f"Instr::TantQue(TantQue {{ condition: Box::new({e_expr(i.condition)}), "
            f"corps: {e_bloc(i.corps)}, {pos(i)} }})"
        )
    if nom == "Pour":
        variable2 = "None" if i.variable2 is None else f"Some({texte_rust(i.variable2)})"
        return (
            f"Instr::Pour(Pour {{ variable: {texte_rust(i.variable)}, "
            f"iterable: Box::new({e_expr(i.iterable)}), corps: {e_bloc(i.corps)}, "
            f"variable2: {variable2}, {pos(i)} }})"
        )
    if nom == "Selon":
        cas = ", ".join(e_cas(c) for c in i.cas)
        sinon = "None" if i.sinon is None else f"Some({e_bloc(i.sinon)})"
        return (
            f"Instr::Selon(Selon {{ sujet: Box::new({e_expr(i.sujet)}), "
            f"cas: vec![{cas}], sinon: {sinon}, {pos(i)} }})"
        )
    if nom == "DeclClasse":
        champs = ", ".join(e_champ(c) for c in i.champs)
        methodes = ", ".join(e_decl_fonction(m) for m in i.methodes)
        constantes = ", ".join(e_decl_variable(c) for c in i.constantes)
        parent = "None" if i.parent is None else f"Some({texte_rust(i.parent)})"
        return (
            f"Instr::DeclClasse(DeclClasse {{ nom: {texte_rust(i.nom)}, "
            f"parent: {parent}, champs: vec![{champs}], methodes: vec![{methodes}], "
            f"constantes: vec![{constantes}], {pos(i)} }})"
        )
    if nom == "Essayer":
        clauses = ", ".join(e_attraper(c) for c in i.clauses)
        enfin = "None" if i.enfin is None else f"Some({e_bloc(i.enfin)})"
        return (
            f"Instr::Essayer(Essayer {{ corps: {e_bloc(i.corps)}, "
            f"clauses: vec![{clauses}], enfin: {enfin}, {pos(i)} }})"
        )
    if nom == "Lever":
        return f"Instr::Lever(Lever {{ valeur: Box::new({e_expr(i.valeur)}), {pos(i)} }})"
    if nom == "Importer":
        alias = "None" if i.alias is None else f"Some({texte_rust(i.alias)})"
        noms = (
            "None"
            if i.noms is None
            else f"Some(vec![{', '.join(texte_rust(n) for n in i.noms)}])"
        )
        return (
            f"Instr::Importer(Importer {{ chemin: {texte_rust(i.chemin)}, "
            f"alias: {alias}, noms: {noms}, {pos(i)} }})"
        )
    if nom == "Retourner":
        valeur = "None" if i.valeur is None else f"Some(Box::new({e_expr(i.valeur)}))"
        return f"Instr::Retourner(Retourner {{ valeur: {valeur}, {pos(i)} }})"
    if nom == "Arreter":
        return f"Instr::Arreter(Arreter {{ {pos(i)} }})"
    if nom == "Continuer":
        return f"Instr::Continuer(Continuer {{ {pos(i)} }})"
    raise TypeError(f"instruction non gérée : {nom}")


def e_programme(prog) -> str:
    # Une instruction par ligne : le fichier généré reste lisible malgré les
    # AST imbriqués (une ligne par nœud serait illisible, une seule ligne de
    # 30 000 caractères aussi).
    instructions = ",\n            ".join(e_instr(i) for i in prog.instructions)
    return f"Programme {{ instructions: vec![{instructions}], {pos(prog)} }}"


# ------------------------------------------------------------------ attendu


def attendu_py(source: str):
    """(`'OK'` ou `('ERR', ligne, colonne, message)`) produit par le Python."""
    prog = parser(source, FICHIER_TEST)
    try:
        verifier_py(prog, FICHIER_TEST)
    except ErreurType as exc:
        return ("ERR", exc.ligne, exc.colonne, exc.message)
    return ("OK",)


# ------------------------------------------------------------------- emisión

LARGEUR = 100


def entete(nb_cas: int) -> str:
    return f'''//! CAS DU VÉRIFICATEUR (paquet P2) — **fichier généré, ne pas éditer à la main**.
//!
//! Régénérer avec : `python3 outils/fix_verificateur.py`.
//!
//! Chaque entrée = un programme NCK, son AST (sérialisé depuis le parseur
//! Python de référence, positions comprises) et **l'attendu produit par le
//! moteur Python** (`nck/verificateur.py`). `tests/port_verificateur.rs`
//! soumet ces AST au vérificateur Rust et compare : même espèce d'erreur,
//! même message (octet pour octet), même position.
//!
//! Le corpus vient de `tests/cas_verificateur/cas/*.nck` (cas écrits à la main,
//! dont les erreurs de type de `tests/test_nck.py`) et de `exemples/**/*.nck`
//! (tous valides).
//!
//! Note : les attributs dynamiques posés par `parseur.py` (`position_nom`,
//! `position_nom2`, `ligne_fin`) n'existent pas dans l'AST gelé `arbre.rs`
//! (règle R4 de `moteur/PLAN.md`) ; ils ne servent qu'aux annotations LSP
//! (P6) et jamais aux messages d'erreur, d'où leur absence ici.

use nck_moteur::arbre::*;

/// Une entrée du corpus : programme, AST et résultat attendu du moteur Python.
pub struct CasFixture {{
    /// Nom du cas (= nom du fichier, sans extension) ou chemin de l'exemple.
    pub nom: &'static str,
    /// Source NCK d'origine (pour les messages d'échec lisibles).
    pub source: &'static str,
    /// AST du programme (positions réelles comprises).
    pub prog: Programme,
    /// `Ok(())` si le Python vérifie sans erreur, sinon la première `ErreurType`.
    pub attendu: Result<(), Attendu>,
}}

/// Erreur attendue : espèce, message, position (1-based, en caractères).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attendu {{
    pub ligne: usize,
    pub colonne: usize,
    pub message: &'static str,
}}

impl std::fmt::Display for Attendu {{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{
        write!(f, "{{}} (ligne {{}}, colonne {{}})", self.message, self.ligne, self.colonne)
    }}
}}

/// Toutes les entrées du corpus, dans l'ordre du corpus (voir `corps()`).
'''


TAILLE_MORCEAU = 48


def corps(cas: list) -> str:
    """Morceaux de `TAILLE_MORCEAU` cas + l'assembleur `cas()`."""
    blocs = []
    for nom, source, prog, attendu in cas:
        attendu_rust = (
            "Ok(())"
            if attendu[0] == "OK"
            else (
                f"Err(Attendu {{ ligne: {attendu[1]}, colonne: {attendu[2]}, "
                f"message: {chaine_rust(attendu[3])} }})"
            )
        )
        blocs.append(
            "    cas.push(CasFixture {\n"
            f"        nom: {chaine_rust(nom)},\n"
            f"        source: {chaine_rust(source)},\n"
            f"        prog: {e_programme(prog)},\n"
            f"        attendu: {attendu_rust},\n"
            "    });\n"
        )
    morceaux = []
    noms = []
    for index in range(0, len(blocs), TAILLE_MORCEAU):
        troncon = blocs[index:index + TAILLE_MORCEAU]
        nom_fn = f"cas_morceau_{index // TAILLE_MORCEAU}"
        noms.append(nom_fn)
        morceaux.append(
            f"fn {nom_fn}() -> Vec<CasFixture> {{\n"
            f"    let mut cas = Vec::with_capacity({len(troncon)});\n"
            + "".join(troncon)
            + "    cas\n}\n\n"
        )
    appeles = "".join(f"    tous.extend({nom}());\n" for nom in noms)
    assembleur = (
        "/// Toutes les entrées du corpus, dans l'ordre du corpus.\n"
        "///\n"
        "/// Réparti en morceaux (`cas_morceau_N`) : une seule fonction construisant\n"
        f"/// les {len(cas)} cas demanderait une pile de plusieurs dizaines de\n"
        "/// mégaoctets en mode debug (chaque littéral de structure vit sur la pile)\n"
        "/// et ferait déborder la pile des threads de test.\n"
        "pub fn cas() -> Vec<CasFixture> {\n"
        f"    let mut tous = Vec::with_capacity({len(cas)});\n"
        + appeles
        + "    tous\n}\n"
    )
    return "".join(morceaux) + assembleur


# ------------------------------------------------------------- synthèses
#
# Deux familles de cas **générés** viennent compléter le corpus écrit à la
# main : elles couvrent systématiquement les messages des natifs et des
# méthodes natives (aritypes, types d'arguments, suggestions), là où se
# glissent le plus facilement les déviations de formulation.
#
#   1. `natif/<nom>/<forme>`   : chaque natif appelé avec chaque forme
#      d'arguments (aucun, un, deux, trois ; entier, texte, liste, dico…()) ;
#   2. `methode/<type>/<nom>`  : chaque méthode native de
#      `METHODES_PAR_TYPE` appelée sur un récepteur de son type, sans
#      argument puis avec un argument mal typé.

FORMES: list[tuple[str, str]] = [
    ("sans_argument", ""),
    ("entier", "1"),
    ("reel", "2.5"),
    ("texte", "\"abc\""),
    ("booleen", "vrai"),
    ("nul", "nul"),
    ("liste", "[1]"),
    ("dico", "{\"cle\": 1}"),
    ("entier_texte", "1, \"abc\""),
    ("texte_entier", "\"abc\", 1"),
    ("liste_entier", "[1], 1"),
    ("dico_texte", "{\"cle\": 1}, \"abc\""),
    ("trois_entiers", "1, 2, 3"),
]

RECEPTEURS: dict[str, str] = {
    "entier": "variable v: entier = 1",
    "reel": "variable v: reel = 1.5",
    "texte": "variable v: texte = \"abc\"",
    "booleen": "variable v: booleen = vrai",
    "liste": "variable v: liste<entier> = [1]",
    "dico": "variable v: dico<texte, entier> = {\"cle\": 1}",
}

ARGUMENTS_METHODE: list[tuple[str, str]] = [
    ("sans_argument", ""),
    ("entier", "1"),
    ("texte", "\"abc\""),
    ("liste", "[1]"),
]


def synthese_natifs() -> list[tuple[str, str]]:
    """`(nom, source)` pour chaque natif appelé avec chaque forme d'arguments."""
    from nck.natifs import NATIFS

    cas = []
    for nom in sorted(NATIFS):
        for forme_nom, arguments in FORMES:
            cas.append((f"natif/{nom}/{forme_nom}", f"{nom}({arguments})\n"))
    return cas


def synthese_methodes() -> list[tuple[str, str]]:
    """`(nom, source)` pour chaque méthode native, sur un récepteur de son type."""
    from nck.documentation import METHODES_PAR_TYPE

    cas = []
    for type_base in sorted(METHODES_PAR_TYPE):
        receptorat = RECEPTEURS[type_base]
        for methode in sorted(METHODES_PAR_TYPE[type_base]):
            for forme_nom, argument in ARGUMENTS_METHODE:
                source = f"{receptorat}\nv.{methode}({argument})\n"
                cas.append((f"methode/{type_base}/{methode}/{forme_nom}", source))
    return cas


def nom_de_fichier(chemin: pathlib.Path) -> str:
    """Nom du cas : `exemples/...` pour les exemples, sinon le nom du fichier."""
    if "exemples" in chemin.parts:
        return "exemples/" + chemin.relative_to(RACINE).as_posix().removeprefix("exemples/")
    return chemin.stem


def fichiers() -> list[pathlib.Path]:
    """Corpus : tous les `.nck` valides + les cas écrits à la main.

    `exemples/gui/**` (interface graphique, hors moteur) et
    `exemples/modules/**` sont exclus : la vérification d'un `importer` dépend
    de la résolution du chemin du fichier (et de la lecture du module importé),
    qui est du domaine du paquet P5 (`modules.rs`) et passe par le crochet
    `resolveur` de l'état partagé — une table de fixtures ne peut pas le porter.
    """
    fichiers = sorted((RACINE / "exemples").rglob("*.nck"))
    fichiers = [f for f in fichiers if "gui" not in f.parts and "modules" not in f.parts]
    fichiers += sorted(CAS.rglob("*.nck"))
    return fichiers


def main() -> int:
    analyseur = argparse.ArgumentParser(description=__doc__)
    analyseur.add_argument("--verbeux", action="store_true", help="résumé par cas")
    options = analyseur.parse_args()

    corpus = [(nom_de_fichier(chemin), chemin.read_text(encoding="utf-8")) for chemin in fichiers()]
    corpus += synthese_natifs()
    corpus += synthese_methodes()

    entrees = []
    non_geres = []
    for nom, source in corpus:
        try:
            prog = parser(source, FICHIER_TEST)
            attendu = attendu_py(source)
        except Exception as exc:  # noqa: BLE001
            # Un cas qui ne se parse pas n'est pas un cas du vérificateur :
            # il relève du parseur (P1). On le signale, on ne bloque pas.
            non_geres.append((nom, f"{type(exc).__name__}: {exc}"))
            continue
        try:
            e_programme(prog)
        except TypeError as exc:
            non_geres.append((nom, f"AST non sérialisable : {exc}"))
            continue
        entrees.append((nom, source, prog, attendu))
        if options.verbeux:
            if attendu[0] == "OK":
                print(f"  OK    {nom}")
            else:
                print(f"  ERR   {nom} → {attendu[1]}:{attendu[2]} {attendu[3]}")

    if non_geres:
        print("Cas ignorés (non gérés par le générateur) :", file=sys.stderr)
        for nom, raison in non_geres:
            print(f"  {nom} : {raison}", file=sys.stderr)

    SORTIE.write_text(entete(len(entrees)) + corps(entrees), encoding="utf-8")
    nb_ok = sum(1 for e in entrees if e[3][0] == "OK")
    print(
        f"fixtures.rs généré : {len(entrees)} cas ({nb_ok} valides, "
        f"{len(entrees) - nb_ok} erreurs attendues)"
        + (f", {len(non_geres)} ignorés" if non_geres else "")
    )
    return 1 if non_geres else 0


if __name__ == "__main__":
    raise SystemExit(main())