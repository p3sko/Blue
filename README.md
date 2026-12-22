<p align="center"><img src="docs/img/hero.webp" width="100%" alt="Blue, le compagnon League of Legends qui t'aide avant, pendant et après chaque partie"></p>

<p align="center">
  <img src="https://img.shields.io/github/v/release/p3sko/Blue?style=for-the-badge&label=version&labelColor=0d1526&color=3f7bff" alt="Dernière version">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-16b7d9?style=for-the-badge&labelColor=0d1526" alt="Windows 10 et 11">
  <img src="https://img.shields.io/badge/prix-gratuit-12c79a?style=for-the-badge&labelColor=0d1526" alt="Gratuit">
  <img src="https://img.shields.io/badge/pub-aucune-8a4bff?style=for-the-badge&labelColor=0d1526" alt="Aucune publicité">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-ff9d3c?style=for-the-badge&labelColor=0d1526" alt="Licence MIT"></a>
</p>

<p align="center"><a href="https://github.com/p3sko/Blue/releases/latest/download/Blue-Setup.exe"><img src="docs/img/telecharger.svg" width="360" alt="Télécharger Blue pour Windows"></a></p>

<p align="center"><a href="#in-english">In English</a> · <a href="#installer-blue">Installer</a> · <a href="#questions-fréquentes">Questions fréquentes</a></p>

## C'est quoi, Blue ?

**Blue est une petite application Windows qui t'accompagne quand tu joues à League of Legends.** Tu la laisses ouverte : elle voit quand une partie commence et t'affiche la bonne information au bon moment, sans que tu aies à chercher sur un site.

| | Moment | Ce que Blue fait pour toi |
|:-:|---|---|
| 🔵 | **Avant la partie** | Il trouve les runes, les sorts et les objets de ton champion, et les met dans ton client. |
| 🟣 | **Pendant la partie** | Il te dit quoi acheter, quelle compétence monter et quand arrive le prochain objectif. |
| 🟢 | **Après la partie** | Il note ta partie et te dit quoi travailler. |

Pas de compte à créer, pas de pub, environ 2 Mo à télécharger.

## La vidéo

https://github.com/user-attachments/assets/34ca2783-40d4-49be-80ff-2ea1b5096c8b

## 🔵 Avant la partie

<p align="center"><img src="docs/img/avant.webp" width="100%" alt="Écran de sélection des champions : runes, sorts, build, counters, bans et analyse des compositions"></p>

- **Tout est importé** : runes, sorts et objets (onglet Recommandés de la boutique). Un clic pour annuler.
- **Adapté à toi** : ton champion, ton rôle et ton rang, avec les stats d'OP.GG et de Lolalytics côte à côte.
- **Bien choisir** : ton adversaire de voie, les bons choix, les counters, les bans conseillés et ton bilan contre lui.
- **Les deux équipes** : type de dégâts, première ligne, qui engage, et le rang de tes alliés.

## 🟣 Pendant la partie

<p align="center"><img src="docs/img/partie.webp" width="100%" alt="Affichages en partie : rangs des dix joueurs avec Tab, ordre des compétences et combos, notifications d'objectifs et d'objets"></p>

- **Compétences et combos** : l'ordre niveau par niveau et trois combos de ton champion, au bord de l'écran.
- **Quoi acheter** : selon ton or, l'équipe d'en face et ce que tu as déjà. Tu changes de plan ? Blue suit.
- **Objectifs** : Drake, Larves, Héraut et Nashor annoncés une minute avant, puis l'heure du suivant.
- **Avec Tab** : rang, LP et taux de victoire des 10 joueurs, et s'ils ont l'habitude de leur champion.
- **Discret** : tout se désactive séparément, la voix est coupée par défaut et **Ctrl+Alt+B** coupe tout.

> [!IMPORTANT]
> Mets League en **plein écran fenêtré** (« sans bordure ») dans les paramètres vidéo du jeu. En plein écran exclusif, les affichages de Blue ne peuvent pas passer devant.

## 🟢 Après la partie

<p align="center"><img src="docs/img/apres.webp" width="100%" alt="Bilan de la partie noté sur 100 et profil avec la courbe de LP"></p>

- **Ton bilan** : une note sur 100, ton point fort, deux axes de progrès et ton face-à-face de voie.
- **Ton profil** : courbe de LP, stats par file et rôles joués, comparés aux repères de ton rang.
- **Ton historique** : chaque partie en détail, avec l'or des deux équipes minute par minute.
- **Tes potes** : leur rang, vos parties ensemble et le classement de la semaine.

## 🟠 Et à tout moment

<p align="center"><img src="docs/img/reste.webp" width="100%" alt="Liste des champions, tier list et fiches des objets"></p>

- **Champions, objets et tier list** par rôle et par rang, ARAM compris, avec les augments d'Arena.
- **Notes du patch**, les champions que tu joues en premier.
- **Recherche** : tape un nom n'importe où dans Blue.
- **Quiz** pour réviser le jeu.

