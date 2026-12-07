//! Documentation des natives, des mots-clés et des types — **paquet P6**.
//!
//! Portage de `nck/documentation.py` : les mêmes textes, à la lettre, puisque
//! l'éditeur les affiche et que le banc de parité les compare. `analyse.rs`
//! s'en sert pour le survol, la complétion et l'aide à la signature.
//!
//! Les tables sont **générées** depuis le module Python de référence puis
//! figées ici : `NATIFS_DOC` (80 entrées, une par native), `MOTS_CLES_DOC`,
//! `TYPES_DOC` et `METHODES_PAR_TYPE`.

// ============================================================ documentation
//
// `nck/documentation.py` porté **tel quel** : les textes sont ceux que
// l'éditeur affiche au survol, et ils sont comparés à la sortie Python.
// Table générée depuis le module de référence (`NATIFS_DOC` 80 entrées,
// `MOTS_CLES_DOC`, `TYPES_DOC`, `METHODES_PAR_TYPE`).

/// Documentation des natives **ajoutées après le portage Python**.
///
/// Elles ne figurent pas dans `NATIFS_DOC` : `reference.json` (corpus du
/// moteur Python, figé) contient exactement 80 entrées, et deux tests
/// vérifient cette parité. Les natives de base de données sont donc
/// documentées à part — l'éditeur les affiche quand même, puisque
/// [`natifs_doc`] consulte les deux tables.
pub fn natifs_doc_ajouts(nom: &str) -> Option<(&'static str, &'static str)> {
    let entree = match nom {
        "base_ouvrir" => (
            "base_ouvrir(chemin: texte) -> entier",
            "Ouvre (ou crée) une base SQLite et rend son identifiant de connexion. Erreur attrapable si la bibliothèque SQLite est absente.",
        ),
        "base_fermer" => (
            "base_fermer(identifiant: entier) -> rien",
            "Ferme une connexion ouverte par `base_ouvrir`.",
        ),
        "base_executer" => (
            "base_executer(identifiant: entier, sql: texte, parametres: liste = []) -> entier",
            "Exécute une instruction sans résultat (CREATE, INSERT…) et rend le nombre de lignes modifiées. Les paramètres sont liés, jamais concaténés.",
        ),
        "base_lire" => (
            "base_lire(identifiant: entier, sql: texte, parametres: liste = []) -> liste<dico<texte, quelconque>>",
            "Exécute une requête et rend les lignes sous forme de dictionnaires colonne → valeur (INTEGER → entier, FLOAT → reel, TEXT → texte, NULL → nul).",
        ),
        "base_derniere_erreur" => (
            "base_derniere_erreur() -> texte",
            "Dernier message d'erreur produit par les natives de base de données.",
        ),
        "base_dernier_identifiant" => (
            "base_dernier_identifiant(identifiant: entier) -> entier",
            "Clé auto-incrémentée de la dernière insertion (`last_insert_rowid`).",
        ),
        "base_version" => (
            "base_version() -> texte",
            "Version de SQLite chargée. Erreur attrapable si la bibliothèque est absente.",
        ),
        _ => return None,
    };
    Some(entree)
}

