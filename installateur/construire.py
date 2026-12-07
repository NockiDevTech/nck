"""Construit la distribution NCK à partir du binaire **natif** (Rust).

    python installateur/construire.py            -> dist/nck/  +  dist/nck-<version>-<os>-<arch>.zip|.tar.gz

Depuis le paquet **P8**, l'installateur ne repose plus sur PyInstaller : le
moteur est le binaire produit par `cargo build --release` dans `moteur/`
(`moteur/target/release/nck`, plus le moteur de fichiers `nck-exec`). Le
résultat est un programme autonome — ni Python ni dépendance à installer.

Prérequis : une chaîne Rust (`cargo`). Sur Debian/Ubuntu :
`apt install rustc cargo` ou https://rustup.rs.

La version vient de `moteur/nck-moteur/src/cli.rs` (`pub const VERSION`), qui
est la source unique depuis la suppression du paquet Python.
"""

import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOTEUR = os.path.join(RACINE, "moteur")


def version() -> str:
    """`pub const VERSION: &str = "x.y.z";` dans `src/cli.rs`."""
    chemin = os.path.join(MOTEUR, "nck-moteur", "src", "cli.rs")
    with open(chemin, encoding="utf-8") as flux:
        trouve = re.search(r'pub const VERSION: &str = "([^"]+)"', flux.read())
    if not trouve:
        raise SystemExit(f"version introuvable dans {chemin}")
    return trouve.group(1)


def verifier_prerequis() -> bool:
    """`cargo` doit être là : c'est lui qui construit le moteur."""
    if shutil.which("cargo") is None:
        print(
            "Erreur : `cargo` est introuvable.\n"
            "L'installateur construit le moteur Rust : installez une chaîne Rust\n"
            "(https://rustup.rs, ou `apt install rustc cargo`), puis relancez.\n"
            "Aucun dossier build/dist n'a été supprimé.",
            file=sys.stderr,
        )
        return False
    return True


def construire_binaire() -> bool:
    """`cargo build --release` : les deux binaires embarqués dans la distribution."""
    commande = [
        "cargo",
        "build",
        "--release",
        "--bin",
        "nck",
        "--bin",
        "nck-exec",
    ]
    print("construction :", " ".join(commande), f"(dans {MOTEUR})")
    resultat = subprocess.run(commande, cwd=MOTEUR)
    return resultat.returncode == 0


def main() -> int:
    if not verifier_prerequis():
        return 1
    numero = version()
    os.chdir(RACINE)
    for dossier in ("build", os.path.join("dist", "nck")):
        shutil.rmtree(dossier, ignore_errors=True)
    if not construire_binaire():
        return 1
    dossier = os.path.join("dist", "nck")
    os.makedirs(dossier, exist_ok=True)
    # 1. Les binaires. `nck` est le point d'entrée ; `nck-exec` l'exécuteur de
    #    fichiers utilisé par la distribution (même rôle qu'avant).
    for binaire in ("nck", "nck-exec"):
        nom = binaire + (".exe" if platform.system() == "Windows" else "")
        source = os.path.join(MOTEUR, "target", "release", nom)
        if not os.path.isfile(source):
            print(f"Erreur : {source} absent après la construction.", file=sys.stderr)
            return 1
        cible = os.path.join(dossier, nom)
        shutil.copy2(source, cible)
        os.chmod(cible, 0o755)
    # 2. Fichiers visibles à côté de l'exécutable (utilisés par nck.iss,
    #    installer.sh et l'utilisateur).
    for source, cible in (
        ("exemples", "exemples"),
        ("docs", "docs"),
        (os.path.join("editeurs", "vscode"), os.path.join("editeurs", "vscode")),
    ):
        shutil.copytree(
            source,
            os.path.join(dossier, cible),
            dirs_exist_ok=True,
            ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
        )
    for fichier in ("LICENSE", "README.md", "CHANGELOG.md"):
        shutil.copy(fichier, dossier)
    # 3. L'archive.
    systeme = {
        "Windows": "windows",
        "Darwin": "macos",
        "Linux": "linux",
    }.get(platform.system(), platform.system().lower())
    arch = {
        "AMD64": "x64",
        "x86_64": "x64",
        "arm64": "arm64",
        "aarch64": "arm64",
    }.get(platform.machine(), platform.machine())
    base = f"nck-{numero}-{systeme}-{arch}"
    if systeme == "windows":
        archive = os.path.join("dist", base + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
            for rep, _, fichiers in os.walk(dossier):
                for f in fichiers:
                    chemin = os.path.join(rep, f)
                    z.write(chemin, os.path.relpath(chemin, "dist"))
    else:
        archive = os.path.join("dist", base + ".tar.gz")
        with tarfile.open(archive, "w:gz") as t:
            t.add(dossier, arcname="nck")
    taille = sum(
        os.path.getsize(os.path.join(r, f)) for r, _, fs in os.walk(dossier) for f in fs
    ) / 1e6
    print(
        f"\nOK : {dossier}/ ({taille:.1f} Mo)  ->  {archive} "
        f"({os.path.getsize(archive) / 1e6:.1f} Mo)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
