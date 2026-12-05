# Boutique, Réglages et Personnaliser du bureau

Ce document fixe le contrat entre le cœur, le service, l'application Tauri
et l'interface. Il fait foi pour les chantiers menés en parallèle.

## Principe

La Boutique est une application du bureau (Accueil) qui contient des fonds
d'écran, des **plugins** (ajout du 05/12/2026, isolés : voir PLUGINS.md)
et la vitrine Logiciels. Chacun peut y publier des
fonds fixes ou animés. Une publication est un **article** signé par la clé
de partage de son auteur (comme les fiches), qui circule de Veldra en
Veldra par le serveur public des pairs (comme les propositions de sources).
Le contenu, le **paquet**, est téléchargé à la demande chez les pairs qui
l'ont, vérifié par son SHA-256. Rien ne s'installe sans un clic.

Formes d'un fond (`form`) :

| form    | Contenu du paquet                                  | Taille max |
|---------|----------------------------------------------------|------------|
| `image` | une image PNG, JPEG ou WebP                        | 25 Mo      |
| `gif`   | un GIF animé                                       | 25 Mo      |
| `video` | une vidéo WebM ou MP4 en boucle, muette            | 25 Mo      |
| `scene` | une scène animée intégrée (`essaim`, `pieces`, `dht`, `flux`) avec ses couleurs et sa vitesse | 4 Ko |

Pas de SVG ni de HTML : un fond n'exécute jamais rien.

## Cœur : `crates/veldra-core/src/boutique.rs`

```rust
pub enum Form { Image, Gif, Video, Scene }       // serde : "image" | "gif" | "video" | "scene"
pub struct ItemBody {
    pub id: String,             // 32 hex, tiré au hasard à la 1re publication, gardé ensuite
    pub form: Form,
    pub name: String,           // 1..=60 caractères
    pub description: String,    // ≤ 500 octets
    pub tags: Vec<String>,      // ≤ 5, chacun ≤ 24 caractères
    pub version: u32,           // ≥ 1, croît à chaque publication
    pub package_sha256: String, // 64 hex
    pub package_size: u64,
    pub mime: String,           // image/png, image/jpeg, image/webp, image/gif, video/webm, video/mp4, application/json (scène)
    pub preview_hex: String,    // vignette JPEG ou WebP ≤ 120 Ko, 16/9
    pub publisher: String,      // clé publique hex
    pub publisher_name: String,
    pub published_at: u64,
}
pub struct Item { #[serde(flatten)] pub body: ItemBody, pub signature: String }
```

`ItemBody::sign(&Identity)`, `Item::verify()` : signature, champs, taille
selon la forme, et cohérence `form`/`mime`.

**Paquet** : les octets du fichier tels quels. `check_package(form, mime,
bytes)` vérifie la signature binaire du format (magic bytes PNG, JPEG,
WebP, GIF, WebM/Matroska, MP4 `ftyp`) ; pour `scene`, un JSON
`{ "scene": "essaim", "colors": ["#rrggbb" ×5], "speed": 0.25..=3.0 }`.

## Service

Données dans `data_dir/boutique/` :
- `articles.json` : dernière version connue de chaque article ;
- `paquets/<sha256>` ;
- `installes.json` : `{ id: { version, auto } }` (auto = mises à jour
  automatiques, vrai par défaut) ;
- `masques.json`.

Limites : 30 articles par auteur, 2000 en tout. Un `id` appartient à la
première clé qui l'a publié ; une version n'est acceptée que si elle vient
du même auteur et qu'elle est plus grande (ou de même numéro et plus
récente).