/// `NATIFS_DOC` : `nom -> (signature, description)`.
pub fn natifs_doc(nom: &str) -> Option<(&'static str, &'static str)> {
    let entree = match nom {
        "ecrire" => ("ecrire(...valeurs) -> rien", "Affiche les valeurs séparées par un espace, puis un retour à la ligne."),
        "ecrire_erreur" => ("ecrire_erreur(...valeurs) -> rien", "Comme `ecrire`, mais sur la sortie d'erreur."),
        "lire" => ("lire(invite: texte = \"\") -> texte", "Lit une ligne saisie au clavier (sans le retour à la ligne)."),
        "texte" => ("texte(valeur: quelconque) -> texte", "Convertit n'importe quelle valeur en texte."),
        "entier" => ("entier(valeur: quelconque) -> entier", "Convertit en entier (\"42\" → 42, 3.9 → 3, vrai → 1). Erreur si impossible."),
        "reel" => ("reel(valeur: quelconque) -> reel", "Convertit en nombre réel (\"2.5\" ou \"2,5\" → 2.5)."),
        "booleen" => ("booleen(valeur: quelconque) -> booleen", "Convertit en booléen (\"vrai\"/\"oui\"/\"1\" → vrai)."),
        "est_un" => ("est_un(valeur: quelconque, classe) -> booleen", "Vrai si la valeur est une instance de la classe (ou d'une classe enfant)."),
        "type_de" => ("type_de(valeur: quelconque) -> texte", "Nom du type d'une valeur à l'exécution (\"entier\", \"liste\", nom de classe…)."),
        "longueur" => ("longueur(x: liste | texte | dico) -> entier", "Nombre d'éléments d'une liste ou d'un dico, ou de caractères d'un texte."),
        "intervalle" => ("intervalle(debut: entier, fin: entier, pas: entier = 1) -> liste<entier>", "Liste d'entiers de `debut` (inclus) à `fin` (exclu). `intervalle(5)` = [0, 1, 2, 3, 4]."),
        "ajouter" => ("ajouter(l: liste<T>, element: T) -> rien", "Ajoute un élément à la fin de la liste."),
        "inserer" => ("inserer(l: liste<T>, index: entier, element: T) -> rien", "Insère un élément à la position donnée."),
        "retirer" => ("retirer(l: liste<T>, index: entier = -1) -> T", "Retire et retourne l'élément à l'index (le dernier par défaut). Pour un dico : `retirer(d, cle)`."),
        "contient" => ("contient(c: liste | texte | dico, x) -> booleen", "Vrai si la liste contient `x`, si le texte contient le sous-texte, ou si le dico a la clé."),
        "position" => ("position(c: liste | texte, x) -> entier", "Index de la première occurrence, ou -1 si absent."),
        "appliquer" => ("appliquer(l: liste<T>, f: fonction<T, R>) -> liste<R>", "Nouvelle liste obtenue en appliquant `f` à chaque élément : `appliquer(l, fonction(x): x * 2)`."),
        "filtrer" => ("filtrer(l: liste<T>, f: fonction<T, booleen>) -> liste<T>", "Éléments pour lesquels `f` retourne vrai."),
        "reduire" => ("reduire(l: liste<T>, f: fonction<R, T, R>, initial: R) -> R", "Combine les éléments : `reduire(l, fonction(acc, x): acc + x, 0)`."),
        "chaque" => ("chaque(l: liste<T>, f: fonction<T, rien>) -> rien", "Appelle `f` sur chaque élément (pour les effets, ex : ecrire)."),
        "trouver" => ("trouver(l: liste<T>, f: fonction<T, booleen>) -> T?", "Premier élément pour lequel `f` retourne vrai, ou nul."),
        "tous" => ("tous(l: liste<T>, f: fonction<T, booleen>) -> booleen", "Vrai si `f` retourne vrai pour tous les éléments."),
        "au_moins_un" => ("au_moins_un(l: liste<T>, f: fonction<T, booleen>) -> booleen", "Vrai si `f` retourne vrai pour au moins un élément."),
        "trier" => ("trier(l: liste<T>) -> liste<T>", "Nouvelle liste triée par ordre croissant."),
        "inverser" => ("inverser(l: liste<T>) -> liste<T>", "Nouvelle liste dans l'ordre inverse."),
        "copier" => ("copier(x: liste | dico) -> liste | dico", "Copie superficielle d'une liste ou d'un dico."),
        "tranche" => ("tranche(c: liste | texte, debut: entier, fin: entier = longueur) -> liste | texte", "Sous-liste ou sous-texte de `debut` (inclus) à `fin` (exclu)."),
        "somme" => ("somme(l: liste<entier | reel>) -> entier | reel", "Somme des nombres de la liste."),
        "minimum" => ("minimum(l: liste) | minimum(a, b, ...) -> T", "Plus petite valeur d'une liste ou des arguments."),
        "maximum" => ("maximum(l: liste) | maximum(a, b, ...) -> T", "Plus grande valeur d'une liste ou des arguments."),
        "cles" => ("cles(d: dico<K, V>) -> liste<K>", "Liste des clés du dictionnaire (dans l'ordre d'insertion)."),
        "valeurs" => ("valeurs(d: dico<K, V>) -> liste<V>", "Liste des valeurs du dictionnaire."),
        "obtenir" => ("obtenir(d: dico<K, V>, cle: K, defaut: V) -> V", "Valeur associée à la clé, ou `defaut` si la clé est absente. Sans `defaut`, le résultat est un `V?` (peut être nul)."),
        "fusionner" => ("fusionner(a: dico, b: dico) -> dico", "Nouveau dico contenant les entrées de `a` puis de `b` (qui l'emporte)."),
        "majuscule" => ("majuscule(t: texte) -> texte", "Texte en majuscules."),
        "minuscule" => ("minuscule(t: texte) -> texte", "Texte en minuscules."),
        "nettoyer" => ("nettoyer(t: texte) -> texte", "Supprime les espaces au début et à la fin."),
        "remplacer" => ("remplacer(t: texte, ancien: texte, nouveau: texte) -> texte", "Remplace toutes les occurrences de `ancien` par `nouveau`."),
        "decouper" => ("decouper(t: texte, separateur: texte = espaces) -> liste<texte>", "Découpe le texte en morceaux. Sans séparateur : sur les espaces."),
        "joindre" => ("joindre(l: liste, separateur: texte = \"\") -> texte", "Assemble les éléments en un texte, séparés par `separateur`."),
        "commence_par" => ("commence_par(t: texte, prefixe: texte) -> booleen", "Vrai si le texte commence par `prefixe`."),
        "termine_par" => ("termine_par(t: texte, suffixe: texte) -> booleen", "Vrai si le texte se termine par `suffixe`."),
        "caractere" => ("caractere(code: entier) -> texte", "Caractère correspondant au code Unicode (65 → \"A\")."),
        "code" => ("code(c: texte) -> entier", "Code Unicode d'un caractère (\"A\" → 65)."),
        "formater" => ("formater(modele: texte, ...valeurs) -> texte", "Remplace chaque `{}` par la valeur suivante (ou `{0}`, `{1}` par position)."),
        "est_nombre" => ("est_nombre(t: texte) -> booleen", "Vrai si le texte représente un nombre (\"3.5\", \"-2\")."),
        "est_entier" => ("est_entier(t: texte) -> booleen", "Vrai si le texte représente un entier (\"42\", \"-7\")."),
        "remplir_gauche" => ("remplir_gauche(t: texte, taille: entier, car: texte) -> texte", "Complète à gauche jusqu'à `taille` caractères (\"7\", 3, \"0\" → \"007\")."),
        "remplir_droite" => ("remplir_droite(t: texte, taille: entier, car: texte) -> texte", "Complète à droite jusqu'à `taille` caractères."),
        "absolu" => ("absolu(x: entier | reel) -> entier | reel", "Valeur absolue."),
        "racine" => ("racine(x: reel) -> reel", "Racine carrée (erreur si négatif)."),
        "puissance" => ("puissance(base: reel, exposant: reel) -> reel", "`base` élevé à la puissance `exposant` (entier si les deux sont entiers)."),
        "arrondir" => ("arrondir(x: reel, decimales: entier = 0) -> entier | reel", "Arrondit (entier sans décimales, réel sinon)."),
        "plancher" => ("plancher(x: reel) -> entier", "Plus grand entier ≤ x."),
        "plafond" => ("plafond(x: reel) -> entier", "Plus petit entier ≥ x."),
        "division_entiere" => ("division_entiere(a: entier, b: entier) -> entier", "Quotient entier (7, 2 → 3). `/` donne toujours un réel."),
        "aleatoire" => ("aleatoire() -> reel | aleatoire(max) | aleatoire(min, max) -> entier", "Réel dans [0, 1[ sans argument ; entier entre les bornes incluses sinon."),
        "horloge" => ("horloge() -> reel", "Secondes écoulées (haute précision) : pour chronométrer."),
        "attendre" => ("attendre(secondes: reel) -> rien", "Met le programme en pause."),
        "maintenant" => ("maintenant() -> reel", "Horodatage actuel (secondes depuis le 1er janvier 1970)."),
        "date" => ("date(horodatage: reel = maintenant()) -> dico<texte, entier>", "Dico avec annee, mois, jour, heure, minute, seconde, jour_semaine (1 = lundi)."),
        "formater_date" => ("formater_date(format: texte = \"JJ/MM/AAAA hh:mm:ss\", horodatage: reel = maintenant()) -> texte", "Date formatée : AAAA, AA, MM, JJ, hh, mm, ss."),
        "creer_date" => ("creer_date(annee, mois, jour, heure = 0, minute = 0, seconde = 0) -> reel", "Horodatage d'une date donnée."),
        "lire_fichier" => ("lire_fichier(chemin: texte) -> texte", "Contenu complet d'un fichier texte (UTF-8). Erreur attrapable si introuvable."),
        "lire_lignes" => ("lire_lignes(chemin: texte) -> liste<texte>", "Lignes d'un fichier texte."),
        "ecrire_fichier" => ("ecrire_fichier(chemin: texte, contenu: texte) -> rien", "Écrit le texte dans le fichier (écrase l'existant)."),
        "ajouter_fichier" => ("ajouter_fichier(chemin: texte, contenu: texte) -> rien", "Ajoute le texte à la fin du fichier."),
        "supprimer_fichier" => ("supprimer_fichier(chemin: texte) -> rien", "Supprime un fichier."),
        "fichier_existe" => ("fichier_existe(chemin: texte) -> booleen", "Vrai si le fichier existe."),
        "dossier_existe" => ("dossier_existe(chemin: texte) -> booleen", "Vrai si le dossier existe."),
        "creer_dossier" => ("creer_dossier(chemin: texte) -> rien", "Crée le dossier (et ses parents) s'il n'existe pas."),
        "lister_dossier" => ("lister_dossier(chemin: texte = \".\") -> liste<texte>", "Noms des fichiers et dossiers contenus, triés."),
        "joindre_chemin" => ("joindre_chemin(...morceaux: texte) -> texte", "Assemble des morceaux de chemin avec le bon séparateur."),
        "dossier_courant" => ("dossier_courant() -> texte", "Dossier de travail actuel."),
        "vers_json" => ("vers_json(valeur, joli: booleen = faux) -> texte", "Convertit listes, dicos, objets (leurs champs), nombres, textes, booléens en JSON."),
        "depuis_json" => ("depuis_json(t: texte) -> quelconque", "Analyse un texte JSON (dicos, listes…). Erreur attrapable si invalide."),
        "arguments" => ("arguments() -> liste<texte>", "Arguments passés après le fichier : `nck prog.nck a b` → [\"a\", \"b\"]."),
        "variable_env" => ("variable_env(nom: texte, defaut: texte = \"\") -> texte", "Valeur d'une variable d'environnement."),
        "quitter" => ("quitter(code: entier = 0) -> rien", "Arrête le programme avec le code de sortie donné."),
        "verifier" => ("verifier(condition: booleen, message: texte = \"assertion échouée\") -> rien", "Lève une erreur (attrapable) si la condition est fausse."),
        // Natives ajoutées après le portage : consultées en dernier.
        _ => return natifs_doc_ajouts(nom),
    };
    Some(entree)
}

