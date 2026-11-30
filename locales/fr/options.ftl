# La fenêtre Préférences : ses propres textes, les noms de ses sections et un
# libellé pour chaque réglage. Les libellés sont ceux de FlashFXP quand il en a un.

prefs-title = Préférences
prefs-search = Rechercher des options
prefs-nothing-found = Aucune option ne correspond à la recherche.
prefs-apply = Appliquer
prefs-restore-defaults = Rétablir les valeurs par défaut
prefs-structured-hint = Modifié sous forme de texte pour l'instant. Une valeur invalide n'est pas enregistrée.
prefs-invalid = Cette valeur n'est pas valide : { $reason }
prefs-saved = Préférences enregistrées.
prefs-add-line = Un élément par ligne
prefs-proxy-name = Nom
prefs-proxy-add = Ajouter un proxy
prefs-proxy-type = Type
prefs-proxy-ask = Demander le mot de passe à la connexion
prefs-proxy-vault-locked = Le coffre est verrouillé : les mots de passe de proxy saisis n'ont pas été enregistrés.
prefs-proxy-password-hint = laisser vide pour garder celui enregistré

## Sections
prefs-section-general = Général
prefs-section-behaviour = Options
prefs-section-actions = Actions
prefs-section-confirmations = Confirmations
prefs-section-updates = Mises à jour
prefs-section-logging = Journalisation
prefs-section-sounds = Événements sonores
prefs-section-view_edit = Afficher et modifier les fichiers
prefs-section-connection = Connexion
prefs-section-ident = Ident
prefs-section-proxies = Proxy
prefs-section-sftp = Chiffrement SFTP
prefs-section-transfer = Transfert
prefs-section-filters = Filtres
prefs-section-rules = Règles de transfert de fichiers
prefs-section-interface = Interface
prefs-section-colours = Couleurs
prefs-section-file_browser = Explorateur de fichiers
prefs-section-fonts = Polices
prefs-section-graph = Graphique
prefs-section-site = Réglages par défaut des sites

## Groupes des options propres à chaque site
prefs-group-listing = Liste des fichiers
prefs-group-data = Connexion de données
prefs-group-connection = Connexion
prefs-group-keep_alive = Maintien de la connexion
prefs-group-encryption = Chiffrement
prefs-group-transfer = Transfert
prefs-group-browsing = Navigation
prefs-group-sftp = SFTP
prefs-group-glftpd = glftpd

## Général
opt-general-anonymous_email = Adresse e-mail pour le FTP anonyme
opt-general-status_line_limit = Nombre maximal de lignes de la fenêtre d'état de la session
opt-general-quick_connect_history = Nombre de sites de connexion rapide à garder dans l'historique
opt-general-default_download_folder = Dossier de téléchargement par défaut
opt-general-use_last_working_folder = Utiliser le dernier dossier de travail
opt-general-restore_queue_dialog = File d'attente : proposer la restauration de la file au démarrage
opt-general-autosave_queue_on_change = File d'attente : enregistrer automatiquement à chaque modification
opt-general-autosave_queue_on_exit = File d'attente : enregistrer automatiquement en quittant
opt-general-language = Langue
opt-general-unlock_from_keyring = Conserver le mot de passe maître dans le trousseau du système

## Options
opt-behaviour-minimize_to_tray = Réduire dans la zone de notification
opt-behaviour-tab_switches_lists = La touche Tab passe d'une liste de fichiers à l'autre (comme dans la v2.x)
opt-behaviour-extended_tray_tooltip = Infobulle détaillée sur l'icône de la zone de notification
opt-behaviour-activate_on_connect = Activer la fenêtre à la connexion
opt-behaviour-popup_login_messages = Afficher les messages de connexion dans une fenêtre
opt-behaviour-open_site_manager_on_startup = Ouvrir le Gestionnaire de sites au démarrage
opt-behaviour-start_with_transfer_status = Démarrer sur l'état des erreurs/transferts
opt-behaviour-remember_last_site = Mémoriser le dernier site utilisé dans le Gestionnaire de sites
opt-behaviour-enter_folder_after_create = Entrer dans le dossier après sa création
opt-behaviour-semicolon_separates_raw_commands = Interpréter ; comme séparateur de commandes directes
opt-behaviour-quick_connect_in_history = Inclure les sites de connexion rapide dans l'historique
opt-behaviour-reveal_password = Sécurité : afficher le mot de passe quand son champ est sélectionné
opt-behaviour-screen_reader_caption = Titre de la barre des tâches adapté aux lecteurs d'écran
opt-behaviour-single_colour_icon = Utiliser une icône d'application monochrome

