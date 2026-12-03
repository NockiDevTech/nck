#!/usr/bin/env python3
"""Parité d'exécution du paquet P3 : Python (`nck/`) contre Rust (`moteur/`).

Deux modes :

* ``--natifs`` : les 80 natives, une par une. Le script écrit une liste de cas,
  les évalue côté Python avec les natives réelles, puis demande au test Rust
  ``natifs::calibration`` de les évaluer avec les siennes. Chaque côté affiche
  ``nom | résultat`` ; la comparaison porte sur le rendu (`vers_texte`) et sur
  les messages d'erreur.
* (défaut) : parité fin-à-fin, `python3 -m nck fichier args` contre
  `nck-exec fichier args` sur les programmes de `exemples/`.

Usage::

    python3 outils/parity_execution.py --natifs
    python3 outils/parity_execution.py --natifs -v      # affiche les écarts
    python3 outils/parity_execution.py                  # fin-à-fin

Les natives non reproductibles (`aleatoire`, `horloge`, `maintenant`,
`attendre`, `lire`, `quitter`, `arguments`, `variable_env`, `dossier_courant`)
sont écartées du mode `--natifs` : leur résultat dépend du monde extérieur,
pas du programme.
"""

import copy
import glob
import json
import os
import shutil
import subprocess
import sys
import tempfile

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOTEUR = os.path.join(RACINE, "moteur")
if RACINE not in sys.path:
    sys.path.insert(0, RACINE)

from nck.erreurs import ErreurExecution
from nck.natifs import NATIFS, vers_texte  # noqa: E402

# Natives exclues : leur résultat n'est pas une fonction du programme.
INSTABLES = {
    "aleatoire", "horloge", "maintenant", "attendre", "lire", "quitter",
    "arguments", "variable_env", "dossier_courant",
}

CAS = []


def cas(nom, *arguments):
    CAS.append([nom, list(arguments)])


# ---------------------------------------------------------------- les cas

