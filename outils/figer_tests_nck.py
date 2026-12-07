#!/usr/bin/env python3
"""Fige la couverture de `tests/test_nck.py` en corpus d'exécution (P8, étape 2).

`tests/test_nck.py` est la suite de comportement du langage : 103 tests, chacun
un petit programme NCK dont on attend une sortie ou une erreur précise. Elle
disparaîtra avec le moteur Python (P8) — il faut donc en garder l'essentiel
sous une forme que `cargo test` consomme seul.

Ce script **lit la source Python des tests** (analyse statique, pas
d'exécution) et en extrait, pour chaque `def test_*` :

- la source NCK (littéraux passés à `run(...)` / `compiler_source(...)` /
  `executer_source(...)`), y compris les affectations `src = …` locales ;
- l'attendu : soit `run(src) == "sortie"`, soit
  `pytest.raises(ErreurX, match="…")` (espèce et fragment de message) ;
- le cas échéant, le **fixture** de fichiers dont le test a besoin (les tests
  `tmp_path` écrivent des modules `.nck` ; deux d'entre eux sont reproduits
  ici à l'identique).

Le résultat va dans `moteur/nck-moteur/tests/cas_execution/test_nck.json`, au
**même format** que `attendus.json` (consommé par `tests/port_interpretation.rs`) :
`{nom, fichier, source, arguments, entree, stdout, stderr, code, erreur}`.

Les tests qui dépendent du monde extérieur (fichiers temporaires, `arguments()`,
GUI, distribution) sont listés dans `EXCLUS` avec leur raison — ils restent
couverts par les bancs `parity_*` (CLI, paquets) qui, eux, survivent à P8.

Usage :
    python3 outils/figer_tests_nck.py            # écrit le corpus
    python3 outils/figer_tests_nck.py --verbeux  # + un lignage par test
"""

from __future__ import annotations

import ast
import io
import json
import os
import re
import sys
import contextlib

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, RACINE)
SOURCE_TESTS = os.path.join(RACINE, "tests", "test_nck.py")
SORTIE = os.path.join(
    RACINE, "moteur", "nck-moteur", "tests", "cas_execution", "test_nck.json"
)

#: Tests écartés, avec la raison. Ceux qui écrivent des fichiers sont couverts
#: par les fixtures ci-dessous ; les autres dépendent d'un état du monde.
EXCLUS = {
    "test_arguments_et_env": "lit sys.argv et l'environnement (fixture de la CLI)",
    "test_fichiers": "écrit puis relit un fichier temporaire",
    "test_modules": "nécessite un arbre de modules sur disque",
    "test_modules_erreurs": "nécessite des fichiers .nck sur disque",
    "test_entree_standard": "lit stdin",
}

#: Fixtures de fichiers reproduites telles quelles (chemin → contenu), pour les
#: tests qui écrivent des modules NCK avant d'exécuter un programme principal.
FIXTURES = {
    "modules": {
        "outils/maths.nck": "fonction doubler(x: entier) -> entier:\n    retourner x * 2\nfin\n",
        "outils/geo.nck": "constante PI = 3.14\nfonction aire(r: reel) -> reel:\n    retourner PI * r * r\nfin\n",
    },
}

#: Signatures des assistants de test, sans effet sur le corpus.
ASSISTANTS = {"run", "compiler_source", "executer_source"}


def litteral(noeud):
    """La valeur d'un littéral Python, ou `None`."""
    try:
        return ast.literal_eval(noeud)
    except (ValueError, SyntaxError):
        return None


def source_du_noeud(noeud, locales: dict):
    """Le programme NCK d'un argument : littéral direct ou variable locale."""
    if isinstance(noeud, ast.Constant) and isinstance(noeud.value, str):
        return noeud.value
    if isinstance(noeud, ast.Name) and noeud.id in locales:
        return locales[noeud.id]
    if isinstance(noeud, ast.JoinedStr):
        # f-string simple : on garde les parties constantes, les autres
        # deviennent un marqueur — ces cas sont exclus du corpus.
        morceaux = []
        for partie in noeud.values:
            if isinstance(partie, ast.Constant) and isinstance(partie.value, str):
                morceaux.append(partie.value)
            else:
                return None
        return "".join(morceaux)
    if isinstance(noeud, ast.BinOp) and isinstance(noeud.op, ast.Add):
        gauche = source_du_noeud(noeud.left, locales)
        droite = source_du_noeud(noeud.right, locales)
        if gauche is not None and droite is not None:
            return gauche + droite
    return None


def localiser(fonction: ast.FunctionDef) -> dict:
    """Les variables locales affectées à une chaîne, dans le test."""
    locales = {}
    for noeud in ast.walk(fonction):
        if isinstance(noeud, ast.Assign) and len(noeud.targets) == 1:
            cible = noeud.targets[0]
            if isinstance(cible, ast.Name):
                valeur = source_du_noeud(noeud.value, locales)
                if valeur is not None:
                    locales[cible.id] = valeur
    return locales


