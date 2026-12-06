#!/usr/bin/env python3
"""Parité de la documentation — paquet P6, début de `nck/documentation.py`.

`src/documentation.rs` fige les tables du module de référence. Ce banc les
**régénère** depuis `nck/documentation.py` et lance le test Rust qui les
compare caractère par caractère.

    python3 outils/parity_doc.py            # régénère le corpus, vérifie
    python3 outils/parity_doc.py -v         # affiche la sortie du test

Les textes sont ceux que l'éditeur affiche au survol : une virgule de
différence est un vrai écart, pas un détail.
"""

import json
import os
import subprocess
import sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOTEUR = os.path.join(RACINE, "moteur")
if RACINE not in sys.path:
    sys.path.insert(0, RACINE)

from nck.documentation import (  # noqa: E402
    METHODES_PAR_TYPE,
    MOTS_CLES_DOC,
    NATIFS_DOC,
    TYPES_DOC,
)

CORPUS = os.path.join(MOTEUR, "target", "corpus-doc")


def ecrire_corpus():
    """La référence, telle que `documentation.py` la déclare."""
    os.makedirs(CORPUS, exist_ok=True)
    donnees = {
        "natifs": {nom: [sig, desc] for nom, (sig, desc) in NATIFS_DOC.items()},
        "mots_cles": MOTS_CLES_DOC,
        "types": TYPES_DOC,
        "methodes": {nom: list(methodes) for nom, methodes in METHODES_PAR_TYPE.items()},
    }
    chemin = os.path.join(CORPUS, "reference.json")
    with open(chemin, "w", encoding="utf-8") as flux:
        json.dump(donnees, flux, ensure_ascii=False, indent=1)
    return chemin, donnees


def lancer_tests(verbeux):
    environnement = dict(os.environ)
    environnement["PATH"] = "/tmp/rusttc/rust/bin:" + environnement.get("PATH", "")
    environnement["CARGO_HOME"] = "/tmp/cargo-home"
    resultat = subprocess.run(
        ["cargo", "test", "--lib", "tests_documentation"],
        cwd=MOTEUR,
        env=environnement,
        capture_output=True,
        text=True,
    )
    if verbeux or resultat.returncode != 0:
        print(resultat.stdout[-4000:])
        if resultat.returncode != 0:
            print(resultat.stderr[-3000:])
    return resultat.returncode == 0


def main():
    verbeux = "-v" in sys.argv or "--verbeux" in sys.argv
    chemin, donnees = ecrire_corpus()
    print(
        f"référence : {len(donnees['natifs'])} natives, "
        f"{len(donnees['mots_cles'])} mots-clés, {len(donnees['types'])} types, "
        f"{len(donnees['methodes'])} types avec méthodes"
    )
    print(f"corpus : {os.path.relpath(chemin, RACINE)}")
    if not lancer_tests(verbeux):
        print("PARITÉ DOC ÉCHEC")
        return 1
    print("PARITÉ DOC OK (tables identiques au module de référence)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