## Actions
opt-actions-drag_drop = Glisser-déposer
opt-actions-drag_from_system = Glisser-déposer depuis le gestionnaire de fichiers
opt-actions-local_to_local = Glisser-déposer : de local à local
opt-actions-double_click_local = Double-clic : liste des fichiers locaux
opt-actions-double_click_remote = Double-clic : liste des fichiers distants
opt-actions-double_click_queue = Double-clic : file d'attente
opt-actions-enter_local = Touche Entrée : liste des fichiers locaux
opt-actions-enter_remote = Touche Entrée : liste des fichiers distants
opt-actions-clipboard_monitor = Surveillance des URL dans le presse-papiers
opt-actions-clipboard_auto_transfer = Presse-papiers : transfert automatique

## Confirmations
opt-confirmations-delete = Supprimer des fichiers/dossiers
opt-confirmations-move_items = Déplacer des fichiers/dossiers
opt-confirmations-clear_queue = Vider la file d'attente
opt-confirmations-delete_queue_items = Supprimer des éléments de la file d'attente
opt-confirmations-exit_with_queue = Quitter avec une file d'attente non vide
opt-confirmations-exit_during_transfer = Quitter pendant un transfert
opt-confirmations-save_site_changes = Enregistrer les modifications d'un site dans le Gestionnaire de sites
opt-confirmations-delete_saved_queue = Supprimer une file dans la fenêtre de restauration des files

## Mises à jour
opt-updates-check_automatically = Rechercher automatiquement les mises à jour
opt-updates-check_every_days = Vérifier tous les N jours
opt-updates-channel = Type de version
opt-updates-web_proxy = Recherche de mises à jour : type de connexion
opt-updates-web_proxy_address = Recherche de mises à jour : adresse du proxy
opt-updates-web_proxy_port = Recherche de mises à jour : port du proxy
opt-updates-web_proxy_user = Recherche de mises à jour : utilisateur du proxy

## Journalisation
opt-logging-enabled = Activer la journalisation globale
opt-logging-session_folders = Ranger les journaux dans un dossier distinct par session
opt-logging-keep_logs = Nombre de journaux à conserver sur le disque (0 = illimité)
opt-logging-limit_megabytes = Limiter la taille du journal de session (MB)
opt-logging-folder = Dossier des journaux
opt-logging-session = Journal : session
opt-logging-uploads = Journal : envois
opt-logging-downloads = Journal : téléchargements
opt-logging-site_to_site = Journal : de site à site
opt-logging-successful = Journal des transferts de fichiers : réussis
opt-logging-failed = Journal des transferts de fichiers : échoués
opt-logging-skipped = Journal des transferts de fichiers : ignorés
opt-logging-summary = Journal des transferts de fichiers : résumé

## Événements sonores
opt-sounds-enabled = Activer les événements sonores
opt-sounds-connect = Son : connexion
opt-sounds-disconnect = Son : déconnexion
opt-sounds-connection_lost = Son : connexion perdue
opt-sounds-queue_complete = Son : file d'attente terminée
opt-sounds-error = Son : erreur
opt-sounds-file_exists = Son : le fichier existe déjà
opt-sounds-keep_alive_sent = Son : maintien de la connexion envoyé
opt-sounds-transfer_error = Son : erreur de transfert
opt-sounds-schedule_start = Son : début de la planification
opt-sounds-schedule_end = Son : fin de la planification
opt-sounds-search_completed = Son : recherche de fichiers sur le serveur terminée
opt-sounds-space_calculated = Son : calcul de l'espace sur le serveur terminé
opt-sounds-edit_uploaded = Son : envoi après modification à distance terminé

