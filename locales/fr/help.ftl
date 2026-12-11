# Le guide du menu Aide : des rubriques générales, puis une explication pour chaque option
# des préférences et des sites.

menu-help-guide = Guide
help-title = Guide de LightFXP
help-search = Rechercher dans le guide
help-nothing-found = Rien dans le guide ne correspond à la recherche.
help-topics = Rubriques
help-options = Options, section par section
help-site-options-note = Ce sont les valeurs de départ de chaque site. Dans le Gestionnaire de sites, chacune peut être modifiée pour un seul site ; un site qui laisse une option sur « Global » suit ce qui est réglé ici.

## Rubriques générales

help-topic-start = Premiers pas
help-topic-start-p1 = La fenêtre comporte deux panneaux côte à côte. Chaque panneau affiche soit les fichiers de cet ordinateur, soit ceux d'un site. En dessous se trouvent la file d'attente, avec ce qui attend d'être transféré, et la fenêtre d'état, avec le dialogue entre le programme et les sites.
help-topic-start-p2 = Pour vous connecter, saisissez une adresse dans la barre du haut (par exemple ftp://host, ftpes://host pour le FTP chiffré, ftps://host pour le TLS implicite, sftp://host) puis appuyez sur Connecter. Les sites que vous utilisez souvent sont conservés dans le Gestionnaire de sites, avec leur mot de passe dans un coffre chiffré. Chaque panneau a aussi un bouton Connecter qui propose les sites enregistrés : l'un comme l'autre peut donc afficher un site.
help-topic-start-p3 = Double-cliquez sur un dossier pour y entrer ; la ligne ".." en haut ramène au dossier parent. Le chemin du panneau peut aussi être saisi. Le bouton droit de la souris sur un fichier ouvre le menu de tout ce qu'on peut en faire. Un clic sur l'en-tête d'une colonne trie la liste selon cette colonne ; un autre clic inverse l'ordre.

help-topic-transfers = Transférer des fichiers
help-topic-transfers-p1 = Sélectionnez des fichiers ou des dossiers dans un panneau et choisissez Transférer : ils vont dans le dossier affiché dans l'autre panneau. Entre cet ordinateur et un site, c'est un envoi ou un téléchargement ; entre deux sites, c'est un transfert de site à site. Mettre en file les ajoute à la file d'attente sans démarrer.
help-topic-transfers-p2 = Une ligne peut aussi être glissée d'un panneau à l'autre, et des fichiers peuvent être déposés sur la fenêtre depuis le gestionnaire de fichiers du système. Ce que fait un dépôt ou un double-clic se choisit dans Actions.
help-topic-transfers-p3 = Quand un fichier est déjà présent, les règles de transfert de fichiers décident : écraser, reprendre, ignorer ou demander, selon les tailles et les dates des deux fichiers. Un transfert qui échoue est relancé autant de fois que l'indiquent les préférences.

help-topic-fxp = Transferts de site à site (FXP)
help-topic-fxp-p1 = Avec un site dans chaque panneau, les fichiers passent directement d'un serveur à l'autre sans transiter par cet ordinateur. Un serveur écoute et l'autre s'y connecte ; le programme essaie la disposition demandée par les options du site puis, si elle est refusée, la disposition inverse.
help-topic-fxp-p2 = Les données entre les deux serveurs peuvent être chiffrées quand au moins l'un d'eux peut jouer le rôle de client TLS (SSCN ou CPSV, comme le peuvent glftpd, ProFTPD et DrFTPD). Quand aucun ne le peut, le transfert est refusé, sauf si le site l'autorise en clair.
help-topic-fxp-p3 = La méthode « Indirecte » fait au contraire passer les données par cet ordinateur : c'est plus lent, mais cela fonctionne entre deux sites quels qu'ils soient, y compris des sites SFTP.

help-topic-queue = La file d'attente
help-topic-queue-p1 = La file d'attente est traitée à partir du haut, un élément à la fois. Les éléments peuvent être déplacés, retirés, réessayés ou marqués comme échoués depuis leur menu. La file peut être enregistrée sous un nom puis rechargée, et elle est conservée d'une exécution du programme à la suivante si les préférences le demandent.
help-topic-queue-p2 = File d'attente > Planification fixe le jour et l'heure auxquels la file démarre d'elle-même, et ce qu'il faut faire quand elle est terminée. À la fin d'un transfert, le programme peut aussi se déconnecter, se fermer, mettre l'ordinateur en veille ou l'éteindre.

help-topic-tools = Outils
help-topic-tools-p1 = Comparer les dossiers sélectionne dans chaque panneau ce que l'autre n'a pas. Navigation synchronisée fait entrer les deux panneaux dans les dossiers et les en fait sortir en même temps. Rechercher des fichiers sur le serveur cherche des noms, des tailles et des dates sous un dossier d'un site, et Espace utilisé sur le serveur additionne ce que contient un dossier.
help-topic-tools-p2 = Afficher et Modifier ouvrent un fichier d'un site avec un programme de cet ordinateur ; un fichier modifié est renvoyé quand il est enregistré. Le menu Commandes contient vos propres commandes à envoyer à un site, et la ligne de commande directe, sous la fenêtre d'état, envoie tout ce qui y est saisi.

help-topic-security = Mots de passe et chiffrement
help-topic-security-p1 = Les mots de passe, les clés privées et les mots de passe de proxy sont conservés dans un coffre chiffré par un mot de passe maître ; rien de secret n'est écrit dans les fichiers de réglages. Le mot de passe maître peut être conservé dans le trousseau du système pour ne pas être demandé à chaque démarrage.
help-topic-security-p2 = Un certificat ou une clé d'hôte SSH inconnus sont présentés avec leur empreinte et doivent être approuvés une fois ; ils sont ensuite mémorisés avec le site. Une clé d'hôte qui change n'est jamais acceptée en silence.
help-topic-security-p3 = Les sites qui ne proposent qu'un chiffrement ancien (TLS 1.0 et 1.1, ou d'anciens chiffrements) ne sont joints qu'avec votre accord, et ce choix est conservé avec le site.

