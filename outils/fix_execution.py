#!/usr/bin/env python3
"""Génère `moteur/nck-moteur/tests/cas_execution/attendus.json` (paquet **P3**).

Même principe que `fix_parseur.py` pour P1 : les attendus d'exécution ne sont
pas écrits à la main, ils sont **extraits du moteur Python de référence**
(`nck/__init__.py :: executer_source`) et figés dans un JSON que
`tests/port_interpretation.rs` soumettra au moteur Rust.

Pour chaque programme du corpus :

1. on l'exécute **deux fois** ; si les deux passes diffèrent, le programme est
   refusé (il dépend du monde extérieur : `horloge`, `aleatoire`, `maintenant`,
   fichiers, `lire`) — mieux vaut un corpus plus petit que des ors faux ;
2. on capture ce que produit le Python : sortie standard, sortie d'erreur,
   code de retour, ou l'erreur levée (espèce, message, ligne, colonne) ;
3. on écrit le tout dans `attendus.json`.

Usage :
    python3 outils/fix_execution.py             # régénère attendus.json
    python3 outils/fix_execution.py --verbeux   # idem + résumé par cas
    python3 outils/fix_execution.py a.nck b.nck # programmes choisis

Ce fichier est un outil de développement : il ne fait pas partie du moteur.
"""

from __future__ import annotations

import argparse
import contextlib
import io
import json
import pathlib
import sys
import traceback

RACINE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE))

from nck import executer_source  # noqa: E402
from nck.erreurs import ErreurNck  # noqa: E402

MOTEUR = RACINE / "moteur" / "nck-moteur"
CAS = MOTEUR / "tests" / "cas_execution"
SORTIE = CAS / "attendus.json"

#: Programmes exclus du corpus (clé = nom **sans** extension), avec la raison
#: (visible dans `--verbeux`). Un programme non déterministe est de toute façon
#: refusé automatiquement par la double passe — cette liste couvre ce que la
#: double passe ne voit pas : les programmes qui écrivent sur le disque ou
#: whose sortie vieillit (date), et ceux qui dépendent du paquet P5.
EXCLUS = {
    "benchmark": "horloge() : la durée mesurée change à chaque passe",
    "stdlib": "écrit un fichier sur le disque et affiche une date : ors qui vieilliraient",
    "principal": "importer : le système de modules est le paquet P5",
    "maths": "importer : le système de modules est le paquet P5",
    "personnes": "importer : le système de modules est le paquet P5",
    "module": "paquets : le système de modules est le paquet P5",
}

#: Programme par défaut si la ligne de commande n'en donne aucun : les exemples
#: de la racine (les sous-dossiers `gui/`, `modules/` et `paquets/` sont hors
#: périmètre P3) plus les programmes écrits pour ce corpus.
DEFAUT = ["exemples/*.nck", "moteur/nck-moteur/tests/cas_execution/programmes/*.nck"]


def programs(chemins: list[str]) -> list[pathlib.Path]:
    """Les programmes du corpus : motifs par défaut, ou ceux de la ligne de commande."""
    motifs = chemins or DEFAUT
    vus: list[pathlib.Path] = []
    for motif in motifs:
        direct = pathlib.Path(motif)
        if not direct.is_absolute():
            direct = RACINE / direct
        if direct.is_file():
            candidates = [direct]
        else:
            candidates = sorted(RACINE.glob(motif))
        for chemin in candidates:
            if chemin.is_file() and "gui" not in chemin.parts and chemin not in vus:
                vus.append(chemin)
    return vus


def executer(chemin: pathlib.Path) -> dict:
    """Ce que le moteur Python produit pour `chemin` (deux passes, comparées)."""
    source = chemin.read_text(encoding="utf-8")
    passes = [une_passe(source, chemin.name) for _ in range(2)]
    if passes[0] != passes[1]:
        return {"stable": False, "resultat": passes[0]}
    return {"stable": True, "resultat": passes[0]}


def une_passe(source: str, nom: str) -> dict:
    """Une exécution : sortie capturée, ou erreur levée."""
    sortie, erreur_sys = io.StringIO(), io.StringIO()
    try:
        with contextlib.redirect_stdout(sortie), contextlib.redirect_stderr(erreur_sys):
            executer_source(source, nom)
    except ErreurNck as exc:
        return {
            "stdout": sortie.getvalue(),
            "stderr": erreur_sys.getvalue(),
            "code": 1,
            "erreur": {
                "type": type(exc).__name__,
                "message": exc.message,
                "ligne": exc.ligne,
                "colonne": exc.colonne,
            },
        }
    except Exception:  # noqa: BLE001  (bug du moteur Python : à signaler, R9)
        return {
            "stdout": sortie.getvalue(),
            "stderr": erreur_sys.getvalue(),
            "code": 2,
            "erreur": {"type": traceback.format_exc().splitlines()[-1], "message": "", "ligne": 0, "colonne": 0},
        }
    return {
        "stdout": sortie.getvalue(),
        "stderr": erreur_sys.getvalue(),
        "code": 0,
        "erreur": None,
    }


def main() -> int:
    analyseur = argparse.ArgumentParser(description=__doc__)
    analyseur.add_argument("programmes", nargs="*", help="fichiers .nck (par défaut : exemples/*.nck)")
    analyseur.add_argument("--verbeux", action="store_true", help="résumé par cas")
    options = analyseur.parse_args()

    cas = []
    refuses = []
    for chemin in programs(options.programmes):
        nom = chemin.stem
        if nom in EXCLUS:
            refuses.append((nom, EXCLUS[nom]))
            continue
        resultat = executer(chemin)
        if not resultat["stable"]:
            refuses.append((nom, "deux passes différentes (programme non déterministe)"))
            continue
        cas.append(
            {
                "nom": nom,
                "fichier": nom,
                "source": chemin.read_text(encoding="utf-8"),
                "arguments": [],
                "entree": "",
                **resultat["resultat"],
            }
        )

    CAS.mkdir(parents=True, exist_ok=True)
    SORTIE.write_text(
        json.dumps({"cas": cas}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )

    if options.verbeux:
        for cas_ in cas:
            erreur = cas_["erreur"]
            detail = (
                "aucune erreur"
                if erreur is None
                else f"{erreur['type']} ligne {erreur['ligne']}, colonne {erreur['colonne']} : {erreur['message'][:60]}"
            )
            lignes = len(cas_["stdout"].splitlines())
            print(f"OK   {cas_['nom']:<24} {lignes:>3} ligne(s) de sortie — {detail}")
        for nom, raison in refuses:
            print(f"REFUS {nom:<24} {raison}")
    deterministes = sum(1 for c in cas if c["erreur"] is None)
    print(
        f"{SORTIE.relative_to(RACINE)} écrit — {len(cas)} cas "
        f"({deterministes} sans erreur, {len(cas) - deterministes} avec erreur), "
        f"{len(refuses)} refusé(s)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())