**Serveur public des pairs** (même serveur que `/v1/fiches`) :
- `GET /v1/boutique` : tous les articles connus et valides (on relaie ceux
  des autres pour qu'ils se répandent) ;
- `GET /v1/boutique/paquet/<sha256>` : le paquet s'il est là.

Les articles sont relevés chez les pairs dans la même boucle que les
propositions de sources. Une nouvelle version d'un article installé en mode
`auto` est téléchargée toute seule.

**API locale** (réservée à l'application ; aucune de ces routes n'est
interrogée en boucle par l'interface) :

| Route | Rôle |
|---|---|
| `GET /v1/boutique?forme=image\|gif\|video\|scene&q=texte` | liste sans vignettes (forme et q facultatifs) : champs de l'article sauf `preview_hex` + `etat` (`absent`, `telechargement`, `installe`, `maj`, `erreur`), `installed_version`, `auto`, `mine`, `hidden` |
| `GET /v1/boutique/<id>/apercu` | `{ "preview_hex": … }` |
| `POST /v1/boutique/<id>/installer` | lance le téléchargement en arrière-plan, répond aussitôt |
| `POST /v1/boutique/<id>/auto` `{ "auto": bool }` | mises à jour auto de ce fond |
| `DELETE /v1/boutique/<id>` | désinstalle (le paquet reste s'il est à moi) |
| `POST /v1/boutique/<id>/masquer` `{ "hidden": bool }` | masque ou réaffiche chez moi |
| `GET /v1/boutique/<id>/fichier` | octets du fond installé ou à moi, avec son `Content-Type` |
| `POST /v1/boutique/publier` | `{ id?, form, name, description, tags, mime, preview_b64, package_b64 }` → article signé (nouvelle version si `id` est à moi) |
| `GET /v1/boutique/installes` | fonds installés (pour Personnaliser et le bureau) |

## Application Tauri

- Commandes proxy : `boutique_list(form, q)`, `boutique_preview(id)`,
  `boutique_install(id)`, `boutique_auto(id, auto)`,
  `boutique_uninstall(id)`, `boutique_hide(id, hidden)`,
  `boutique_publish(payload)`, `boutique_installed()`.
- Schéma d'adresse `boutique` : `boutique://localhost/<id>`
  (`http://boutique.localhost/<id>` sous Windows) sert le fichier via
  `GET /v1/boutique/<id>/fichier`, avec son `Content-Type`,
  `X-Content-Type-Options: nosniff` et `Content-Security-Policy:
  default-src 'none'`. Seuls les types image/vidéo listés plus haut sont
  servis.
- La CSP de la fenêtre principale autorise ce schéma en `img-src` et
  `media-src`, rien d'autre.

## Interface

- `js/desktop/boutique*.js` : l'application Boutique (filtres Tous, Images,
  Animés ; recherche ; onglet Mes créations), la fiche d'un fond (aperçu
  grand, auteur, taille, Installer / Appliquer / Désinstaller, Masquer), et
  la publication (importer une image, un GIF ou une vidéo, ou composer une
  scène animée avec ses couleurs et sa vitesse ; vignette générée par un
  canvas).
- Les fonds installés apparaissent dans Personnaliser ; valeur de
  préférence `wallpaper: "boutique:<id>"`. Le bureau affiche une image ou un
  GIF en fond CSS, une vidéo en `<video muted loop autoplay playsinline>`,
  une scène via `createLiveWallpaper` avec la palette du paquet.
- **Réglages** (nouvelle appli du bureau) : le fonctionnement du bureau
  (grille et alignement des icônes, clic simple ou double, position et
  comportement de la barre, applis ouvertes au démarrage, mises à jour
  auto des fonds de la Boutique, réinitialiser le bureau).
- **Personnaliser** : l'apparence seulement (fonds, couleurs d'accent,
  transparence et effet verre, taille et style des icônes, horloge).

## Onglet « Logiciels » (ajout du 04/12/2026)

Deuxième onglet de la Boutique, à côté des fonds d'écran. On y entre
seulement après avoir accepté un avertissement (une fois, gardé dans les
préférences) : « Attention, vous êtes responsable de ce que vous
téléchargez. Le créateur ne sera pas responsable du contenu qui est
là-dedans. »

Une publication de logiciel est une **vitrine** : rien de ce qu'elle
contient ne s'exécute jamais dans Veldra Mesh.

- Nouvelle forme `logiciel` dans `Form` (serde `"logiciel"`). Champs en
  plus dans `ItemBody`, facultatifs pour les fonds (`#[serde(default,
  skip_serializing_if = …)]`) :
  - `magnet: Option<String>` (obligatoire pour `logiciel`, même règle que
    les fiches) ;
  - `platforms: Vec<String>` (`windows`, `linux`, `macos`, `android`,
    `autre`) ;
  - `software_version: String` (≤ 32, texte libre, ex. « 1.2.0 ») ;
  - `content_sha256: Option<String>` (empreinte du fichier principal,
    affichée pour vérification) ;
  - `screenshots: Vec<String>` : SHA-256 de 0 à 4 captures, chacune un
    paquet image (PNG/JPEG/WebP ≤ 2 Mo, magic bytes vérifiés) servi comme
    les paquets de fonds.
  Pour `logiciel`, `package_sha256`/`package_size`/`mime` décrivent la
  première capture si elle existe, sinon `package_sha256` est vide et
  `package_size` vaut 0 (pas de paquet). `preview_hex` reste la vignette.
- La description est du **texte brut** (≤ 2000 octets pour `logiciel`),
  affichée avec `textContent` : ni HTML, ni Markdown, ni lien cliquable.
- Publier : `POST /v1/boutique/publier` avec `form: "logiciel"`,
  `path` (fichier ou dossier sur ce PC) au lieu de `package_b64`, et
  `screenshots_b64: [..]`. Le service fabrique le torrent comme pour un
  partage (réutiliser `shares`/`torrent_maker`), le partage, et signe
  l'article avec le magnet.
- Télécharger : `POST /v1/boutique/<id>/installer` sur un `logiciel`
  ajoute le magnet au moteur torrent intégré (comme un téléchargement du
  catalogue, sous-dossier « Boutique » du dossier de téléchargement si c'est
  simple). Veldra n'ouvre jamais le fichier, ne le rend jamais exécutable
  et ne le lance jamais ; l'interface n'a aucun bouton « Lancer ».
- `GET /v1/boutique/<id>/capture/<n>` : octets de la n-ième capture (si
  reçue), servis par le schéma `boutique://localhost/<id>/capture/<n>`.
- Les captures sont relevées chez les pairs à l'ouverture de la fiche
  (`POST /v1/boutique/<id>/captures` lance leur téléchargement).
- Masquer un auteur : `POST /v1/boutique/auteur/<cle>/masquer
  { "hidden": bool }`.
- Liste : `GET /v1/boutique?forme=logiciel&q=…` ; la liste sans `forme`
  renvoie seulement les fonds.