help-topic-settings = Préférences et options des sites
help-topic-settings-p1 = Outils > Préférences regroupe ce qui vaut pour tout le programme. Chaque option peut être retrouvée grâce au champ de recherche en haut de cette fenêtre, et chaque section peut être ramenée à ses valeurs d'origine.
help-topic-settings-p2 = Ce qui concerne la connexion à un serveur se règle site par site dans le Gestionnaire de sites. La section « Réglages par défaut des sites » des préférences donne les valeurs qu'un site utilise quand il laisse une option sur « Global ».
help-topic-settings-p3 = La suite de ce guide explique chaque option, dans l'ordre des préférences.

## Sections

help-section-general = Les choix de base : qui vous êtes pour les sites anonymes, où vont les téléchargements, la langue, et si la file d'attente est conservée d'une exécution à l'autre.
help-section-behaviour = Le comportement de la fenêtre : ce qu'elle fait au démarrage et à la connexion, l'icône de la zone de notification, et quelques habitudes du clavier.
help-section-actions = Ce que font un double-clic, la touche Entrée et un glisser-déposer dans chaque liste, et ce qui se passe quand l'adresse d'un fichier est copiée ailleurs sur l'ordinateur.
help-section-confirmations = Les actions qui demandent une confirmation avant d'être exécutées.
help-section-updates = Si le programme recherche une version plus récente, et à quelle fréquence. Il se contente de vous prévenir : il ne télécharge ni ne remplace jamais rien de lui-même.
help-section-logging = Ce qui est écrit dans des fichiers journaux sur le disque, à quel endroit, et ce qui en est conservé.
help-section-sounds = Un fichier son (WAV) pour chaque événement qui peut se produire pendant que vous ne regardez pas la fenêtre.
help-section-view_edit = Les programmes qui ouvrent les fichiers d'un site pour les afficher et les modifier, et ce qui se passe quand un fichier modifié est enregistré.
help-section-connection = Des réglages réseau qui valent pour toutes les connexions, surtout pour le mode actif (PORT), où c'est le serveur qui se connecte à cet ordinateur.
help-section-ident = Le petit service Ident que certains serveurs interrogent à la connexion pour connaître un nom d'utilisateur.
help-section-proxies = Les serveurs proxy par lesquels les connexions peuvent passer, et celui qui est utilisé quand un site n'en choisit pas.
help-section-sftp = Les algorithmes de chiffrement proposés aux serveurs SFTP.
help-section-transfer = Le déroulement des transferts : texte ou binaire, nouvelles tentatives, que faire quand tout est terminé, compression et vitesse.
help-section-filters = Les fichiers laissés de côté, ceux qui passent en premier, ceux qui sont envoyés comme texte et ceux qui sont affichés en couleur.
help-section-rules = Que faire quand un fichier à transférer se trouve déjà à sa destination, et comment sont gérées les reprises de transfert et les dates des fichiers.
help-section-interface = La disposition de la fenêtre et celles de ses parties qui sont affichées.
help-section-colours = Les couleurs des listes, de la fenêtre d'état et de la barre de progression. Une valeur vide garde la couleur du thème.
help-section-file_browser = Le tri et l'aspect des listes de fichiers, et la manière dont les suppressions locales sont faites.
help-section-fonts = La taille du texte dans chaque partie de la fenêtre. Seule la taille indiquée est utilisée ; la police est celle du programme.
help-section-graph = Le graphique de la vitesse de transfert au cours des dernières minutes : quand il est mis à jour et comment il est tracé.
help-section-site = Ce qui régit la connexion à un serveur : liste des fichiers, connexions de données, maintien de la connexion, chiffrement, détails des transferts.

## Général

help-general-anonymous_email = L'adresse e-mail envoyée comme mot de passe lors d'une connexion anonyme à un site. Les serveurs ne la demandent que par usage ; n'importe quelle adresse convient.
help-general-status_line_limit = Le nombre de lignes que garde la fenêtre d'état. Les lignes les plus anciennes sont supprimées quand la limite est atteinte.
help-general-quick_connect_history = Le nombre d'adresses saisies dans la barre de connexion qui sont mémorisées. Zéro n'en garde aucune.
help-general-default_download_folder = Le dossier de cet ordinateur affiché au démarrage du programme. Vide, c'est votre dossier personnel qui est utilisé.
help-general-use_last_working_folder = Démarrer dans le dossier de cet ordinateur qui était affiché à la dernière fermeture du programme, au lieu du dossier de téléchargement par défaut.
help-general-restore_queue_dialog = Quand la dernière exécution a laissé des éléments dans la file d'attente, demander au démarrage s'il faut les remettre, au lieu de les restaurer sans demander.
help-general-autosave_queue_on_change = Enregistrer la file d'attente sur le disque à chaque modification, pour que rien ne soit perdu si le programme ou l'ordinateur s'arrête de façon inattendue.
help-general-autosave_queue_on_exit = Enregistrer la file d'attente à la fermeture du programme. Si cette option et la précédente sont toutes deux désactivées, la file n'est pas conservée d'une exécution à l'autre.
help-general-language = La langue du programme. Elle change immédiatement, sans redémarrage.
help-general-unlock_from_keyring = Conserver le mot de passe maître du coffre dans le trousseau du système (le trousseau de clés sous Linux, Keychain sous macOS, Credential Manager sous Windows), pour que le coffre s'ouvre de lui-même quand votre session est ouverte.

## Options

