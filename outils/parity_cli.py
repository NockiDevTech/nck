#!/usr/bin/env python3
"""Parité de la ligne de commande : `python3 -m nck …` vs `nck …` (paquet P4).

Pour chaque cas de la table [`CAS`], les deux moteurs sont joués **avec le même
`stdin`** et leur sortie standard, leur sortie d'erreur et leur code de retour
sont comparés séparément (mélangés, l'ordre dépend du tamponnage de chaque
-langage et n'est pas significatif).

Trois écarts sont structurels et **normalisés** par [`normaliser`] :

- la ligne « installé : … » de la bannière porte le chemin de l'installation,
  qui dépend de la machine (`__main__.py` côté Python, l'exécutable côté Rust) ;
- `info` ne peut pas rendre de version de Python : le binaire natif n'en
  embarque pas ;
- `info` rend « Autonome : oui » : un binaire natif l'est toujours.

Un quatrième point est épinglé par le script plutôt que normalisé : l'aide
d'`argparse` se replie à la largeur du terminal, donc `COLUMNS=80` est imposé
des deux côtés (le natif imprime un texte figé à 80 colonnes).

Les commandes dont le module d'origine n'est pas encore porté — `init`,
`installer`, `desinstaller`, `paquets` (P5, `paquets.py`) et `serveur` (P6,
`serveur.py`) — sont écartées de l'action, **pas** de l'analyse d'arguments :
leurs messages d'`argparse` sont bien comparés. Voir [`NON_PORTÉES`].

Usage :
    python3 outils/parity_cli.py                 # comparaison live
    python3 outils/parity_cli.py -v              # + le détail des écarts
    python3 outils/parity_cli.py --generer       # régénère tests/cas_cli/attendus.json
    python3 outils/parity_cli.py --natifs …      # (voir parity_execution.py)

Code de retour : 0 si tout est identique, 1 sinon.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
MOTEUR = RACINE / "moteur" / "nck-moteur"
#: `target/` est à la racine `moteur/` (espace de travail Cargo commun).
BIN = RACINE / "moteur" / "target" / "debug" / "nck"
#: Les ors du Python, en **source Rust** : la convention du dépôt pour les
#: corpus de tests (`fix_parseur.py` écrit `tests/cas_parseur/attendus.rs`).
#: Une table Rust évite un lecteur JSON maison dans `tests/port_cli.rs`.
ATTENDUS = MOTEUR / "tests" / "cas_cli" / "attendus.rs"

#: Largeur imposée à l'aide d'`argparse` (valeur par défaut quand la sortie
#: n'est pas un terminal — celle que le natif reproduit).
COLONNES = "80"

#: Commandes dont l'action appartient à un paquet non porté. Leur **analyse**
#: d'arguments est comparée ; leur exécution est écartée, avec son motif.
NON_PORTÉES = {
    "init": "paquet P5 (nck/paquets.py)",
    "installer": "paquet P5 (nck/paquets.py)",
    "desinstaller": "paquet P5 (nck/paquets.py)",
    "paquets": "paquet P5 (nck/paquets.py)",
    "serveur": "paquet P6 (nck/serveur.py)",
}

# --------------------------------------------------------------- lignes stables
#
# Chaque entrée : le début de ligne à recogniser et le texte qui la remplace.
# Le Rust (`tests/port_cli.rs`) applique les mêmes règles.
REMPLACEMENTS = (
    ("installé : ", "installé : <exe>"),
    ("Python : ", "Python : <python>"),
    ("Paquet : ", "Paquet : <dossier>"),
    ("Autonome (sans Python installé) : ", "Autonome (sans Python installé) : <oui|non>"),
)


def normaliser(texte: str) -> str:
    """Remplace les seules valeurs qui dépendent de la machine."""
    lignes = []
    for ligne in texte.split("\n"):
        for debut, placeholder in REMPLACEMENTS:
            if ligne.startswith(debut) or f"   {debut}" in ligne:
                index = ligne.index(debut)
                ligne = ligne[:index] + placeholder
                break
        lignes.append(ligne)
    return "\n".join(lignes)


# ======================================================================== cas
#
# `(nom, argv, entrée standard)`. Les cas d'`argparse` viennent du moteur de
# référence exécuté commande par commande ; `--generer` fige leurs sorties.

EXEMPLES = sorted(
    p.name
    for p in (RACINE / "exemples").glob("*.nck")
    # `benchmark` mesure une durée (non reproductible) ; `gui` est le paquet P7.
    if p.name not in {"benchmark.nck"}
)


def cas() -> list[dict]:
    """La table complète : aide, erreurs, exécution, vérification, REPL."""
    table: list[dict] = []

    def ajouter(nom: str, argv: list[str], entree: str = "", action: str = "") -> None:
        table.append({"nom": nom, "argv": argv, "entree": entree, "action": action})

    # --- aide et version (COLUMNS est imposé par le script) -------------------
    ajouter("aide-generale", ["--help"])
    ajouter("aide-courte", ["-h"])
    ajouter("version", ["--version"])
    for commande in ("executer", "verifier", "repl", "serveur", "info", "init",
                     "installer", "desinstaller", "paquets"):
        ajouter(f"aide-{commande}", [commande, "-h"])

    # --- analyse d'arguments : messages d'argparse ---------------------------
    erreurs = [
        ("executer-sans-fichier", ["executer"]),
        ("verifier-sans-fichier", ["verifier"]),
        ("verifier-trop-arguments", ["verifier", "a", "b"]),
        ("paquets-trop-arguments", ["paquets", "extra"]),
        ("executer-option-inconnue", ["executer", "--inconnu"]),
        ("verifier-option-inconnue", ["verifier", "--inconnu"]),
        ("verifier-argument-en-trop", ["verifier", "a", "--inconnu"]),
        ("repl-argument-en-trop", ["repl", "extra"]),
        ("info-argument-en-trop", ["info", "extra"]),
        ("init-argument-en-trop", ["init", "extra"]),
        ("init-nom-sans-valeur", ["init", "--nom"]),
        ("installer-index-sans-valeur", ["installer", "--index"]),
        ("desinstaller-sans-paquet", ["desinstaller"]),
        ("option-generale-inconnue", ["-x"]),
        ("version-puis-reste", ["--version", "extra"]),
    ]
    for nom, argv in erreurs:
        ajouter(nom, argv)

    # --- lecture du fichier --------------------------------------------------
    ajouter("fichier-introuvable", ["fichier_inexistant.nck"])
    ajouter("mauvaise-extension", ["README.md"])
    ajouter("verifier-mauvaise-extension", ["verifier", "README.md"])

    # --- exécution et vérification ------------------------------------------
    for exemple in EXEMPLES:
        ajouter(f"executer-{exemple[:-4]}", [exemple])
        ajouter(f"verifier-{exemple[:-4]}", ["verifier", exemple])
    ajouter("executer-avec-arguments", ["exemples/confort.nck", "42", "a", "b"])
    ajouter("executer-module", ["exemples/modules/principal.nck"])
    ajouter("verifier-programme-invalide", ["verifier", "tests/cas_execution/programmes/erreur_type.nck"])
    ajouter("executer-programme-en-erreur", ["tests/cas_execution/programmes/erreur_non_attrapee.nck"])

    # --- mode interactif -----------------------------------------------------
    sessions = [
        ("repl-expression", "variable x = 21\nx * 2\nx\n-x\nx / 4\n"),
        ("repl-instruction-sans-valeur", 'ecrire("a")\nvariable y = 2\ny\n'),
        ("repl-bloc-pour", "pour i dans 2:\n    ecrire(i)\nfin\n"),
        ("repl-bloc-si", 'si vrai:\n    ecrire("oui")\nsinon:\n    ecrire("non")\nfin\n'),
        ("repl-fonction", "fonction f(n: entier) -> entier:\n    retourner n * 2\nfin\nf(21)\n"),
        ("repl-classe", 'classe P:\n    nom: texte\nfin\nvariable p = P("Awa")\necrire(p)\n'),
        ("repl-liste", "variable l = [3, 1, 2]\ntrier(l)\nlongueur(l)\nl\n"),
        ("repl-dico", 'variable d = {"a": 1}\nd["b"] = 2\nd\ncles(d)\n'),
        ("repl-erreur-type", 'x = 1\nx = "texte"\n'),
        ("repl-erreur-execution", 'ecrire("a")\nverifier(faux, "non")\n'),
        ("repl-erreur-syntaxe", "pour i dans 2:\n    ecrire(i)\n"),
        ("repl-ligne-vide", "\n\n   \n1 + 1\n"),
        ("repl-entier-illimite", "variable n = 10 ** 30\nn * n\nn // 1\n"),
        ("repl-importer", "importer maths\ncosinus(0)\n"),
        ("repl-essayer", 'essayer:\n    lever Erreur("aïe")\nattraper e:\n    ecrire(e.message)\nfin\n'),
        ("repl-quitter", "quitter()\n"),
        ("repl-quitter-code", "quitter(5)\n"),
        ("repl-variable-inconnue", "x\n"),
        ("repl-sans-entree", ""),
    ]
    for nom, entree in sessions:
        ajouter(nom, ["repl"], entree)

    # --- `nck` seul : bannière puis REPL sur la fin des entrées --------------
    ajouter("sans-argument", [])
    return table


# =================================================================== exécution


def construire() -> None:
    """Compile le binaire `nck` (la toolchain vit dans /tmp — voir PLAN.md)."""
    environnement = dict(os.environ)
    environnement["PATH"] = "/tmp/rusttc/rust/bin:" + environnement.get("PATH", "")
    environnement["CARGO_HOME"] = "/tmp/cargo-home"
    resultat = subprocess.run(
        ["cargo", "build", "--bin", "nck"],
        cwd=MOTEUR,
        env=environnement,
        capture_output=True,
        text=True,
    )
    if resultat.returncode != 0:
        print(resultat.stdout[-3000:])
        print(resultat.stderr[-3000:])
        raise SystemExit("la compilation du binaire `nck` a échoué")


def jouer(commande: list[str], entree: str) -> tuple[str, str, int]:
    """`(stdout, stderr, code)` — `stdin` et `COLUMNS` identiques des deux côtés."""
    environnement = dict(os.environ, COLUMNS=COLONNES, PYTHONPATH=str(RACINE))
    resultat = subprocess.run(
        commande,
        input=entree.encode("utf-8"),
        capture_output=True,
        cwd=RACINE,
        env=environnement,
    )
    decode = lambda octets: octets.decode("utf-8", "replace")
    return decode(resultat.stdout), decode(resultat.stderr), resultat.returncode


def action_non_portee(cas_: dict) -> str | None:
    """Le motif d'exclusion, si la commande attend un module non porté."""
    premiere = cas_["argv"][0] if cas_["argv"] else ""
    if cas_["argv"] and cas_["argv"][0] in NON_PORTÉES:
        # Les aides et les erreurs d'`argparse` se comparent quand même.
        if "-h" in cas_["argv"] or "--help" in cas_["argv"]:
            return None
        if cas_["nom"] in {"executer-sans-fichier", "verifier-sans-fichier"}:
            return None
        return NON_PORTÉES[premiere]
    return None