## Afficher et modifier les fichiers
opt-view_edit-viewer = Visionneuse de fichiers par défaut
opt-view_edit-editor = Éditeur de fichiers par défaut
opt-view_edit-on_save = Modification à distance : action par défaut à l'enregistrement
opt-view_edit-show_active_edits = Afficher la fenêtre des modifications en cours pendant la modification d'un fichier
opt-view_edit-remember_history = Mémoriser l'historique des modifications
opt-view_edit-history_includes_uploads = Inclure les envois dans l'historique des modifications
opt-view_edit-backup_before_upload = Créer une copie de sauvegarde du fichier d'origine lors de l'envoi
opt-view_edit-temporary_folder = Dossier des fichiers en cours d'affichage ou de modification

## Connexion
opt-connection-quality_of_service = QoS respectueuse du réseau
opt-connection-limit_active_ports = Mode actif (PORT) : limiter la plage de ports locaux
opt-connection-active_port_minimum = Mode actif : port le plus bas
opt-connection-active_port_maximum = Mode actif : port le plus haut
opt-connection-active_address = Forcer le mode actif à utiliser cette adresse IP
opt-connection-active_address_only_when_needed = N'utiliser cette IP que pour les connexions SSL/TLS ou sur un autre port que le 21
opt-connection-listing_cache_megabytes = Mémoire pour les listes en cache (MB)
opt-connection-nat_workaround = Contourner les routeurs qui réécrivent les commandes FTP

## Ident
opt-ident-enabled = Activer Ident
opt-ident-only_while_connecting = Ident : activer uniquement pendant la connexion
opt-ident-user = Ident : identifiant utilisateur
opt-ident-system = Ident : système
opt-ident-port = Ident : port

## Proxy
opt-proxies-profiles = Serveurs proxy
opt-proxies-default_profile = Serveur proxy par défaut

## Chiffrement SFTP
opt-sftp-ciphers = Algorithmes de chiffrement SFTP, dans l'ordre
opt-sftp-macs = MACs SFTP, dans l'ordre
opt-sftp-no_compression_on_local_network = Compression SFTP : désactiver pour les transferts sur le réseau local

## Transfert
opt-transfer-mode = Mode de transfert (par défaut)
opt-transfer-smart_mode = Utiliser la gestion intelligente du mode quand Automatique est sélectionné
opt-transfer-on_complete = À la fin du transfert (par défaut)
opt-transfer-retry_failed_before_completing = À la fin du transfert : d'abord réinitialiser et relancer les transferts échoués
opt-transfer-confirm_completion_action = À la fin du transfert : demander confirmation
opt-transfer-retry_at_bottom = Relancer les transferts échoués : les placer d'abord en bas de la file d'attente
opt-transfer-retry_uploads = Relancer les transferts échoués : envois, N fois
opt-transfer-retry_downloads = Relancer les transferts échoués : téléchargements, N fois
opt-transfer-retry_site_to_site = Relancer les transferts échoués : de site à site, N fois
opt-transfer-check_free_space = Vérifier l'espace libre avant un téléchargement
opt-transfer-flash_on_complete = Faire clignoter la fenêtre à la fin du transfert
opt-transfer-remove_empty_folder_on_failure = Supprimer le dossier vide si l'envoi échoue
opt-transfer-follow_symbolic_links = Suivre les liens symboliques récursivement
opt-transfer-close_unused_connections = Fermer les connexions au serveur inutilisées pendant le transfert
opt-transfer-remove_failed_from_queue = Retirer les transferts échoués de la file d'attente
opt-transfer-stalled_seconds = Relancer un transfert si aucune donnée n'est transférée pendant N secondes
opt-transfer-no_mode_z_on_local_network = MODE Z : désactiver pour les serveurs du réseau local
opt-transfer-mode_z_level = MODE Z : niveau de compression
opt-transfer-no_speed_limit_on_local_network = Limites de vitesse : désactiver pour les serveurs du réseau local
opt-transfer-disk_buffer_kilobytes = Tampon disque (KB)
opt-transfer-measure_local_folders = Calculer la taille des dossiers locaux en arrière-plan
opt-transfer-run_after_transfer = Programme à lancer après chaque transfert
opt-transfer-run_after_transfer_arguments = Arguments du programme lancé après chaque transfert
opt-transfer-caption_transfer = Titre de la fenêtre pendant un transfert
opt-transfer-caption_site_to_site = Titre de la fenêtre pendant un transfert de site à site