help-behaviour-minimize_to_tray = Quand la fenêtre est réduite, elle quitte la barre des tâches pour une icône dans la zone de notification ; un clic sur l'icône la fait revenir. Sous Wayland, un programme ne peut pas masquer sa propre fenêtre : l'icône y reste visible tant que cette option est activée, et un clic ramène la fenêtre au premier plan. Si le bureau n'a pas de zone de notification, rien ne se passe.
help-behaviour-tab_switches_lists = La touche Tab passe d'une liste de fichiers à l'autre, comme dans les anciennes versions de FlashFXP, au lieu de parcourir tous les contrôles de la fenêtre.
help-behaviour-extended_tray_tooltip = L'icône de la zone de notification indique aussi ce qui est en cours de transfert, à quelle vitesse, et combien d'éléments attendent dans la file.
help-behaviour-activate_on_connect = Amener la fenêtre au premier plan quand la connexion à un site réussit.
help-behaviour-popup_login_messages = Afficher dans une fenêtre à part ce qu'un site dit à la connexion (son message d'accueil).
help-behaviour-open_site_manager_on_startup = Ouvrir le Gestionnaire de sites dès le démarrage du programme.
help-behaviour-start_with_transfer_status = Démarrer avec la fenêtre d'état sur la vue qui ne montre que les transferts et les erreurs, plutôt que tout le dialogue avec les sites.
help-behaviour-remember_last_site = À l'ouverture du Gestionnaire de sites, sélectionner le site auquel on s'est connecté en dernier.
help-behaviour-enter_folder_after_create = Après la création d'un nouveau dossier, y entrer.
help-behaviour-semicolon_separates_raw_commands = Dans la ligne de commande directe, un point-virgule sépare plusieurs commandes envoyées l'une après l'autre. Désactivez cette option pour envoyer des commandes qui contiennent un point-virgule.
help-behaviour-quick_connect_in_history = Mémoriser les adresses saisies dans la barre de connexion, pour pouvoir les choisir de nouveau.
help-behaviour-reveal_password = Afficher en clair le mot de passe d'un site tant que son champ est sélectionné dans le Gestionnaire de sites. Sinon, il reste masqué.
help-behaviour-screen_reader_caption = Placer le nom du site avant le nom du programme dans le titre de la fenêtre : c'est ce que les lecteurs d'écran annoncent en premier.
help-behaviour-single_colour_icon = Garder l'icône de la fenêtre toujours identique. Quand cette option est désactivée, l'icône porte un point qui indique ce que fait le programme : rouge hors ligne, orange connexion en cours, bleu connecté, vert transfert en cours. Tous les systèmes ne l'affichent pas.

## Actions

help-actions-drag_drop = Ce qui se passe quand des fichiers sont glissés d'un panneau à l'autre : les transférer immédiatement, les ajouter à la file d'attente, ou rien.
help-actions-drag_from_system = Ce qu'il advient des fichiers déposés sur la fenêtre depuis le gestionnaire de fichiers du système : les transférer vers le panneau où ils arrivent, les mettre en file, ou rien.
help-actions-local_to_local = Ce que fait un glisser-déposer quand les deux panneaux affichent des dossiers de cet ordinateur : déplacer les fichiers ou les copier.
help-actions-double_click_local = Ce que fait un double-clic sur un fichier de cet ordinateur : l'ouvrir, le transférer, le mettre en file, l'afficher ou le modifier. On entre toujours dans un dossier.
help-actions-double_click_remote = Ce que fait un double-clic sur un fichier d'un site : le transférer, le mettre en file, l'afficher ou le modifier, ou rien. On entre toujours dans un dossier.
help-actions-double_click_queue = Ce que fait un double-clic sur un élément de la file d'attente, par exemple afficher son dossier source ou son dossier de destination dans les panneaux.
help-actions-enter_local = Ce que fait la touche Entrée avec le fichier sélectionné dans une liste de cet ordinateur.
help-actions-enter_remote = Ce que fait la touche Entrée avec le fichier sélectionné dans une liste d'un site.
help-actions-clipboard_monitor = Surveiller le presse-papiers pour y repérer les adresses de fichiers d'un site (ftp://, ftpes://, ftps://, sftp://). Quand l'une d'elles est copiée n'importe où sur l'ordinateur, le programme se connecte, va dans le dossier et met le fichier en file. Activé, désactivé, ou tel que l'a laissé l'interrupteur du menu Outils. Le presse-papiers n'est lu que tant que cette option est activée.
help-actions-clipboard_auto_transfer = Lancer immédiatement le transfert d'une adresse copiée, au lieu de seulement l'ajouter à la file d'attente.

## Confirmations

help-confirmations-delete = Demander avant de supprimer des fichiers ou des dossiers.
help-confirmations-move_items = Demander avant de déplacer des fichiers ou des dossiers par glisser-déposer.
help-confirmations-clear_queue = Demander avant de vider la file d'attente.
help-confirmations-delete_queue_items = Demander avant de retirer des éléments de la file d'attente.
help-confirmations-exit_with_queue = Demander avant de fermer le programme alors que des éléments attendent dans la file.
help-confirmations-exit_during_transfer = Demander avant de fermer le programme pendant qu'un transfert est en cours.
help-confirmations-save_site_changes = Dans le Gestionnaire de sites, demander s'il faut enregistrer un site modifié avant de le quitter. Quand cette option est désactivée, les modifications sont enregistrées sans demander.
help-confirmations-delete_saved_queue = Demander avant de supprimer une file enregistrée de la liste des files.

## Mises à jour

help-updates-check_automatically = Rechercher de lui-même une version plus récente. Une fenêtre n'apparaît que s'il y en a une ; Aide > Rechercher des mises à jour lance la recherche à tout moment.
help-updates-check_every_days = Le nombre de jours entre une recherche automatique et la suivante, de 1 à 30.
help-updates-channel = Les versions prises en compte : seulement les versions stables, ou aussi les versions bêta.
help-updates-web_proxy = Comment la recherche atteint le web : directement, selon la configuration du système (les variables de proxy habituelles), ou par le proxy indiqué ci-dessous.
help-updates-web_proxy_address = Le nom d'hôte ou l'adresse du proxy web utilisé pour la recherche.
help-updates-web_proxy_port = Le port de ce proxy web.
help-updates-web_proxy_user = Le nom d'utilisateur pour ce proxy web, s'il en demande un.

## Journalisation

