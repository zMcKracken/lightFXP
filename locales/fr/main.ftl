# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

## Menus

menu-session = Session
menu-session-quick-connect = Connexion rapide…
menu-session-new = Nouvelle session
menu-session-exit = Quitter
tray-show = Afficher LightFXP
menu-sites = Sites
menu-sites-manager = Gestionnaire de sites…
menu-sites-key-manager = Gestionnaire de clés…
menu-sites-import = Importer des sites…
menu-queue = File d'attente
menu-queue-transfer = Transférer la file
menu-queue-load = Charger une file…
menu-queue-save = Enregistrer la file…
menu-queue-clear = Vider la file
menu-commands = Commandes
menu-commands-raw = Commande directe…
menu-commands-edit = Modifier les commandes…
menu-tools = Outils
menu-tools-compare = Comparer les dossiers
menu-tools-find = Rechercher des fichiers sur le serveur…
menu-tools-sync-browsing = Navigation synchronisée
menu-tools-schedule = Planification…
menu-tools-preferences = Préférences…
menu-view = Affichage
menu-view-theme-dark = Thème sombre
menu-view-theme-light = Thème clair
menu-view-language = Langue
menu-view-status = Fenêtre d’état
menu-view-queue = Fenêtre de la file
menu-view-raw = Ligne de commande directe
menu-view-graph = Graphique des transferts
menu-view-left-tree = Arborescence de gauche
menu-view-right-tree = Arborescence de droite
tree-expand = Afficher les dossiers de { $name }
tree-collapse = Masquer les dossiers de { $name }
menu-more = Plus
log-view-session = Session
log-view-transfers = Transferts et erreurs
graph-now = Vitesse actuelle : { $speed }. Haut du graphique : { $top }.
graph-hint = { $speed }, il y a { $seconds } s
menu-help = Aide
menu-help-about = À propos de { -brand }
menu-help-updates = Rechercher des mises à jour…
updates-title = Mises à jour
updates-checking = Recherche d’une version plus récente…
updates-available = LightFXP { $version } est disponible. Celle-ci est la { $running }.
updates-latest = C’est la version la plus récente ({ $running }).
updates-failed = La recherche de mises à jour a échoué : { $reason }
updates-open = Ouvrir la page de téléchargement

## Actions

action-ok = OK
action-cancel = Annuler
action-connect = Connecter
action-disconnect = Déconnecter
action-abort = Interrompre
action-refresh = Actualiser
action-transfer = Transférer
action-queue = Mettre en file
action-save = Enregistrer
action-close = Fermer

## Toolbar

toolbar-quick-connect-hint = hôte:port ou adresse ftp://, ftpes://, sftp://
transfer-mode = Mode de transfert
transfer-mode-auto = Automatique
transfer-mode-binary = Binaire
transfer-mode-ascii = ASCII

## File panes

pane-local = Local
pane-queue = File d'attente
pane-status = État
pane-not-connected = Non connecté
pane-secure = Connexion chiffrée ({ $protocol })
pane-insecure = Connexion non chiffrée
pane-path-hint = Chemin du dossier
pane-summary = Dossiers : { $folders } · Fichiers : { $files } · { $size }
pane-selected = { $count } sélectionnés · { $size }
column-name = Nom
column-size = Taille
column-modified = Modifié
column-permissions = Droits
column-owner = Propriétaire

## Queue

queue-items =
    { $count ->
        [one] { $count } élément en file d'attente
       *[other] { $count } éléments en file d'attente
    }
queue-column-route = Trajet
queue-column-progress = Progression
queue-kind-download = Téléchargement
queue-kind-upload = Envoi
queue-kind-fxp = De site à site
queue-state-pending = En attente
queue-state-done = Terminé
queue-state-failed = Échec

## Status bar

status-idle = Inactif
status-transferring = Transfert de { $name } à { $speed }

## Live session

