# Construire et publier NCK

Cette page s'adresse aux personnes qui veulent **contribuer** au langage ou produire leurs propres exécutables.
Pour simplement installer NCK, voir [Installation](../INSTALLATION.md).

## Construire depuis le dépôt

Rust stable (installé par https://rustup.rs) est le seul prérequis du moteur :

```bash
git clone https://github.com/NockiProgramTECH/nck.git
cd nck
cargo test --manifest-path moteur/Cargo.toml           # tests du moteur
cargo build --release --manifest-path moteur/Cargo.toml # → moteur/target/release/nck
python3 outils/verifier_doc.py                        # exécute tous les exemples de la documentation
```

`outils/verifier_doc.py` a besoin du binaire `nck` dans le `PATH` (ou de la
variable `NCK_BIN`). Il code en couleur la mise en forme du site : c'est le même
outil que la CI, il n'y a pas de second contrôle à maintenir.

## Structure du dépôt

| Dossier / fichier | Rôle |
|---|---|
| `moteur/nck-moteur/src/lexeur.rs` | découpe le texte en jetons |
| `moteur/nck-moteur/src/parseur.rs` | construit l'arbre syntaxique (`arbre.rs`) |
| `moteur/nck-moteur/src/verificateur.rs` | vérification des types, affinement, exhaustivité |
| `moteur/nck-moteur/src/interpreteur.rs` | exécution de l'arbre |
| `moteur/nck-moteur/src/natifs.rs`, `documentation.rs` | fonctions natives et leur documentation (survol VS Code, `NATIFS.md`) |
| `moteur/nck-moteur/src/analyse.rs`, `serveur.rs` | complétion, survol, définition — serveur pour l'extension |
| `moteur/nck-moteur/src/cli.rs` | commande `nck` |
| `moteur/nck-moteur/src/paquets.rs` | gestionnaire et préparation de bibliothèques |
| `moteur/nck-moteur/tests/ors/` | corpus figés des tests (sorties relues, jamais régénérées à la volée) |
| `editeurs/vscode/` | extension VS Code |
| `installateur/` | construction de la distribution, Inno Setup |
| `docs/`, `mkdocs.yml` | ce site |
| `outils/` | vérification de la documentation, coloration du site |

## Construire l'exécutable autonome

```bash
cargo build --release --manifest-path moteur/Cargo.toml --bin nck --bin nck-exec
python3 installateur/construire.py       # → dist/nck/ + archive .tar.gz ou .zip
```

`construire.py` lit la version dans `moteur/nck-moteur/src/cli.rs`, appelle
`cargo build --release`, copie `nck`, `nck-exec`, `exemples/`, `docs/`,
`editeurs/vscode/` et les fichiers de licence, puis fabrique l'archive. Le
binaire est autonome : il ne dépend ni de Python ni d'une bibliothèque partagée.
Si la construction échoue, elle conserve les anciens artefacts.

Après construction, validez la distribution hors du dépôt et sans réseau :

```bash
python installateur/verifier_autonome.py dist/nck/nck
```

Sous Windows, utilisez `dist/nck/nck.exe`. Le scénario lance le binaire avec un
`PATH` réduit à son dossier. Il vérifie la CLI, l'installation de dépendances
transitives depuis un index local, la vérification des types, l'exécution, le
verrou inchangé lors d'une réinstallation sans index, le refus d'un SHA-256
incorrect sans perte de l'installation et la désinstallation. Les dossiers de
test ont des espaces et des caractères accentués. Ce script est un outil de
développement : il n'est pas exécuté par les utilisateurs de NCK.

Windows, pour l'assistant `NCK-Setup.exe` (installe Inno Setup s'il manque) :

```powershell
powershell -ExecutionPolicy Bypass -File installateur\windows\construire_setup.ps1
```

## Publier une version

1. Mettre à jour `nck/__init__.py` (`__version__`) et `CHANGELOG.md`.
2. Pousser un tag :

```bash
git tag v0.13.0
git push origin v0.13.0
```

GitHub Actions (`.github/workflows/release.yml`) construit Linux x64/arm64 et Windows x64 (+ Setup),
teste chaque exécutable avec ce scénario et publie la Release uniquement si toutes
les constructions et validations réussissent. Un lancement manuel du workflow
construit les artefacts sans publier de release (absence de tag).

### Plateformes prises en charge

Les releases et les tests automatiques ciblent actuellement **Linux et Windows**.
Les exécutables macOS sont reportés et ne bloquent plus la publication.
Il n'est pas nécessaire de posséder un Mac pour utiliser un runner GitHub macOS,
mais leur réactivation attendra une validation de cette plateforme. La construction
manuelle depuis les sources reste possible, sans garantie de support macOS.

## Préparer une bibliothèque NCK

```bash
nck paquet-preparer exemples/paquets/maths-plus --sortie registre-local
```

Cette commande ne publie rien : elle génère une archive reproductible, calcule son
SHA-256 et met à jour un index local sans écraser une version existante.
`--url-base` permet de préparer un index HTTPS pour une publication manuelle. Consultez le
[guide des paquets](../PAQUETS.md) pour le format et la procédure de déploiement.

## Construire ce site de documentation

```bash
pip install mkdocs-material ./outils/pygments_nck
mkdocs serve          # aperçu local sur http://127.0.0.1:8000
mkdocs build          # → site/
```

Le workflow `.github/workflows/docs.yml` construit et vérifie la documentation sur `main` et les branches `arena/**`.
Seule la branche `main` peut publier le site sur GitHub Pages ; les branches de travail ne déclenchent aucun déploiement. Tous les blocs `nck` de la documentation sont vérifiés et exécutés par `outils/verifier_doc.py` (en CI aussi).

### Nom de domaine personnalisé

Pour servir le site sur votre propre domaine (ex. `docs.nck-lang.org`) :

1. créez le fichier `docs/CNAME` contenant le domaine (une ligne) — il est copié tel quel dans le site ;
2. chez votre registrar, ajoutez un enregistrement `CNAME` de `docs` vers `nockiprogramtech.github.io` ;
3. dans GitHub → *Settings → Pages*, renseignez le domaine et cochez *Enforce HTTPS* ;
4. mettez `site_url` à jour dans `mkdocs.yml`.