/// `MOTS_CLES_DOC` : `mot-clé -> description`.
pub fn mots_cles_doc(nom: &str) -> Option<&'static str> {
    Some(match nom {
        "variable" => "Déclare une variable : `variable nom: type = valeur` (le type peut être déduit).",
        "constante" => "Déclare une constante non modifiable : `constante PI = 3.14`.",
        "fonction" => "Déclare une fonction : `fonction nom(param: type) -> type_retour:` … `fin`.",
        "retourner" => "Quitte la fonction en renvoyant une valeur (ou rien).",
        "si" => "Condition : `si (cond): …` puis `sinon si` / `sinon`, terminé par `fin`.",
        "sinon" => "Branche exécutée si la condition du `si` (ou les `cas` du `selon`) ne correspond pas.",
        "selon" => "Choix multiple : `selon (valeur): cas 1: … cas 2, 3: … sinon: … fin`.",
        "cas" => "Une branche d'un `selon` ; plusieurs valeurs séparées par des virgules.",
        "tantque" => "Boucle tant que la condition est vraie : `tantque (cond): … fin`.",
        "pour" => "Boucle sur une liste, un texte, un dico ou un intervalle : `pour x dans liste:` / `pour i, x dans liste:`.",
        "dans" => "Sépare la variable et la collection dans une boucle `pour`.",
        "fin" => "Termine un bloc (`si`, `tantque`, `pour`, `fonction`, `classe`, `essayer`, `selon`).",
        "arreter" => "Sort immédiatement de la boucle en cours.",
        "continuer" => "Passe directement à l'itération suivante de la boucle.",
        "classe" => "Déclare une classe : champs typés (`nom: texte = defaut`) et méthodes (`fonction …`).",
        "herite" => "Héritage : `classe Enfant herite Parent:`.",
        "soi" => "L'objet courant dans une méthode (`soi.champ`).",
        "enumeration" => "Ensemble fermé de valeurs nommées : `enumeration Couleur: ROUGE, VERT fin` puis `Couleur.ROUGE`.",
        "alors" => "Expression conditionnelle : `si condition alors valeur sinon autre`.",
        "parent" => "Dans une méthode, accès à la classe parente : `parent.methode()`.",
        "statique" => "Méthode de classe, appelée sans objet : `statique fonction creer()` puis `Classe.creer()`.",
        "abstraite" => "Méthode sans corps que les classes enfants doivent implémenter ; la classe ne peut pas être instanciée.",
        "essayer" => "Bloc protégé : `essayer: … attraper e: … enfin: … fin`.",
        "attraper" => "Attrape une erreur : `attraper e:` ou `attraper TypeErreur e:`.",
        "enfin" => "Bloc toujours exécuté à la fin d'un `essayer`.",
        "lever" => "Lève une erreur : `lever \"message\"` ou `lever MonErreur(...)`.",
        "importer" => "Importe un module : `importer \"fichier.nck\"` (accès via `fichier.nom`) ou `… comme alias`.",
        "depuis" => "Importe des noms précis : `depuis \"fichier.nck\" importer a, b`.",
        "comme" => "Donne un alias à un module importé.",
        "et" => "ET logique (évaluation paresseuse).",
        "ou" => "OU logique (évaluation paresseuse).",
        "non" => "Négation logique.",
        "vrai" => "Booléen vrai.",
        "faux" => "Booléen faux.",
        "nul" => "Absence de valeur.",
        _ => return None,
    })
}

