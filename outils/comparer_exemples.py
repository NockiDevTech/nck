#!/usr/bin/env python3
"""Comparaison rapide Python/Rust sur les exemples (outil de développement P3).

Usage : `python3 outils/comparer_exemples.py [fichier.nck …]`

Sans argument, tous les `exemples/*.nck` sont comparés (hors `gui/`). Affiche
`OK` ou le premier écart (stdout, stderr, code de sortie).
"""

import os
import subprocess
import sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXECUTABLE = os.path.join(RACINE, "moteur", "target", "debug", "nck-exec")


def lancer(commande, entree=b""):
    resultat = subprocess.run(commande, cwd=RACINE, input=entree, capture_output=True)
    return resultat.stdout, resultat.stderr, resultat.returncode


NOMS_FLUX = ("stdout", "stderr", "code")


def comparer(chemin):
    """`None` si les deux moteurs concordent, sinon le détail des écarts."""
    python = lancer([sys.executable, "-m", "nck", chemin])
    rust = lancer([EXECUTABLE, chemin])
    if python == rust:
        return None
    lignes = []
    for indice, nom in enumerate(NOMS_FLUX):
        if python[indice] != rust[indice]:
            lignes.append(f"--- {nom} Python ---\n{python[indice]!r}"[:1200])
            lignes.append(f"--- {nom} Rust ---\n{rust[indice]!r}"[:1200])
    return "\n".join(lignes)


def main():
    if not os.path.exists(EXECUTABLE):
        print(f"compiler d'abord : cargo build --bin nck-exec (absent : {EXECUTABLE})")
        return 1
    fichiers = sys.argv[1:]
    if not fichiers:
        dossier = os.path.join(RACINE, "exemples")
        fichiers = sorted(
            os.path.join(dossier, nom)
            for nom in os.listdir(dossier)
            if nom.endswith(".nck")
        )
    concordent = 0
    for fichier in fichiers:
        chemin = os.path.relpath(fichier, RACINE)
        ecart = comparer(chemin)
        if ecart is None:
            concordent += 1
            print(f"OK   {chemin}")
        else:
            print(f"ÉCART {chemin}")
            print(ecart[:2000])
    total = len(fichiers)
    print(f"PARITÉ OK {concordent}/{total}")
    return 0 if concordent == total else 1


if __name__ == "__main__":
    raise SystemExit(main())