def construire_cas():
    # --- conversions ---
    cas("texte", None)
    cas("texte", True)
    cas("texte", 3.5)
    cas("texte", [1, "a", None])
    cas("texte", {"b": 1, "a": [True, 2.0]})
    cas("texte", "x")
    cas("entier", True)
    cas("entier", 42)
    cas("entier", -7)
    cas("entier", 2.9)
    cas("entier", -2.9)
    cas("entier", "  123  ")
    cas("entier", "3.7")
    cas("entier", "1e3")
    cas("entier", 10**30)
    cas("reel", True)
    cas("reel", 7)
    cas("reel", "1,5")
    cas("reel", " 2 ")
    cas("reel", 1e300)
    cas("booleen", "")
    cas("booleen", "  OUI ")
    cas("booleen", "faux")
    cas("booleen", 0)
    cas("booleen", [1])
    cas("booleen", {})
    cas("booleen", 0.0)
    cas("type_de", None)
    cas("type_de", [])
    cas("type_de", {})
    cas("type_de", 1.5)
    cas("type_de", "a")

    # --- listes et dictionnaires ---
    cas("longueur", "abc")
    cas("longueur", [1, 2, 3])
    cas("longueur", {"a": 1, "b": 2})
    cas("intervalle", 5)
    cas("intervalle", 1, 5)
    cas("intervalle", 0, 10, 3)
    cas("intervalle", 5, 0, -2)
    cas("intervalle", -2, 3)
    cas("contient", "abc", "b")
    cas("contient", [1, 2], 3)
    cas("contient", {"a": 1}, "a")
    cas("cles", {"z": 1, "a": 2})
    cas("valeurs", {"z": 1, "a": 2})
    cas("obtenir", {"a": 1}, "a")
    cas("obtenir", {"a": 1}, "b")
    cas("obtenir", {"a": 1}, "b", 99)
    cas("fusionner", {"a": 1, "b": 2}, {"b": 3, "c": 4})
    cas("position", "abcabc", "bc")
    cas("position", [1, 2, 3], 3)
    cas("position", [1, 2], 9)
    cas("retirer", {"a": 1, "b": 2}, "a")
    cas("retirer", [1, 2, 3])
    cas("retirer", [1, 2, 3], 1)
    cas("copier", [1, 2])
    cas("copier", {"a": 1})
    cas("tranche", "abcdef", 1, 4)
    cas("tranche", "abcdef", -2)
    cas("tranche", [1, 2, 3, 4], 1)
    cas("inverser", [1, 2, 3])
    cas("trier", [3, 1, 2])
    cas("trier", ["b", "a", "c"])
    cas("trier", [True, False, 2, 0])
    cas("trier", [2.5, 1, 3])
    cas("somme", [1, 2, 3])
    cas("somme", [1.5, 2])
    cas("somme", [])
    cas("minimum", [3, 1, 2])
    cas("maximum", [3, 1, 2])
    cas("minimum", 5, 2, 9)
    cas("maximum", "a", "b")

    # --- textes ---
    cas("majuscule", "abcdé")
    cas("minuscule", "ÀÉ")
    cas("nettoyer", "  x  ")
    cas("remplacer", "banana", "a", "o")
    cas("remplacer", "abc", "", "-")
    cas("decouper", "a,b,,c", ",")
    cas("decouper", " a  b ")
    cas("decouper", "abc")
    cas("decouper", "abc", "")
    cas("joindre", [1, "a", None], "-")
    cas("commence_par", "nck", "nc")
    cas("termine_par", "nck", "ck")
    cas("caractere", 65)
    cas("caractere", 0x1F600)
    cas("code", "A")
    cas("code", "é")
    cas("formater", "{} a {} ans", "Ana", 30)
    cas("formater", "{1} avant {0}", "b", "a")
    cas("formater", "50% de {}", 10)
    cas("est_nombre", "12")
    cas("est_nombre", "1,5")
    cas("est_nombre", "abc")
    cas("est_nombre", "-3")
    cas("est_entier", "12")
    cas("est_entier", "-12")
    cas("est_entier", "1.5")
    cas("est_entier", "")
    cas("remplir_gauche", "7", 3, "0")
    cas("remplir_droite", "ab", 5, ".")

    # --- mathématiques ---
    cas("absolu", -5)
    cas("absolu", -2.5)
    cas("absolu", 3)
    cas("racine", 9)
    cas("racine", 2)
    cas("puissance", 2, 10)
    cas("puissance", 2, -1)
    cas("puissance", 2.0, 0.5)
    cas("arrondir", 2.5)
    cas("arrondir", 3.5)
    cas("arrondir", -2.5)
    cas("arrondir", 2.675, 2)
    cas("plancher", 2.7)
    cas("plancher", -2.7)
    cas("plafond", 2.1)
    cas("plafond", -2.1)
    cas("division_entiere", 7, 2)
    cas("division_entiere", -7, 2)
    cas("division_entiere", 7, -2)

    # --- JSON ---
    cas("vers_json", None)
    cas("vers_json", [1, "a", True, None, 2.5])
    cas("vers_json", {"b": 1, "a": [1, {"c": None}]})
    cas("vers_json", {"b": 1, "a": 2}, True)
    cas("vers_json", "héllo \"x\"\n\ty")
    cas("depuis_json", '[1, 2, {"a": null}]')
    cas("depuis_json", '{"x": 1.5e2}')
    cas("depuis_json", "  { }  ")
    cas("depuis_json", '"\\u00e9\\n"')

    # --- erreurs attendues (messages comparés) ---
    cas("racine", -1)
    cas("division_entiere", 1, 0)
    cas("retirer", [])
    cas("retirer", [1, 2], 5)
    cas("retirer", {"a": 1}, "z")
    cas("intervalle", 0, 5, 0)
    cas("contient", "a", 1)
    cas("verifier", False, "message")
    cas("verifier", False)
    cas("code", "ab")
    cas("entier", [1])
    cas("reel", [1])
    cas("booleen", "peut-etre")
    cas("longueur", 5)
    cas("ajouter", "a", 1)
    cas("cles", [1])
    cas("valeurs", 1)
    cas("obtenir", [1], "a")
    cas("minimum", [])
    cas("maximum", [])
    cas("trier", [1, "a"])
    cas("est_un", 1, "x")

    # --- fichiers : chemins relatifs, chaque côté dans son propre dossier ---
    cas("ecrire_fichier", "a.txt", "premier\ndeuxieme")
    cas("lire_fichier", "a.txt")
    cas("ajouter_fichier", "a.txt", "\ntroisieme")
    cas("lire_fichier", "a.txt")
    cas("lire_lignes", "a.txt")
    cas("fichier_existe", "a.txt")
    cas("fichier_existe", "absent.txt")
    cas("fichier_existe", ".")
    cas("dossier_existe", ".")
    cas("dossier_existe", "a.txt")
    cas("creer_dossier", "sous")
    cas("dossier_existe", "sous")
    cas("ecrire_fichier", "sous/b.txt", "x")
    cas("lister_dossier", ".")
    cas("lister_dossier")
    cas("supprimer_fichier", "sous/b.txt")
    cas("fichier_existe", "sous/b.txt")
    cas("lire_fichier", "absent.txt")
    cas("lire_lignes", "absent.txt")
    cas("supprimer_fichier", "absent.txt")
    cas("lister_dossier", "absent")
    cas("lire_fichier", ".")
    cas("lire_lignes", ".")
    cas("joindre_chemin", "a", "b", "c")
    cas("joindre_chemin", "a", "/b")
    cas("joindre_chemin", "a/", "b")
    cas("joindre_chemin", "a", "", "b")
    cas("creer_dossier", "profond/sous/suite")
    cas("lire_fichier", "profond/sous/suite")

    # --- JSON : erreurs de syntaxe, avec ligne et colonne ---
    cas("depuis_json", "[1,")
    cas("depuis_json", "{")
    cas("depuis_json", '{"a" 1}')
    cas("depuis_json", "tru")
    cas("depuis_json", "[1] [2]")
    cas("depuis_json", '"sans fin')
    cas("depuis_json", "")

    # --- dates : instants fixes, donc reproductibles ---
    for arguments in [
        (2026, 12, 3),
        (1970, 1, 1),
        (2000, 2, 29),
        (1969, 12, 31, 23, 59, 59),
        (2024, 1, 1, 12, 30, 45),
        (1900, 3, 1),
        (2100, 2, 28),
    ]:
        cas("creer_date", *arguments)
        instant = NATIFS["creer_date"].fn(*arguments)
        cas("date", instant)
        cas("formater_date", "JJ/MM/AAAA hh:mm:ss", instant)
        cas("formater_date", "AAAA-MM-JJ", instant)
        cas("formater_date", "JJ {mois} AAAA", instant)


