#!/usr/bin/env python3
"""Fige les ors de parité dans le dépôt (paquet **P8**, étape 1).

Jusqu'ici, les corpus de référence vivaient sous `moteur/target/` : hors Git,
donc regenerables — et perdus à chaque nettoyage. Ils étaient produits à la
demande par les bancs `outils/parity_*.py`, qui ont besoin du **moteur
Python vivant**. P8 supprimant ce moteur, les ors doivent devenir des fichiers
versionnés que `cargo test` lit seul, sans Python.

Ce script écrit une **dernière fois** les cinq corpus avec le Python de
référence, dans `moteur/nck-moteur/tests/ors/` :

| corpus              | contenu                                        | test consommateur |
|---------------------|------------------------------------------------|-------------------|
| `doc/reference.json`| NATIFS_DOC, MOTS_CLES_DOC, TYPES_DOC, methodes | `tests_documentation` |
| `analyse/reference.json` | 6 scènes, 31 requêtes, 58 enregistrements | `tests_analyse` |
| `archives/*.zip`    | ZIP stocké et deflaté (3 méthodes de lecture)  | `tests_zip` |
| `archives-piegees/` | ZIP que Python refuse (symlink, évasion…)      | `tests_zip` |
| `execution.json`    | sortie attendue des `.nck` exécutables         | `tests_execution` |

Après P8, ce script n'est plus exécutable (il importe `nck`) : il documente
l'origine des ors et sert de référence historique. Les fichiers produits, eux,
restent et suffisent.

Usage :
    python3 outils/figer_ors.py            # (re)génère tous les ors
    python3 outils/figer_ors.py --verifier  # contrôle sans écrire
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOTEUR = os.path.join(RACINE, "moteur")
ORS = os.path.join(MOTEUR, "nck-moteur", "tests", "ors")
sys.path.insert(0, RACINE)

# --------------------------------------------------------------------- doc

def figer_doc() -> str:
    from nck.documentation import (
        METHODES_PAR_TYPE,
        MOTS_CLES_DOC,
        NATIFS_DOC,
        TYPES_DOC,
    )

    donnees = {
        "natifs": {nom: [sig, desc] for nom, (sig, desc) in NATIFS_DOC.items()},
        "mots_cles": MOTS_CLES_DOC,
        "types": TYPES_DOC,
        "methodes": {nom: list(methodes) for nom, methodes in METHODES_PAR_TYPE.items()},
    }
    return ecrire_json(os.path.join(ORS, "doc", "reference.json"), donnees, indent=1)


# ----------------------------------------------------------------- analyse

def figer_analyse() -> str:
    """Les scènes de `outils/parity_analyse.py`, telles que Python les produit."""
    import importlib.util

    chemin = os.path.join(RACINE, "outils", "parity_analyse.py")
    specification = importlib.util.spec_from_file_location("parity_analyse", chemin)
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)  # `main()` n'est pas appelé
    scenes = module.construire()
    return ecrire_json(os.path.join(ORS, "analyse", "reference.json"), scenes, indent=2)


# ----------------------------------------------------------------- archives

def figer_archives() -> list[str]:
    """Les ZIP que `tests_zip` décode : stocké **et** deflaté, plusieurs formes."""
    import zipfile

    dossier = os.path.join(ORS, "archives")
    os.makedirs(dossier, exist_ok=True)
    ecrits = []
    cas = {
        "petit": [("module.nck", b"ecriture(1)\n")],
        "texte-long": [("a.nck", ("// commentaire\n" * 500).encode())],
        "blocs-variés": [("a.nck", bytes(range(256)) * 20), ("b.txt", b"x" * 100000)],
        "dossier": [("module.nck", b"ecriture(2)\n"), ("sous/", b""), ("sous/x.txt", b"hi\n")],
        "octets-aleatoires": [("a.nck", hashlib.sha256(b"graine").digest() * 3000)],
    }
    for nom, entrees in cas.items():
        for methode, etiquette in (
            (zipfile.ZIP_STORED, "stocke"),
            (zipfile.ZIP_DEFLATED, "deflate"),
        ):
            chemin = os.path.join(dossier, f"{nom}-{etiquette}.zip")
            with zipfile.ZipFile(chemin, "w", methode) as archive:
                for entree, contenu in entrees:
                    archive.writestr(entree, contenu)
            ecrits.append(chemin)
    return ecrits


def figer_archives_piegees() -> list[str]:
    """Les archives invalides que `tests_zip` soumet à `extraire`.

    Noms et contenus **identiques** à `outils/parity_paquets.py` : les
    messages attendus citent les entrées fautives.
    """
    import zipfile

    dossier = os.path.join(ORS, "archives-piegees")
    os.makedirs(dossier, exist_ok=True)
    manifeste = (
        json.dumps(
            {
                "nom": "x",
                "version": "1.0.0",
                "point_entree": "module.nck",
                "dependances": {},
            },
            indent=2,
        )
        + "\n"
    )

    def zip_de(entrees, chemin):
        with zipfile.ZipFile(chemin, "w", zipfile.ZIP_DEFLATED) as archive:
            for entree in entrees:
                if isinstance(entree, zipfile.ZipInfo):
                    archive.writestr(entree, "")
                else:
                    archive.writestr(*entree)

    ecrits = []

    def ecrire(nom, entrees):
        chemin = os.path.join(dossier, nom)
        zip_de(entrees, chemin)
        ecrits.append(chemin)

    # Valide : manifeste, module, sous-dossier, licence.
    ecrire(
        "valide.zip",
        [
            ("paquet.json", manifeste),
            ("module.nck", "ecriture(1)\n"),
            ("sous/a.txt", "texte\n"),
            ("LICENSE", "MIT\n"),
            ("sous/", ""),
        ],
    )
    # Lien symbolique et fichier spécial.
    lien = zipfile.ZipInfo("lien.nck")
    lien.external_attr = 0o120777 << 16
    lien.create_system = 3
    ecrire("symlink.zip", [("paquet.json", manifeste), lien])
    special = zipfile.ZipInfo("bidon.nck")
    special.external_attr = 0o060644 << 16
    special.create_system = 3
    ecrire("special.zip", [("paquet.json", manifeste), special])
    # Évasions : `..`, absolu, antislash.
    for entree, etiquette in (
        ("../evasion.nck", "evasion"),
        ("/abs.nck", "absolu"),
        ("a\\b.nck", "antislash"),
    ):
        ecrire(f"{etiquette}.zip", [("paquet.json", manifeste), (entree, "x")])
    # Doublon (casse comprise), extension interdite, sans manifeste, sans entrée.
    ecrire(
        "doublon.zip",
        [("paquet.json", manifeste), ("A.nck", "1"), ("a.nck", "2")],
    )
    ecrire("extension.zip", [("paquet.json", manifeste), ("script.py", "print(1)")])
    ecrire("sans-manifeste.zip", [("module.nck", "ecriture(1)\n")])
    ecrire("sans-entree.zip", [("paquet.json", manifeste)])
    return ecrits


# ---------------------------------------------------------------- execution

def figer_execution() -> str:
    """Sortie attendue des `.nck` exécutables — l'or de `parity_execution`."""
    import subprocess

    fichiers = []
    for base in ("exemples",):
        dossier = os.path.join(RACINE, base)
        for nom in sorted(os.listdir(dossier)):
            if nom.endswith(".nck"):
                fichiers.append(os.path.join(dossier, nom))
    # Les sous-dossiers d'exemples qui s'exécutent sans entrée ni réseau.
    for nom in ("avance", "boucles", "erreurs", "fonctions", "structures"):
        dossier = os.path.join(RACINE, "exemples", nom)
        if not os.path.isdir(dossier):
            continue
        for fichier in sorted(os.listdir(dossier)):
            if fichier.endswith(".nck"):
                fichiers.append(os.path.join(dossier, fichier))

    env = dict(os.environ)
    env["PYTHONPATH"] = RACINE
    entrees = []
    for chemin in fichiers:
        resultat = subprocess.run(
            [sys.executable, "-m", "nck", chemin],
            capture_output=True,
            text=True,
            cwd=RACINE,
            env=env,
        )
        entrees.append(
            {
                "fichier": os.path.relpath(chemin, RACINE),
                "code": resultat.returncode,
                "sortie": resultat.stdout,
                "erreur": resultat.stderr,
            }
        )
    return ecrire_json(os.path.join(ORS, "execution.json"), entrees, indent=1)