help-logging-enabled = Écrire des fichiers journaux sur le disque. Rien de ce qui suit n'a d'effet tant que cette option est désactivée.
help-logging-session_folders = Donner à chaque exécution du programme son propre dossier pour ses journaux, au lieu d'ajouter aux mêmes fichiers.
help-logging-keep_logs = Le nombre de journaux conservés sur le disque ; au-delà, les plus anciens sont supprimés. Zéro les garde tous.
help-logging-limit_megabytes = La taille maximale qu'un journal de session peut atteindre, en mégaoctets. Zéro ne fixe aucune limite.
help-logging-folder = L'endroit où les journaux sont écrits. Vide, c'est le dossier des journaux situé à côté des réglages qui est utilisé.
help-logging-session = Journaliser le dialogue avec les sites : commandes envoyées et réponses reçues. Les mots de passe ne sont jamais écrits.
help-logging-uploads = Tenir un journal des envois.
help-logging-downloads = Tenir un journal des téléchargements.
help-logging-site_to_site = Tenir un journal des transferts de site à site.
help-logging-successful = Dans les journaux des transferts, écrire les fichiers qui ont été transférés.
help-logging-failed = Dans les journaux des transferts, écrire les fichiers qui ont échoué, avec la raison.
help-logging-skipped = Dans les journaux des transferts, écrire les fichiers qui ont été ignorés, avec la raison.
help-logging-summary = À la fin de chaque file d'attente, écrire une ligne indiquant combien de fichiers ont été transférés, ont échoué et ont été ignorés.

## Événements sonores

help-sounds-enabled = Jouer les sons choisis ci-dessous. Quand cette option est désactivée, le programme reste silencieux quels que soient les fichiers indiqués.
help-sounds-connect = Le fichier WAV joué quand un panneau se connecte à un site. Vide pour aucun son.
help-sounds-disconnect = Le fichier WAV joué quand un panneau se déconnecte d'un site à votre demande.
help-sounds-connection_lost = Le fichier WAV joué quand une connexion se révèle perdue.
help-sounds-queue_complete = Le fichier WAV joué quand la file d'attente arrive à son terme.
help-sounds-error = Le fichier WAV joué quand quelque chose ne peut pas être fait.
help-sounds-file_exists = Le fichier WAV joué quand un fichier à transférer est déjà présent et qu'on vous demande quoi faire.
help-sounds-keep_alive_sent = Le fichier WAV joué chaque fois qu'une commande de maintien de la connexion est envoyée à un site.
help-sounds-transfer_error = Le fichier WAV joué quand un élément de la file d'attente échoue.
help-sounds-schedule_start = Le fichier WAV joué quand une file planifiée démarre.
help-sounds-schedule_end = Le fichier WAV joué quand une file planifiée est arrêtée parce que son temps est écoulé.
help-sounds-search_completed = Le fichier WAV joué quand une recherche sur un serveur se termine.
help-sounds-space_calculated = Le fichier WAV joué quand le calcul de l'espace utilisé sur un serveur est terminé.
help-sounds-edit_uploaded = Le fichier WAV joué quand un fichier modifié ici a été renvoyé sur son site.

## Afficher et modifier les fichiers

help-view_edit-viewer = Le programme qui ouvre un fichier pour l'afficher. Vide, c'est le programme que le système associe au fichier qui est utilisé ; « internal » utilise la fenêtre de texte intégrée ; toute autre valeur est un programme à lancer, où %f représente le fichier.
help-view_edit-editor = Le programme qui ouvre un fichier pour le modifier, choisi de la même façon que la visionneuse.
help-view_edit-on_save = Ce qui se passe quand un fichier d'un site en cours de modification est enregistré par son éditeur : l'envoyer immédiatement, demander d'abord, ou seulement le marquer comme modifié.
help-view_edit-show_active_edits = Ouvrir la liste des fichiers en cours de modification chaque fois qu'un fichier est ouvert pour être modifié.
help-view_edit-remember_history = Mémoriser les fichiers de sites modifiés récemment, pour pouvoir les rouvrir depuis la liste.
help-view_edit-backup_before_upload = La première fois qu'un fichier modifié est renvoyé, garder sur le site une copie de l'original sous un autre nom.
help-view_edit-temporary_folder = L'endroit où sont gardés les fichiers des sites pendant qu'ils sont affichés ou modifiés. Vide, c'est le dossier temporaire du système qui est utilisé. Les copies sont supprimées à la fermeture du programme.

## Connexion

help-connection-quality_of_service = Marquer les paquets de chaque connexion comme données en masse, pour que les routeurs qui en tiennent compte laissent passer d'abord le trafic interactif (appels, jeux).
help-connection-limit_active_ports = En mode actif, n'écouter que sur les ports de la plage indiquée ci-dessous. Nécessaire quand un pare-feu ou un routeur ne redirige que certains ports vers cet ordinateur.
help-connection-active_port_minimum = Le port le plus bas utilisé pour le mode actif quand la plage est limitée.
help-connection-active_port_maximum = Le port le plus haut utilisé pour le mode actif quand la plage est limitée.
help-connection-active_address = L'adresse indiquée aux serveurs en mode actif, à la place de celle de cet ordinateur. En général, l'adresse publique de votre routeur, quand cet ordinateur se trouve derrière un routeur.
help-connection-active_address_only_when_needed = N'utiliser cette adresse que pour les connexions qu'un routeur ne peut pas corriger de lui-même : celles qui sont chiffrées et celles vers un autre port que le 21. Les connexions non chiffrées vers le port 21 sont en général réécrites par le routeur.
help-connection-listing_cache_megabytes = La quantité de mémoire que peuvent occuper les listes des dossiers déjà visités. Quand elle est pleine, les plus anciennes sont oubliées.

## Ident

help-ident-enabled = Répondre aux requêtes Ident sur cet ordinateur. Certains serveurs lui demandent qui se connecte, et attendent ou refusent en l'absence de réponse.
help-ident-only_while_connecting = Ne répondre que pendant l'établissement d'une connexion, et rester fermé le reste du temps.
help-ident-user = Le nom d'utilisateur donné dans la réponse.
help-ident-system = Le nom du système d'exploitation donné dans la réponse, en général UNIX.
help-ident-port = Le port sur lequel le service écoute. Le port standard est le 113, que seul un administrateur peut ouvrir sur de nombreux systèmes.