def rendu(valeur):
    """Le résultat, à la manière dont `ecrire` l'afficherait.

    Les retours à la ligne sont échappés : la comparaison se fait ligne à ligne,
    et un texte contenant un saut de ligne décalerait tout le fichier.
    """
    return vers_texte(valeur).replace("\n", "\\n")


def evaluer_python(cas):
    dossier = tempfile.mkdtemp(prefix="calibre-python-")
    avant = os.getcwd()
    os.chdir(dossier)
    try:
        return _evaluer_dans(cas)
    finally:
        os.chdir(avant)
        shutil.rmtree(dossier, ignore_errors=True)


def _evaluer_dans(cas):
    lignes = []
    for nom, arguments in cas:
        if nom in INSTABLES:
            continue
        try:
            valeur = NATIFS[nom].fn(*copy.deepcopy(arguments))
        except ErreurExecution as erreur:
            valeur = "!! {}".format(erreur)
        except Exception as erreur:  # noqa: BLE001 - on compare les messages
            valeur = "!! {} : {}".format(type(erreur).__name__, erreur)
        lignes.append("{} | {}".format(nom, rendu(valeur)))
    return lignes


def evaluer_rust(cas):
    """Évalue les cas côté Rust ; rend ``(lignes, dossier)`` à nettoyer."""
    # Le dossier de travail du Rust et celui du fichier de cas sont distincts :
    # `lister_dossier(".")` ne doit voir que les fichiers des cas.
    dossier = tempfile.mkdtemp(prefix="parity-natifs-")
    cases = tempfile.mkdtemp(prefix="parity-natifs-cas-")
    chemin = os.path.join(cases, "cas.json")
    with open(chemin, "w", encoding="utf-8") as fichier:
        json.dump(copy.deepcopy(cas), fichier, ensure_ascii=False)
    environnement = dict(os.environ)
    environnement["NCK_CALIBRE"] = chemin
    # La toolchain installée par `rustc-bin` vit dans /tmp (voir PLAN.md).
    environnement["PATH"] = "/tmp/rusttc/rust/bin:" + environnement.get("PATH", "")
    environnement["CARGO_HOME"] = "/tmp/cargo-home"
    environnement["NCK_CALIBRE_DIR"] = dossier
    resultat = subprocess.run(
        [
            "cargo", "test", "--lib", "natifs::calibration",
            "--", "--nocapture", "--test-threads=1",
        ],
        cwd=MOTEUR,
        env=environnement,
        capture_output=True,
        text=True,
    )
    if resultat.returncode != 0:
        print(resultat.stdout[-4000:])
        print(resultat.stderr[-4000:])
        shutil.rmtree(dossier, ignore_errors=True)
        shutil.rmtree(cases, ignore_errors=True)
        raise SystemExit("le test Rust natifs::calibration a échoué")
    lignes = []
    for ligne in resultat.stdout.splitlines():
        # `--nocapture` colle la première ligne de sortie au titre du test.
        if ligne.startswith("test ") and " ... " in ligne:
            ligne = ligne.split(" ... ", 1)[1]
        if " | " in ligne:
            lignes.append(ligne.strip())
    shutil.rmtree(cases, ignore_errors=True)
    return lignes, dossier


