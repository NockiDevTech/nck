#!/usr/bin/env python3
"""Parité de l'analyse d'éditeur (P6 : `nck/analyse.py` → `src/analyse.rs`).

Le module de référence est la source de vérité : on lui soumet les scènes du
corpus (`moteur/target/corpus-analyse/reference.json`) puis on lance le test
Rust `tests_analyse`, qui compare les réponses JSON.

Les scènes couvrent les cinq requêtes de l'éditeur (diagnostics, complétions,
survol, définition, signature) sur des programmes variés : types déclarés,
frappe en cours, erreur de type, fichier vide, import incomplet.

Le corpus contient en plus, pour chaque scène, les **enregistrements complets**
(`enregistrements`) : c'est la preuve que les positions d'éditeur (nom de la
déclaration, et non du mot-clé) sont identiques — pas seulement les réponses
aux 18 requêtes.

Usage :
    python3 outils/parity_analyse.py            # régénère le corpus puis teste
    python3 outils/parity_analyse.py --corpus   # régénère seulement
"""

import json
import os
import subprocess
import sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SORTIE = os.path.join(RACINE, "moteur", "target", "corpus-analyse", "reference.json")
sys.path.insert(0, RACINE)

from nck.analyse import Analyse  # noqa: E402

# ---------------------------------------------------------------------------
# Scènes : (nom, source).  Les requêtes sont posées après coup, aux positions
# calculées sur la source, ce qui évite de compter les lignes à la main.
# ---------------------------------------------------------------------------

SCENES = []


def scene(nom, source):
    SCENES.append({"nom": nom, "source": source})
    return source


# « types » : classe, énumération, types paramétrés ; la dernière ligne sert
# de support aux complétions générales (`noms.` en fin de programme).
SOURCE_TYPES = scene(
    "types",
    "\n".join(
        [
            "classe Point:",
            "    x: entier",
            "    y: entier",
            "",
            "    fonction norme() -> reel:",
            "        retourner 0.0",
            "    fin",
            "fin",
            "",
            "enumeration Couleur:",
            "    ROUGE, VERT",
            "fin",
            "",
            "fonction doubler(n: entier) -> entier:",
            "    retourner n * 2",
            "fin",
            "",
            "variable p: Point = Point(3, 4)",
            "variable c: Couleur = Couleur.ROUGE",
            "variable noms: liste<texte> = []",
            "variable couleurs: liste<Couleur> = []",
            "variable total: entier = doubler(p.x)",
            "ecrire(total, c, noms, couleurs)",
        ]
    ),
)

SOURCE_BOUCLES = scene(
    "boucles",
    "\n".join(
        [
            "classe Compteur:",
            "    valeur: entier",
            "",
            "    fonction ajouter(n: entier) -> rien:",
            "        soi.valeur = soi.valeur + n",
            "    fin",
            "fin",
            "",
            "variable compte: Compteur = Compteur(0)",
            "variable paires: dico<texte, entier> = {}",
            "variable indices: liste<entier> = [1, 2, 3]",
            "",
            "pour i, element dans indices:",
            "    compte.ajouter(element)",
            "fin",
            "",
            "pour cle, valeur dans paires:",
            "    ecrire(cle, valeur)",
            "fin",
            "",
            "essayer:",
            "    compte.ajouter(1)",
            "attraper erreur:",
            "    ecrire(erreur.message)",
            "fin",
        ]
    ),
)

SOURCE_FRAPPE = scene(
    "frappe",
    "\n".join(
        [
            "fonction carre(x: entier) -> entier",
            "    retourner x * x",
            "",
            "variable a: entier = carre(3)",
            "variable b: entier = carre(",
            "ecrire(a, b)",
        ]
    ),
)

# « erreur-type » : une affectation fausse ; les diagnostics portent sur la
# première passe et les déclarations valides restent visibles.
SOURCE_ERREUR = scene(
    "erreur-type",
    "\n".join(
        [
            "variable entier_un: entier = 1",
            "variable texte_un: texte = \"un\"",
            "entier_un = texte_un",
            "ecrire(entier_un)",
        ]
    ),
)

# « vide » : programme vide — aucune requête ne doit lever.
SOURCE_VIDE = scene("vide", "")

# « import » : import incomplet (guillemet non fermé) → liste vide.
SOURCE_IMPORT = scene("import", 'importer "maths')


# ---------------------------------------------------------------------------
# Requêtes : positions calculées dans la source, pas devinées.
# ---------------------------------------------------------------------------


def position(source, index):
    """(ligne, colonne) base 1 de l'index de caractère `index`."""
    avant = source[:index]
    ligne = avant.count("\n") + 1
    colonne = index - avant.rfind("\n")
    return ligne, colonne


def requete(analyse, methode, ligne=None, colonne=None):
    """Exécute une requête de l'éditeur.

    Les noms sont ceux du test Rust (`tests_analyse`) : `analyser`,
    `completions`, `survol`, `definition`, `signature`.
    """
    if methode == "analyser":
        return analyse.diagnostics()
    if methode == "completions":
        return analyse.completions(ligne, colonne)
    if methode == "survol":
        return analyse.survol(ligne, colonne)
    if methode == "definition":
        return analyse.definition(ligne, colonne)
    if methode == "signature":
        return analyse.signature(ligne, colonne)
    raise ValueError("méthode inconnue : " + methode)


