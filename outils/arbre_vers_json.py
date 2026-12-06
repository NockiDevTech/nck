#!/usr/bin/env python3
"""Convertit un programme NCK en AST JSON, dans le format que lit `nck-verif`.

Utilité
-------
`moteur/nck-moteur/src/bin/nck-verif.rs` lit un AST JSON sur son entrée standard et
rend le verdict du vérificateur Rust :

    {"ok": true}
    {"ok": false, "type": "ErreurType", "message": "…", "l": 3, "c": 12}

Cet outil fournit la moitié manquante — la traduction **Python → JSON** du programme
courant — pour comparer les deux moteurs sans dépendre du parseur Rust (P1, pas
encore terminé). Sans lui, `nck-verif` est impossible à lancer depuis l'extérieur.

    python3 outils/arbre_vers_json.py exemples/types.nck        # écrit le JSON
    python3 outils/arbre_vers_json.py --verif exemples/types.nck # compare aux deux

Portée assumée
--------------
`nck-verif.rs` ne décode qu'une partie de l'AST (voir son `decode_instr`). Cet outil
ne traduit que les formes déjà couvertes des deux côtés ; dès qu'il rencontre autre
chose, il s'arrête avec le code 3 et le nom du nœud, au lieu de faire croire à une
parité qui n'existe pas. Le corpus complet, lui, est couvert par
`outils/parity_verificateur.py` (1 498 cas), qui passe par `verifier_arbre` et donc
par le vrai vérificateur Rust.

Deux attributs de `parseur.py` ne sont pas reproduits (`position_nom`,
`position_nom2`, `ligne_fin`) : ils n'existent pas dans l'AST gelé de `arbre.rs`
(règle R4 du plan) et ne servent qu'aux annotations du serveur LSP (P6). Aucune
position de message n'en dépend.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1]
if str(RACINE) not in sys.path:
    sys.path.insert(0, str(RACINE))

from nck.arbre import (  # noqa: E402
    Affectation, AffectationMultiple, Appel, Arreter, Binaire, Bloc, Continuer,
    Conditionnelle, DeclClasse, DeclEnum, DeclFonction, DeclMultiple,
    DeclVariable, DicoLit, Essayer, Etalement, ExprInstr, FonctionAnonyme, Identifiant,
    Index, Importer, Litteral, ListeLit, Logique, Lever, Membre, Pour, Retourner,
    Si, Selon, TantQue, TexteFormate, Unaire,
)


class HorsPortee(Exception):
    """Forme demandée non couverte par `nck-verif` (ni traduisible, ni décodable)."""


def _pos(noeud) -> dict:
    """Position du nœud + `position_nom` / `position_nom2` (P6).

    Ces attributs sont posés dynamiquement par `parseur.py` ; ils portent la
    position du **nom** déclaré, celle que l'éditeur utilise. On les exporte
    pour que le vérificateur Rust les reçoive et les compare.
    """
    sortie = {"ligne": noeud.ligne, "colonne": noeud.colonne}
    for cle in ("position_nom", "position_nom2"):
        pos = getattr(noeud, cle, None)
        if pos is not None:
            sortie[cle] = [pos[0], pos[1]]
    return sortie


def _annot(annot) -> dict | None:
    """`TypeAnnot` → JSON. Une annotation absente devient `null`."""
    if annot is None:
        return None
    return {"nom": annot.nom, "params": [_annot(p) for p in annot.params], **_pos(annot)}


def _exp(expr):
    """Traduit une expression ; `None` (absence de valeur) devient JSON `null`."""
    if expr is None:
        return None
    if isinstance(expr, Litteral):
        # Python normalise au lexage (`007` → 7) et par `float(brut)` pour les réels.
        # Le décodeur Rust refait la même chose à partir du texte JSON : un nombre
        # avec `.`, `e` ou `E` devient `reel`, sinon `entier`. `json.dumps` produit
        # déjà cette distinction (`7` et `2.0`), donc la valeur part telle quelle.
        return {"type": "Litteral", "valeur": expr.valeur, **_pos(expr)}
    if isinstance(expr, Identifiant):
        return {"type": "Identifiant", "nom": expr.nom, **_pos(expr)}
    if isinstance(expr, Binaire):
        return {"type": "Binaire", "op": expr.op, "gauche": _exp(expr.gauche),
                "droite": _exp(expr.droite), **_pos(expr)}
    if isinstance(expr, Logique):
        return {"type": "Logique", "op": expr.op, "gauche": _exp(expr.gauche),
                "droite": _exp(expr.droite), **_pos(expr)}
    if isinstance(expr, Unaire):
        return {"type": "Unaire", "op": expr.op, "operande": _exp(expr.operande),
                **_pos(expr)}
    if isinstance(expr, Appel):
        return {"type": "Appel", "cible": _exp(expr.cible),
                "arguments": [_exp(a) for a in expr.arguments],
                "nommes": [[nom, _exp(valeur)] for nom, valeur in expr.nommes],
                **_pos(expr)}
    if isinstance(expr, Membre):
        return {"type": "Membre", "objet": _exp(expr.objet), "nom": expr.nom, **_pos(expr)}
    if isinstance(expr, ListeLit):
        return {"type": "ListeLit", "elements": [_exp(e) for e in expr.elements],
                **_pos(expr)}
    if isinstance(expr, Index):
        return {"type": "Index", "cible": _exp(expr.cible), "index": _exp(expr.index),
                **_pos(expr)}
    if isinstance(expr, DicoLit):
        return {"type": "DicoLit",
                "entrees": [[_exp(cle), _exp(valeur)] for cle, valeur in expr.entrees],
                **_pos(expr)}
    if isinstance(expr, TexteFormate):
        # Une partie est une chaîne brute ou une expression interpolée.
        return {"type": "TexteFormate",
                "parties": [p if isinstance(p, str) else _exp(p) for p in expr.parties],
                **_pos(expr)}
    if isinstance(expr, FonctionAnonyme):
        return {"type": "FonctionAnonyme", "parametres": _parametres(expr.parametres),
                "type_retour": _annot(expr.type_retour), "corps": _bloc(expr.corps),
                "expression": _exp(expr.expression), **_pos(expr)}
    if isinstance(expr, Conditionnelle):
        return {"type": "Conditionnelle", "condition": _exp(expr.condition),
                "alors": _exp(expr.alors), "sinon": _exp(expr.sinon), **_pos(expr)}
    if isinstance(expr, Etalement):
        return {"type": "Etalement", "valeur": _exp(expr.valeur), **_pos(expr)}
    raise HorsPortee(type(expr).__name__)


def _parametres(parametres) -> list[dict]:
    return [_parametre(p) for p in parametres]


def _parametre(p) -> dict:
    return {"nom": p.nom, "type_annot": _annot(p.type_annot), "defaut": _exp(p.defaut),
            "variadique": p.variadique, **_pos(p)}


def _bloc(bloc) -> dict | None:
    if bloc is None:
        return None
    return {"type": "Bloc", "instructions": [_instr(i) for i in bloc.instructions],
            **_pos(bloc)}


def _sinon(sinon) -> dict | None:
    """`sinon` d'un `si` : un bloc, un autre `si`, ou rien."""
    if isinstance(sinon, Si):
        return _instr(sinon)
    if isinstance(sinon, Bloc):
        return _bloc(sinon)
    return None