def parite_natifs(verbeux):
    """Comparaison natif par natif des 80 fonctions natives."""
    construire_cas()
    attente = evaluer_python(CAS)
    obtention, dossier = evaluer_rust(CAS)
    total = len(attente)
    if len(obtention) != total:
        print(f"nombre de lignes inégale : Python {total}, Rust {len(obtention)}")
        return 1
    ecart = 0
    for index, (python, rust) in enumerate(zip(attente, obtention)):
        if python != rust:
            ecart += 1
            if verbeux:
                print(f"écart #{index + 1}")
                print(f"  Python : {python}")
                print(f"  Rust   : {rust}")
    shutil.rmtree(dossier, ignore_errors=True)
    print(f"PARITÉ NATIFS OK {total - ecart}/{total}")
    return 1 if ecart else 0


# --------------------------------------------------------------- fin-à-fin
#
# `python3 -m nck fichier args` contre `nck-exec fichier args` : la sortie
# standard, la sortie d'erreur **et** le code de sortie doivent être identiques.

#: Programmes écartés du banc fin-à-fin, avec la raison (mêmes clés et mêmes
#: motifs que `outils/fix_execution.py`).
EXCLUS = {
    "benchmark": "horloge() : la durée mesurée change à chaque passe",
    "gui": "module natif gui : paquet P7, non porté",
}

EXECUTABLE = os.path.join(MOTEUR, "target", "debug", "nck-exec")


def construire_binaire():
    """Compile `nck-exec` (la toolchain vit dans /tmp — voir PLAN.md)."""
    environnement = dict(os.environ)
    environnement["PATH"] = "/tmp/rusttc/rust/bin:" + environnement.get("PATH", "")
    environnement["CARGO_HOME"] = "/tmp/cargo-home"
    resultat = subprocess.run(
        ["cargo", "build", "--bin", "nck-exec"],
        cwd=MOTEUR,
        env=environnement,
        capture_output=True,
        text=True,
    )
    if resultat.returncode != 0:
        print(resultat.stdout[-3000:])
        print(resultat.stderr[-3000:])
        raise SystemExit("la compilation de nck-exec a échoué")


def programmes():
    """Les programmes du banc : `exemples/*.nck` puis le corpus de tests."""
    motifs = [os.path.join(RACINE, "exemples", "*.nck")]
    corpus = os.path.join(MOTEUR, "nck-moteur", "tests", "cas_execution", "programmes")
    if os.path.isdir(corpus):
        motifs.append(os.path.join(corpus, "*.nck"))
    vus = []
    for motif in motifs:
        for chemin in sorted(glob.glob(motif)):
            nom = os.path.splitext(os.path.basename(chemin))[0]
            if nom in EXCLUS or "gui" in chemin.split(os.sep):
                continue
            vus.append(chemin)
    return vus


def une_passe(commande, entree, dossier_travail=None):
    """`(stdout, stderr, code)` d'une exécution.

    `dossier_travail` est le répertoire du programme (ses fichiers relatifs) ;
    sans lui, la commande tourne dans le dépôt — nécessaire au moteur Python,
    dont le module `nck` n'est trouvable que depuis `RACINE`.
    """
    environnement = dict(os.environ)
    environnement["PYTHONPATH"] = RACINE
    resultat = subprocess.run(
        commande,
        input=entree.encode("utf-8"),
        capture_output=True,
        cwd=dossier_travail,
        env=environnement,
    )
    decode = lambda octets: octets.decode("utf-8", "replace")
    return decode(resultat.stdout), decode(resultat.stderr), resultat.returncode


def parite_fin_a_fin(verbeux):
    """Compare les deux moteurs, programme par programme."""
    if not os.path.exists(EXECUTABLE):
        construire_binaire()
    total = 0
    ecart = 0
    for chemin in programmes():
        total += 1
        nom = os.path.relpath(chemin, RACINE)
        # Chemin absolu : les deux moteurs tournent dans un dossier temporaire
        # distinct (les programmes qui écrivent un fichier ne salissent pas le
        # dépôt), et ce dossier ne contient donc pas le source.
        absolu = os.path.abspath(chemin)
        python = une_passe([sys.executable, "-m", "nck", absolu], "")
        rust = une_passe([EXECUTABLE, absolu], "", tempfile.gettempdir())
        if python == rust:
            print(f"OK   {nom}")
            continue
        ecart += 1
        print(f"ÉCART {nom}")
        if verbeux:
            for indice, flux in enumerate(("stdout", "stderr", "code")):
                if python[indice] != rust[indice]:
                    print(f"  {flux} Python : {python[indice]!r}")
                    print(f"  {flux} Rust   : {rust[indice]!r}")
    print(f"PARITÉ OK {total - ecart}/{total}")
    return 1 if ecart else 0


def main():
    verbeux = "-v" in sys.argv or "--verbeux" in sys.argv
    if "--natifs" in sys.argv:
        return parite_natifs(verbeux)
    return parite_fin_a_fin(verbeux)


if __name__ == "__main__":
    raise SystemExit(main())