# ------------------------------------------------------------------- communs

def ecrire_json(chemin: str, valeur, indent: int) -> str:
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    with open(chemin, "w", encoding="utf-8") as flux:
        json.dump(valeur, flux, ensure_ascii=False, indent=indent)
        flux.write("\n")
    return chemin


def main(argv: list) -> int:
    verifier = "--verifier" in argv
    if verifier:
        print("mode --verifier : les ors existants ne sont pas réécrits")
        for dossier in ("doc", "analyse", "archives", "archives-piegees"):
            chemin = os.path.join(ORS, dossier)
            existe = os.path.isdir(chemin)
            print(f"  {dossier:18} {'présent' if existe else 'ABSENT'}")
        return 0
    shutil.rmtree(ORS, ignore_errors=True)
    os.makedirs(ORS, exist_ok=True)
    print("doc      :", figer_doc())
    print("analyse  :", figer_analyse())
    archives = figer_archives()
    print(f"archives : {len(archives)} ZIP")
    piegees = figer_archives_piegees()
    print(f"archives-piegees : {len(piegees)} ZIP")
    print("execution:", figer_execution())
    total = sum(
        len(fichiers)
        for _, _, fichiers in os.walk(ORS)
    )
    taille = sum(
        os.path.getsize(os.path.join(d, f)) for d, _, fs in os.walk(ORS) for f in fs
    )
    print(f"FIGÉ : {total} fichiers, {taille / 1024:.1f} Kio dans moteur/nck-moteur/tests/ors/")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
