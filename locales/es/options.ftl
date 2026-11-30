# La ventana Preferencias: sus propios textos, los nombres de sus secciones y una
# etiqueta para cada ajuste. Las etiquetas son las que usa FlashFXP cuando tiene una.

prefs-title = Preferencias
prefs-search = Buscar opciones
prefs-nothing-found = Ninguna opción coincide con la búsqueda.
prefs-apply = Aplicar
prefs-restore-defaults = Restaurar valores predeterminados
prefs-structured-hint = Por ahora se edita como texto. Un valor no válido no se guarda.
prefs-invalid = Este valor no es válido: { $reason }
prefs-saved = Preferencias guardadas.
prefs-add-line = Uno por línea
prefs-proxy-name = Nombre
prefs-proxy-add = Añadir un proxy
prefs-proxy-type = Tipo
prefs-proxy-ask = Pedir la contraseña al conectar
prefs-proxy-vault-locked = El almacén está bloqueado: las contraseñas de proxy escritas no se han guardado.
prefs-proxy-password-hint = dejar en blanco para conservar la guardada

## Secciones
prefs-section-general = General
prefs-section-behaviour = Opciones
prefs-section-actions = Acciones
prefs-section-confirmations = Confirmaciones
prefs-section-updates = Actualizaciones
prefs-section-logging = Registro
prefs-section-sounds = Eventos de sonido
prefs-section-view_edit = Ver y editar archivos
prefs-section-connection = Conexión
prefs-section-ident = Ident
prefs-section-proxies = Proxy
prefs-section-sftp = Cifrado SFTP
prefs-section-transfer = Transferencia
prefs-section-filters = Filtros
prefs-section-rules = Reglas de transferencia de archivos
prefs-section-interface = Interfaz
prefs-section-colours = Colores
prefs-section-file_browser = Explorador de archivos
prefs-section-fonts = Fuentes
prefs-section-graph = Gráfico
prefs-section-site = Valores predeterminados de los sitios

## Grupos de las opciones por sitio
prefs-group-listing = Listado
prefs-group-data = Conexión de datos
prefs-group-connection = Conexión
prefs-group-keep_alive = Mantener la conexión
prefs-group-encryption = Cifrado
prefs-group-transfer = Transferencia
prefs-group-browsing = Navegación
prefs-group-sftp = SFTP
prefs-group-glftpd = glftpd

## General
opt-general-anonymous_email = Dirección de correo para FTP anónimo
opt-general-status_line_limit = Límite de líneas de la ventana de estado de la sesión
opt-general-quick_connect_history = Sitios de conexión rápida que se conservan en el historial
opt-general-default_download_folder = Carpeta de descarga predeterminada
opt-general-use_last_working_folder = Usar la última carpeta de trabajo
opt-general-restore_queue_dialog = Cola: mostrar el diálogo de restaurar cola al iniciar
opt-general-autosave_queue_on_change = Cola: guardar automáticamente al cambiar
opt-general-autosave_queue_on_exit = Cola: guardar automáticamente al salir
opt-general-language = Idioma
opt-general-unlock_from_keyring = Guardar la contraseña maestra en el almacén de credenciales del sistema

## Opciones
opt-behaviour-minimize_to_tray = Minimizar a la bandeja del sistema
opt-behaviour-tab_switches_lists = La tecla Tab cambia entre las listas de archivos (estilo v2.x)
opt-behaviour-extended_tray_tooltip = Ventana de información ampliada en el icono de la bandeja
opt-behaviour-activate_on_connect = Activar la ventana al conectar
opt-behaviour-popup_login_messages = Ventana emergente para los mensajes de inicio de sesión
opt-behaviour-open_site_manager_on_startup = Abrir el Gestor de sitios al iniciar
opt-behaviour-start_with_transfer_status = Iniciar con el estado de errores/transferencias
opt-behaviour-remember_last_site = Recordar el último sitio usado en el Gestor de sitios
opt-behaviour-enter_folder_after_create = Entrar en la carpeta después de crearla
opt-behaviour-semicolon_separates_raw_commands = Interpretar ; como separador de comandos directos
opt-behaviour-quick_connect_in_history = Incluir los sitios de conexión rápida en el historial
opt-behaviour-reveal_password = Seguridad: mostrar la contraseña al seleccionar su campo
opt-behaviour-screen_reader_caption = Título de la barra de tareas apto para lectores de pantalla
opt-behaviour-single_colour_icon = Usar un icono de aplicación de un solo color

