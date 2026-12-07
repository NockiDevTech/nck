# base-donnees

Accès **SQLite** depuis NCK. Une base réelle, des requêtes préparées, des
résultats typés — sans aucune dépendance.

```nck
depuis "base-donnees" importer BaseDonnees

variable b = BaseDonnees.ouvrir("app.db")
b.executer("CREATE TABLE IF NOT EXISTS clients (id INTEGER PRIMARY KEY, nom TEXT, solde REAL)")

b.inserer("clients", {"nom": "Awa", "solde": 1250.5})

pour client dans b.lire("SELECT * FROM clients WHERE solde > ?1", [1000]):
    ecrire(client["nom"], client["solde"])
fin

b.fermer()
```

## Comment ça marche — sans dépendance

Le moteur NCK n'a **aucune dépendance externe**. SQLite est donc chargé
**dynamiquement** (`dlopen`/`dlsym`) au premier usage : ni crate, ni en-tête C,
ni `-lsqlite3` à la compilation.

| Système | Bibliothèque cherchée |
|---|---|
| Linux | `libsqlite3.so.0`, `libsqlite3.so` |
| macOS | `/usr/lib/libsqlite3.dylib` |
| Windows | `winsqlite3.dll` (fournie avec Windows 10+), `sqlite3.dll` |

Si aucune n'est trouvée, `base_ouvrir` lève une erreur **claire et attrapable**,
jamais un plantage — et le reste du langage continue de fonctionner.

## Installation

```bash
nck installer base-donnees --index /chemin/vers/index.json
```

## API

### Cycle de vie

| Appel | Effet |
|---|---|
| `BaseDonnees.ouvrir("app.db")` | ouvre (ou crée) la base |
| `BaseDonnees.memoire()` | base en mémoire, pour les tests |
| `b.fermer()` | ferme ; sans effet si déjà fermée |
| `b.est_ouverte()` | état de la connexion |

### Requêtes

| Méthode | Résultat |
|---|---|
| `b.executer(sql, parametres)` | nombre de lignes modifiées |
| `b.lire(sql, parametres)` | `liste<dico<texte, quelconque>>` |
| `b.lire_une(sql, parametres)` | première ligne ou `nul` |
| `b.lire_valeur(sql, parametres, defaut)` | première colonne de la première ligne |
| `b.compter(table, condition, parametres)` | `SELECT COUNT(*)` |

### Raccourcis

| Méthode | Effet |
|---|---|
| `b.inserer(table, dico)` | `INSERT` lié, rend l'id auto-incrémenté |
| `b.modifier(table, dico, condition, params)` | `UPDATE` lié |
| `b.supprimer(table, condition, params)` | `DELETE` lié |

`modifier` renumérote automatiquement les `?n` de la condition pour qu'ils
suivent les colonnes du `SET` :

```nck
b.modifier("clients", {"solde": 99, "ville": "Ouaga"}, "id = ?1", [7])
// génère : UPDATE clients SET solde = ?1, ville = ?2 WHERE id = ?3
```

### Transactions

```nck
variable action = fonction():
    b.executer("INSERT INTO comptes (nom, solde) VALUES (?1, ?2)", ["Awa", 100])
    b.executer("INSERT INTO comptes (nom, solde) VALUES (?1, ?2)", ["Issa", -100])
fin
b.transaction(action)     // COMMIT si tout passe, ROLLBACK sinon
```

### Introspection

`b.tables()`, `b.colonnes("clients")`, `b.version()`, `version_sqlite()`.

## Types SQLite → NCK

| SQLite | NCK |
|---|---|
| `INTEGER` | `entier` (BigInt) |
| `FLOAT` | `reel` |
| `TEXT` | `texte` |
| `NULL` | `nul` |
| `BLOB` | `"<blob N octets>"` (pas de type binaire en NCK) |

Les paramètres sont convertis dans l'autre sens : `entier`, `reel`, `texte`,
`booleen` (→ 0/1), `nul`. Une liste ou un dico passé en paramètre devient sa
représentation NCK, stockée en `TEXT`.

## Sécurité : l'injection est impossible

Toute valeur passe par `sqlite3_bind_*`. Le SQL n'est **jamais** concaténé avec
des données :

```nck
variable hostile = "x'); DROP TABLE clients; --"
b.executer("INSERT INTO clients (nom) VALUES (?1)", [hostile])
// la table survit, la valeur est stockée telle quelle
```

C'est testé explicitement dans `tests.nck` et dans
`moteur/nck-moteur/tests/base_de_donnees.rs`.

!!! warning "Le SQL reste du SQL"
    `b.executer(table + " …")` avec une **table** construite à partir d'une
    saisie utilisateur reste une injection : SQLite ne lie pas les noms de
    tables. Pour une table dynamique, validez son nom contre `b.tables()`.

## Limites

- **BLOB** non pris en charge (NCK n'a pas de type binaire).
- Une seule base par connexion, pas de pool : ouvrez au démarrage, fermez à la
  fin.
- `PRAGMA` passe par `lire`/`executer` (ex. `b.lire("PRAGMA table_info(clients)")`).
- Les erreurs SQLite **non enveloppées** (message du moteur) remontent telles
  quelles : `SELEC *` donne `near "SELEC": syntax error`.

## Tests

```bash
nck verifier tests.nck
nck tests.nck      # « 47 tests, 0 échec(s) »
```

Les tests utilisent un fichier `tests.db` recréé à chaque exécution, et n'ont
besoin d'aucune installation.
