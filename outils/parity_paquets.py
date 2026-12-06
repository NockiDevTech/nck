#!/usr/bin/env python3
"""Parité du paquet P5 : modules installés et gestionnaire de paquets.

Le banc compare `python3 -m nck …` à `nck …` (le binaire natif) dans
**deux dossiers temporaires identiques**, un par moteur : `nck init` écrit un
manifeste, `nck paquets` liste, `importer "x"` résout le point d'entrée. Les
moteurs tournent chacun chez eux, donc ils ne se marchent pas dessus.

    python3 outils/parity_paquets.py          # tout
    python3 outils/parity_paquets.py -v       # affiche les écarts

Ce qui n'est **pas** comparé, et pourquoi (décision consignée dans PLAN.md) :

* les téléchargements HTTPS : le moteur natif n'embarque pas de TLS. Ce banc
  n'installe donc pas de paquet par le réseau ; l'installation locale (ZIP,
  SHA-256, index `file:`) est du même lot P5 et sera comparée à part ;
* les chemins absolus des messages d'erreur, qui diffèrent par construction
  entre les deux dossiers temporaires — ils sont normalisés avant comparaison.
"""

import glob
import hashlib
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

EXECUTABLE = os.path.join(MOTEUR, "target", "debug", "nck")


def construire_binaire():
    """Compile `nck` (la toolchain vit dans /tmp — voir PLAN.md §3)."""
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
        raise SystemExit("la compilation de nck a échoué")


# --------------------------------------------------------------- les scènes
#
# Une scène prépare un projet : des paquets déposés dans `nck_modules/`, un
# `paquet.json`, des programmes. Le même contenu est écrit dans les deux
# dossiers temporaires, puis chaque moteur joue la même suite de commandes.


def ecrire(racine, relatif, contenu):
    chemin = os.path.join(racine, relatif)
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    if isinstance(contenu, bytes):
        with open(chemin, "wb") as flux:
            flux.write(contenu)
    else:
        with open(chemin, "w", encoding="utf-8") as flux:
            flux.write(contenu)


def scene_paquet(racine):
    """`maths-plus` installé à la main, importé et utilisé."""
    for nom in ("module.nck", "paquet.json", "README.md"):
        source = os.path.join(RACINE, "exemples", "paquets", "maths-plus", nom)
        with open(source, encoding="utf-8") as flux:
            ecrire(racine, os.path.join("nck_modules", "maths-plus", nom), flux.read())
    ecrire(racine, "prog.nck", 'importer "maths-plus" comme maths\n\necriture(maths.carre(7))\necriture(maths.cube(3))\n')


def scene_projet(racine):
    """Un `paquet.json` et une dépendance non installée."""
    ecrire(racine, "paquet.json", json.dumps({
        "nom": "mon-projet", "version": "0.1.0", "description": "",
        "point_entree": "module.nck",
        "dependances": {"maths-plus": "^1.0", "absent": "*"},
    }, ensure_ascii=False, indent=2) + "\n")
    ecrire(racine, "module.nck", "// Point d’entrée du paquet NCK.\n")


def scene_manifeste_casse(racine):
    """Manifestes invalides : versions, noms, points d'entrée."""
    invalides = {
        "version-courte": '{"nom":"x","version":"1"}',
        "nom-majuscule": '{"nom":"X","version":"1.0.0"}',
        "pas-objet": '[1, 2]',
        "json-casse": '{"nom":',
        "entree-hors": '{"nom":"x","version":"1.0.0","point_entree":"../x.nck"}',
        "entree-texte": '{"nom":"x","version":"1.0.0","point_entree":"a.txt"}',
        "dep-contrainte": '{"nom":"x","version":"1.0.0","dependances":{"y":"1"}}',
    }
    for nom, contenu in invalides.items():
        ecrire(racine, os.path.join("nck_modules", nom, "paquet.json"), contenu)
    ecrire(racine, "prog.nck", "ecriture(1)\n")


# Commandes : (arguments, programme à écrire avant, dossier de travail).
# `dossier` vaut "" pour la racine de la scène ou un sous-dossier.