## Acciones
opt-actions-drag_drop = Arrastrar y soltar
opt-actions-drag_from_system = Arrastrar y soltar desde el gestor de archivos
opt-actions-local_to_local = Arrastrar y soltar: de local a local
opt-actions-double_click_local = Doble clic: listado de archivos local
opt-actions-double_click_remote = Doble clic: listado de archivos remoto
opt-actions-double_click_queue = Doble clic: lista de la cola
opt-actions-enter_local = Tecla Intro: listado de archivos local
opt-actions-enter_remote = Tecla Intro: listado de archivos remoto
opt-actions-clipboard_monitor = Monitor de URL del portapapeles
opt-actions-clipboard_auto_transfer = Portapapeles: transferencia automática

## Confirmaciones
opt-confirmations-delete = Eliminar archivos/carpetas
opt-confirmations-move_items = Mover archivos/carpetas
opt-confirmations-clear_queue = Vaciar la cola
opt-confirmations-delete_queue_items = Eliminar elementos de la cola
opt-confirmations-exit_with_queue = Salir con la cola no vacía
opt-confirmations-exit_during_transfer = Salir durante una transferencia
opt-confirmations-save_site_changes = Guardar los cambios de un sitio en el Gestor de sitios
opt-confirmations-delete_saved_queue = Eliminar una cola en el diálogo de restaurar cola

## Actualizaciones
opt-updates-check_automatically = Buscar actualizaciones automáticamente
opt-updates-check_every_days = Buscar cada N días
opt-updates-channel = Tipo de versión
opt-updates-web_proxy = Búsqueda de actualizaciones: tipo de conexión
opt-updates-web_proxy_address = Búsqueda de actualizaciones: dirección del proxy
opt-updates-web_proxy_port = Búsqueda de actualizaciones: puerto del proxy
opt-updates-web_proxy_user = Búsqueda de actualizaciones: usuario del proxy

## Registro
opt-logging-enabled = Activar el registro global
opt-logging-session_folders = Guardar los registros en carpetas únicas por sesión
opt-logging-keep_logs = Número de registros que se guardan en disco (0 = sin límite)
opt-logging-limit_megabytes = Limitar el tamaño del registro de sesión (MB)
opt-logging-folder = Carpeta de registros
opt-logging-session = Registro: sesión
opt-logging-uploads = Registro: subidas
opt-logging-downloads = Registro: descargas
opt-logging-site_to_site = Registro: de sitio a sitio
opt-logging-successful = Registrar transferencias de archivos: correctas
opt-logging-failed = Registrar transferencias de archivos: fallidas
opt-logging-skipped = Registrar transferencias de archivos: omitidas
opt-logging-summary = Registrar transferencias de archivos: resumen

## Eventos de sonido
opt-sounds-enabled = Activar los eventos de sonido
opt-sounds-connect = Sonido: conexión
opt-sounds-disconnect = Sonido: desconexión
opt-sounds-connection_lost = Sonido: conexión perdida
opt-sounds-queue_complete = Sonido: cola completada
opt-sounds-error = Sonido: error
opt-sounds-file_exists = Sonido: el archivo ya existe
opt-sounds-keep_alive_sent = Sonido: comando para mantener la conexión enviado
opt-sounds-transfer_error = Sonido: error de transferencia
opt-sounds-schedule_start = Sonido: inicio de la programación
opt-sounds-schedule_end = Sonido: fin de la programación
opt-sounds-search_completed = Sonido: búsqueda de archivos en el servidor completada
opt-sounds-space_calculated = Sonido: cálculo del espacio en el servidor completado
opt-sounds-edit_uploaded = Sonido: subida de la edición remota completada

