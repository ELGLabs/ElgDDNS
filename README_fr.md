# ElgDDNS

[English](README.md) · [Tiếng Việt](README_vi.md) · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · **Français** · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Gardez votre enregistrement DNS Cloudflare à jour même lorsque votre fournisseur d’accès change votre adresse IP publique.** ElgDDNS est un client DNS dynamique (DDNS) léger écrit en Rust. Installez-le sur un ordinateur, un NAS ou un routeur de votre réseau. Une fois les mises à jour en arrière-plan activées, il vérifie l’adresse IP toutes les minutes par défaut, même après la fermeture du terminal. Il ne modifie les enregistrements DNS qu’en cas de besoin.

[Télécharger une version](https://github.com/ELGLabs/ElgDDNS/releases) · [Choisir une version dynamique, statique ou Lite (en anglais)](docs/en/platforms.md#release-downloads)

```sh
./elgddns       # Configurer ou synchroniser en ligne de commande
./elgddns tui   # Ouvrir le tableau de bord interactif Ratatui
```

![Saisie du nom d’hôte dans ElgDDNS sur un terminal de 112×32, avec un trait animé entre les deux logos](docs/tui.gif)

## Compiler à partir des sources

Utilisez la version stable de Rust et un compilateur C. Le projet a été testé avec Rust 1.95 sous Linux. Sous Debian ou Ubuntu, installez `build-essential`, `pkg-config` et `cmake`. Si vous utilisez la bibliothèque libcurl du système, installez aussi `libcurl4-openssl-dev` et `ca-certificates`. Sous macOS, installez les Xcode Command Line Tools.

Exécutez les commandes suivantes à la racine du dépôt. Si vous comptez planifier les mises à jour, placez l’exécutable à son emplacement définitif avant le premier lancement.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Sous Windows, après la compilation, exécutez `.\target\release\elgddns.exe tui` à la racine du dépôt. Pour obtenir une version allégée en ligne de commande qui conserve les mises à jour en arrière-plan, utilisez `cargo build --locked --release --no-default-features`.

[Plateformes, OpenWrt et Docker (en anglais)](docs/en/platforms.md)

## Se connecter à Cloudflare

1. Choisissez un nom d’hôte réservé au DDNS, par exemple `home.example.com`, dans une zone active sur Cloudflare. Saisissez les noms de domaine internationalisés au format Punycode.
2. Créez un [jeton d’API Cloudflare](https://dash.cloudflare.com/profile/api-tokens) propre à cet appareil. Accordez les autorisations **Zone Read** et **DNS Write** (**DNS Edit** dans certaines interfaces). Limitez l’accès aux zones à mettre à jour. N’utilisez pas la Global API Key.
3. Exécutez l’une des deux commandes ci-dessus. Saisissez un nom ou plusieurs noms séparés par des virgules, par exemple `example.com, home.example.com, nas.example.net`. Collez le jeton dans le champ masqué. ElgDDNS recherche les identifiants de zone et d’enregistrements pour chaque nom.
4. Vérifiez les adresses IP détectées et les changements DNS proposés. N’appuyez sur `Y` que si l’appareil, le nom d’hôte et les types d’enregistrements sont corrects. Si aucun trousseau de clés système n’est disponible, choisissez une phrase secrète unique d’au moins 12 caractères pour chiffrer le jeton.
5. Pour poursuivre la synchronisation après la fermeture du terminal, appuyez sur `Y` à la question **Enable background updates?** Appuyez sur `Enter` pour garder l’intervalle par défaut de 1 minute, ou saisissez un nombre entier de **1 à 1440** minutes, par exemple `7` ou `90`. Attendez le message **You can close the terminal** avant de quitter.

**Jusqu’à 16 domaines et sous-domaines** peuvent partager l’IP publique de cet appareil et la même planification. Chaque nom accepte au plus un enregistrement A et un AAAA. Vérifiez chaque nom. Seule la dernière confirmation applique les modifications DNS. Si les jetons diffèrent, ajoutez les noms par groupes.

Appuyez sur `E` dans le tableau de bord pour ouvrir **Settings → Hostnames & tokens** ou utilisez le menu de la CLI après la synchronisation. Utilisez `A` pour ajouter des noms, `E` pour modifier un nom ou son jeton et `R` pour cesser de gérer un nom sur cet appareil. Les enregistrements restent chez Cloudflare. Dans le champ du jeton, `Enter` réutilise celui du nom affiché.

**Vous utilisez `v0.0.1` ?** Avant d’ajouter un deuxième nom, mettez à jour l’exécutable de la tâche planifiée et redémarrez tout processus ou service de l’ancienne version. La nouvelle version ouvre automatiquement le coffre existant. Les anciennes versions ne peuvent pas lire un coffre contenant plusieurs noms.

## Modifier ou arrêter les mises à jour en arrière-plan

Ouvrez `./elgddns tui`, appuyez sur `S` (Settings) → `Enter` (Timer), puis sur `Y`. Saisissez un nouvel intervalle, appuyez sur `Enter` pour conserver la valeur affichée, ou tapez `0` et confirmez pour arrêter les mises à jour. Dans la CLI, choisissez `T` après la synchronisation. Choisissez `N` pour conserver les réglages actuels. Dans un script non interactif, la commande ne synchronise qu’une fois par défaut.

**Consultez la ligne `Timer` avant de fermer votre session ou de redémarrer.** Les tâches liées à votre compte peuvent nécessiter une nouvelle connexion. Si la ligne indique `Background / … min`, relancez le processus en arrière-plan après le redémarrage. Pour un serveur qui doit fonctionner en continu, consultez les guides sur le [lancement au démarrage](docs/en/services.md) et la [planification selon le système](docs/en/operations.md#background-updates) en anglais.

## Utiliser le tableau de bord

Appuyez sur `S` pour ouvrir **Settings**. Déplacez-vous avec `↑` / `↓` ou `Tab` et appuyez sur `Enter` pour ouvrir ou modifier une option. Vous pouvez aussi cliquer sur une ligne. Revenez avec `Esc`. Les réglages de l’affichage et de la souris ne valent que pour cette session. Dans la vue d’ensemble, **Q Close UI** ferme le tableau de bord sans modifier la planification.

Cliquez sur les boutons si le terminal prend en charge la souris. Faire glisser le pointeur sur un bouton annule le clic. Pour copier du texte, appuyez sur `F2`, sélectionnez le texte comme d’habitude puis appuyez à nouveau sur `F2` pour rétablir le contrôle à la souris. Certains terminaux permettent aussi de sélectionner du texte en maintenant `Shift` enfoncée.

| Touche | Action |
| --- | --- |
| `F2` | Alterner entre le contrôle à la souris et la sélection de texte |
| `F3` | Suspendre ou reprendre l’animation |
| `F4` | Passer des pixels fins aux blocs ASCII et inversement si l’affichage est incorrect |
| `↑` / `↓` ou molette | Faire défiler le contenu qui dépasse de la fenêtre |
| `U` | Vérifier tous les noms maintenant, même si l’IP est en cache |
| `E` | Ouvrir la liste des noms |
| `←` / `→` | Changer de nom dans la vue d’ensemble |
| `S` | Ouvrir `Settings` pour régler la planification, le nom d’hôte, le jeton, l’affichage et la souris |
| `T` | Activer, reprogrammer ou arrêter les mises à jour en arrière-plan |
| `F` | Alterner entre couleur et monochrome dans la vue d’ensemble |
| `Q` / `Esc` | Quitter le tableau de bord ou annuler l’action en cours |

**Taille de la fenêtre.** Un terminal couleur de 80×24 compatible UTF-8 affiche les deux logos et le titre en gras. À partir de 92 colonnes, si la hauteur le permet, le nom ElgDDNS apparaît en grand. Dans une petite fenêtre, le titre tient sur une ligne pour laisser plus de place au formulaire. La taille minimale est de 40×14. Agrandissez la fenêtre avant de confirmer si vous ne voyez pas tous les changements DNS.

**Affichage et animation.** ElgDDNS détecte le type de terminal et la prise en charge des couleurs et de l’UTF-8. Il ne peut pas vérifier chaque caractère de votre police. Appuyez sur `F4` si vous voyez des carrés ou des traits interrompus. Définissez `NO_MOTION=1` pour démarrer sans animation ou `NO_COLOR=1` pour un affichage monochrome. Avec `TERM=dumb`, le programme pose les questions en texte brut.

L’animation est limitée à 8 images par seconde, à 4 sur SSH et à 2,5 sur MIPS. Elle se met en pause pendant la sélection de texte ou lorsque le terminal signale qu’il a perdu le focus. La ligne de commande et les tâches planifiées n’affichent pas le tableau de bord.

## Quels changements sont apportés au DNS ?

- **Enregistrements existants.** ElgDDNS utilise [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/) pour modifier uniquement l’adresse IP, en conservant le TTL et les paramètres du proxy. Lors de la première configuration, il gère uniquement les familles d’adresses déjà présentes que l’appareil peut détecter.
- **Nouveau nom d’hôte.** Selon la connexion disponible, ElgDDNS propose de créer un enregistrement A, un AAAA ou les deux. **Les nouveaux enregistrements utilisent le mode DNS only et rendent l’adresse IP publique visible.** Le TTL est réglé sur Auto.
- **Conflits.** Un CNAME, des doublons du même type ou un changement d’identifiant bloquent la mise à jour concernée. Si une famille d’adresses perd sa connexion, l’autre peut continuer à se synchroniser. ElgDDNS ne supprime aucun enregistrement.
- **IP inchangée.** Chaque vérification planifiée consulte le DNS de Cloudflare. Une requête par nom couvre les enregistrements A et AAAA. Un échec pour un nom ne bloque pas les autres. Seuls les enregistrements qui diffèrent sont modifiés. **Last auto sync** indique la dernière synchronisation automatique réussie et **DNS verified** la dernière vérification réussie de chaque enregistrement.
- **Détection de l’IP.** Sous OpenWrt, ElgDDNS privilégie l’adresse IPv4 publique du WAN s’il n’y en a qu’une. Sinon, il interroge le service de diagnostic [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/) en HTTPS. Si la détection échoue, les enregistrements de cette famille restent inchangés.

Le DDNS n’ouvre pas de ports sur le routeur et ne contourne pas le CGNAT. Si vous utilisez un VPN ou plusieurs connexions Internet, vérifiez l’IP détectée avant de confirmer.

## Données locales et sécurité

ElgDDNS stocke ses fichiers dans `~/.elglabs/elgddns/`. Le fichier chiffré `vault.bin` contient les jetons et la configuration. `state.json` met en cache les IP, les empreintes des identifiants, les indicateurs d’échec et les heures de vérification. `schedule.json` contient la planification. Des fichiers de verrouillage empêchent les mises à jour simultanées. Le jeton est envoyé uniquement à `api.cloudflare.com` en HTTPS. ELGLabs n’exploite aucun serveur intermédiaire.

Consultez le [guide de protection du coffre, de remplacement du jeton et de suppression des tâches (en anglais)](docs/en/operations.md). En cas de fuite présumée, [renouvelez immédiatement le jeton dans Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/).

## Licence

ElgDDNS est distribué sous la [GNU GPL version 3](LICENSE) (`GPL-3.0-only`). Si vous distribuez une version modifiée couverte par la GPL, conservez la licence et fournissez le code source correspondant conformément à ses conditions. La [FAQ de GNU](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) explique l’usage privé et la redistribution.