## Filtres
opt-filters-ascii = Fichiers transférés comme texte (ASCII)
opt-filters-skiplist = Liste d'exclusion
opt-filters-skiplist_enabled = Activer la liste d'exclusion
opt-filters-skip_empty_files = Ignorer les fichiers de 0 octet
opt-filters-skip_empty_folders = Ignorer les dossiers vides
opt-filters-skipped_colour = Couleur des éléments ignorés
opt-filters-skip_when = Quand ignorer
opt-filters-priority = Liste de priorité
opt-filters-highlights = Mises en évidence
opt-filters-highlights_enabled = Activer les mises en évidence
opt-filters-selective = Jeux de transfert sélectif

## Règles de transfert de fichiers
opt-rules-rules = Règles de transfert de fichiers
opt-rules-no_match = Si aucune règle ne correspond
opt-rules-on_error = En cas d'erreur de transfert
opt-rules-ask_timeout_seconds = Après une question, attendre N secondes puis écraser (0 = attendre)
opt-rules-rollback_kb = Retour en arrière (KB) à la reprise d'un téléchargement
opt-rules-resume_binary_only = Ne reprendre que les fichiers transférés en mode binaire
opt-rules-request_size_and_date = Demander la taille et la date avant le transfert
opt-rules-preserve_date_upload = Conserver la date du fichier : envoi
opt-rules-preserve_date_download = Conserver la date du fichier : téléchargement
opt-rules-preserve_date_site_to_site = Conserver la date du fichier : de site à site

## Interface
opt-interface-theme = Thème
opt-interface-panes = Disposition : volets principaux
opt-interface-queue_and_status = Disposition : file d'attente et état
opt-interface-folder_tree = Disposition : arborescence des dossiers
opt-interface-queue_position = Position : file d'attente et état
opt-interface-graph_position = Position : graphique des transferts
opt-interface-list_style = Icônes de la liste des fichiers
opt-interface-break_menu_at = Couper les menus à (lignes)
opt-interface-speed_format = Format des vitesses
opt-interface-size_format = Format des tailles
opt-interface-show_left_tree = Afficher l'arborescence des dossiers de gauche
opt-interface-show_right_tree = Afficher l'arborescence des dossiers de droite
opt-interface-show_status = Afficher la fenêtre d'état
opt-interface-show_queue = Afficher la fenêtre de la file d'attente
opt-interface-show_raw_command_line = Afficher la ligne de commande directe
opt-interface-show_graph = Afficher le graphique
opt-interface-log_timestamps = Fenêtre d'état : horodatage
opt-interface-log_side_tags = Fenêtre d'état : étiquettes d'identification

## Couleurs
opt-colours-list_text = Liste des fichiers : texte
opt-colours-list_background = Liste des fichiers : arrière-plan
opt-colours-list_background_offline = Liste des fichiers : arrière-plan (hors ligne)
opt-colours-bar_active = Barre d'information : active
opt-colours-bar_normal = Barre d'information : normale
opt-colours-log_command = Fenêtre d'état : commande
opt-colours-log_reply_left = Fenêtre d'état : réponse du serveur de gauche
opt-colours-log_reply_right = Fenêtre d'état : réponse du serveur de droite
opt-colours-log_error = Fenêtre d'état : erreur
opt-colours-log_info = Fenêtre d'état : information
opt-colours-log_queue_completed = Fenêtre d'état : file d'attente terminée
opt-colours-log_url = Fenêtre d'état : URL
opt-colours-log_background = Fenêtre d'état : arrière-plan
opt-colours-progress_existing = Barre de progression : progression existante
opt-colours-progress_new = Barre de progression : nouvelle progression
opt-colours-progress_blend = Barre de progression : fondre avec le thème