## Ver y editar archivos
opt-view_edit-viewer = Visor de archivos predeterminado
opt-view_edit-editor = Editor de archivos predeterminado
opt-view_edit-on_save = Edición remota: acción predeterminada al guardar
opt-view_edit-show_active_edits = Mostrar la ventana de ediciones activas al editar un archivo
opt-view_edit-remember_history = Recordar el historial de ediciones
opt-view_edit-history_includes_uploads = Incluir las subidas en el historial de ediciones
opt-view_edit-backup_before_upload = Crear una copia de seguridad del archivo original al subir
opt-view_edit-temporary_folder = Carpeta para los archivos que se ven o editan

## Conexión
opt-connection-quality_of_service = QoS respetuoso con la red
opt-connection-limit_active_ports = Modo activo (PORT): limitar el intervalo de puertos locales
opt-connection-active_port_minimum = Modo activo: puerto más bajo
opt-connection-active_port_maximum = Modo activo: puerto más alto
opt-connection-active_address = Forzar el modo activo a usar esta dirección IP
opt-connection-active_address_only_when_needed = Usar esta IP solo en conexiones SSL/TLS o a puertos distintos del 21
opt-connection-listing_cache_megabytes = Memoria para los listados en caché (MB)
opt-connection-nat_workaround = Sortear los routers que reescriben los comandos FTP

## Ident
opt-ident-enabled = Activar Ident
opt-ident-only_while_connecting = Ident: activar solo al conectar
opt-ident-user = Ident: ID de usuario
opt-ident-system = Ident: sistema
opt-ident-port = Ident: puerto

## Proxy
opt-proxies-profiles = Servidores proxy
opt-proxies-default_profile = Servidor proxy predeterminado

## Cifrado SFTP
opt-sftp-ciphers = Cifrados de SFTP, en orden
opt-sftp-macs = MACs de SFTP, en orden
opt-sftp-no_compression_on_local_network = Compresión SFTP: desactivar en transferencias por la red local

## Transferencia
opt-transfer-mode = Modo de transferencia (predeterminado)
opt-transfer-smart_mode = Usar la gestión inteligente del modo cuando se selecciona automático
opt-transfer-on_complete = Al completar la transferencia (predeterminado)
opt-transfer-retry_failed_before_completing = Al completar la transferencia: reiniciar y reintentar antes las transferencias fallidas
opt-transfer-confirm_completion_action = Al completar la transferencia: mostrar confirmación
opt-transfer-retry_at_bottom = Reintentar transferencias fallidas: moverlas antes al final de la cola
opt-transfer-retry_uploads = Reintentar transferencias fallidas: subidas, N veces
opt-transfer-retry_downloads = Reintentar transferencias fallidas: descargas, N veces
opt-transfer-retry_site_to_site = Reintentar transferencias fallidas: de sitio a sitio, N veces
opt-transfer-check_free_space = Comprobar el espacio libre antes de descargar
opt-transfer-flash_on_complete = Hacer parpadear la ventana al completar la transferencia
opt-transfer-remove_empty_folder_on_failure = Eliminar la carpeta vacía si falla la subida
opt-transfer-follow_symbolic_links = Seguir los enlaces simbólicos de forma recursiva
opt-transfer-close_unused_connections = Cerrar las conexiones al servidor no usadas durante la transferencia
opt-transfer-remove_failed_from_queue = Quitar de la cola las transferencias fallidas
opt-transfer-stalled_seconds = Reiniciar una transferencia si no se transfieren datos durante N segundos
opt-transfer-no_mode_z_on_local_network = MODE Z: desactivar para servidores de la red local
opt-transfer-mode_z_level = MODE Z: nivel de compresión
opt-transfer-no_speed_limit_on_local_network = Límites de velocidad: desactivar para servidores de la red local
opt-transfer-disk_buffer_kilobytes = Búfer de disco (KB)
opt-transfer-measure_local_folders = Medir el tamaño de las carpetas locales en segundo plano
opt-transfer-run_after_transfer = Programa que se ejecuta después de cada transferencia
opt-transfer-run_after_transfer_arguments = Argumentos del programa que se ejecuta después de cada transferencia
opt-transfer-caption_transfer = Título de la ventana durante una transferencia
opt-transfer-caption_site_to_site = Título de la ventana durante una transferencia de sitio a sitio