## Proxy

help-proxies-profiles = Les serveurs proxy par lesquels les connexions peuvent passer : SOCKS 4, 4a et 5, HTTP CONNECT et les types de proxy FTP de FlashFXP. Leurs mots de passe sont conservés dans le coffre.
help-proxies-default_profile = Le proxy utilisé par les adresses saisies dans la barre de connexion et par les sites qui laissent ce choix aux préférences. « Aucun » se connecte directement.

## Chiffrement SFTP

help-sftp-ciphers = Les algorithmes de chiffrement proposés aux serveurs SFTP, par ordre de préférence. Les noms que le programme ne connaît pas sont ignorés ; une liste vide utilise les valeurs par défaut.
help-sftp-macs = Les algorithmes d'intégrité (MACs) proposés aux serveurs SFTP, par ordre de préférence.
help-sftp-no_compression_on_local_network = Ne pas compresser les connexions SFTP vers les serveurs du réseau local, où la compression ne fait que coûter du temps.

## Transfert

help-transfer-mode = Comment les fichiers sont envoyés : Binaire les envoie octet par octet, ASCII convertit les fins de ligne des fichiers texte, Automatique choisit ASCII pour les noms de fichiers listés dans Filtres et binaire pour tout le reste.
help-transfer-smart_mode = En mode Automatique, quand un site refuse un transfert en mode texte, le fichier est renvoyé en binaire, et cette connexion reste en binaire.
help-transfer-on_complete = Ce que fait le programme quand la file d'attente est terminée : rien, se déconnecter, se fermer, ou bien mettre l'ordinateur en veille, le mettre en veille prolongée, fermer la session ou l'éteindre.
help-transfer-retry_failed_before_completing = Avant d'exécuter cette action, relancer une fois de plus les transferts qui ont échoué.
help-transfer-confirm_completion_action = Afficher un compte à rebours avant d'exécuter cette action, pour qu'elle puisse être annulée.
help-transfer-retry_at_bottom = Un transfert qui a échoué passe en bas de la file d'attente avant d'être relancé, pour ne pas retarder les autres.
help-transfer-retry_uploads = Le nombre de nouvelles tentatives pour un envoi qui a échoué. Zéro ne réessaie pas.
help-transfer-retry_downloads = Le nombre de nouvelles tentatives pour un téléchargement qui a échoué. Zéro ne réessaie pas.
help-transfer-retry_site_to_site = Le nombre de nouvelles tentatives pour un transfert de site à site qui a échoué. Zéro ne réessaie pas.
help-transfer-check_free_space = Avant un téléchargement, vérifier que le disque a assez de place pour le fichier, et ne pas le lancer dans le cas contraire.
help-transfer-flash_on_complete = Faire en sorte que la fenêtre attire l'attention dans la barre des tâches quand la file d'attente est terminée.
help-transfer-remove_empty_folder_on_failure = Quand tous les envois vers un nouveau dossier ont échoué, supprimer le dossier qui avait été créé pour eux et qui est resté vide.
help-transfer-follow_symbolic_links = Lors du transfert d'un dossier, entrer aussi dans les dossiers vers lesquels pointent des liens. Désactivé, les liens sont laissés de côté.
help-transfer-close_unused_connections = Tant qu'un élément n'utilise qu'un seul des deux sites connectés, fermer la connexion à l'autre. Elle est rouverte au besoin.
help-transfer-remove_failed_from_queue = Retirer de la file d'attente les transferts qui ont échoué, au lieu de les y laisser marqués comme échoués.
help-transfer-stalled_seconds = Quand aucune donnée ne circule pendant ce nombre de secondes, le transfert est arrêté puis repris là où il en était. Zéro attend indéfiniment.
help-transfer-no_mode_z_on_local_network = Ne pas compresser les transferts avec les serveurs du réseau local.
help-transfer-mode_z_level = Le niveau de compression des données en MODE Z, de 1 (le plus rapide) à 9 (le plus compact).
help-transfer-no_speed_limit_on_local_network = Ne pas appliquer les limites de vitesse aux serveurs du réseau local.
help-transfer-disk_buffer_kilobytes = La quantité d'un téléchargement accumulée en mémoire avant d'être écrite sur le disque, de 32 à 2048 KB. Des valeurs plus grandes écrivent moins souvent.
help-transfer-measure_local_folders = Additionner la taille d'un dossier de cet ordinateur pendant qu'il attend dans la file, pour que la file puisse indiquer la quantité à envoyer avant que le dossier soit ouvert.
help-transfer-run_after_transfer = Un programme lancé après chaque fichier transféré. Vide, rien n'est lancé.
help-transfer-run_after_transfer_arguments = Ce qui est passé à ce programme ; %f représente le fichier transféré.
help-transfer-caption_transfer = Le titre de la fenêtre pendant l'envoi ou le téléchargement d'un fichier. Il peut contenir des variables telles que le nom du fichier, le pourcentage accompli et la vitesse.
help-transfer-caption_site_to_site = Le titre de la fenêtre pendant un transfert de site à site.

## Filtres

help-filters-ascii = Les noms de fichiers (avec des caractères génériques, comme *.txt) que le mode Automatique envoie comme texte.
help-filters-skiplist = Les noms qui ne sont jamais transférés : fichiers, dossiers ou les deux, avec des caractères génériques. Ils apparaissent dans les listes dans la couleur des éléments ignorés.
help-filters-skiplist_enabled = Appliquer la liste d'exclusion. Désactivé, rien n'est ignoré à cause de son nom.
help-filters-skip_empty_files = Ne pas transférer les fichiers de 0 octet.
help-filters-skip_empty_folders = Ne pas créer à la destination les dossiers qui ne contiennent rien.
help-filters-skipped_colour = La couleur dans laquelle les listes affichent ce que la liste d'exclusion laisse de côté.
help-filters-skip_when = Quand la liste d'exclusion s'applique : à ce qui se trouve dans les dossiers transférés, à ce que vous choisissez à la main, ou aux deux.
help-filters-priority = Les noms transférés avant le reste de leur dossier, dans cet ordre : par exemple *.sfv et *.nfo en premier.
help-filters-highlights = Les noms affichés dans une couleur qui leur est propre dans les listes, avec des caractères génériques.
help-filters-highlights_enabled = Appliquer les mises en évidence.
help-filters-selective = Des jeux nommés de masques de fichiers. Un transfert peut être limité à un jeu, pour que seuls les fichiers correspondants soient envoyés.

