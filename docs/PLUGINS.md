# Plugins de la Boutique

Décision de Damien du 05/12/2026 : la Boutique accepte des **plugins**
qui peuvent ajouter une page au menu, une appli à l'Accueil et changer
l'apparence, toujours après un avertissement à l'utilisateur. Cela
remplace la règle du 04/12 « rien ne s'exécute dans Veldra » : un plugin
s'exécute, mais **isolé**. Les fonds d'écran et la vitrine Logiciels ne
changent pas (voir BOUTIQUE.md).

Le guide pour les créateurs (tout le format, l'API, l'exemple) est le
texte de `app/ui/js/plugins/guide-fr.js` (et `guide-en.js`), affiché par
le bouton « Comment créer mon plugin » à côté de « Publier » et
téléchargeable en .txt. Ce document-ci est le contrat interne.

## Format

Une archive .zip (8 Mo au plus) avec `manifest.json` à la racine (ou dans
un unique dossier de premier niveau) et au moins une page HTML.

- Lecteur maison `crates/veldra-core/src/boutique/zip.rs` : stocké ou
  deflate (miniz_oxide), pas de zip64 ni de chiffrement, 300 fichiers,
  10 Mo par fichier et 24 Mo en tout une fois décompressés (vérifié avant
  de décompresser), CRC-32 vérifié, chemins `[A-Za-z0-9._-]` et `/`
  seulement. `__MACOSX/`, `.DS_Store`, `Thumbs.db`, `desktop.ini` ignorés.
- Manifeste `crates/veldra-core/src/boutique/plugin.rs` (`deny_unknown_fields`) :
  `format` (1), `name`, `version`, `description`, `entry`, `permissions`,
  `menu { title, section, page }`, `home { title, width, height, page }`,
  `theme { variable: valeur }`.
- Permissions : `menu`, `home`, `theme`, `notify`, `storage`,
  `catalogue`, `downloads`, `internet`.
- Types de fichiers admis : liste `FILE_TYPES` (rien d'exécutable par le
  système : pas d'exe, wasm, sh…).

## Article

`Form::Plugin` (serde `"plugin"`), `mime` = `application/zip`. L'article
signé porte en plus `software_version` (= `version` du manifeste) et
`permissions` (= celles du manifeste) : l'avertissement s'affiche avant de
télécharger quoi que ce soit, et l'archive reçue doit correspondre
(`ItemBody::matches_plugin`). Un pair d'une ancienne version ignore ces
articles (forme inconnue).

## Service

- Publication : `POST /v1/boutique/publier` avec `form: "plugin"`,
  `package_b64` (l'archive), `preview_b64`. Version et permissions sont
  lues dans le manifeste.
- Installation, diffusion de pair à pair, masquage : comme les fonds.
- **Mise à jour automatique seulement si la nouvelle version ne demande
  pas de permission en plus** (`Installed.permissions` garde celles
  acceptées) ; sinon l'article reste en `maj` jusqu'à l'accord.
- `GET /v1/boutique/plugins` : plugins installés (et l'essai) avec leur
  manifeste.
- `GET /v1/boutique/<id>/plugin/<chemin>` : un fichier de l'archive
  (route brute, type d'après l'extension).
- Essai sans publier : `POST /v1/boutique/plugins/essai { package_b64 }`
  (fichier `data_dir/boutique/essai.zip`, identifiant réservé
  `000…0`), `DELETE /v1/boutique/plugins/essai`.

## Application Tauri (`app/src-tauri/src/plugins.rs`)

- Schéma `plugin://localhost/<id>/<chemin>` (`http://plugin.localhost/…`
  sous Windows). Chaque page HTML reçoit une CSP : scripts, styles,
  images, polices du schéma seulement (styles en ligne permis), aucune
  connexion (`connect-src 'none'`, ou `https:` avec `internet`), pas de
  cadre, de worker, de formulaire, de `base`.
- La CSP de la fenêtre principale autorise ce schéma en `frame-src`.
- Les commandes Tauri restent réservées à la fenêtre principale
  (capabilities/default.json) ; l'iframe a une origine opaque.
- Commandes : `plugins_list`, `plugin_test_load(package_b64)`,
  `plugin_test_remove`, `save_text_file(name, text)` (guide .txt).

## Interface

- `js/plugins/host.js` : iframe `sandbox="allow-scripts"` (sans
  `allow-same-origin`), pont `postMessage` ; chaque méthode vérifie sa
  permission ; 40 appels par seconde au plus. `downloads.add` demande
  l'accord de l'utilisateur à chaque fois.
- `js/plugins/mount.js` : page du menu (`#plugin-<id>`, iframe créée à la
  première ouverture), appli de l'Accueil (`plugin-<id>` dans `APPS`),
  thème. Relu sur `plugins:reload`, émet `plugins:changed`.
- `js/plugins/theme.js` : 12 variables CSS, valeurs vérifiées comme dans
  le cœur ; tout s'en va à la désinstallation.
- `js/desktop/boutique-plugins.js` : onglet Plugins, accord obligatoire
  (case à cocher, permissions expliquées, avertissement de Damien) avant
  installation et avant une mise à jour.
- `js/desktop/plugin-guide.js` : « Comment créer mon plugin ».

## Ce qu'un plugin n'a jamais

Clés (partage, messagerie, créateur), mots de passe, trousseau, clés
d'API, fichiers du PC, commandes Tauri, DOM ou `localStorage` de Veldra,
autres plugins.
