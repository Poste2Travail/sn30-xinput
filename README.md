# SN30 XInput

Fait reconnaître la manette **8BitDo SN30 Pro pour Xbox Cloud Gaming** (mode Android, Bluetooth) comme une **manette Xbox 360 (XInput)** sous Windows 10 et 11.

> **État : expérimental.** Le programme et l'installateur ont été essayés sous Wine et le décodage sur des données simulées. L'essai avec une vraie manette sous Windows reste à confirmer.

## Installation

1. Télécharge `SN30-XInput-Setup-x.y.z.exe` depuis la page [Releases](../../releases).
2. Lance-le. Il installe aussi [ViGEmBus](https://github.com/nefarius/ViGEmBus) et [HidHide](https://github.com/nefarius/HidHide) s'ils sont absents.
3. Appaire la manette en Bluetooth et allume-la : l'icône verte de la zone de notification confirme la connexion.
4. Clic droit sur l'icône > « Masquer la manette d'origine aux jeux », pour éviter les doubles entrées.

L'installateur n'est pas signé : Windows SmartScreen affiche un avertissement. L'empreinte SHA-256 de chaque version est publiée dans `SHA256SUMS.txt`.

## Fonctions

- Lecture HID directe de la SN30 Pro (VID `2DC8`, PID `2101`), que SDL 2.32 ne connaît pas ; autres manettes via SDL2
- Boutons, croix avec diagonales, sticks et gâchettes
- Inversion A/B et X/Y, démarrage avec Windows, journal, console de diagnostic

## Limites

- Pas de vibrations avec la SN30 Pro en lecture directe.
- ViGEmBus n'est plus maintenu par son auteur.

## Signaler un problème

Lance « SN30 XInput (diagnostic) » depuis le menu Démarrer, appuie sur le bouton en cause, puis ouvre une *issue* avec les lignes `brut : …` et ta version de Windows.

## Compiler

Voir [COMPILER.md](COMPILER.md). Mode d'emploi complet : [LISEZMOI.txt](installer/LISEZMOI.txt).

## Code signing policy

**État : les versions actuelles ne sont pas signées.** Une demande auprès de SignPath Foundation est envisagée. La mention « Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org) » s'appliquera seulement si elle est acceptée.

- **Auteur, relecteur et approbateur :** [Poste2Travail](https://github.com/Poste2Travail)
- **Origine des fichiers :** les installateurs publiés sont compilés par GitHub Actions à partir de ce dépôt. Chaque signature sera approuvée à la main.
- **Portée :** `sn30-xinput.exe`, son installateur et son désinstallateur. ViGEmBus et HidHide sont les installateurs officiels de Nefarius, inclus sans modification ; ce projet ne les signe pas.
- **Modifications du système :** l'installateur annonce les pilotes ViGEmBus et HidHide dès son premier écran. Le démarrage avec Windows est une option décochable. Le masquage de la manette ne s'active qu'à ta demande.

### Vie privée

SN30 XInput n'envoie aucune information sur le réseau. Le journal reste sur ton PC, dans `%LOCALAPPDATA%\SN30XInput`. ViGEmBus et HidHide sont des logiciels tiers, avec leurs propres conditions.

## Crédits et licence

- Disposition des rapports HID d'après [Volanaro/SN30pro-Xcloud_Windows](https://github.com/Volanaro/SN30pro-Xcloud_Windows)
- [SDL](https://github.com/libsdl-org/SDL), [vigem-client](https://crates.io/crates/vigem-client), ViGEmBus et HidHide : voir [LICENCES-TIERS.txt](installer/LICENCES-TIERS.txt)

Code sous licence [MIT](LICENSE). Projet indépendant, sans lien avec 8BitDo ni Microsoft.