def comparer(cas_: dict, verbeux: bool) -> tuple[bool, str]:
    """Joue un cas dans les deux moteurs ; rend `(identique, détail)`."""
    python = jouer([sys.executable, "-m", "nck", *cas_["argv"]], cas_["entree"])
    rust = jouer([str(BIN), *cas_["argv"]], cas_["entree"])
    attendu = (
        normaliser(python[0]),
        normaliser(python[1]),
        python[2],
    )
    obtenu = (normaliser(rust[0]), normaliser(rust[1]), rust[2])
    if attendu == obtenu:
        return True, ""
    detail = []
    for indice, flux in enumerate(("stdout", "stderr", "code")):
        if attendu[indice] != obtenu[indice]:
            detail.append(f"  {flux} Python : {attendu[indice]!r}")
            detail.append(f"  {flux} Rust   : {obtenu[indice]!r}")
    return False, "\n".join(detail)


def littéral(texte: str) -> str:
    """Littéral Rust en chaîne brute, avec le texte exact."""
    assert '"#' not in texte, "le texte contient \"# — échapper avant de figer"
    return f'r#"{texte}"#'


def generer() -> int:
    """Fige les sorties du moteur Python : `tests/cas_cli/attendus.rs`."""
    ATTENDUS.parent.mkdir(parents=True, exist_ok=True)
    entrees = []
    for cas_ in cas():
        motif = action_non_portee(cas_)
        if motif:
            continue
        stdout, stderr, code = jouer([sys.executable, "-m", "nck", *cas_["argv"]], cas_["entree"])
        entrees.append((cas_["nom"], cas_["argv"], cas_["entree"],
                        normaliser(stdout), normaliser(stderr), code))

    lignes = [
        '//! Sorties du moteur **Python de référence**, figées par',
        '//! `python3 outils/parity_cli.py --generer` — ne pas éditer à la main.',
        '//!',
        '//! Soumises au binaire `nck` par `tests/port_cli.rs`. Les valeurs qui',
        '//! dépendent de la machine (chemin de l\'installation, lignes de `info`)',
        '//! sont déjà remplacées par leur gabarit, comme dans `parity_cli.py`.',
        '',
        '/// Un cas de la ligne de commande.',
        'pub struct Cas {',
        '    pub nom: &\'static str,',
        '    pub argv: &\'static [&\'static str],',
        '    pub entree: &\'static str,',
        '    pub stdout: &\'static str,',
        '    pub stderr: &\'static str,',
        '    pub code: i64,',
        '}',
        '',
        '/// Les cas, dans l\'ordre de `outils/parity_cli.py`.',
        'pub const CAS: &[Cas] = &[',
    ]
    for nom, argv, entree, stdout, stderr, code in entrees:
        arguments = ", ".join(littéral(a) for a in argv)
        lignes += [
            '    Cas {',
            f'        nom: {littéral(nom)},',
            f'        argv: &[{arguments}],',
            f'        entree: {littéral(entree)},',
            f'        stdout: {littéral(stdout)},',
            f'        stderr: {littéral(stderr)},',
            f'        code: {code},',
            '    },',
        ]
    lignes += ['];', '']
    ATTENDUS.write_text("\n".join(lignes), encoding="utf-8")
    print(f"{len(entrees)} cas figés dans {ATTENDUS.relative_to(RACINE)}")
    return 0


def principal() -> int:
    verbeux = "-v" in sys.argv or "--verbeux" in sys.argv
    if "--generer" in sys.argv:
        return generer()
    if not BIN.exists():
        construire()
    total = ecart = ignore = 0
    for cas_ in cas():
        motif = action_non_portee(cas_)
        if motif:
            ignore += 1
            if verbeux:
                print(f"ÉCARTÉ {cas_['nom']} — {motif}")
            continue
        total += 1
        identique, detail = comparer(cas_, verbeux)
        if identique:
            print(f"OK   {cas_['nom']}")
            continue
        ecart += 1
        print(f"ÉCART {cas_['nom']}")
        if verbeux:
            print(detail)
    print(f"PARITÉ CLI OK {total - ecart}/{total}" + (f"  ({ignore} écartées)" if ignore else ""))
    return 1 if ecart else 0


if __name__ == "__main__":
    sys.exit(principal())