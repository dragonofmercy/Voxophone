# Voxophone

[![Dernière version](https://badgen.net/github/release/dragonofmercy/voxophone/stable?icon=github)](https://github.com/dragonofmercy/voxophone/releases/latest)
[![Licence](https://badgen.net/github/license/dragonofmercy/voxophone)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Plateforme](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?logo=windows&logoColor=white)](https://www.microsoft.com/windows)

Un softphone SIP léger pour Windows 10 et 11, pensé pour un serveur Asterisk.

Voxophone tient dans une colonne étroite qu'on laisse dans un coin de l'écran. On choisit son compte, on tape un numéro, on appelle. Les postes des collègues s'affichent en dessous avec leur état, et un clic sur un poste qui sonne intercepte l'appel. Fermer la fenêtre ne coupe rien : Voxophone reste dans la zone de notification et continue de recevoir les appels.

## Fonctions

- Plusieurs comptes SIP enregistrés en même temps, dont un compte par défaut pour les appels sortants. Une pastille montre l'état de l'enregistrement (vert, orange, rouge, gris), avec la raison en clair en cas d'échec.
- Appels entrants et sortants, mise en attente, micro coupé, clavier DTMF.
- Transfert direct et transfert supervisé.
- Supervision de postes (BLF) : libre, en communication ou en train de sonner.
- Interception d'un appel qui sonne chez un collègue, d'un clic sur son poste.
- Signal discret quand un deuxième appel arrive pendant une communication.
- Notification Windows et fenêtre au premier plan à chaque appel entrant.
- Historique des appels récents, rappel d'un clic.
- Choix du micro et du haut-parleur.
- Lancement au démarrage de Windows (optionnel), directement dans la zone de notification.
- Mises à jour automatiques : quand une nouvelle version sort, un bandeau propose de l'installer à l'ouverture de la fenêtre. Rien ne s'installe sans votre clic, ni pendant un appel.

## Installation

Téléchargez l'installeur sur la [page des versions](https://github.com/dragonofmercy/voxophone/releases/latest) : `Voxophone_<version>_x64-setup.exe` ou le paquet `.msi` pour un déploiement géré. Il faut Windows 10 ou 11 et le runtime Microsoft Edge WebView2, déjà présent sur Windows 11 et sur un Windows 10 à jour.

## Premier compte

Au premier lancement, Voxophone n'a aucun compte. Cliquez sur **Ajouter un compte** et remplissez le formulaire :

- **Nom affiché** : facultatif, sinon le compte porte le numéro du poste.
- **Poste** : votre numéro interne.
- **Mot de passe** : le secret SIP du poste.
- **Serveur** : déjà rempli avec `198.51.100.250`.

Enregistrez. La pastille passe au vert quand le serveur a accepté le compte. Si elle reste rouge, la raison s'affiche juste en dessous (mot de passe refusé, serveur injoignable) et Voxophone réessaie tout seul.

La section **Avancé** du formulaire contient l'identifiant d'authentification (le numéro du poste par défaut) et le préfixe d'interception. Le port SIP local se règle dans la section **Avancé** des paramètres : par défaut, Windows en choisit un libre, ce qui permet de garder un autre softphone ouvert sur le même PC.

Le mot de passe est rangé dans le Gestionnaire d'identification de Windows, jamais dans un fichier.

## Supervision des postes (BLF)

Dans le formulaire du compte, la section **Postes supervisés** liste les postes à suivre. Chacun apparaît ensuite dans la grille de la fenêtre principale, avec une icône de couleur :

- combiné blanc : libre, un clic l'appelle ;
- combiné rouge avec une flèche : en communication ;
- combiné jaune avec des ondes, cadre clignotant : il sonne, un clic intercepte l'appel ;
- combiné barré gris : état inconnu (pas encore de réponse du serveur, ou supervision refusée).

Un poste déconnecté (téléphone éteint, softphone fermé) apparaît libre : le serveur Asterisk annonce la même chose pour un poste libre et pour un poste injoignable.

L'interception compose `**` suivi du poste, qui est le code d'interception dirigée du serveur. Le préfixe se change dans **Avancé** si un autre serveur utilise un autre code. Attention, `*8` n'est pas l'interception d'un poste précis : c'est l'interception de groupe.

## Transferts

Pendant un appel, cliquez sur **Transférer**, ou sur un poste de la grille BLF.

- **Transfert direct** : l'appel part tout de suite vers le poste choisi, et vous êtes libéré.
- **Transfert supervisé** : votre correspondant est mis en attente et vous appelez d'abord le destinataire. Quand il a accepté, **Terminer le transfert** les met en relation. **Annuler** raccroche l'appel de consultation et vous ramène à votre correspondant.

## Mise en service sur le serveur

Le serveur n'accepte qu'un seul appareil enregistré par poste (`max_contacts = 1` avec `remove_existing = true`). Dès que Voxophone s'enregistre sur un poste, l'appareil qui y était enregistré, par exemple XTelsio, est déconnecté sans prévenir et ne reçoit plus d'appels. On ne peut donc pas faire tourner les deux en parallèle sur le même poste : chaque utilisateur bascule d'un coup, en fermant son ancien softphone au moment où il configure Voxophone.

## Où sont les données

- Comptes, postes supervisés et réglages : `%APPDATA%\com.voxophone.app\accounts.json`
- Historique des appels : `%APPDATA%\com.voxophone.app\history.json`
- Mots de passe : Gestionnaire d'identification de Windows, service `Voxophone`

Un fichier `accounts.json` illisible ou modifié à la main n'est jamais écrasé : il est mis de côté sous `accounts.json.<horodatage>.bak` et Voxophone démarre sans compte.

## Compiler depuis les sources

Il faut [Rust](https://rustup.rs), [Node.js](https://nodejs.org), Git, la CLI Tauri (`cargo install tauri-cli`) et Visual Studio Build Tools avec la charge de travail C++ (MSBuild et le SDK Windows 10).

```
.\build.ps1
```

Le script télécharge et compile PJSIP (`scripts\build-pjsip.ps1`, une seule fois), installe les dépendances npm si besoin, puis lance `cargo tauri build`. Les installeurs MSI et NSIS sont écrits dans `src-tauri\target\release\bundle\`.

PJSIP est compilé avec le jeu d'outils MSVC le plus récent installé (v143 pour Visual Studio 2022, v145 pour Visual Studio 18). Pour en imposer un autre : `.\scripts\build-pjsip.ps1 -Toolset v143`.

`build.ps1` signe les fichiers de mise à jour avec la clé du mainteneur (`..\keys\updater.key`, hors du dépôt). Sans cette clé, compilez sans signature :

```
.\scripts\build-pjsip.ps1
cargo tauri build --config '{\"bundle\":{\"createUpdaterArtifacts\":false}}'
```

## Avertissement IA

Cette application est développée avec l'aide de [Claude Code](https://claude.com/claude-code), un assistant de programmation. Je décide de ce qui est construit, je relis les changements, et je teste chaque fonction à la main avant de la publier.

## Licence

Voxophone est distribué sous licence GNU General Public License version 3 uniquement (GPL-3.0-only). Le texte complet est dans `LICENSE`.

Voxophone utilise [PJSIP](https://www.pjsip.org) (pjproject 2.18), de Teluu, pour toute la partie SIP et audio. PJSIP est sous double licence, GNU GPL version 2 ou ultérieure, ou licence commerciale de Teluu. Voxophone l'utilise sous la GPL : les bibliothèques PJSIP sont compilées depuis les sources officielles et liées statiquement dans l'exécutable, qui est donc lui-même couvert par la GPL v3. Le code source de PJSIP est disponible sur [github.com/pjsip/pjproject](https://github.com/pjsip/pjproject).

La sonnerie par défaut est "Téléphone fixe sonnerie" (ID 0063) de [La Sonothèque](https://lasonotheque.org), son libre de droits.