/// `TYPES_DOC` : `type -> description`.
pub fn types_doc(nom: &str) -> Option<&'static str> {
    Some(match nom {
        "entier" => "Nombre entier (taille illimitée).",
        "reel" => "Nombre à virgule flottante.",
        "texte" => "Chaîne de caractères (UTF-8).",
        "booleen" => "`vrai` ou `faux`.",
        "liste" => "Liste d'éléments : `liste<entier>`.",
        "dico" => "Dictionnaire clé → valeur : `dico<texte, entier>`.",
        "fonction" => "Type fonction : `fonction<param1, param2, retour>`. Fonction anonyme : `fonction(x): x * 2`.",
        "optionnel" => "`T?` : une valeur de type T ou `nul`. À tester avec `si x != nul` ou à remplacer avec `x ?? repli`.",
        "quelconque" => "N'importe quelle valeur (vérifiée à l'exécution).",
        "rien" => "Type de retour d'une fonction sans valeur.",
        "Erreur" => "Classe de base des erreurs (champ `message: texte`).",
        _ => return None,
    })
}

/// `METHODES_PAR_TYPE` : les méthodes utilisables sur une valeur de base.
pub fn methodes_par_type(type_: &str) -> Option<&'static [&'static str]> {
    Some(match type_ {
        "liste" => &["longueur", "ajouter", "inserer", "retirer", "contient", "position", "appliquer", "filtrer", "reduire", "chaque", "trouver", "tous", "au_moins_un", "trier", "inverser", "copier", "tranche", "somme", "minimum", "maximum", "joindre", "texte", "vers_json"],
        "texte" => &["longueur", "contient", "position", "tranche", "majuscule", "minuscule", "nettoyer", "remplacer", "decouper", "commence_par", "termine_par", "code", "formater", "est_nombre", "est_entier", "remplir_gauche", "remplir_droite", "entier", "reel", "booleen", "depuis_json", "lire_fichier", "lire_lignes", "ecrire_fichier", "fichier_existe", "dossier_existe"],
        "dico" => &["longueur", "contient", "cles", "valeurs", "obtenir", "fusionner", "copier", "vers_json"],
        "entier" => &["texte", "reel", "absolu", "puissance", "caractere", "division_entiere", "date", "formater_date"],
        "reel" => &["texte", "entier", "absolu", "racine", "puissance", "arrondir", "plancher", "plafond", "date", "formater_date"],
        "booleen" => &["texte", "entier"],
        _ => return None,
    })
}