## Explorateur de fichiers
opt-file_browser-sort_local = Tri par défaut : local
opt-file_browser-sort_local_descending = Tri par défaut : local, décroissant
opt-file_browser-sort_remote = Tri par défaut : distant
opt-file_browser-sort_remote_descending = Tri par défaut : distant, décroissant
opt-file_browser-autosize_file_columns = Ajuster automatiquement les colonnes de la liste des fichiers
opt-file_browser-autosize_queue_columns = Ajuster automatiquement les colonnes de la file d'attente
opt-file_browser-folders_first = Regrouper les dossiers en haut
opt-file_browser-links_after_folders = Regrouper les liens symboliques vers des dossiers sous les dossiers ordinaires
opt-file_browser-full_row_select = Sélection de la ligne entière
opt-file_browser-grid_lines = Quadrillage
opt-file_browser-tree_auto_expand = Arborescence des dossiers : développer automatiquement les dossiers
opt-file_browser-tree_double_click = Arborescence des dossiers : double-clic pour changer de dossier
opt-file_browser-show_hidden_local = Explorateur local : afficher les fichiers, dossiers et lecteurs cachés
opt-file_browser-show_hidden_remote = Panneau des sites : afficher les fichiers cachés (noms commençant par un point)
opt-file_browser-folders_in_selection_size = Compter les dossiers dans la taille de la sélection
opt-file_browser-delete_to_bin = Mettre à la corbeille les fichiers locaux supprimés

## Polices
opt-fonts-application = Police : application
opt-fonts-file_list = Police : liste des fichiers
opt-fonts-status = Police : fenêtre d'état
opt-fonts-queue = Police : fenêtre de la file d'attente
opt-fonts-graph = Police : graphique

## Graphique
opt-graph-clear_on_connect = Effacer le graphique à la connexion
opt-graph-monitor = Graphique : surveillance
opt-graph-scale = Graphique : valeurs de l'échelle
opt-graph-no_hint = Graphique : désactiver l'infobulle
opt-graph-grid = Graphique : style de la grille
opt-graph-kind = Graphique : type
opt-graph-maximum_kbps = Graphique : valeur maximale (KB/s)
opt-graph-colour_transfer = Couleur du graphique : transfert
opt-graph-colour_text = Couleur du graphique : texte
opt-graph-colour_grid = Couleur du graphique : grille
opt-graph-colour_border = Couleur du graphique : bordure
opt-graph-colour_graph_background = Couleur du graphique : arrière-plan du tracé
opt-graph-colour_background = Couleur du graphique : arrière-plan