def _annot_retour(f) -> dict:
    """Annotation de retour d'une fonction nommée.

    Côté Python le parseur **ne laisse jamais** `type_retour` à `None` : sans
    `-> type`, il écrit `TypeAnnot("rien")` aux coordonnées du nom. L'AST gelé de
    `arbre.rs` representing cette même règle par un champ non optionnel, il faut
    reproduire la valeur par défaut ici, sinon le décodeur Rust la perd.
    """
    annot = _annot(f.type_retour)
    if annot is not None:
        return annot
    # Injoignable avec le parseur Python ; on retombe sur la position du nœud.
    return {"nom": "rien", "params": [], **_pos(f)}


def _decl_fonction(f, *, method=False) -> dict:
    """`DeclFonction` (méthode de classe comprise) → JSON."""
    return {"type": "DeclFonction", "nom": f.nom, "parametres": _parametres(f.parametres),
            "type_retour": _annot_retour(f), "corps": _bloc(f.corps),
            "decorateurs": [_exp(d) for d in f.decorateurs],
            "statique": f.statique, "abstraite": f.abstraite, **_pos(f)}


def _instr(instr) -> dict:
    if isinstance(instr, DeclVariable):
        return {"type": "DeclVariable", "nom": instr.nom, "type_annot": _annot(instr.type_annot),
                "valeur": _exp(instr.valeur), "constante": instr.constante, **_pos(instr)}
    if isinstance(instr, DeclMultiple):
        return {"type": "DeclMultiple", "noms": list(instr.noms),
                "valeurs": [_exp(v) for v in instr.valeurs], "constante": instr.constante,
                "positions": [[l, c] for l, c in instr.positions], **_pos(instr)}
    if isinstance(instr, Affectation):
        return {"type": "Affectation", "cible": _exp(instr.cible),
                "valeur": _exp(instr.valeur), "op": instr.op, **_pos(instr)}
    if isinstance(instr, AffectationMultiple):
        return {"type": "AffectationMultiple", "cibles": [_exp(c) for c in instr.cibles],
                "valeurs": [_exp(v) for v in instr.valeurs], **_pos(instr)}
    if isinstance(instr, ExprInstr):
        return {"type": "ExprInstr", "expr": _exp(instr.expr), **_pos(instr)}
    if isinstance(instr, Bloc):
        return _bloc(instr)
    if isinstance(instr, Si):
        return {"type": "Si", "condition": _exp(instr.condition), "alors": _bloc(instr.alors),
                "sinon": _sinon(instr.sinon), **_pos(instr)}
    if isinstance(instr, TantQue):
        return {"type": "TantQue", "condition": _exp(instr.condition),
                "corps": _bloc(instr.corps), **_pos(instr)}
    if isinstance(instr, Pour):
        return {"type": "Pour", "variable": instr.variable, "iterable": _exp(instr.iterable),
                "corps": _bloc(instr.corps), "variable2": instr.variable2, **_pos(instr)}
    if isinstance(instr, DeclFonction):
        return _decl_fonction(instr)
    if isinstance(instr, FonctionAnonyme):
        return {"type": "FonctionAnonyme", "parametres": _parametres(instr.parametres),
                "type_retour": _annot(instr.type_retour), "corps": _bloc(instr.corps),
                "expression": _exp(instr.expression), **_pos(instr)}
    if isinstance(instr, DeclClasse):
        return {"type": "DeclClasse", "nom": instr.nom, "parent": instr.parent,
                "champs": [{"nom": c.nom, "type_annot": _annot(c.type_annot),
                            "defaut": _exp(c.defaut), **_pos(c)} for c in instr.champs],
                "methodes": [_decl_fonction(m, method=True) for m in instr.methodes],
                "constantes": [_instr(k) for k in instr.constantes], **_pos(instr)}
    if isinstance(instr, Essayer):
        return {"type": "Essayer", "corps": _bloc(instr.corps),
                "clauses": [{"variable": c.variable, "type_annot": _annot(c.type_annot),
                             "corps": _bloc(c.corps), **_pos(c)} for c in instr.clauses],
                "enfin": _bloc(instr.enfin), **_pos(instr)}
    if isinstance(instr, Lever):
        return {"type": "Lever", "valeur": _exp(instr.valeur), **_pos(instr)}
    if isinstance(instr, Importer):
        return {"type": "Importer", "chemin": instr.chemin, "alias": instr.alias,
                "noms": list(instr.noms) if instr.noms else None, **_pos(instr)}
    if isinstance(instr, Selon):
        return {"type": "Selon", "sujet": _exp(instr.sujet),
                "cas": [{"valeurs": [_exp(v) for v in cas.valeurs], "corps": _bloc(cas.corps),
                         **_pos(cas)} for cas in instr.cas],
                "sinon": _bloc(instr.sinon), **_pos(instr)}
    if isinstance(instr, Retourner):
        return {"type": "Retourner", "valeur": _exp(instr.valeur), **_pos(instr)}
    if isinstance(instr, Arreter):
        return {"type": "Arreter", **_pos(instr)}
    if isinstance(instr, Continuer):
        return {"type": "Continuer", **_pos(instr)}
    if isinstance(instr, DeclEnum):
        return {"type": "DeclEnum", "nom": instr.nom, "valeurs": list(instr.valeurs),
                **_pos(instr)}
    raise HorsPortee(type(instr).__name__)