## Filtros
opt-filters-ascii = Archivos transferidos como texto (ASCII)
opt-filters-skiplist = Lista de omisión
opt-filters-skiplist_enabled = Activar la lista de omisión
opt-filters-skip_empty_files = Omitir archivos de 0 bytes
opt-filters-skip_empty_folders = Omitir carpetas vacías
opt-filters-skipped_colour = Color de los elementos omitidos
opt-filters-skip_when = Cuándo omitir
opt-filters-priority = Lista de prioridad
opt-filters-highlights = Resaltados
opt-filters-highlights_enabled = Activar los resaltados
opt-filters-selective = Conjuntos de transferencia selectiva

## Reglas de transferencia de archivos
opt-rules-rules = Reglas de transferencia de archivos
opt-rules-no_match = Si ninguna regla coincide
opt-rules-on_error = Si hay un error de transferencia
opt-rules-ask_timeout_seconds = Al preguntar, esperar N segundos y sobrescribir (0 = esperar)
opt-rules-rollback_kb = KB que se retroceden al reanudar descargas
opt-rules-resume_binary_only = Reanudar solo los archivos transferidos en modo binario
opt-rules-request_size_and_date = Pedir tamaño/fecha antes de transferir
opt-rules-preserve_date_upload = Conservar la fecha del archivo: subida
opt-rules-preserve_date_download = Conservar la fecha del archivo: descarga
opt-rules-preserve_date_site_to_site = Conservar la fecha del archivo: de sitio a sitio

## Interfaz
opt-interface-theme = Tema
opt-interface-panes = Disposición: paneles principales
opt-interface-queue_and_status = Disposición: cola y estado
opt-interface-folder_tree = Disposición: árbol de carpetas
opt-interface-queue_position = Posición: cola y estado
opt-interface-graph_position = Posición: gráfico de transferencia
opt-interface-list_style = Iconos de la lista de archivos
opt-interface-break_menu_at = Dividir los menús a partir de (líneas)
opt-interface-speed_format = Formato de velocidad
opt-interface-size_format = Formato de tamaño
opt-interface-show_left_tree = Mostrar el árbol de carpetas izquierdo
opt-interface-show_right_tree = Mostrar el árbol de carpetas derecho
opt-interface-show_status = Mostrar la ventana de estado
opt-interface-show_queue = Mostrar la ventana de la cola
opt-interface-show_raw_command_line = Mostrar la línea de comandos directos
opt-interface-show_graph = Mostrar el gráfico
opt-interface-log_timestamps = Ventana de estado: marcas de tiempo
opt-interface-log_side_tags = Ventana de estado: etiquetas de identificación

## Colores
opt-colours-list_text = Listado de archivos: texto
opt-colours-list_background = Listado de archivos: fondo
opt-colours-list_background_offline = Listado de archivos: fondo (sin conexión)
opt-colours-bar_active = Barra de información: activa
opt-colours-bar_normal = Barra de información: normal
opt-colours-log_command = Ventana de estado: comando
opt-colours-log_reply_left = Ventana de estado: respuesta del servidor izquierdo
opt-colours-log_reply_right = Ventana de estado: respuesta del servidor derecho
opt-colours-log_error = Ventana de estado: error
opt-colours-log_info = Ventana de estado: información
opt-colours-log_queue_completed = Ventana de estado: cola completada
opt-colours-log_url = Ventana de estado: URL
opt-colours-log_background = Ventana de estado: fondo
opt-colours-progress_existing = Barra de progreso: progreso existente
opt-colours-progress_new = Barra de progreso: progreso nuevo
opt-colours-progress_blend = Barra de progreso: fundir con el tema