def preparer_index_local(racine):
    """Un index `file:` avec deux paquets, dont un transitif, et des archives."""
    import hashlib
    import zipfile
    index_dir = os.path.join(racine, "index")
    os.makedirs(os.path.join(index_dir, "archives"), exist_ok=True)

    def paquet(nom, version, dependances):
        manifeste = {"nom": nom, "version": version, "description": "",
                     "point_entree": "module.nck", "dependances": dependances}
        chemin = os.path.join(index_dir, "archives", f"{nom}-{version}.zip")
        with zipfile.ZipFile(chemin, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("paquet.json",
                             json.dumps(manifeste, ensure_ascii=False, indent=2) + "\n")
            archive.writestr("module.nck",
                             f"fonction qui() -> texte:\n    retourner \"{nom} {version}\"\nfin\n")
        with open(chemin, "rb") as flux:
            return hashlib.sha256(flux.read()).hexdigest()

    maths_12 = paquet("maths", "1.2.0", {})
    maths_13 = paquet("maths", "1.3.0", {})
    utils = paquet("utils", "0.1.0", {"maths": "^1.2"})
    index = {
        "maths": {"versions": {
            "1.2.0": {"url": "archives/maths-1.2.0.zip", "sha256": maths_12},
            "1.3.0": {"url": "archives/maths-1.3.0.zip", "sha256": maths_13},
        }},
        "utils": {"versions": {
            "0.1.0": {"url": "archives/utils-0.1.0.zip", "sha256": utils},
        }},
    }
    with open(os.path.join(index_dir, "index.json"), "w", encoding="utf-8") as flux:
        flux.write(json.dumps(index, indent=2) + "\n")


def scene_installation(racine):
    """Un projet vierge ; l'index local est écrit à part, identique des deux côtés."""
    ecrire(racine, "paquet.json", json.dumps({
        "nom": "essai", "version": "0.1.0", "description": "",
        "point_entree": "module.nck", "dependances": {},
    }, ensure_ascii=False, indent=2) + "\n")
    ecrire(racine, "module.nck", "// Point d’entrée du paquet NCK.\n")
    preparer_index_local(racine)


SCENES = [
    ("paquet-installe", scene_paquet, [
        (["prog.nck"], None, ""),
        (["verifier", "prog.nck"], None, ""),
        (["paquets"], None, ""),
        # depuis un sous-dossier : `projet` remonte les parents
        (["paquets"], None, "sous/dossier"),
    ]),
    ("projet-declare", scene_projet, [
        (["paquets"], None, ""),
        (["paquets"], None, "sous"),
    ]),
    ("installation", scene_installation, [
        (["installer", "maths", "--index", "index/index.json"], None, ""),
        (["paquets"], None, ""),
        # déjà installé : la résolution repart du verrou
        (["installer"], None, ""),
        (["installer", "utils", "--index", "index/index.json"], None, ""),
        (["paquets"], None, ""),
        # `maths` est transitive : la retirer comme directe échoue
        (["desinstaller", "maths", "--index", "index/index.json"], None, ""),
        (["desinstaller", "utils", "--index", "index/index.json"], None, ""),
        (["paquets"], None, ""),
        # contrainte explicite, puis paquet absent de l'index
        (["installer", "maths@^1.2", "--index", "index/index.json"], None, ""),
        (["installer", "inconnu", "--index", "index/index.json"], None, ""),
        # le verrou satisfait encore : l'index indiqué n'est pas ouvert
        # (`possibilites()` est un générateur : zéro accès réseau)
        # contrainte que le verrou ne satisfait pas : l'index absent est lu
        (["installer", "maths@^2", "--index", "index/absent.json"], None, ""),
        # nom invalide et contrainte impossible
        (["installer", "Maths", "--index", "index/index.json"], None, ""),
        (["installer", "maths@1", "--index", "index/index.json"], None, ""),
    ]),
    ("projet-neuf", lambda racine: None, [
        # nom dérivé du dossier courant
        (["init"], None, "mon_projet"),
        # nom explicite valide
        (["init", "--nom", "maths-plus"], None, "vide"),
        # nom explicite invalide : refusé par le manifeste
        (["init", "--nom", "Maths"], None, "autre"),
        # déjà initialisé : refusé sans toucher aux fichiers
        (["init"], None, "mon_projet"),
        # puis `paquets` sur un projet sans dépendance
        (["paquets"], None, "mon_projet"),
    ]),
    ("manifestes-casses", scene_manifeste_casse, [
        (["paquets"], None, ""),
    ] + [
        (["importer %r" % nom], 'importer "%s" comme m\n' % nom, "")
        for nom in ("version-courte", "nom-majuscule", "pas-objet", "json-casse",
                    "entree-hors", "entree-texte", "dep-contrainte")
    ] + [
        (["absent.nck"], 'importer "absent"\n', ""),
        (["mauvais.nck"], 'importer "x/y.nck" comme z\n', ""),
        # dossier au nom invalide (majuscules) : `init` dérive le nom du dossier
        (["init"], None, "Projet_Majuscule"),
    ]),
]


def une_passe(commande, dossier, entree="", environnement=None):
    environnement = dict(os.environ) if environnement is None else dict(os.environ, **environnement)
    environnement["PYTHONPATH"] = RACINE
    resultat = subprocess.run(
        commande, input=entree.encode("utf-8"), capture_output=True,
        cwd=dossier, env=environnement,
    )
    decode = lambda octets: octets.decode("utf-8", "replace")
    return decode(resultat.stdout), decode(resultat.stderr), resultat.returncode


def normaliser(texte, dossier):
    """Le dossier temporaire disparaît des messages : les deux moteurs en ont
    un différent par construction."""
    return texte.replace(os.path.abspath(dossier), "<TMP>")


def ecrire_programme(dossier, nom, contenu):
    chemin = os.path.join(dossier, nom)
    os.makedirs(os.path.dirname(chemin), exist_ok=True) if os.path.dirname(chemin) else None
    with open(chemin, "w", encoding="utf-8") as flux:
        flux.write(contenu)


def jouer(racine, commande, dossier_relatif):
    dossier = os.path.join(racine, dossier_relatif) if dossier_relatif else racine
    os.makedirs(dossier, exist_ok=True)
    # `NCK_INDEX` : les deux moteurs voient le même index local, donc
    # `nck installer` sans `--index` peut repartir du verrou sans réseau.
    environnement = {"NCK_INDEX": os.path.join(racine, "index", "index.json")}
    return une_passe(commande, dossier, environnement=environnement)


def preparer_archives():
    """Fabrique les ZIP que le test Rust `tests_zip` décode (trois méthodes)."""
    import zipfile
    dossier = os.path.join(MOTEUR, "target", "corpus-archives")
    shutil.rmtree(dossier, ignore_errors=True)
    os.makedirs(dossier, exist_ok=True)
    cas = {
        "petit": [("module.nck", b"ecriture(1)\n")],
        "texte-long": [("a.nck", ("// commentaire\n" * 500).encode())],
        "blocs-vari\u00e9s": [("a.nck", bytes(range(256)) * 20), ("b.txt", b"x" * 100000)],
        "dossier": [("module.nck", b"ecriture(2)\n"), ("sous/", b""), ("sous/x.txt", b"hi\n")],
        "octets-aleatoires": [("a.nck", hashlib.sha256(b"graine").digest() * 3000)],
    }
    for nom, entrees in cas.items():
        for methode, etiquette in ((zipfile.ZIP_STORED, "stocke"),
                                   (zipfile.ZIP_DEFLATED, "deflate")):
            chemin = os.path.join(dossier, f"{nom}-{etiquette}.zip")
            with zipfile.ZipFile(chemin, "w", methode) as archive:
                for entree, contenu in entrees:
                    archive.writestr(entree, contenu)


def preparer_archives_piegees():
    """Les archives que le test Rust `extraire_refuse_ce_que_python_refuse`
    soumet : valide, symlink, évasions, doublon, extension, sans manifeste."""
    import zipfile
    dossier = os.path.join(MOTEUR, "target", "corpus-archives-piegees")
    shutil.rmtree(dossier, ignore_errors=True)
    os.makedirs(dossier, exist_ok=True)
    manifeste = json.dumps({"nom": "x", "version": "1.0.0", "point_entree": "module.nck",
                            "dependances": {}}, indent=2) + "\n"

    def zip_de(entrees, chemin):
        with zipfile.ZipFile(chemin, "w", zipfile.ZIP_DEFLATED) as archive:
            for entree in entrees:
                if isinstance(entree, zipfile.ZipInfo):
                    archive.writestr(entree, "")
                else:
                    archive.writestr(*entree)

    zip_de([("paquet.json", manifeste), ("module.nck", "ecriture(1)\n"),
            ("sous/a.txt", "texte\n"), ("LICENSE", "MIT\n"), ("sous/", "")],
           os.path.join(dossier, "valide.zip"))
    lien = zipfile.ZipInfo("lien.nck")
    lien.external_attr = 0o120777 << 16
    lien.create_system = 3
    zip_de([("paquet.json", manifeste), lien], os.path.join(dossier, "symlink.zip"))
    special = zipfile.ZipInfo("bidon.nck")
    special.external_attr = 0o060644 << 16
    special.create_system = 3
    zip_de([("paquet.json", manifeste), special], os.path.join(dossier, "special.zip"))
    for nom, etiquette in (("../evasion.nck", "evasion"), ("/abs.nck", "absolu"),
                           ("a\\b.nck", "antislash")):
        zip_de([("paquet.json", manifeste), (nom, "x")], os.path.join(dossier, f"{etiquette}.zip"))
    zip_de([("paquet.json", manifeste), ("A.nck", "1"), ("a.nck", "2")],
           os.path.join(dossier, "doublon.zip"))
    zip_de([("paquet.json", manifeste), ("script.py", "print(1)")],
           os.path.join(dossier, "extension.zip"))
    zip_de([("module.nck", "ecriture(1)\n")], os.path.join(dossier, "sans-manifeste.zip"))
    zip_de([("paquet.json", manifeste)], os.path.join(dossier, "sans-entree.zip"))


def parite(verbeux):
    if not os.path.exists(EXECUTABLE):
        construire_binaire()
    preparer_archives()
    preparer_archives_piegees()
    total = 0
    ecart = 0
    for titre, scene, commandes in SCENES:
        with tempfile.TemporaryDirectory() as gauche, tempfile.TemporaryDirectory() as droite:
            scene(gauche)
            scene(droite)
            for arguments, programme, dossier_relatif in commandes:
                total += 1
                etiquette = f"{titre} : nck {' '.join(arguments)}"
                if dossier_relatif:
                    etiquette += f"  (dans {dossier_relatif})"
                if programme is not None:
                    ecrire_programme(gauche, "prog.nck", programme)
                    ecrire_programme(droite, "prog.nck", programme)
                python = jouer(gauche, [sys.executable, "-m", "nck", *arguments], dossier_relatif)
                rust = jouer(droite, [EXECUTABLE, *arguments], dossier_relatif)
                python = tuple(normaliser(partie, gauche) if isinstance(partie, str) else partie
                               for partie in python)
                rust = tuple(normaliser(partie, droite) if isinstance(partie, str) else partie
                             for partie in rust)
                if python == rust:
                    print(f"OK    {etiquette}")
                    continue
                ecart += 1
                print(f"ÉCART {etiquette}")
                if verbeux:
                    for indice, flux in enumerate(("stdout", "stderr", "code")):
                        if python[indice] != rust[indice]:
                            print(f"  {flux} Python : {python[indice]!r}")
                            print(f"  {flux} Rust   : {rust[indice]!r}")
    # Le corpus ZIP feed aussi les tests unitaires Rust : on les lance ici,
    # pour que `cargo test` ne dépende pas d'un corpus périmé ou absent.
    environnement = dict(os.environ)
    environnement["PATH"] = "/tmp/rusttc/rust/bin:" + environnement.get("PATH", "")
    environnement["CARGO_HOME"] = "/tmp/cargo-home"
    resultat = subprocess.run(["cargo", "test", "--lib", "tests_zip"], cwd=MOTEUR,
                              env=environnement, capture_output=True, text=True)
    if resultat.returncode != 0:
        ecart += 1
        print("ÉCART tests unitaires ZIP")
        if verbeux:
            print(resultat.stdout[-3000:])
    else:
        total += 1
        print("OK    tests unitaires ZIP (décompression du corpus)")

    print(f"PARITÉ PAQUETS {'OK' if not ecart else 'ÉCHEC'} {total - ecart}/{total}")
    return 1 if ecart else 0


def main():
    verbeux = "-v" in sys.argv or "--verbeux" in sys.argv
    return parite(verbeux)


if __name__ == "__main__":
    sys.exit(main())
