<p align="center"><img src="assets/blue.png" width="96" alt="Logo de Blue"></p>

<h1 align="center">Blue</h1>
<p align="center">Compagnon League of Legends léger pour Windows : builds, objets à acheter, timers d'objectifs et conseils en partie.</p>

<p align="center"><a href="https://github.com/p3sko/Blue/releases/latest/download/Blue-Setup.exe"><b>Télécharger Blue pour Windows</b></a></p>

https://github.com/user-attachments/assets/3de93ae8-2d9a-40c0-83bd-f25efb2ccfa6

<p align="center"><a href="https://youtu.be/QwTHAh-6f_g">Aussi sur YouTube</a></p>

---

> **In English:** Blue speaks English when Windows is not in French (Settings > Language to switch). Download [Blue-Setup.exe](https://github.com/p3sko/Blue/releases/latest/download/Blue-Setup.exe), open it, click **Install**, then **Launch Blue**. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**.

## Installer

1. Clique sur **Télécharger Blue pour Windows** ci-dessus.
2. Ouvre **Blue-Setup.exe**.
3. Si Windows affiche « Windows a protégé votre ordinateur » : clique **Informations complémentaires**, puis **Exécuter quand même**. Ce message apparaît pour toutes les petites applis non signées.
4. Clique **Installer**, puis **Lancer Blue**.

Pas besoin de droits administrateur. Blue s'installe dans ton dossier utilisateur et se lance avec Windows (tu peux décocher l'option). Il vit près de l'horloge : clique sur l'icône du husky, ou **Ctrl+Alt+M**.

**Mettre à jour** : quand une version sort, Blue te prévient. Réglages → **Télécharger la mise à jour**, puis ouvre le fichier : il remplace l'ancienne version et garde tes réglages.

**Désinstaller** : Paramètres Windows → Applications → Blue → Désinstaller (ou Réglages de Blue → Désinstaller).

## Ce que fait Blue

**En sélection des champions**, tout sur un écran :
- runes, sorts, objets de départ, build et bottes pour ton champion, ton rôle et ton rang (stats Émeraude+ d'OP.GG, Lolalytics à côté) ;
- import automatique des runes, des objets (onglet Recommandés de la boutique) et des sorts, annulable en un clic ;
- ton adversaire de voie, les bons choix et les counters, ton propre bilan contre lui, les bans conseillés, l'analyse des deux compositions, tes alliés et leur rang.

**En partie**, des petites bulles discrètes au milieu à droite de l'écran :
- objectifs une minute avant (Drake, Larves, Héraut, Nashor, âme du dragon), puis l'heure du prochain dès qu'il tombe ;
- avec Tab, en haut de l'écran : rang et LP des 10 joueurs, leur taux de victoire, celui sur leur champion et s'ils ont l'habitude de le jouer ;
- **quoi acheter maintenant** avec ton or, adapté à l'équipe adverse et aux objets que tu as déjà pris, annoncé quand tu es mort ou quand l'objet devient finançable ;
- **toute la partie, au bord de l'écran** : l'ordre des compétences niveau par niveau et trois combos de ton champion (désactivable) ;
- pics de puissance, repères de farm et de vision ;
- la voix est désactivée par défaut et **Ctrl+Alt+B** coupe tout.

**Après la partie** : une note sur 100, ta participation aux kills, ton face-à-face avec l'adversaire de voie, ton point fort, deux axes de progrès, l'or des deux équipes minute par minute.

**Entre deux parties** : ton rang, ta journée, le point à travailler, tes stats contre les repères de ton rang, tes trois mains, tes dernières parties et le classement de tes potes.

**Le reste de l'appli** : profil (courbe de LP, stats par file,  rôles joués, séries, meilleures heures, comparaison avec tes potes), historique détaillé, tier list par rôle et par rang (ARAM compris), fiches des champions et des objets (avec les augments Arena), potes et vos parties ensemble, notes du patch, quiz.

Les bulles s'affichent si League tourne en **plein écran fenêtré** ; en plein écran exclusif, seule la voix passe.

## Accessibilité

- Thème **clair**, **sombre** ou **comme Windows** ; textes contrastés (au moins 4,5:1).
- **Taille du texte** normale ou grande (Réglages).
- Tout se fait au clavier : **Tab** / **Maj+Tab** pour se déplacer, **Entrée** pour ouvrir, **Page préc./suiv.** pour défiler, **Échap** pour effacer la recherche. Taper du texte n'importe où lance la recherche.
- La voix, les bulles et chaque type d'annonce se règlent séparément.

## Léger, et dans les règles de Riot

- Un seul exe d'environ 2 Mo, autour de 40 Mo de mémoire fenêtre ouverte, presque aucun processeur au repos. Pas de pub, pas de compte.
- Blue lit uniquement les API officielles du client et de la partie. Il ne lit jamais la mémoire du jeu, ne capture pas l'écran, n'affiche aucune information cachée (temps de recharge ennemis) et ne lève pas l'anonymat de la sélection classée.
- Les conseils sont des options, jamais des ordres.

## Pour les développeurs

Rust (Win32 natif, dessin CPU, pas de framework d'interface).

```powershell
cargo build --release
cargo test --release
```

`target\release\blue.exe --portable` lance Blue sans l'installer ; `--dump <dossier>` enregistre chaque écran en image. Publier une version : renommer l'exe en `Blue-Setup.exe` et l'attacher à une release GitHub taguée `vX.Y.Z` (la version de `Cargo.toml`).

Recherches : [API Riot](docs/research-riot.md), [sites et sources de builds](docs/research-sites.md), [fonctions de Blitz](docs/research-blitz.md).

## Politique de signature du code

- Les versions publiées sont construites par GitHub Actions à partir de ce dépôt (`.github/workflows/build.yml`), puis signées.
- Rôles : auteur, relecteur et approbateur des versions : [p3sko](https://github.com/p3sko).
- Confidentialité : Blue n'envoie aucune donnée personnelle. Il lit les API locales du client League, télécharge des données publiques (Riot Data Dragon, CommunityDragon, OP.GG, Lolalytics) et vérifie les nouvelles versions sur GitHub.

## Licence

MIT, voir [LICENSE](LICENSE).

## Mentions légales

Blue n'est pas approuvé par Riot Games et ne reflète pas les opinions de Riot Games ni de quiconque officiellement impliqué dans la production ou la gestion des propriétés de Riot Games. Riot Games et toutes les propriétés associées sont des marques commerciales ou des marques déposées de Riot Games, Inc.

Statistiques : OP.GG et Lolalytics. Images et données de jeu : Riot Data Dragon.