## Explorador de archivos
opt-file_browser-sort_local = Orden predeterminado: local
opt-file_browser-sort_local_descending = Orden predeterminado: local, descendente
opt-file_browser-sort_remote = Orden predeterminado: remoto
opt-file_browser-sort_remote_descending = Orden predeterminado: remoto, descendente
opt-file_browser-autosize_file_columns = Ajustar automáticamente las columnas de la lista de archivos
opt-file_browser-autosize_queue_columns = Ajustar automáticamente las columnas de la lista de la cola
opt-file_browser-folders_first = Agrupar las carpetas arriba
opt-file_browser-links_after_folders = Agrupar las carpetas de enlace simbólico debajo de las carpetas normales
opt-file_browser-full_row_select = Seleccionar la fila completa
opt-file_browser-grid_lines = Líneas de cuadrícula
opt-file_browser-tree_auto_expand = Árbol de carpetas: expandir las carpetas automáticamente
opt-file_browser-tree_double_click = Árbol de carpetas: doble clic para cambiar de carpeta
opt-file_browser-show_hidden_local = Explorador local: mostrar archivos, carpetas y unidades ocultos
opt-file_browser-show_hidden_remote = Panel de sitios: mostrar archivos ocultos (nombres que empiezan por un punto)
opt-file_browser-folders_in_selection_size = Contar las carpetas en el tamaño de la selección
opt-file_browser-delete_to_bin = Enviar a la papelera los archivos locales eliminados

## Fuentes
opt-fonts-application = Fuente: aplicación
opt-fonts-file_list = Fuente: listado de archivos
opt-fonts-status = Fuente: ventana de estado
opt-fonts-queue = Fuente: ventana de la cola
opt-fonts-graph = Fuente: gráfico

## Gráfico
opt-graph-clear_on_connect = Borrar el gráfico al conectar
opt-graph-monitor = Gráfico: supervisar
opt-graph-scale = Gráfico: valores de la escala
opt-graph-no_hint = Gráfico: desactivar la ventana de información
opt-graph-grid = Gráfico: estilo de la cuadrícula
opt-graph-kind = Gráfico: tipo
opt-graph-maximum_kbps = Gráfico: valor máximo (KB/s)
opt-graph-colour_transfer = Color del gráfico: transferencia
opt-graph-colour_text = Color del gráfico: texto
opt-graph-colour_grid = Color del gráfico: cuadrícula
opt-graph-colour_border = Color del gráfico: borde
opt-graph-colour_graph_background = Color del gráfico: fondo del gráfico
opt-graph-colour_background = Color del gráfico: fondo

