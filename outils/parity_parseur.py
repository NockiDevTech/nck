#!/usr/bin/env python3
"""Vérifie la parité entre le parseur Python (`nck/parseur.py`) et le parseur
Rust (`moteur/nck-moteur`, via le binaire `nck-arbre`) — paquet **P1**.

Pour chaque fichier `.nck`, les deux parseurs doivent produire exactement le
même arbre (mêmes nœuds, mêmes champs, mêmes positions) ou exactement la même
erreur de syntaxe (espèce, message, position, fichier).

Le format du dump est celui du binaire Rust (`src/bin/nck-arbre.rs`) : chaque
nœud est un objet `{"type": …, "ligne": …, "colonne": …, …}` dont les champs
suivent l'ordre de déclaration du `@dataclass` Python. Les valeurs sont
« native JSON » de part en part :

- les entiers (arbitrairement grands) et les réels sont des **chaînes** —
  `repr()` de CPython côté Python, `repr_reel` côté Rust ;
- les paires (`DicoLit.entrees`, `Appel.nommes`) deviennent
  `{"type": "Entree"|"Nomme", …}` ;
- les parties de texte formaté deviennent `{"type": "Texte"|"Code", …}`.

Trois attributs dynamiques de `parseur.py` ne sont pas dans l'AST gelé de
`arbre.rs` (règle R4) : `position_nom`, `position_nom2`, `ligne_fin`. Ils sont
absents des deux dumps.

Usage :
    python3 outils/parity_parseur.py              # exemples + cas de test
    python3 outils/parity_parseur.py a.nck b.nck  # fichiers choisis

Le binaire Rust est construit si besoin (`cargo build` dans `moteur/`).
Code de retour : 0 si tout est identique, 1 sinon.
"""

import dataclasses
import json
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE))

from nck.arbre import Litteral, Noeud, TexteFormate  # noqa: E402
from nck.erreurs import ErreurNck  # noqa: E402
from nck.parseur import parser as parser_py  # noqa: E402

BIN = RACINE / "moteur" / "target" / "debug" / "nck-arbre"

FICHIER = "<entrée>"


# --------------------------------------------------------------- dumper Python


def chaine(v: str) -> str:
    """Échappe une chaîne comme `json.dumps(..., ensure_ascii=False)`."""
    return json.dumps(v, ensure_ascii=False)


def objet(type_: str, noeud, champs: list[tuple[str, str]]) -> str:
    tete = [f'"type": {chaine(type_)}', f'"ligne": {noeud.ligne}', f'"colonne": {noeud.colonne}']
    tete.extend(f"{chaine(cle)}: {valeur}" for cle, valeur in champs)
    return "{" + ", ".join(tete) + "}"


def tableau(elements: list[str]) -> str:
    return "[" + ", ".join(elements) + "]"


def scalaire(v) -> str:
    if v is None:
        return "null"
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return chaine(v)
    raise TypeError(f"valeur non scalable : {v!r}")


def dump_valeur(valeur) -> str:
    """`Litteral.valeur` : étiqueté, comme côté Rust."""
    if isinstance(valeur, bool):          # avant int : isinstance(True, int) est vrai
        return '{"type": "Booleen", "valeur": ' + scalaire(valeur) + "}"
    if isinstance(valeur, int):
        return '{"type": "Entier", "valeur": ' + chaine(str(valeur)) + "}"
    if isinstance(valeur, float):
        return '{"type": "Reel", "valeur": ' + chaine(repr(valeur)) + "}"
    if isinstance(valeur, str):
        return '{"type": "Texte", "valeur": ' + chaine(valeur) + "}"
    if valeur is None:
        return '{"type": "Nul"}'
    raise TypeError(f"littéral inconnu : {valeur!r}")


def dump_partie(partie) -> str:
    if isinstance(partie, str):
        return '{"type": "Texte", "valeur": ' + chaine(partie) + "}"
    return '{"type": "Code", "expr": ' + dump_noeud(partie) + "}"