## Réglages par défaut des sites
opt-site-list_command = Commande de liste
opt-site-list_parameters = Paramètres de liste
opt-site-cache_directories = Mettre les dossiers en cache
opt-site-cache_refresh_on_transfer = Cache des dossiers : actualiser lors d'un transfert de fichiers
opt-site-cache_expiry_minutes = Cache des dossiers : expiration après N minutes (0 = jamais)
opt-site-character_encoding = Encodage des caractères
opt-site-strict_character_encoding = Encodage des caractères strict
opt-site-use_feat = Demander ses fonctions au serveur (FEAT)
opt-site-data_mode = Mode de la connexion de données
opt-site-passive_address = Adresse utilisée pour les connexions en mode passif
opt-site-use_active_address = Forcer une adresse IP personnalisée en mode actif
opt-site-resume_support = Prise en charge de la reprise
opt-site-resume_uploads_with_appe = Utiliser APPE pour reprendre les envois
opt-site-pret = Envoyer PRET avant les transferts
opt-site-mode_z_list = Compression (MODE Z) : liste
opt-site-mode_z_upload = Compression (MODE Z) : envoi
opt-site-mode_z_download = Compression (MODE Z) : téléchargement
opt-site-mode_z_site_to_site = Compression (MODE Z) : de site à site
opt-site-connect_timeout_seconds = Délai de connexion (secondes)
opt-site-retry_delay_seconds = Attente entre les tentatives (secondes)
opt-site-retry_count = Nombre de tentatives
opt-site-bind_address = Adresse IP locale à utiliser
opt-site-ident_user = Identifiant utilisateur Ident
opt-site-send_buffer = Taille du tampon TCP/IP : envoi
opt-site-receive_buffer = Taille du tampon TCP/IP : réception
opt-site-keep_alive = Envoyer des commandes de maintien de la connexion
opt-site-keep_alive_command = Maintien de la connexion : commande
opt-site-keep_alive_interval_seconds = Maintien de la connexion : intervalle (secondes)
opt-site-keep_alive_stop_after_minutes = Maintien de la connexion : arrêter après N minutes (0 = jamais)
opt-site-noop_during_transfer = Envoyer la commande NOOP pendant le transfert (déconseillé)
opt-site-noop_during_transfer_interval_seconds = NOOP pendant le transfert : intervalle (secondes)
opt-site-secure_listing = Liste des fichiers chiffrée
opt-site-secure_transfers = Transferts de fichiers chiffrés
opt-site-secure_site_to_site = Transferts de site à site chiffrés
opt-site-allow_clear_site_to_site = Autoriser le site à site en clair quand le chiffrement est impossible
opt-site-check_data_certificate = Vérifier le certificat des connexions de données
opt-site-clear_command_channel = Après l'authentification, repasser le canal de commandes en clair (CCC)
opt-site-tls_compression = TLS : utiliser la compression (obsolète)
opt-site-tls_ciphers = TLS : suites de chiffrement (obsolète)
opt-site-tls_minimum_version = TLS : version minimale du protocole
opt-site-download_limit_kbps = Limite de vitesse : téléchargement (KB/s, 0 = aucune)
opt-site-upload_limit_kbps = Limite de vitesse : envoi (KB/s, 0 = aucune)
opt-site-case_conversion_upload = Conversion de la casse des noms de fichiers : envoi
opt-site-case_conversion_download = Conversion de la casse des noms de fichiers : téléchargement
opt-site-case_conversion_site_to_site = Conversion de la casse des noms de fichiers : de site à site
opt-site-site_to_site_method = Méthode de site à site
opt-site-source_uses_active_mode = Site à site : comme source, utiliser le mode actif (PORT)
opt-site-target_uses_passive_mode = Site à site : comme destination, utiliser le mode passif (PASV)
opt-site-simultaneous_transfers = Transferts simultanés sur des connexions séparées
opt-site-use_skiplist = Utiliser la liste d'exclusion
opt-site-skiplist = Liste d'exclusion personnalisée
opt-site-transfer_rules = Règles de transfert de fichiers personnalisées
opt-site-synchronized_browsing = Activer la navigation synchronisée à la connexion
opt-site-http_url = Correspondance pour la copie d'URL : URL HTTP
opt-site-http_root_path = Correspondance pour la copie d'URL : chemin de la racine web du serveur
opt-site-sftp_version = SFTP : version du protocole
opt-site-sftp_compression = SFTP : activer la compression
opt-site-sftp_ciphers = SFTP : algorithmes de chiffrement personnalisés, dans l'ordre
opt-site-sftp_macs = SFTP : MACs personnalisés, dans l'ordre
opt-site-sftp_server = SFTP : programme serveur personnalisé
opt-site-kill_ghost_logins = Sur « trop de connexions », se reconnecter pour fermer les connexions fantômes