## Règles de transfert de fichiers

help-rules-rules = Que faire quand un fichier se trouve déjà à sa destination. Chaque règle compare les tailles et les dates des deux fichiers, pour un type de transfert, et indique écraser, reprendre, ignorer ou demander. La première règle qui correspond est celle qui s'applique.
help-rules-no_match = Que faire quand aucune règle ne correspond.
help-rules-on_error = Que faire d'un fichier dont le transfert échoue : réessayer, l'ignorer, ou demander.
help-rules-ask_timeout_seconds = Quand le programme demande que faire d'un fichier existant et que personne ne répond dans ce nombre de secondes, le fichier est écrasé. Zéro attend une réponse.
help-rules-rollback_kb = À la reprise d'un téléchargement, revenir en arrière de ce nombre de kilooctets et les récupérer de nouveau, au cas où la fin du fichier partiel serait endommagée.
help-rules-resume_binary_only = Ne reprendre que les fichiers transférés en mode binaire. Les fichiers texte sont renvoyés depuis le début, car leur taille diffère d'un système à l'autre.
help-rules-request_size_and_date = Avant chaque transfert, demander au serveur la taille et la date exactes du fichier au lieu de se fier à la liste.
help-rules-preserve_date_upload = Donner aux fichiers envoyés la date qu'ils ont sur cet ordinateur, quand le serveur le permet.
help-rules-preserve_date_download = Donner aux fichiers téléchargés la date qu'ils ont sur le site.
help-rules-preserve_date_site_to_site = Après un transfert de site à site, donner au fichier la date qu'il a sur le site source, quand la destination le permet.

## Interface

help-interface-theme = Sombre, clair, ou celui que le système utilise.
help-interface-panes = Les deux panneaux de fichiers côte à côte ou l'un au-dessus de l'autre.
help-interface-queue_and_status = La file d'attente et la fenêtre d'état côte à côte ou l'une au-dessus de l'autre.
help-interface-folder_tree = L'arborescence des dossiers à côté de la liste des fichiers ou au-dessus.
help-interface-queue_position = La file d'attente et la fenêtre d'état sous les panneaux de fichiers ou au-dessus.
help-interface-graph_position = L'endroit où le graphique de vitesse est tracé : en bas de la fenêtre, sous la fenêtre d'état ou sous la file d'attente.
help-interface-list_style = L'aspect des listes de fichiers : détails avec toutes les colonnes, noms seuls, ou grandes icônes avec des lignes plus hautes.
help-interface-break_menu_at = Le nombre de sites que le menu Connecter d'un panneau énumère avant que le reste passe sous « Plus ».
help-interface-speed_format = L'unité dans laquelle les vitesses sont affichées, ou Automatique pour choisir celle qui convient.
help-interface-size_format = L'unité dans laquelle les tailles sont affichées, ou Automatique pour choisir celle qui convient.
help-interface-show_left_tree = Afficher l'arborescence des dossiers du panneau de gauche.
help-interface-show_right_tree = Afficher l'arborescence des dossiers du panneau de droite.
help-interface-show_status = Afficher la fenêtre d'état.
help-interface-show_queue = Afficher la file d'attente.
help-interface-show_raw_command_line = Afficher, sous la fenêtre d'état, la ligne où des commandes peuvent être saisies et envoyées à un site.
help-interface-show_graph = Afficher le graphique de vitesse.
help-interface-log_timestamps = Placer l'heure devant chaque ligne de la fenêtre d'état.
help-interface-log_side_tags = Placer devant chaque ligne de la fenêtre d'état une étiquette qui indique à quel panneau elle appartient : [L] ou [R].

## Couleurs

help-colours-list_text = La couleur des noms dans les listes de fichiers.
help-colours-list_background = L'arrière-plan des listes de fichiers.
help-colours-list_background_offline = L'arrière-plan d'un panneau qui n'est pas connecté.
help-colours-bar_active = La couleur du titre du panneau actif.
help-colours-bar_normal = La couleur du titre de l'autre panneau.
help-colours-log_command = Dans la fenêtre d'état, les commandes envoyées.
help-colours-log_reply_left = Dans la fenêtre d'état, les réponses du site du panneau de gauche.
help-colours-log_reply_right = Dans la fenêtre d'état, les réponses du site du panneau de droite.
help-colours-log_error = Dans la fenêtre d'état, les erreurs.
help-colours-log_info = Dans la fenêtre d'état, les informations du programme.
help-colours-log_queue_completed = Dans la fenêtre d'état, la ligne qui indique qu'une file d'attente est terminée.
help-colours-log_url = Dans la fenêtre d'état, les adresses.
help-colours-log_background = L'arrière-plan de la fenêtre d'état.
help-colours-progress_existing = Dans la barre de progression, la partie qu'un fichier repris avait déjà.
help-colours-progress_new = Dans la barre de progression, la partie transférée maintenant.
help-colours-progress_blend = Mélanger la couleur de la barre de progression à celle du thème, pour qu'elle ne ressorte pas trop.

## Explorateur de fichiers