/// `METHODES_PAR_TYPE` en entier, pour les tests et la doc.
pub fn types_avec_methodes() -> &'static [&'static str] {
    &["liste", "texte", "dico", "entier", "reel", "booleen"]
}

// ======================================= confrontation au module de référence

#[cfg(test)]
mod tests_documentation {
    use super::*;
    use crate::paquets::{analyser, Json};

    /// La référence vient de `nck/documentation.py` (corpus écrit par
    /// ``outils/parity_doc.py` (supprimé en P8)`). Chaque texte est comparé **caractère par
    /// caractère** : l'éditeur les affiche tels quels.
    fn reference() -> Json {
        let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("ors")
            .join("doc")
            .join("reference.json");
        let brut = std::fs::read_to_string(&chemin).unwrap_or_else(|e| {
            panic!(
                "corpus doc absent ({} : {e}) : or figé manquant : relancer `python3 outils/figer_ors.py`",
                chemin.display()
            )
        });
        analyser(&brut).expect("référence JSON valide")
    }

    #[test]
    fn natifs_identiques_au_python() {
        let reference = reference();
        let natifs = reference.obtenir("natifs").expect("natifs");
        let paires = natifs.objet().expect("objet");
        assert_eq!(paires.len(), 80, "80 natives documentées");
        for (nom, valeur) in paires {
            // La valeur est la liste `[signature, description]`.
            let Json::Liste(attendu) = valeur else {
                panic!("{nom} : une paire attendue");
            };
            let texte = |valeur: &Json| match valeur {
                Json::Texte(t) => t.clone(),
                autre => panic!("{nom} : un texte attendu, obtenu {autre:?}"),
            };
            let sig_attendue = texte(&attendu[0]);
            let desc_attendue = texte(&attendu[1]);
            let (sig_rust, desc_rust) = natifs_doc(nom)
                .unwrap_or_else(|| panic!("native {nom} absente de documentation.rs"));
            assert_eq!(sig_rust, sig_attendue, "signature de {nom}");
            assert_eq!(desc_rust, desc_attendue, "description de {nom}");
        }
    }

