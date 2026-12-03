# Corpus du vérificateur (paquet P2)

Ce répertoire contient le corpus de parité du vérificateur NCK :
`nck/verificateur.py` (Python, référence) contre `src/verificateur.rs` (Rust).

## Contenu

| Élément | Rôle |
|--------|------|
| `cas/*.nck` | **Programmes écrits à la main** — un fichier par cas. `v*` = programmes que le moteur doit accepter, `e*` = cas d'erreur de type (dont les erreurs de `tests/test_nck.py`). |
| `fixtures.rs` | **Généré — ne pas éditer.** Table `cas()` : pour chaque cas, l'AST (sérialisée depuis le parseur Python) **et** le résultat produit par le moteur Python (espèce, message, position). |
| `../port_verificateur.rs` | La suite qui soumet `fixtures.rs` au vérificateur Rust et compare. |

D'où viennent les cas :

- `cas/*.nck` et `exemples/**/*.nck` → corpus écrit à la main + exemples valides ;
- `natif/<nom>/<forme>` → chaque natif appelé avec chaque forme d'arguments
  (synthétisé par `outils/fix_verificateur.py`, jamais écrit à la main) ;
- `methode/<type>/<nom>/<forme>` → chaque méthode native de
  `METHODES_PAR_TYPE` appelée sur un récepteur de son type.

## Régénérer

```bash
python3 outils/fix_verificateur.py          # réécrit fixtures.rs
python3 outils/parity_verificateur.py       # lance la comparaison
```

Le générateur **exécute le moteur Python** pour calculer chaque attendu : si un
message change côté Python, `fixtures.rs` change et `cargo test` le révèle.

## Pourquoi des AST et pas du source ?

Le parseur Rust (`src/parseur.rs`) appartient au paquet **P1**
(`moteur/PLAN.md`) : tant qu'il n'est pas fusionné, le Rust ne sait pas lire du
NCK. Les tests construisent donc leur AST à la main — d'où ce corpus généré.

## Les deux comparaisons disponibles

| Commande | Ce qu'elle compare | Portée |
| --- | --- | --- |
| `python3 outils/parity_verificateur.py` | `verifier_arbre` (Rust) contre `verifier_programme` (Python), cas par cas | les 1 498 cas du corpus |
| `python3 outils/parite_nck_verif.py` | idem, **en plus** à travers le décodeur JSON de `nck-verif` | 149 programmes (`exemples/` + `cas/`) |

La seconde est celle qui valide `src/bin/nck-verif.rs` : le Rust y reçoit un AST
**sérialisé**, donc un champ oublié ou une position perdue dans le décodeur se
voit immédiatement. `outils/parity_verificateur.py --sources` délègue à elle.

Le passage par JSON impose deux conventions, toutes deux visibles dans
`outils/arbre_vers_json.py` :

- les positions sont des **nombres** (`positions` de `DeclMultiple` : `[[1, 10]]`) ;
- une annotation absente s'écrit `null`, sauf `DeclFonction.type_retour`, qui est
  un champ **obligatoire** côté Rust : le parseur Python y met `rien` quand le
  `-> type` est omis, et le dumper reproduit cette valeur.

## Note sur l'AST gelé

Les attributs dynamiques posés par `parseur.py` (`position_nom`,
`position_nom2`, `ligne_fin`) n'existent pas dans `arbre.rs` (règle R4). Ils
n'affectent **aucun** message d'erreur (ils ne servent qu'aux annotations LSP,
paquet P6) : leur absence ne change donc pas la parité vérifiée ici.