## Les valeurs possibles des réglages qui sont un choix
choice-active = Actif (PORT)
choice-always = Toujours
choice-announced = Telle qu'annoncée par le serveur
choice-ansi = ANSI
choice-ascii = Texte (ASCII)
choice-ask = Demander
choice-attributes = Attributs
choice-auto = Automatique
choice-automatic = Transferts automatiques
choice-beta = Bêta
choice-binary = Binaire
choice-both = Les deux
choice-bottom = En bas
choice-bytes = Octets
choice-continuously = En continu
choice-copy = Copier
choice-custom = Personnalisé
choice-cwd = CWD
choice-dark = Sombre
choice-date = Date
choice-details = Détails
choice-direct = Directe (FXP)
choice-disconnect = Déconnecter
choice-dotted = Pointillé
choice-during-transfer = Pendant les transferts
choice-edit = Modifier
choice-execute = Ouvrir
choice-extension = Extension
choice-first-upper = Première lettre en majuscule
choice-group = Groupe
choice-hibernate = Mettre en veille prolongée
choice-horizontal = Horizontale
choice-idle = Ne rien faire
choice-indirect = Indirecte (par cet ordinateur)
choice-kilobits-per-second = kbit/s
choice-kilobytes = Kilooctets
choice-kilobytes-per-second = KB/s
choice-large-icons = Grandes icônes
choice-left = À gauche
choice-light = Clair
choice-line = Ligne
choice-list = LIST
choice-log-off = Fermer la session
choice-lower = Minuscules
choice-manual = Transferts manuels
choice-mlsd = MLSD
choice-move = Déplacer
choice-name = Nom
choice-never = Jamais
choice-no = Non
choice-none = Aucun
choice-noop = NOOP
choice-nothing = Rien
choice-off = Désactivé
choice-on = Activé
choice-open-both = Ouvrir les deux
choice-open-source = Ouvrir la source
choice-open-target = Ouvrir la destination
choice-overwrite = Écraser
choice-owner = Propriétaire
choice-passive = Passif (PASV)
choice-previous = Comme la dernière fois
choice-prompt = Demander
choice-pwd = PWD
choice-queue = Mettre en file
choice-quit = Quitter l'application
choice-refresh = Actualiser la liste
choice-rename = Renommer
choice-resume = Reprendre
choice-right = À droite
choice-shut-down = Éteindre l'ordinateur
choice-site-address = L'adresse du site
choice-size = Taille
choice-skip = Ignorer
choice-sleep = Mettre en veille
choice-small-icons = Petites icônes
choice-solid = Plein
choice-stable = Stable
choice-stat-l = STAT -l
choice-system = Comme le système
choice-three-d = 3D
choice-tls10 = TLS 1.0
choice-tls11 = TLS 1.1
choice-tls12 = TLS 1.2
choice-tls13 = TLS 1.3
choice-top = En haut
choice-transfer = Transférer
choice-under-queue = Sous la file d'attente
choice-under-status = Sous la fenêtre d'état
choice-upload = Envoyer
choice-upper = Majuscules
choice-use-rules = Appliquer les règles
choice-utf8 = UTF-8
choice-v2 = 2
choice-v3 = 3
choice-v4 = 4
choice-v5 = 5
choice-v6 = 6
choice-vertical = Verticale
choice-view = Afficher
choice-while-connected = Tant que connecté
choice-yes = Oui

# Là où un choix a, pour un réglage précis, un autre sens qu'ailleurs.
choice-updates-web_proxy-direct = Connexion directe
choice-interface-list_style-list = Liste
choice-graph-kind-solid = Plein

# The editors of rules, skip list and highlights.
choice-any = Indifférent
choice-smaller = Plus petit
choice-equal = Égal
choice-larger = Plus grand
choice-different = Différent
choice-older = Plus ancien
choice-newer = Plus récent
choice-download = Téléchargement
choice-site-to-site = De site à site
choice-file-name = Nom du fichier
choice-folder-name = Nom du dossier
choice-file-path = Chemin du fichier
choice-folder-path = Chemin du dossier
prefs-rules-size = Taille à destination
prefs-rules-date = Date à destination
prefs-rules-transfer = Transfert
prefs-rules-action = Action
prefs-rules-add = Ajouter une règle
prefs-skip-pattern = Masque
prefs-skip-compare = Comparer avec
prefs-skip-add = Ajouter une entrée
prefs-highlight-colour = Couleur
prefs-highlight-add = Ajouter une mise en évidence
prefs-up = Monter
prefs-down = Descendre