    #[test]
    fn mots_cles_types_et_methodes_identiques() {
        let reference = reference();
        // `Json::Texte` d'un objet : on parcourt les paires.
        let comparer_textes = |cle: &str, f: &dyn Fn(&str) -> Option<&'static str>| {
            let objet = reference.obtenir(cle).expect("table");
            let mut vus = 0;
            for (nom, valeur) in objet.objet().expect("objet") {
                let attendu = match valeur {
                    Json::Texte(t) => t.clone(),
                    _ => panic!("{cle}.{nom} n'est pas un texte"),
                };
                let obtenu = f(nom).unwrap_or_else(|| panic!("{cle} : {nom} absent"));
                assert_eq!(obtenu, attendu, "{cle}.{nom}");
                vus += 1;
            }
            vus
        };
        assert_eq!(comparer_textes("mots_cles", &mots_cles_doc), 35);
        assert_eq!(comparer_textes("types", &types_doc), 11);

        let methodes = reference.obtenir("methodes").expect("methodes");
        let mut types = 0;
        for (type_, valeur) in methodes.objet().expect("objet") {
            let attendues: Vec<String> = match valeur {
                Json::Liste(elements) => elements
                    .iter()
                    .map(|e| match e {
                        Json::Texte(t) => t.clone(),
                        autre => panic!("methodes.{type_} : {autre:?}"),
                    })
                    .collect(),
                _ => panic!("methodes.{type_} n'est pas une liste"),
            };
            let obtenues = methodes_par_type(type_)
                .unwrap_or_else(|| panic!("type {type_} absent de documentation.rs"));
            assert_eq!(
                obtenues.iter().map(|m| m.to_string()).collect::<Vec<_>>(),
                attendues,
                "méthodes de {type_}"
            );
            types += 1;
        }
        assert_eq!(types, 6, "six types ont des méthodes");
        // L'inventaire des types est cohérent avec les entrées.
        for nom in types_avec_methodes() {
            assert!(methodes_par_type(nom).is_some(), "{nom}");
        }
    }
}
