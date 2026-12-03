#!/usr/bin/env python3
"""Parité en direct du vérificateur Python et Rust (paquet P2).

Le parseur Rust est encore un paquet P1 séparé ; ce pilote réutilise donc le
parseur Python uniquement pour produire le même AST JSON que consomme
`nck-verif`. Les cas autorisés sont les fixtures sous `tests/cas_verificateur/`;
le contrat JSON peut aussi être utilisé avec un AST de programme fourni par
l'appelant.
"""

from __future__ import annotations

import dataclasses
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from nck.erreurs import ErreurNck  # noqa: E402
from nck.parseur import parser  # noqa: E402
from nck.verificateur import verifier  # noqa: E402

BIN = ROOT / "moteur" / "target" / "debug" / "nck-verif"
CASES = ROOT / "moteur" / "nck-moteur" / "tests" / "cas_verificateur"


def ast_json(value):
    """Sérialise les dataclasses AST, en préservant leurs noms et positions."""
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        out = {field.name: ast_json(getattr(value, field.name)) for field in dataclasses.fields(value)}
        out["type"] = type(value).__name__
        return out
    if isinstance(value, (list, tuple)):
        return [ast_json(v) for v in value]
    if isinstance(value, dict):
        return {k: ast_json(v) for k, v in value.items()}
    if isinstance(value, (str, int, float, bool)) or value is None:
        return value
    raise TypeError(f"AST non sérialisable : {type(value).__name__}")


def python_result(source: str, fichier: str):
    try:
        programme = parser(source, fichier)
        verifier(programme, fichier)
        return {"ok": True}
    except ErreurNck as err:
        return {
            "ok": False,
            "type": type(err).__name__,
            "message": err.message,
            "l": err.ligne,
            "c": err.colonne,
            "f": err.fichier,
        }


def rust_result(source: str, fichier: str):
    programme = parser(source, fichier)
    entree = json.dumps({"programme": ast_json(programme), "fichier": fichier}, ensure_ascii=False)
    resultat = subprocess.run([str(BIN)], input=entree, capture_output=True, text=True, check=True)
    return json.loads(resultat.stdout)


def main():
    subprocess.run(["cargo", "build", "--bin", "nck-verif"], cwd=ROOT / "moteur", check=True)
    fichiers = sorted(CASES.rglob("*.nck"))
    echecs = 0
    for chemin in fichiers:
        source = chemin.read_text(encoding="utf-8")
        relatif = chemin.relative_to(ROOT).as_posix()
        try:
            attendu = python_result(source, relatif)
            obtenu = rust_result(source, relatif)
        except Exception as err:  # le pilote signale les formats AST non encore implémentés
            echecs += 1
            print(f"ECHEC {relatif}: {type(err).__name__}: {err}")
            continue
        if attendu == obtenu:
            print(f"OK    {relatif}")
        else:
            echecs += 1
            print(f"ECHEC {relatif}")
            print("  Python:", json.dumps(attendu, ensure_ascii=False))
            print("  Rust  :", json.dumps(obtenu, ensure_ascii=False))
    print()
    if echecs:
        print(f"PARITÉ ÉCHOUÉE : {echecs}/{len(fichiers)} cas divergents")
        return 1
    print(f"PARITÉ OK : {len(fichiers)}/{len(fichiers)} cas identiques")
    return 0


if __name__ == "__main__":
    sys.exit(main())