def arbre_vers_json(prog, fichier: str) -> dict:
    """AST JSON du programme, au format de `nck_verif::decode`.

    Le nom du fichier est passé séparément : `Programme` de `arbre.py` ne le porte
    pas (il n'existe que côté Rust), alors que le décodeur Rust s'en sert pour les
    messages d'erreur.
    """
    return {"programme": {"type": "Programme",
                          "instructions": [_instr(i) for i in prog.instructions],
                          **_pos(prog)},
            "fichier": fichier}


# ------------------------------------------------------------------------ moteur
def parse(fichier: str):
    """Analyse un fichier NCK avec le moteur Python (la référence gelée)."""
    from nck.parseur import parser

    return parser(Path(fichier).read_text(encoding="utf-8"), fichier)


def reference(prog, fichier: str) -> dict:
    """Verdict du vérificateur Python, au format de `nck-verif`."""
    from nck.erreurs import ErreurNck
    from nck.verificateur import verifier as verifier_prog

    try:
        verifier_prog(prog, fichier)
    except ErreurNck as exc:
        return {"ok": False, "type": exc.nom_classe_python, "message": str(exc),
                "l": exc.ligne, "c": exc.colonne}
    return {"ok": True}


# --------------------------------------------------------------------- interface
def main(argv=None) -> int:
    analyseur = argparse.ArgumentParser(
        description="Convertit un programme NCK en AST JSON pour nck-verif.")
    analyseur.add_argument("fichier")
    analyseur.add_argument("--verif", action="store_true",
                           help="enchaîne nck-verif et compare au vérificateur Python")
    options = analyseur.parse_args(argv)

    try:
        prog = parse(options.fichier)
        texte = json.dumps(arbre_vers_json(prog, options.fichier), ensure_ascii=False)
    except HorsPortee as exc:
        sys.stderr.write(
            f"forme hors de la portée de nck-verif : {exc}\n"
            f"Ce programme ne peut donc pas être comparé par ce chemin ; le corpus complet\n"
            f"(outils/parity_verificateur.py, 1 498 cas) couvre tout le vérificateur.\n")
        return 3

    if not options.verif:
        sys.stdout.write(texte + "\n")
        return 0

    import subprocess
    # `moteur/Cargo.toml` déclare `target-dir` à la racine de `moteur/`.
    binaire = RACINE / "moteur/target/debug/nck-verif"
    if not binaire.exists():
        sys.stderr.write(f"nck-verif est introuvable ({binaire}) : lancez d'abord\n"
                         f"    cd moteur && cargo build --bin nck-verif\n")
        return 2
    proc = subprocess.run([str(binaire)], input=texte, capture_output=True, text=True)
    if not proc.stdout.strip():
        sys.stderr.write(f"nck-verif n'a rien rendu : {proc.stderr.strip()}\n")
        return 2
    rust = json.loads(proc.stdout)
    python = reference(prog, options.fichier)
    if python == rust:
        sys.stdout.write(json.dumps(python, ensure_ascii=False) + "\n")
        return 0
    sys.stdout.write("DIVERGENCE\n  Python : " + json.dumps(python, ensure_ascii=False)
                     + "\n  Rust   : " + json.dumps(rust, ensure_ascii=False) + "\n")
    return 1


if __name__ == "__main__":
    sys.exit(main())