queue-kind-copy = Copie locale
action-up = Dossier parent
action-delete = Supprimer
action-rename = Renommer
action-new-folder = Nouveau dossier
action-show-hidden = Afficher les fichiers cachés
action-copy-url = Copier l’URL
pane-connect = Connecter
pane-connect-hint = Choisissez ce que ce panneau affiche : les fichiers de cet ordinateur ou un site. Avec un site dans chaque panneau, les fichiers passent directement d’un site à l’autre (FXP).
pane-show-local = Fichiers de cet ordinateur
pane-no-sites = Aucun site enregistré
about-description = Client FTP, FTPS, SFTP et de site à site (FXP)
about-version = Version { $version }
about-licence = Logiciel libre : vous pouvez le redistribuer et le modifier selon les termes de la GNU General Public License, version 3 ou ultérieure. Il est fourni sans aucune garantie.
files-delete-one = Supprimer { $name } ?
files-delete-many = Supprimer les { $count } éléments sélectionnés ?
files-delete-note = Les dossiers sont supprimés avec tout leur contenu.
files-delete-bin = Ils vont dans la corbeille de cet ordinateur.
files-rename-label = Nouveau nom
files-new-folder-label = Nom du dossier
raw-command-hint = Commande directe pour le panneau actif
toolbar-password-hint = Mot de passe
certificate-title = Certificat inconnu
certificate-question = Le serveur { $host } a présenté un certificat qui n'est pas approuvé.
certificate-reason = Raison : { $reason }
certificate-fingerprint = Empreinte SHA-256
certificate-trust = Approuver et connecter
encryption-title = Chiffrement obsolète
encryption-question = Le serveur { $host } ne propose qu’un chiffrement qui n’est plus considéré comme sûr.
encryption-explanation = Il n’a aucune version du protocole ni aucun chiffrement en commun avec ceux que LightFXP utilise par défaut. Le moteur hérité (OpenSSL) peut encore l’atteindre avec d’anciennes versions de TLS et d’anciens chiffrements, qui protègent moins bien ce qui passe par la connexion.
encryption-kept = Le choix est enregistré avec le site : Gestionnaire de sites, TLS, version minimale du protocole.
encryption-once = Le choix ne vaut que pour cette connexion.
encryption-accept = Se connecter quand même
hostkey-title = Clé d'hôte inconnue
hostkey-question = Le serveur SFTP { $host } a présenté une clé d'hôte qui n'a jamais été vue.
hostkey-changed-title = Clé d'hôte modifiée
hostkey-changed-text = La clé d'hôte de { $host } n'est pas celle acceptée auparavant. Quelqu'un intercepte peut-être la connexion : rien n'a été envoyé. Si le site a vraiment changé de clé, oubliez l'ancienne dans le Gestionnaire de sites puis reconnectez-vous.
status-address-invalid = Adresse de site invalide : { $reason }

menu-queue-stop = Arrêter après le transfert en cours
queue-kind-action = Action
queue-state-skipped = Ignoré
queue-remove = Retirer de la file
queue-move-top = Placer en tête
queue-move-up = Monter
queue-move-down = Descendre
queue-move-bottom = Placer en fin
queue-open-source = Ouvrir le dossier source
queue-open-target = Ouvrir le dossier de destination
queue-reset = Réessayer
queue-mark-failed = Marquer comme échoué
queue-reset-all-failed = Réessayer tous les échecs
queue-clear-failed = Retirer tous les échecs
queue-confirm-remove =
    { $count ->
        [one] Retirer cet élément de la file ?
       *[other] Retirer { $count } éléments de la file ?
    }
queue-confirm-clear = Retirer tout le contenu de la file ?
ask-title = Le fichier existe déjà
ask-question = { $name } est déjà présent à la destination.
ask-source = Source : { $size }
ask-target = Destination : { $size }
ask-timeout = Sans réponse, il est écrasé après { $seconds } s.
ask-overwrite = Écraser
ask-resume = Reprendre
ask-rename = Renommer l'ancien
ask-skip = Ignorer