## Valores predeterminados de los sitios
opt-site-list_command = Comando de listado
opt-site-list_parameters = Parámetros del listado
opt-site-cache_directories = Guardar las carpetas en caché
opt-site-cache_refresh_on_transfer = Caché de carpetas: actualizar al transferir archivos
opt-site-cache_expiry_minutes = Caché de carpetas: caduca tras N minutos (0 = nunca)
opt-site-character_encoding = Codificación de caracteres
opt-site-strict_character_encoding = Codificación de caracteres estricta
opt-site-use_feat = Preguntar al servidor sus funciones (FEAT)
opt-site-data_mode = Modo de la conexión de datos
opt-site-passive_address = Dirección usada para las conexiones en modo pasivo
opt-site-use_active_address = Forzar una dirección IP personalizada en modo activo
opt-site-resume_support = Admite reanudación
opt-site-resume_uploads_with_appe = Usar APPE para reanudar subidas
opt-site-pret = Enviar PRET antes de las transferencias
opt-site-mode_z_list = Compresión (MODE Z): listado
opt-site-mode_z_upload = Compresión (MODE Z): subida
opt-site-mode_z_download = Compresión (MODE Z): descarga
opt-site-mode_z_site_to_site = Compresión (MODE Z): de sitio a sitio
opt-site-connect_timeout_seconds = Tiempo de espera de conexión (segundos)
opt-site-retry_delay_seconds = Espera entre intentos (segundos)
opt-site-retry_count = Número de reintentos
opt-site-bind_address = Dirección IP local a usar
opt-site-ident_user = ID de usuario de Ident
opt-site-send_buffer = Tamaño del búfer TCP/IP: envío
opt-site-receive_buffer = Tamaño del búfer TCP/IP: recepción
opt-site-keep_alive = Enviar comandos para mantener la conexión activa
opt-site-keep_alive_command = Mantener la conexión: comando
opt-site-keep_alive_interval_seconds = Mantener la conexión: intervalo (segundos)
opt-site-keep_alive_stop_after_minutes = Mantener la conexión: parar tras N minutos (0 = nunca)
opt-site-noop_during_transfer = Enviar el comando NOOP durante la transferencia (no recomendado)
opt-site-noop_during_transfer_interval_seconds = NOOP durante la transferencia: intervalo (segundos)
opt-site-secure_listing = Listado de archivos cifrado
opt-site-secure_transfers = Transferencias de archivos cifradas
opt-site-secure_site_to_site = Transferencias de sitio a sitio cifradas
opt-site-allow_clear_site_to_site = Permitir transferencias de sitio a sitio sin cifrar cuando cifrar es imposible
opt-site-check_data_certificate = Comprobar el certificado de las conexiones de datos
opt-site-clear_command_channel = Tras iniciar sesión, usar el canal de comandos sin cifrar (CCC)
opt-site-tls_compression = TLS: usar compresión (obsoleto)
opt-site-tls_ciphers = TLS: cifrados (obsoleto)
opt-site-tls_minimum_version = TLS: versión mínima del protocolo
opt-site-download_limit_kbps = Límite de velocidad: descarga (KB/s, 0 = sin límite)
opt-site-upload_limit_kbps = Límite de velocidad: subida (KB/s, 0 = sin límite)
opt-site-case_conversion_upload = Mayúsculas/minúsculas en nombres de archivo: subida
opt-site-case_conversion_download = Mayúsculas/minúsculas en nombres de archivo: descarga
opt-site-case_conversion_site_to_site = Mayúsculas/minúsculas en nombres de archivo: de sitio a sitio
opt-site-site_to_site_method = Método de sitio a sitio
opt-site-source_uses_active_mode = Sitio a sitio: como origen, usar el modo activo (PORT)
opt-site-target_uses_passive_mode = Sitio a sitio: como destino, usar el modo pasivo (PASV)
opt-site-simultaneous_transfers = Transferencias simultáneas por conexiones separadas
opt-site-use_skiplist = Usar la lista de omisión
opt-site-skiplist = Lista de omisión personalizada
opt-site-transfer_rules = Reglas de transferencia de archivos personalizadas
opt-site-synchronized_browsing = Activar la navegación sincronizada al conectar
opt-site-http_url = Asignación para copiar URL: URL HTTP
opt-site-http_root_path = Asignación para copiar URL: ruta raíz web del servidor
opt-site-sftp_version = SFTP: versión del protocolo
opt-site-sftp_compression = SFTP: activar la compresión
opt-site-sftp_ciphers = SFTP: cifrados personalizados, en orden
opt-site-sftp_macs = SFTP: MACs personalizados, en orden
opt-site-sftp_server = SFTP: programa de servidor personalizado
opt-site-kill_ghost_logins = Ante «demasiadas conexiones», iniciar sesión de nuevo para cerrar las antiguas