def analyser_test(fonction: ast.FunctionDef) -> list[dict]:
    """Extrait les assertions d'un test.

    Un test peut en contenir plusieurs : `assert run(src) == "…"` (sortie
    attendue) **et** `with pytest.raises(…): compiler_source(src)` (erreur
    attendue). Chacune devient un cas indépendant — les fusionner produirait
    des attendus faux (une source d'erreur comparée à une sortie).
    """
    locales = localiser(fonction)
    cas: list[dict] = []

    for noeud in ast.walk(fonction):
        # 1. assert run("…") == "…"
        if isinstance(noeud, ast.Compare) and len(noeud.comparators) == 1:
            gauche, droite = noeud.left, noeud.comparators[0]
            if isinstance(noeud.ops[0], ast.Eq) and isinstance(gauche, ast.Call):
                if isinstance(gauche.func, ast.Name) and gauche.func.id in ASSISTANTS and gauche.args:
                    source = source_du_noeud(gauche.args[0], locales)
                    attendu = litteral(droite)
                    if source is not None and isinstance(attendu, str):
                        cas.append({"source": source, "attendu": {"stdout": attendu}})
        # 2. with pytest.raises(ErreurX, match="…"): <appel>
        if isinstance(noeud, ast.With):
            for element in noeud.items:
                appel = element.context_expr
                if not (isinstance(appel, ast.Call) and isinstance(appel.func, ast.Attribute)):
                    continue
                if not (isinstance(appel.func.value, ast.Name) and appel.func.value.id == "pytest"):
                    continue
                if appel.func.attr != "raises":
                    continue
                espece = None
                if appel.args and isinstance(appel.args[0], ast.Name):
                    espece = appel.args[0].id
                motif = None
                for mot in appel.keywords:
                    if mot.arg == "match":
                        motif = litteral(mot.value)
                for instruction in noeud.body:
                    for dedans in ast.walk(instruction):
                        if isinstance(dedans, ast.Call) and dedans.args:
                            source = source_du_noeud(dedans.args[0], locales)
                            if source is not None:
                                cas.append(
                                    {
                                        "source": source,
                                        "attendu": {"erreur": {"type": espece, "match": motif}},
                                    }
                                )
                                break
    return cas


def executer(source: str, fichier: str):
    """Ce que produit le moteur Python : sortie, ou erreur (espèce, message)."""
    import traceback

    from nck import executer_source
    from nck.erreurs import ErreurNck

    tampon = io.StringIO()
    try:
        with contextlib.redirect_stdout(tampon):
            executer_source(source, fichier)
    except ErreurNck as erreur:
        return {
            "stdout": tampon.getvalue(),
            "erreur": {
                "type": type(erreur).__name__,
                "message": erreur.message,
                "ligne": erreur.ligne,
                "colonne": erreur.colonne,
            },
        }
    except RecursionError:
        return {"stdout": tampon.getvalue(), "erreur": {"type": "RecursionError", "message": "", "ligne": 0, "colonne": 0}}
    except Exception as autre:  # noqa: BLE001 — le corpus note l'imprévu
        return {
            "stdout": tampon.getvalue(),
            "erreur": {"type": type(autre).__name__, "message": str(autre), "ligne": 0, "colonne": 0},
        }
    return {"stdout": tampon.getvalue(), "erreur": None}


def main(argv: list) -> int:
    verbeux = "--verbeux" in argv
    arbre = ast.parse(open(SOURCE_TESTS, encoding="utf-8").read())
    cas = []
    ignores = []
    for noeud in arbre.body:
        if not isinstance(noeud, ast.FunctionDef) or not noeud.name.startswith("test_"):
            continue
        nom = noeud.name
        if nom in EXCLUS:
            ignores.append((nom, EXCLUS[nom]))
            continue
        extraits = analyser_test(noeud)
        if not extraits:
            ignores.append((nom, "motif non reconnu (analyse statique)"))
            continue
        for indice, extrait in enumerate(extraits, 1):
            etiquette = nom if len(extraits) == 1 else f"{nom}_{indice}"
            resultat = executer(extrait["source"], "<test>")
            attendu = extrait["attendu"]

            # 1. L'attendu du test doit correspondre à ce que produit le
            #    moteur : sinon, soit l'extraction est fausse, soit le test
            #    est trompeur — dans les deux cas, ne pas figer.
            ecart = None
            if "stdout" in attendu:
                if attendu["stdout"] != resultat["stdout"]:
                    ecart = f"sortie attendue {attendu['stdout']!r}, obtenue {resultat['stdout']!r}"
                elif resultat["erreur"] is not None:
                    ecart = f"erreur inattendue : {resultat['erreur']}"
            if "erreur" in attendu:
                espece = attendu["erreur"]["type"]
                if resultat["erreur"] is None:
                    ecart = "aucune erreur levée"
                else:
                    if espece and resultat["erreur"]["type"] != espece:
                        ecart = f"espèce {resultat['erreur']['type']}, attendu {espece}"
                    motif = attendu["erreur"].get("match")
                    if motif and not re.search(motif, resultat["erreur"]["message"]):
                        ecart = f"message {resultat['erreur']['message']!r} ne contient pas {motif!r}"
            if ecart:
                ignores.append((etiquette, f"désaccord : {ecart}"))
                continue

            # 2. Le fixture, pour les tests qui écrivent des modules.
            fixture = None
            for cle in FIXTURES:
                if cle in etiquette or cle in extrait["source"]:
                    fixture = FIXTURES[cle]
                    break
            cas.append(
                {
                    "nom": etiquette,
                    "fichier": "<test>",
                    "source": extrait["source"],
                    "arguments": [],
                    "entree": "",
                    "stdout": resultat["stdout"],
                    "stderr": "",
                    "code": 0 if resultat["erreur"] is None else 1,
                    "erreur": resultat["erreur"],
                    "fixture": fixture,
                }
            )
            if verbeux:
                etat = "erreur" if resultat["erreur"] else "sortie"
                print(f"  {etiquette:46} {etat:7} {len(extrait['source']):4} octets")

    os.makedirs(os.path.dirname(SORTIE), exist_ok=True)
    with open(SORTIE, "w", encoding="utf-8") as flux:
        json.dump({"cas": cas}, flux, ensure_ascii=False, indent=1)
        flux.write("\n")
    print(f"corpus : {len(cas)} cas → {os.path.relpath(SORTIE, RACINE)}")
    print(f"écartés : {len(ignores)}")
    for nom, raison in ignores:
        print(f"  - {nom} : {raison}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