def dump_noeud(noeud) -> str:
    """Un nœud de l'AST Python, au format du binaire Rust."""
    if isinstance(noeud, Litteral):
        return objet("Litteral", noeud, [("valeur", dump_valeur(noeud.valeur))])
    if isinstance(noeud, TexteFormate):
        return objet(
            "TexteFormate",
            noeud,
            [("parties", tableau([dump_partie(p) for p in noeud.parties]))],
        )
    champs: list[tuple[str, str]] = []
    for champ in dataclasses.fields(noeud):
        if champ.name in ("ligne", "colonne"):
            continue
        valeur = getattr(noeud, champ.name)
        if champ.name == "entrees":                     # DicoLit
            champs.append((
                "entrees",
                tableau([
                    '{"type": "Entree", "cle": ' + dump_noeud(cle)
                    + ', "valeur": ' + dump_noeud(val) + "}"
                    for cle, val in valeur
                ]),
            ))
        elif champ.name == "nommes":                    # Appel
            champs.append((
                "nommes",
                tableau([
                    '{"type": "Nomme", "nom": ' + chaine(nom)
                    + ', "expr": ' + dump_noeud(expr) + "}"
                    for nom, expr in valeur
                ]),
            ))
        elif champ.name == "positions":                 # DeclMultiple / DeclEnum
            champs.append(("positions", tableau([f"[{l}, {c}]" for l, c in valeur])))
        elif isinstance(valeur, list):
            # list[Expr] (elements, instructions, …) ou list[str] (noms, valeurs…)
            elements = [dump_noeud(x) if isinstance(x, Noeud) else dump(x) for x in valeur]
            champs.append((champ.name, tableau(elements)))
        else:
            champs.append((champ.name, dump(valeur)))
    return objet(type(noeud).__name__, noeud, champs)


def dump(valeur) -> str:
    if valeur is None or isinstance(valeur, (bool, int, str)):
        return scalaire(valeur)
    if isinstance(valeur, list):
        return tableau([dump(x) for x in valeur])
    return dump_noeud(valeur)


def attendu_py(source: str) -> str:
    """Ce que le parseur Python produit pour `source` (chaîne JSON)."""
    try:
        programme = parser_py(source, FICHIER)
    except ErreurNck as e:
        return json.dumps(
            {"err": {"type": type(e).__name__, "message": e.message,
                     "l": e.ligne, "c": e.colonne, "f": e.fichier}},
            ensure_ascii=False,
        )
    return '{"arbre": ' + dump(programme) + "}"


# ----------------------------------------------------------------- côté Rust


def construire_bin() -> None:
    """Construit le binaire Rust s'il n'existe pas."""
    if BIN.exists():
        return
    subprocess.run(["cargo", "build"], cwd=RACINE / "moteur", check=True)


def obtenu_rust(chemin: Path) -> str:
    resultat = subprocess.run([str(BIN), str(chemin)], capture_output=True, text=True, check=True)
    return resultat.stdout.strip()


# ------------------------------------------------------------------- corpus


def fichiers_a_comparer(chemins: list[str]) -> list[Path]:
    """Fichiers `.nck` par défaut : exemples (hors `gui/`) + cas de tests."""
    if chemins:
        return [(RACINE / c).resolve() if not Path(c).is_absolute() else Path(c) for c in chemins]
    fichiers = sorted((RACINE / "exemples").rglob("*.nck"))
    fichiers = [f for f in fichiers if "gui" not in f.parts]
    cas = RACINE / "moteur" / "nck-moteur" / "tests"
    for dossier in ("cas", "cas_parseur", "cas_verificateur"):
        fichiers += sorted((cas / dossier).rglob("*.nck"))
    return fichiers


def main() -> int:
    construire_bin()
    fichiers = fichiers_a_comparer(sys.argv[1:])
    echecs = 0
    for chemin in fichiers:
        try:
            source = chemin.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            print(f"SKIP  {chemin} (pas UTF-8)")
            continue
        attendu = attendu_py(source)
        obtenu = obtenu_rust(chemin)
        if attendu == obtenu:
            nature = "OK " if '"arbre"' in attendu else "ERR"
            print(f"{nature} {chemin.relative_to(RACINE)}")
        else:
            echecs += 1
            print(f"ECHEC {chemin.relative_to(RACINE)}")
            print(f"  Python : {attendu[:600]}")
            print(f"  Rust   : {obtenu[:600]}")
    total = len(fichiers)
    print()
    if echecs:
        print(f"PARITÉ ÉCHOUÉE : {echecs}/{total} fichier(s) divergent")
        return 1
    print(f"PARITÉ OK : {total}/{total} fichier(s) identiques (Python == Rust)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())