import-title = Importer depuis FlashFXP
import-folder = Dossier de données de FlashFXP (celui qui contient Sites.dat)
import-look = Examiner
import-go = Importer
import-found = Trouvé : { $sites } sites, { $quick } connexions rapides, { $queues } files d'attente.
import-done = { $sites } sites importés. { $passwords } mots de passe sont maintenant dans le coffre.
import-no-vault = { $passwords } mots de passe n'ont pas été importés : le coffre est verrouillé ou n'existe pas. Déverrouillez-le puis importez de nouveau.
import-left-out = Laissé de côté : { $name } ({ $reason })
import-not-understood = { $file } : réglages pas encore compris et non importés : { $names }
import-queue-saved = File d'attente { $name } enregistrée parmi les files d'attente.
import-warning = FlashFXP conserve les mots de passe sous une forme que tout le monde peut lire. Une fois que tout est ici, supprimez la copie de ses fichiers.

proxy-password-title = Mot de passe du proxy
proxy-password-question = Le proxy { $proxy } demande son mot de passe.

keys-title = Gestionnaire de clés
keys-empty = Aucune clé pour l'instant.
keys-locked = Les clés sont conservées dans le coffre : déverrouillez-le, ou créez-le, pour les gérer.
keys-name = Nom
keys-kind = Type
keys-generate = Générer
keys-import = Importer
keys-file = Fichier de clé
keys-passphrase = Phrase secrète du fichier, s'il en a une
keys-public = Clé publique : copiez cette ligne dans les clés autorisées du site
keys-show-public = Afficher la clé publique
keys-name-taken = Une clé porte déjà ce nom.
keys-no-name = La clé doit avoir un nom.
keys-done = La clé { $name } est dans le coffre.

commands-title = Commandes personnalisées
commands-command = Commande
commands-menu = Menu (niveaux séparés par /)
commands-shortcut = Raccourci
commands-add = Ajouter une commande
commands-unsupported = « { $step } » dans une commande personnalisée n'est pas encore disponible.
commands-run = Exécuter

exit-title = Quitter LightFXP ?
exit-during-transfer = Un transfert est en cours : quitter maintenant l'interrompt.
exit-with-queue = Il reste des éléments dans la file d'attente.
exit-confirm = Quitter

## Server file search

search-title = Rechercher des fichiers sur le serveur
search-site = Site : { $site }
search-name = Nom
search-look-in = Rechercher dans
search-type = Type
search-type-all = Fichiers et dossiers
search-type-files = Fichiers
search-type-folders = Dossiers
search-size-least = Taille minimale (Ko)
search-size-most = Taille maximale (Ko)
search-depth = Profondeur (0 = sans limite)
search-follow-links = Suivre les liens vers des dossiers
search-date = Modifié :
search-date-all = à tout moment
search-date-days = ces derniers jours :
search-date-months = ces derniers mois :
search-date-between = entre
search-date-from = du
search-date-to = au
search-start = Rechercher
search-stop = Arrêter
search-looking = Recherche dans { $folder }
search-ended = { $found } trouvés dans { $folders } dossiers
search-ended-stopped = Arrêtée : { $found } trouvés dans { $folders } dossiers
search-unreadable = { $count } dossiers n’ont pas pu être listés
search-bad-number = Les tailles, la profondeur et les quantités doivent être des nombres entiers.
search-bad-date = Les dates s’écrivent AAAA-MM-JJ.
search-no-site = Connectez d’abord un panneau à un site.
search-go-to = Aller au dossier
search-column-folder = Dossier

## Schedule of the queue

schedule-title = Planifier la file
schedule-about = La file démarre d’elle-même au moment indiqué, à condition que LightFXP soit en cours d’exécution.
schedule-start = Démarrer le
schedule-at = à
schedule-on-complete = Une fois le transfert terminé
schedule-as-preferences = Comme l’indiquent les préférences
schedule-stop = Arrêter la file si elle n’est pas terminée le
schedule-set = Planifier
schedule-remove = Supprimer la planification
schedule-in-force = La file démarre le { $date } à { $time }
schedule-in-force-stop = et est arrêtée le { $date } à { $time } si elle n’a pas fini
schedule-none = Aucune planification : la file démarre quand vous la lancez.
schedule-bad-moment = Les dates s’écrivent AAAA-MM-JJ et les heures HH:MM.
schedule-stop-before-start = La file ne peut pas être arrêtée avant d’avoir démarré.

