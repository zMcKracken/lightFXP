# SPDX-License-Identifier: GPL-3.0-or-later

sites-title = Gestionnaire de sites
sites-search-hint = Rechercher des sites
sites-new-site = Nouveau site
sites-new-group = Nouveau groupe
sites-options-search-hint = Rechercher des options
sites-inherited = Hérité de { $from }
sites-legacy-warning = Ce site utilise un chiffrement obsolète qui n'est plus considéré comme sûr.

## Sections

sites-section-general = Général
sites-section-ftp = FTP
sites-section-tls = TLS
sites-section-transfer = Transfert
sites-section-sftp = SFTP
sites-section-bookmarks = Signets

## General

sites-field-name = Nom du site
sites-field-connection-type = Type de connexion
sites-conn-ftp = FTP (non chiffré)
sites-conn-ftpes = FTP avec TLS explicite (AUTH TLS)
sites-conn-ftps-implicit = FTP avec TLS implicite
sites-conn-sftp = SFTP sur SSH
sites-field-address = Adresse
sites-field-port = Port
sites-field-login-type = Type d'authentification
sites-login-normal = Normal
sites-login-anonymous = Anonyme
sites-login-prompt = Demander le mot de passe
sites-login-key = Par clé
sites-field-user = Nom d'utilisateur
sites-field-password = Mot de passe
sites-field-remote-path = Chemin distant
sites-field-local-path = Chemin local
sites-field-notes = Notes

## FTP

sites-field-list-command = Commande de liste
sites-list-auto = Détection automatique
sites-field-data-mode = Mode de la connexion de données
sites-data-global = Utiliser le réglage global
sites-data-passive = Passif (PASV)
sites-data-active = Actif (PORT)

## TLS

sites-field-secure-listing = Liste des fichiers chiffrée
sites-field-secure-transfers = Transferts de fichiers chiffrés
sites-field-secure-fxp = Transferts de site à site chiffrés

## Transfer

sites-field-fxp-method = Méthode de site à site
sites-fxp-direct = Directe (FXP)
sites-fxp-indirect = Indirecte (par cet ordinateur)
sites-field-fxp-source-active = Comme source, utiliser le mode actif (PORT)
sites-field-fxp-target-passive = Comme destination, utiliser le mode passif (PASV)

## Gestionnaire de sites avec sites enregistrés, et le coffre

sites-conn-ftpes-ssl = FTP avec TLS explicite (AUTH SSL)
sites-login-agent = Clé détenue par un agent SSH
sites-field-addresses-hint = Une par ligne : hôte ou hôte:port
sites-field-account = Compte
sites-section-connection = Connexion
sites-global = Global ({ $value })
sites-custom = Personnalisé
choice-yes = Oui
choice-no = Non
sites-field-list-parameters = Paramètres de liste
sites-list-params-default = Aucun
sites-list-params-hidden = Afficher les fichiers cachés (-al)
sites-list-params-custom = Paramètres personnalisés
sites-field-passive-address = Adresse en mode passif
sites-passive-auto = Détection automatique
sites-passive-site = Toujours l'adresse du site
sites-passive-announced = Telle qu'annoncée par le serveur
sites-field-appe = Utiliser APPE pour reprendre les envois
sites-field-use-feat = Demander ses fonctions au serveur (FEAT)
sites-field-pret = Envoyer PRET avant les transferts
sites-pret-auto = Quand le serveur en a besoin
sites-pret-always = Toujours
sites-pret-never = Jamais
sites-field-allow-clear-fxp = Autoriser le site à site en clair quand le chiffrement est impossible
sites-field-check-data-cert = Vérifier le certificat des connexions de données
sites-field-tls-min = Version minimale de TLS
sites-field-certificates = Certificat du serveur
sites-certificates-count = { $count } acceptés
sites-certificates-reset = Oublier
sites-field-host-keys = Clé d'hôte
sites-field-private-key = Clé privée
sites-field-connect-timeout = Délai de connexion (secondes)
sites-field-retry-delay = Attente entre les tentatives (secondes)
sites-field-retry-count = Nombre de tentatives
sites-field-bind-address = Adresse IP locale à utiliser
sites-delete = Supprimer
sites-delete-confirm = Vraiment supprimer ?
sites-duplicate = Dupliquer
sites-none-selected = Sélectionnez un site ou créez-en un.
sites-saved = Enregistré.
sites-unsaved = Enregistrer les modifications de { $name } ?
action-discard = Abandonner
sites-group-note = Groupe : ses options s'appliquent aux sites qu'il contient
sites-group-rename = Nom du groupe
sites-error-name = Un nom est nécessaire.
sites-error-address = Le site a besoin d'une adresse du type hôte ou hôte:port.
sites-error-port = Le port doit être un nombre entre 1 et 65535.
sites-error-duplicate = Ce nom est déjà utilisé à cet endroit.
sites-error-storage = Enregistrement impossible : { $reason }
sites-password-locked = Déverrouillez le coffre pour voir ou enregistrer le mot de passe
sites-password-no-vault = Créez le coffre pour enregistrer un mot de passe
vault-create-title = Créer le coffre
vault-unlock-title = Déverrouiller le coffre
vault-explain = Les mots de passe sont conservés chiffrés sous un seul mot de passe maître. S'il est oublié, ils ne peuvent pas être récupérés.
vault-master-password = Mot de passe maître
vault-repeat = Répétez-le
vault-create = Créer
vault-unlock = Déverrouiller
vault-mismatch = Les deux mots de passe diffèrent.
vault-empty = Le mot de passe maître ne peut pas être vide.
vault-wrong = Mot de passe maître incorrect.
password-title = Mot de passe requis
password-question = Mot de passe pour { $site }
vault-remember = La mémoriser dans le trousseau du système