## Installer Blue

1. [**Télécharge Blue-Setup.exe**](https://github.com/p3sko/Blue/releases/latest/download/Blue-Setup.exe) et ouvre-le.
2. Si Windows affiche « Windows a protégé votre ordinateur », clique **Informations complémentaires**, puis **Exécuter quand même**. Ce message apparaît parce que l'installeur n'est pas encore signé.
3. Clique **Installer**, puis **Lancer Blue**.

Blue vit près de l'horloge : clique sur le husky, ou fais **Ctrl+Alt+M**. Pas besoin de droits administrateur. Il se lance avec Windows, tu peux décocher l'option.

- **Mettre à jour** : Blue te prévient. Réglages → **Télécharger la mise à jour**, puis ouvre le fichier. Tes réglages sont gardés.
- **Désinstaller** : Paramètres Windows → Applications → Blue → Désinstaller.

## Questions fréquentes

<details><summary><b>Blue respecte-t-il les règles de Riot ?</b></summary><br>

Blue lit uniquement les API du client et de la partie. Il ne lit jamais la mémoire du jeu, ne capture pas l'écran, ne montre aucune information cachée (comme les temps de recharge ennemis) et ne lève pas l'anonymat de la sélection classée. Les conseils sont des options, jamais des ordres.
</details>

<details><summary><b>Est-ce que ça ralentit mon PC ?</b></summary><br>

Blue est un seul fichier d'environ 2 Mo. Il prend autour de 40 Mo de mémoire fenêtre ouverte et presque rien du processeur au repos.
</details>

<details><summary><b>Mes données partent quelque part ?</b></summary><br>

Non, Blue n'envoie aucune donnée personnelle. Il télécharge des données publiques (Riot Data Dragon, CommunityDragon, OP.GG, Lolalytics) et vérifie les nouvelles versions sur GitHub.
</details>

<details><summary><b>Je ne vois rien pendant la partie</b></summary><br>

Mets League en **plein écran fenêtré**, puis vérifie dans les Réglages de Blue que les bulles sont activées et que Blue n'est pas muet (**Ctrl+Alt+B**).
</details>

<details><summary><b>Blue est-il accessible ?</b></summary><br>

Thème clair, sombre ou comme Windows, textes contrastés (au moins 4,5:1), taille du texte normale ou grande. Tout se fait au clavier : **Tab** pour se déplacer, **Entrée** pour ouvrir, **Page préc./suiv.** pour défiler, **Échap** pour effacer la recherche.
</details>

Un bug, une idée ? [Donne ton avis ici](https://github.com/p3sko/Blue/issues/new/choose).

## In English

**Blue is a small, free Windows companion for League of Legends.** It imports your runes, spells and items in champion select, tells you what to buy, which skill to level and when objectives are coming during the game, then reviews your game and shows what to work on. No ads, no account.

[Download Blue-Setup.exe](https://github.com/p3sko/Blue/releases/latest/download/Blue-Setup.exe), open it, click **Install**, then **Launch Blue**. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. Blue speaks English when Windows is not in French (Settings > Language to switch). Play in **borderless** mode to see it over the game.

---

<details><summary><b>Pour les développeurs</b></summary><br>

Rust (Win32 natif, dessin CPU, pas de framework d'interface).

```powershell
cargo build --release
cargo test --release
```

`target\release\blue.exe --portable` lance Blue sans l'installer ; `--dump <dossier>` enregistre chaque écran en image. Publier une version : pousser un tag `vX.Y.Z` (la version de `Cargo.toml`), puis attacher à la release le `Blue-Setup.exe` construit par GitHub Actions. Les images de cette page viennent de `video/readme.html`, avec des joueurs fictifs.

Recherches : [API Riot](docs/research-riot.md), [sites et sources de builds](docs/research-sites.md), [fonctions de Blitz](docs/research-blitz.md).
</details>

<details><summary><b>Politique de signature du code</b></summary><br>

- À partir de la 1.2.1, les versions publiées sont construites par GitHub Actions à partir de ce dépôt (`.github/workflows/build.yml`). La signature est en préparation : [docs/signing.md](docs/signing.md).
- Auteur, relecteur et approbateur des versions : [p3sko](https://github.com/p3sko).
- Confidentialité : Blue n'envoie aucune donnée personnelle. Il lit les API locales du client League, télécharge des données publiques (Riot Data Dragon, CommunityDragon, OP.GG, Lolalytics) et vérifie les nouvelles versions sur GitHub.
</details>

**Licence** : MIT, voir [LICENSE](LICENSE).

<sub>Blue n'est pas approuvé par Riot Games et ne reflète pas les opinions de Riot Games ni de quiconque officiellement impliqué dans la production ou la gestion des propriétés de Riot Games. Riot Games et toutes les propriétés associées sont des marques commerciales ou des marques déposées de Riot Games, Inc. Statistiques : OP.GG et Lolalytics. Images et données de jeu : Riot Data Dragon.</sub>