## View and edit

action-view = Afficher
action-edit = Modifier
menu-tools-edits = Fichiers en cours de modification…
menu-tools-clipboard = Surveillance des adresses copiées
clipboard-title = Adresse copiée
clipboard-ask = L’adresse d’un site a été copiée et les deux volets sont occupés. Connecter le volet droit à cette adresse ? Le site qu’il affiche sera quitté.
clipboard-connect = Connecter le volet droit
clipboard-ignore = Ignorer
clipboard-taken = Adresse copiée : { $address }
clipboard-queued = Adresse copiée : { $name } ajouté à la file
clipboard-not-found = Adresse copiée : { $name } est introuvable
edits-title = Fichiers en cours de modification
edits-none = Aucun fichier d’un site n’est ouvert pour être affiché ou modifié.
edits-state-fetching = Récupération
edits-state-unchanged = Ouvert
edits-state-changed = Modifié ici
edits-state-uploading = Envoi
edits-state-uploaded = Envoyé
edits-state-failed = Échec
edits-upload = Envoyer
edits-open = Ouvrir
edits-forget = Oublier
edits-history = Modifiés précédemment
edits-clear-history = Vider
edits-changed-title = Fichier modifié
edits-changed-question = { $name } a été enregistré. L’envoyer sur { $site } ?
edits-not-now = Pas maintenant
edits-site-gone = Le panneau n’affiche plus { $site } : reconnectez-le pour envoyer.
edits-open-failed = Ouverture impossible : { $reason }
text-read-only = Lecture seule
text-not-text = Ce n’est pas du texte : affiché au mieux, et non modifiable ici.
text-too-large = Trop volumineux pour être affiché ici.
text-unreadable = Le fichier n’a pas pu être lu.

## Space used on a server

menu-tools-space = Espace utilisé sur le serveur…
space-title = Espace utilisé sur le serveur
space-start-in = Commencer dans
space-calculate = Calculer
space-total = { $files } fichiers dans { $folders } dossiers : { $size }
space-stopped = Arrêté avant la fin : les chiffres portent sur ce qui a été compté.
space-files-here = (fichiers de ce dossier)
space-column-files = Fichiers
space-column-folders = Dossiers
space-no-folder = Indiquez dans quel dossier commencer.
search-busy = Une recherche est déjà en cours sur ce site : attendez sa fin ou arrêtez-la.

## Queues kept as files

queue-restore-title = File de la dernière fois
queue-restore-question =
    { $count ->
        [one] Un élément est resté dans la file la dernière fois. Le remettre ?
       *[other] { $count } éléments sont restés dans la file la dernière fois. Les remettre ?
    }
queue-restore-yes = Restaurer
queue-restore-delete = Les supprimer
queue-restore-later = Pas maintenant
queue-restore-delete-question = Supprimer la file restée de la dernière fois ? Cette action est irréversible.
queue-delete-saved-question = Supprimer la file enregistrée { $name } ? Cette action est irréversible.
queue-delete-saved-go = Supprimer
queue-save-title = Enregistrer la file
queue-save-name = Nom
queue-save-empty = La file est vide : il n’y a rien à enregistrer.
queue-save-no-folder = Ce profil n’est pas conservé sur disque : il n’y a nulle part où enregistrer une file.
queue-save-bad-name = Un nom se compose de lettres, de chiffres, d’espaces, de points, de tirets et de tirets bas.
queue-saved =
    { $count ->
        [one] Un élément enregistré sous { $name }
       *[other] { $count } éléments enregistrés sous { $name }
    }
queue-load-title = Charger une file
queue-load-none = Aucune file enregistrée.
queue-load-go = Charger

## End of the queue, and the welcome of a site

completion-title = File terminée
completion-question = { $action } dans { $seconds } secondes.
completion-now = Le faire maintenant
login-message-title = Message de { $site }