def requetes_de(nom, source):
    """Requêtes du corpus, dans un ordre stable."""
    analyse = Analyse(source, "t.nck")
    sortie = []

    def ajouter(methode, ligne=None, colonne=None):
        entree = {"methode": methode}
        if ligne is not None:
            entree["ligne"] = ligne
            entree["colonne"] = colonne
        sortie.append(
            {
                "requete": entree,
                "resultat": requete(analyse, methode, ligne, colonne),
            }
        )

    if nom == "types":
        ajouter("analyser")
        # Survol et définition d'un nom de classe, d'une fonction, d'une
        # variable : les trois genres d'enregistrement.
        ajouter("survol", *position(source, source.index("Point")))
        ajouter("definition", *position(source, source.index("Point")))
        ajouter("definition", *position(source, source.index("doubler")))
        ajouter("definition", *position(source, source.index("couleurs")))
        ajouter("survol", *position(source, source.index("Couleur")))
        ajouter("definition", *position(source, source.index("Couleur")))
        ajouter("survol", *position(source, source.index("total")))
        ajouter("definition", *position(source, source.index("total")))
        # `doubler(` dans l'appel : aide à la signature.
        i = source.index("doubler(p.x)")
        ajouter("signature", *position(source, i + len("doubler")))
        # Complétions après `p.` (membres de la classe).
        i = source.index("p.x")
        ajouter("completions", *position(source, i + 2))
        # Complétions générales en fin de programme (après `couleurs`).
        ajouter("completions", *position(source, len(source)))
    elif nom == "frappe":
        ajouter("analyser")
        ajouter("signature", *position(source, source.index("carre(") + len("carre")))
        ajouter("survol", *position(source, source.index("carre(3)")))
    elif nom == "boucles":
        ajouter("analyser")
        ajouter("survol", *position(source, source.index("Compteur")))
        ajouter("definition", *position(source, source.index("Compteur")))
        ajouter("definition", *position(source, source.index("element")))
        ajouter("definition", *position(source, source.index("cle")))
        ajouter("completions", *position(source, source.index("compte.ajouter") + 2))
        ajouter("signature", *position(source, source.index("ajouter(element)")))
    elif nom == "erreur-type":
        ajouter("analyser")
        i = source.index("entier_un = texte_un")
        ajouter("survol", *position(source, i))
    elif nom == "vide":
        ajouter("analyser")
        ajouter("completions", 1, 1)
        ajouter("survol", 1, 1)
        ajouter("definition", 1, 1)
        ajouter("signature", 1, 1)
    elif nom == "import":
        ajouter("analyser")
        ajouter("completions", *position(source, len(source)))
    else:
        raise ValueError("scène inconnue : " + nom)
    return sortie


def enregistrements_de(source):
    """Tous les enregistrements produits par le vérificateur Python.

    C'est la preuve des positions d'éditeur : chaque déclaration et chaque
    usage avec sa position de nom (`position_nom`), pas celle du mot-clé.
    """
    sortie = []
    analyse = Analyse(source, "t.nck")
    for e in analyse.verif.enregistrements:
        sym = e["symbole"]
        sortie.append(
            {
                "nom": e["nom"],
                "ligne": e["ligne"],
                "colonne": e["colonne"],
                "longueur": e["longueur"],
                "declaration": e["declaration"],
                "genre": getattr(sym, "genre", "") if sym is not None else "",
                "type": str(getattr(sym, "type", "")) if sym is not None else "",
            }
        )
    return sortie


def construire():
    scenes = []
    for s in SCENES:
        nom, source = s["nom"], s["source"]
        scenes.append(
            {
                "nom": nom,
                "source": source,
                "requetes": requetes_de(nom, source),
                "enregistrements": enregistrements_de(source),
            }
        )
    return scenes


def main(argv):
    scenes = construire()
    os.makedirs(os.path.dirname(SORTIE), exist_ok=True)
    with open(SORTIE, "w", encoding="utf-8") as flux:
        json.dump(scenes, flux, ensure_ascii=False, indent=2)
        flux.write("\n")
    total = sum(len(s["requetes"]) for s in scenes)
    print(f"corpus : {len(scenes)} scènes, {total} requêtes → {SORTIE}")
    if "--corpus" in argv:
        return 0

    env = dict(os.environ)
    rust_bin = os.environ.get("RUST_BIN")
    if rust_bin:
        env["PATH"] = rust_bin + os.pathsep + env.get("PATH", "")
    commande = ["cargo", "test", "--lib", "tests_analyse", "--", "--nocapture"]
    resultat = subprocess.run(commande, cwd=os.path.join(RACINE, "moteur"), env=env)
    if resultat.returncode != 0:
        print("PARITÉ ANALYSE : ÉCHEC", file=sys.stderr)
        return resultat.returncode
    print("PARITÉ ANALYSE OK")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