## Las alternativas de los ajustes que son una elección
choice-active = Activo (PORT)
choice-always = Siempre
choice-announced = Como lo anuncia el servidor
choice-ansi = ANSI
choice-ascii = Texto (ASCII)
choice-ask = Preguntar
choice-attributes = Atributos
choice-auto = Automático
choice-automatic = Transferencias automáticas
choice-beta = Beta
choice-binary = Binario
choice-both = Ambos
choice-bottom = Abajo
choice-bytes = Bytes
choice-continuously = Continuamente
choice-copy = Copiar
choice-custom = Personalizado
choice-cwd = CWD
choice-dark = Oscuro
choice-date = Fecha
choice-details = Detalles
choice-direct = Directo (FXP)
choice-disconnect = Desconectar
choice-dotted = Punteado
choice-during-transfer = Durante las transferencias
choice-edit = Editar
choice-execute = Abrir
choice-extension = Extensión
choice-first-upper = Primera letra en mayúscula
choice-group = Grupo
choice-hibernate = Hibernar
choice-horizontal = Horizontal
choice-idle = No hacer nada
choice-indirect = Indirecto (a través de este equipo)
choice-kilobits-per-second = kbit/s
choice-kilobytes = Kilobytes
choice-kilobytes-per-second = KB/s
choice-large-icons = Iconos grandes
choice-left = Izquierda
choice-light = Claro
choice-line = Línea
choice-list = LIST
choice-log-off = Cerrar sesión
choice-lower = Minúsculas
choice-manual = Transferencias manuales
choice-mlsd = MLSD
choice-move = Mover
choice-name = Nombre
choice-never = Nunca
choice-no = No
choice-none = Ninguno
choice-noop = NOOP
choice-nothing = Nada
choice-off = Desactivado
choice-on = Activado
choice-open-both = Abrir ambos
choice-open-source = Abrir el origen
choice-open-target = Abrir el destino
choice-overwrite = Sobrescribir
choice-owner = Propietario
choice-passive = Pasivo (PASV)
choice-previous = Como la última vez
choice-prompt = Preguntar
choice-pwd = PWD
choice-queue = Encolar
choice-quit = Salir de la aplicación
choice-refresh = Actualizar el listado
choice-rename = Renombrar
choice-resume = Reanudar
choice-right = Derecha
choice-shut-down = Apagar
choice-site-address = La dirección del sitio
choice-size = Tamaño
choice-skip = Omitir
choice-sleep = Suspender
choice-small-icons = Iconos pequeños
choice-solid = Sólido
choice-stable = Estable
choice-stat-l = STAT -l
choice-system = Como el sistema
choice-three-d = 3D
choice-tls10 = TLS 1.0
choice-tls11 = TLS 1.1
choice-tls12 = TLS 1.2
choice-tls13 = TLS 1.3
choice-top = Arriba
choice-transfer = Transferir
choice-under-queue = Debajo de la cola
choice-under-status = Debajo de la ventana de estado
choice-upload = Subir
choice-upper = Mayúsculas
choice-use-rules = Usar las reglas
choice-utf8 = UTF-8
choice-v2 = 2
choice-v3 = 3
choice-v4 = 4
choice-v5 = 5
choice-v6 = 6
choice-vertical = Vertical
choice-view = Ver
choice-while-connected = Mientras hay conexión
choice-yes = Sí

# Donde una alternativa significa, para un ajuste concreto, algo distinto de lo habitual.
choice-updates-web_proxy-direct = Conexión directa
choice-interface-list_style-list = Lista
choice-graph-kind-solid = Relleno

# The editors of rules, skip list and highlights.
choice-any = Cualquiera
choice-smaller = Más pequeño
choice-equal = Igual
choice-larger = Más grande
choice-different = Distinto
choice-older = Más antiguo
choice-newer = Más reciente
choice-download = Descarga
choice-site-to-site = De sitio a sitio
choice-file-name = Nombre del archivo
choice-folder-name = Nombre de la carpeta
choice-file-path = Ruta del archivo
choice-folder-path = Ruta de la carpeta
prefs-rules-size = Tamaño en el destino
prefs-rules-date = Fecha en el destino
prefs-rules-transfer = Transferencia
prefs-rules-action = Acción
prefs-rules-add = Añadir una regla
prefs-skip-pattern = Máscara
prefs-skip-compare = Comparar con
prefs-skip-add = Añadir una entrada
prefs-highlight-colour = Color
prefs-highlight-add = Añadir un resaltado
prefs-up = Subir
prefs-down = Bajar
