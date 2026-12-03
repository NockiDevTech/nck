#!/usr/bin/env python3
"""Vérifie la parité entre le lexer Python (`nck/lexeur.py`) et le lexer Rust
(`moteur/nck-moteur`, via le binaire `nck-jetons`).

C'est l'outil de référence du portage progressif : pour chaque fichier `.nck`,
les deux lexers doivent produire exactement le même flux de jetons (genres,
valeurs, lignes, colonnes) ou exactement la même erreur lexicale (type,
message, position, fichier).

Usage :
    python3 outils/parity_lexeur.py              # exemples + cas de test
    python3 outils/parity_lexeur.py a.nck b.nck  # fichiers choisis

Le binaire Rust est construit si besoin (`cargo build` dans `moteur/`).
Code de retour : 0 si tout est identique, 1 sinon.
"""

import json
import math
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE))

from nck.erreurs import ErreurNck  # noqa: E402
from nck.lexeur import lexer as lexer_py  # noqa: E402

BIN = RACINE / "moteur" / "target" / "debug" / "nck-jetons"


def construire_bin():
    """Construit le binaire Rust s'il n'existe pas."""
    if BIN.exists():
        return
    subprocess.run(["cargo", "build"], cwd=RACINE / "moteur", check=True)


def normaliser(v):
    """Normalise une valeur de jeton pour la comparaison JSON.

    - les entiers Python (arbitrairement grands) deviennent leur chaîne décimale
      (le lexer Rust stocke la forme normalisée des chiffres) ;
    - les infinis/NaN deviennent des chaînes ("inf", "-inf", "nan"), JSON
      n'ayant pas de littéraux pour — le dumper Rust fait pareil.
    """
    if isinstance(v, float):
        if math.isinf(v):
            return "inf" if v > 0 else "-inf"
        if math.isnan(v):
            return "nan"
    return v


def dump_py(source):
    """Dump du lexer Python, au format du binaire Rust.

    Le résultat repasse par JSON pour être « native JSON » de part en part :
    les tuples `(code, ligne, colonne)` des ftextes deviennent des listes,
    comparables à ce que produit le binaire Rust.
    """
    try:
        jetons = lexer_py(source)
    except ErreurNck as e:
        return {"err": {"type": type(e).__name__, "message": e.message,
                        "l": e.ligne, "c": e.colonne, "f": e.fichier}}
    out = []
    for j in jetons:
        v = j.valeur
        if j.genre == "nombre":
            if isinstance(v, int):
                out.append({"g": "entier", "v": str(v), "l": j.ligne, "c": j.colonne})
            else:
                out.append({"g": "reel", "v": normaliser(v), "l": j.ligne, "c": j.colonne})
        else:
            out.append({"g": j.genre, "v": normaliser(v), "l": j.ligne, "c": j.colonne})
    return json.loads(json.dumps({"jetons": out}, ensure_ascii=False))


def dump_rust(chemin):
    """Dump du lexer Rust (binaire nck-jetons) pour un fichier."""
    resultat = subprocess.run([str(BIN), str(chemin)], capture_output=True, text=True, check=True)
    return json.loads(resultat.stdout)


def fichiers_a_comparer(chemins):
    """Fichiers .nck par défaut : exemples/ + cas de tests du moteur Rust."""
    if chemins:
        return [Path(c) for c in chemins]
    fichiers = sorted((RACINE / "exemples").rglob("*.nck"))
    cas = RACINE / "moteur" / "nck-moteur" / "tests" / "cas"
    fichiers += sorted(cas.rglob("*.nck"))
    return fichiers


def main():
    construire_bin()
    fichiers = fichiers_a_comparer(sys.argv[1:])
    echecs = 0
    for chemin in fichiers:
        try:
            source = chemin.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            print(f"SKIP  {chemin} (pas UTF-8)")
            continue
        attendu = dump_py(source)
        obtenu = dump_rust(chemin)
        if attendu == obtenu:
            nature = "OK " if "jetons" in attendu else "ERR"
            print(f"{nature} {chemin.relative_to(RACINE)}")
        else:
            echecs += 1
            print(f"ECHEC {chemin.relative_to(RACINE)}")
            print(f"  Python : {json.dumps(attendu, ensure_ascii=False)[:400]}")
            print(f"  Rust   : {json.dumps(obtenu, ensure_ascii=False)[:400]}")
    total = len(fichiers)
    print()
    if echecs:
        print(f"PARITÉ ÉCHOUÉE : {echecs}/{total} fichier(s) divergent")
        return 1
    print(f"PARITÉ OK : {total}/{total} fichier(s) identiques (Python == Rust)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