help-file_browser-sort_local = La colonne selon laquelle les listes de cet ordinateur sont triées à leur ouverture.
help-file_browser-sort_local_descending = Trier les listes de cet ordinateur du dernier au premier.
help-file_browser-sort_remote = La colonne selon laquelle les listes des sites sont triées à leur ouverture.
help-file_browser-sort_remote_descending = Trier les listes des sites du dernier au premier.
help-file_browser-autosize_file_columns = Donner aux colonnes des listes de fichiers la largeur de leur contenu. Désactivé, elles gardent la largeur que vous leur donnez.
help-file_browser-autosize_queue_columns = Donner aux colonnes de la file d'attente la largeur de leur contenu.
help-file_browser-folders_first = Afficher les dossiers avant les fichiers, quel que soit l'ordre de tri.
help-file_browser-links_after_folders = Afficher les liens vers des dossiers juste après les dossiers, au lieu de les mêler aux fichiers.
help-file_browser-full_row_select = Marquer toute la ligne de ce qui est sélectionné, et pas seulement son nom.
help-file_browser-grid_lines = Tracer un trait sous chaque ligne des listes.
help-file_browser-tree_auto_expand = Dans l'arborescence des dossiers, un dossier dans lequel vous allez s'ouvre pour montrer les dossiers qu'il contient.
help-file_browser-tree_double_click = Dans l'arborescence des dossiers, un clic ne fait que sélectionner un dossier et deux y vont. Désactivé, un seul clic y va.
help-file_browser-show_hidden_local = Afficher les fichiers et dossiers cachés de cet ordinateur. Aussi dans le menu du bouton droit de la souris.
help-file_browser-show_hidden_remote = Afficher sur les sites les fichiers dont le nom commence par un point. Aussi dans le menu du bouton droit de la souris.
help-file_browser-folders_in_selection_size = Sous chaque liste, compter la taille des dossiers sélectionnés dans le total de la sélection (la taille que la liste donne pour le dossier lui-même, pas pour ce qu'il contient).
help-file_browser-delete_to_bin = Ce qui est supprimé dans un panneau de cet ordinateur va dans la corbeille du système au lieu d'être supprimé définitivement.

## Polices

help-fonts-application = La taille du texte des menus, des boutons et des fenêtres.
help-fonts-file_list = La taille du texte des listes de fichiers et des arborescences des dossiers.
help-fonts-status = La taille du texte de la fenêtre d'état.
help-fonts-queue = La taille du texte de la file d'attente.
help-fonts-graph = La taille des chiffres du graphique.

## Graphique

help-graph-clear_on_connect = Repartir d'un graphique vide à chaque connexion à un site.
help-graph-monitor = Quand la vitesse est relevée, une fois par seconde : en permanence, seulement pendant un transfert, ou seulement tant qu'une connexion est établie.
help-graph-scale = L'endroit où sont écrits les chiffres de l'échelle : à gauche, à droite, des deux côtés ou nulle part.
help-graph-no_hint = Ne pas afficher la vitesse sous le pointeur quand il passe sur le graphique.
help-graph-grid = Les lignes qui traversent le graphique : aucune, pleines ou en pointillé.
help-graph-kind = Comment la vitesse est tracée : une ligne, une surface pleine, ou une surface pleine avec une ombre.
help-graph-maximum_kbps = La vitesse que représente le haut du graphique. Zéro laisse le graphique choisir un chiffre rond au-dessus du relevé le plus élevé.
help-graph-colour_transfer = La couleur de la ligne ou de la surface de la vitesse.
help-graph-colour_text = La couleur des chiffres.
help-graph-colour_grid = La couleur des lignes de la grille.
help-graph-colour_border = La couleur de la bordure.
help-graph-colour_graph_background = L'arrière-plan du tracé lui-même.
help-graph-colour_background = L'arrière-plan autour du tracé.

## Réglages par défaut des sites

help-site-list_command = La commande qui demande à un serveur le contenu d'un dossier. Automatique choisit la meilleure que le serveur propose : MLSD quand elle existe, STAT -L sur glftpd (aucune connexion de données nécessaire), sinon LIST.
help-site-list_parameters = Ce qui est ajouté à la commande LIST, par exemple -al pour voir les fichiers cachés. Certains serveurs l'ignorent ou le refusent.
help-site-cache_directories = Mémoriser la liste des fichiers des dossiers déjà visités sur un site, pour qu'y revenir n'interroge pas de nouveau le serveur. Actualiser interroge toujours le serveur.
help-site-cache_refresh_on_transfer = Quand un fichier arrive dans un dossier qu'un panneau affiche, lister de nouveau ce dossier immédiatement.
help-site-cache_expiry_minutes = La durée pendant laquelle une liste mémorisée est tenue pour valable. Zéro la garde jusqu'à la fin de la connexion.
help-site-character_encoding = Comment les noms de fichiers du site sont lus : UTF-8, l'encodage local sur 8 bits, ou Automatique, qui demande UTF-8 au serveur quand il le propose.
help-site-use_feat = Demander au serveur ce qu'il sait faire (FEAT) après l'authentification. Ne désactivez cette option que pour les serveurs qui échouent sur cette commande.
help-site-data_mode = Comment les connexions de données sont établies. Passif : cet ordinateur se connecte au serveur, ce qui fonctionne derrière la plupart des routeurs. Actif : le serveur se connecte à cet ordinateur.
help-site-passive_address = L'adresse à laquelle vont les connexions passives : celle que le serveur annonce, l'adresse du site lui-même, ou Automatique, qui utilise l'adresse du site quand le serveur en annonce une qui ne peut pas être jointe d'ici.
help-site-use_active_address = En mode actif, indiquer à ce site l'adresse définie dans Connexion au lieu de celle de cet ordinateur.
help-site-resume_support = Si les transferts interrompus peuvent être repris sur ce site. Automatique le détermine auprès du serveur.
help-site-resume_uploads_with_appe = Reprendre un envoi interrompu avec la commande APPE, qui ajoute à la fin du fichier, au lieu de REST et STOR. Pour les serveurs qui n'acceptent pas REST pour les envois.
help-site-pret = Annoncer chaque transfert avec PRET avant de demander une connexion de données. Les serveurs dont les machines de transfert sont distinctes, comme DrFTPD, en ont besoin ; Automatique l'envoie quand le serveur le propose.
help-site-mode_z_list = Compresser les listes de dossiers (MODE Z) quand le serveur le peut.
help-site-mode_z_upload = Compresser les envois quand le serveur le peut.
help-site-mode_z_download = Compresser les téléchargements quand le serveur le peut.
help-site-mode_z_site_to_site = Compresser les transferts de site à site quand les deux serveurs le peuvent.
help-site-connect_timeout_seconds = Le temps d'attente d'une réponse du serveur avant d'abandonner la connexion.
help-site-retry_delay_seconds = Le temps d'attente avant une nouvelle tentative de connexion.
help-site-retry_count = Le nombre de nouvelles tentatives pour une connexion qui a échoué. Zéro abandonne au premier échec.
help-site-bind_address = L'adresse de cet ordinateur d'où partent les connexions, quand il en a plusieurs. Vide, c'est le système qui choisit.
help-site-ident_user = Le nom d'utilisateur donné à ce site par le service Ident, à la place de celui des préférences.
help-site-send_buffer = La taille du tampon d'envoi du système pour les connexions à ce site. La valeur par défaut garde celui du système.
help-site-receive_buffer = La taille du tampon de réception du système pour les connexions à ce site. La valeur par défaut garde celui du système.
help-site-keep_alive = Tant qu'une connexion est inactive, envoyer de temps en temps une commande au site pour qu'il ne vous déconnecte pas pour inactivité.
help-site-keep_alive_command = La commande envoyée pour rester connecté : NOOP, PWD, une liste, ou un changement de dossier.
help-site-keep_alive_interval_seconds = Le nombre de secondes entre une commande de maintien de la connexion et la suivante.
help-site-keep_alive_stop_after_minutes = Cesser d'envoyer des commandes de maintien de la connexion après ce nombre de minutes sans activité, et laisser le site déconnecter. Zéro ne s'arrête jamais.
help-site-noop_during_transfer = Envoyer NOOP sur la connexion de commandes pendant qu'un fichier est transféré, pour les routeurs qui ferment une connexion restée silencieuse pendant les longs transferts. Déconseillé : quelques serveurs le gèrent mal.
help-site-noop_during_transfer_interval_seconds = Le nombre de secondes entre ces NOOP.
help-site-secure_listing = Chiffrer la connexion de données des listes de dossiers, quand la connexion au site est chiffrée.
help-site-secure_transfers = Chiffrer la connexion de données des envois et des téléchargements, quand la connexion au site est chiffrée.
help-site-secure_site_to_site = Chiffrer les données qui circulent entre deux sites.
help-site-allow_clear_site_to_site = Quand aucun des deux sites ne peut chiffrer un transfert de site à site, envoyer les données en clair au lieu de refuser le transfert.
help-site-check_data_certificate = Vérifier que le certificat de chaque connexion de données est bien celui du site. Ne désactivez cette option que pour les serveurs qui utilisent un autre certificat pour les données.
help-site-clear_command_channel = Après l'authentification chiffrée, envoyer de nouveau les commandes en clair (CCC), pour qu'un routeur placé entre les deux puisse lire où vont les connexions de données. L'authentification et les données restent chiffrées. Un serveur qui refuse garde tout chiffré.
help-site-tls_ciphers = Une liste de suites de chiffrement dans la notation d'OpenSSL, pour les anciens serveurs qui en exigent de particulières. La renseigner fait utiliser au site le moteur TLS hérité.
help-site-tls_minimum_version = La version de TLS la plus ancienne acceptée de ce site. Les versions antérieures à 1.2 ne sont plus sûres et utilisent le moteur TLS hérité.
help-site-download_limit_kbps = La vitesse maximale des téléchargements depuis ce site, en KB par seconde. Zéro ne fixe aucune limite.
help-site-upload_limit_kbps = La vitesse maximale des envois vers ce site, en KB par seconde. Zéro ne fixe aucune limite.
help-site-case_conversion_upload = Changer la casse des noms de fichiers lors de leur envoi : tout en minuscules, tout en majuscules, première lettre en majuscule, ou tels quels.
help-site-case_conversion_download = Changer la casse des noms de fichiers lors de leur téléchargement.
help-site-case_conversion_site_to_site = Changer la casse des noms de fichiers dans les transferts de site à site.
help-site-site_to_site_method = Directe envoie les données d'un serveur directement à l'autre. Indirecte les fait passer par cet ordinateur : c'est plus lent, mais cela fonctionne entre deux sites quels qu'ils soient.
help-site-source_uses_active_mode = Quand ce site est la source d'un transfert de site à site, c'est lui qui se connecte à l'autre (PORT) au lieu d'écouter.
help-site-target_uses_passive_mode = Quand ce site est la destination d'un transfert de site à site, c'est lui qui écoute (PASV) au lieu de se connecter.
help-site-use_skiplist = Appliquer la liste d'exclusion à ce site.
help-site-skiplist = Les noms ignorés sur ce site seulement, en plus de la liste d'exclusion générale.
help-site-transfer_rules = Des règles de transfert de fichiers pour ce site seulement, essayées avant les règles générales.
help-site-synchronized_browsing = Activer la navigation synchronisée dès la connexion à ce site : les deux panneaux entrent alors dans les dossiers et en sortent en même temps.
help-site-http_url = L'adresse web qui correspond à la racine web du site. Grâce à elle, « Copier l'URL » donne l'adresse web des fichiers situés sous ce dossier.
help-site-http_root_path = Le dossier du site que montre l'adresse web ci-dessus.
help-site-sftp_compression = Compresser la connexion SFTP. Cela aide sur les lignes lentes et coûte du temps sur les lignes rapides.
help-site-sftp_ciphers = Des algorithmes de chiffrement pour ce site seulement, par ordre de préférence, à la place de ceux des préférences.
help-site-sftp_macs = Des algorithmes d'intégrité pour ce site seulement, par ordre de préférence.
help-site-sftp_server = Le programme lancé sur le serveur pour SFTP, à la place de son sous-système standard. Pour les serveurs où sftp-server se trouve à un endroit inhabituel ou doit être exécuté via sudo.
help-site-kill_ghost_logins = Quand glftpd refuse une connexion parce que le compte est connecté trop de fois, se reconnecter en tant que "!user", ce qui fait fermer par le serveur les connexions de ce compte qui sont restées bloquées.
