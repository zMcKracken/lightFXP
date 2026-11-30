# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

## Menus

menu-session = Sesión
menu-session-quick-connect = Conexión rápida…
menu-session-new = Nueva sesión
menu-session-exit = Salir
tray-show = Mostrar LightFXP
menu-sites = Sitios
menu-sites-manager = Gestor de sitios…
menu-sites-key-manager = Gestor de claves…
menu-sites-import = Importar sitios…
menu-queue = Cola
menu-queue-transfer = Transferir la cola
menu-queue-load = Cargar cola…
menu-queue-save = Guardar cola…
menu-queue-clear = Vaciar la cola
menu-commands = Comandos
menu-commands-raw = Comando directo…
menu-commands-edit = Editar comandos…
menu-tools = Herramientas
menu-tools-compare = Comparar carpetas
menu-tools-find = Buscar archivos en el servidor…
menu-tools-sync-browsing = Navegación sincronizada
menu-tools-schedule = Programación…
menu-tools-preferences = Preferencias…
menu-view = Ver
menu-view-theme-dark = Tema oscuro
menu-view-theme-light = Tema claro
menu-view-language = Idioma
menu-view-status = Ventana de estado
menu-view-queue = Ventana de la cola
menu-view-raw = Línea de comandos directos
menu-view-graph = Gráfico de transferencias
menu-view-left-tree = Árbol de carpetas izquierdo
menu-view-right-tree = Árbol de carpetas derecho
tree-expand = Mostrar las carpetas de { $name }
tree-collapse = Ocultar las carpetas de { $name }
menu-more = Más
log-view-session = Sesión
log-view-transfers = Transferencias y errores
graph-now = Velocidad ahora: { $speed }. Tope del gráfico: { $top }.
graph-hint = { $speed }, hace { $seconds } s
menu-help = Ayuda
menu-help-about = Acerca de { -brand }
menu-help-updates = Buscar actualizaciones…
updates-title = Actualizaciones
updates-checking = Buscando una versión más reciente…
updates-available = LightFXP { $version } está disponible. Esta es la { $running }.
updates-latest = Esta es la versión más reciente ({ $running }).
updates-failed = No se pudieron comprobar las actualizaciones: { $reason }
updates-open = Abrir la página de descarga

## Actions

action-ok = Aceptar
action-cancel = Cancelar
action-connect = Conectar
action-disconnect = Desconectar
action-abort = Abortar
action-refresh = Actualizar
action-transfer = Transferir
action-queue = Encolar
action-save = Guardar
action-close = Cerrar

## Toolbar

toolbar-quick-connect-hint = host:puerto o dirección ftp://, ftpes://, sftp://
transfer-mode = Modo de transferencia
transfer-mode-auto = Automático
transfer-mode-binary = Binario
transfer-mode-ascii = ASCII

## File panes

pane-local = Local
pane-queue = Cola
pane-status = Estado
pane-not-connected = Sin conexión
pane-secure = Conexión cifrada ({ $protocol })
pane-insecure = Conexión sin cifrar
pane-path-hint = Ruta de la carpeta
pane-summary = Carpetas: { $folders } · Archivos: { $files } · { $size }
pane-selected = { $count } seleccionados · { $size }
column-name = Nombre
column-size = Tamaño
column-modified = Modificado
column-permissions = Permisos
column-owner = Propietario

## Queue

queue-items =
    { $count ->
        [one] { $count } elemento en cola
       *[other] { $count } elementos en cola
    }
queue-column-route = Trayecto
queue-column-progress = Progreso
queue-kind-download = Descarga
queue-kind-upload = Subida
queue-kind-fxp = De sitio a sitio
queue-state-pending = En espera
queue-state-done = Completado
queue-state-failed = Fallido

## Status bar

status-idle = Inactivo
status-transferring = Transfiriendo { $name } a { $speed }

## Live session

queue-kind-copy = Copia local
action-up = Carpeta superior
action-delete = Eliminar
action-rename = Renombrar
action-new-folder = Nueva carpeta
action-show-hidden = Mostrar archivos ocultos
action-copy-url = Copiar URL
pane-connect = Conectar
pane-connect-hint = Elige qué muestra este panel: los archivos de este equipo o un sitio. Con un sitio en cada panel, los archivos pasan directamente de un sitio al otro (FXP).
pane-show-local = Archivos de este equipo
pane-no-sites = Aún no hay sitios guardados
about-description = Cliente FTP, FTPS, SFTP y de sitio a sitio (FXP)
about-version = Versión { $version }
about-licence = Software libre: puedes redistribuirlo y modificarlo según los términos de la GNU General Public License, versión 3 o posterior. Se distribuye sin garantía alguna.
files-delete-one = ¿Eliminar { $name }?
files-delete-many = ¿Eliminar los { $count } elementos seleccionados?
files-delete-note = Las carpetas se eliminan con todo su contenido.
files-delete-bin = Van a la papelera de este equipo.
files-rename-label = Nuevo nombre
files-new-folder-label = Nombre de la carpeta
raw-command-hint = Comando directo para el panel activo
toolbar-password-hint = Contraseña
certificate-title = Certificado desconocido
certificate-question = El servidor { $host } ha presentado un certificado que no es de confianza.
certificate-reason = Motivo: { $reason }
certificate-fingerprint = Huella SHA-256
certificate-trust = Confiar y conectar
encryption-title = Cifrado obsoleto
encryption-question = El servidor { $host } solo ofrece un cifrado que ya no se considera seguro.
encryption-explanation = No tiene versiones del protocolo ni cifrados en común con los que LightFXP usa de forma predeterminada. El motor heredado (OpenSSL) aún puede alcanzarlo con versiones de TLS y cifrados antiguos, que protegen peor lo que pasa por la conexión.
encryption-kept = La elección se guarda con el sitio: Gestor de sitios, TLS, versión mínima del protocolo.
encryption-once = La elección vale solo para esta conexión.
encryption-accept = Conectar de todos modos
hostkey-title = Clave de host desconocida
hostkey-question = El servidor SFTP { $host } ha presentado una clave de host que no se había visto antes.
hostkey-changed-title = La clave de host ha cambiado
hostkey-changed-text = La clave de host de { $host } no es la que se aceptó antes. Alguien podría estar interceptando la conexión, así que no se ha enviado nada. Si el sitio realmente cambió su clave, olvida la anterior en el Gestor de sitios y vuelve a conectar.
status-address-invalid = Dirección del sitio no válida: { $reason }

menu-queue-stop = Detener tras la transferencia actual
queue-kind-action = Acción
queue-state-skipped = Omitido
queue-remove = Quitar de la cola
queue-move-top = Mover al principio
queue-move-up = Subir
queue-move-down = Bajar
queue-move-bottom = Mover al final
queue-open-source = Abrir la carpeta de origen
queue-open-target = Abrir la carpeta de destino
queue-reset = Reintentar
queue-mark-failed = Marcar como fallido
queue-reset-all-failed = Reintentar todos los fallidos
queue-clear-failed = Quitar todos los fallidos
queue-confirm-remove =
    { $count ->
        [one] ¿Quitar este elemento de la cola?
       *[other] ¿Quitar { $count } elementos de la cola?
    }
queue-confirm-clear = ¿Quitar todo de la cola?
ask-title = El archivo ya existe
ask-question = { $name } ya está en el destino.
ask-source = Origen: { $size }
ask-target = Destino: { $size }
ask-timeout = Sin respuesta se sobrescribe tras { $seconds } s.
ask-overwrite = Sobrescribir
ask-resume = Reanudar
ask-rename = Renombrar el antiguo
ask-skip = Omitir

import-title = Importar desde FlashFXP
import-folder = Carpeta de datos de FlashFXP (la que contiene Sites.dat)
import-look = Examinar
import-go = Importar
import-found = Encontrados: { $sites } sitios, { $quick } conexiones rápidas, { $queues } colas.
import-done = Importados { $sites } sitios. { $passwords } contraseñas están ahora en el almacén.
import-no-vault = { $passwords } contraseñas no se han importado: el almacén está bloqueado o no existe. Desbloquéalo e importa de nuevo.
import-left-out = Omitido: { $name } ({ $reason })
import-not-understood = { $file }: ajustes aún no comprendidos y no importados: { $names }
import-queue-saved = Cola { $name } guardada entre las colas.
import-warning = FlashFXP guarda las contraseñas de una forma que cualquiera puede leer. Cuando todo esté aquí, elimina la copia de sus archivos.

proxy-password-title = Contraseña del proxy
proxy-password-question = El proxy { $proxy } pide su contraseña.

keys-title = Gestor de claves
keys-empty = Todavía no hay claves.
keys-locked = Las claves se guardan en el almacén: desbloquéalo, o créalo, para gestionarlas.
keys-name = Nombre
keys-kind = Tipo
keys-generate = Generar
keys-import = Importar
keys-file = Archivo de la clave
keys-passphrase = Frase de contraseña del archivo, si tiene
keys-public = Clave pública: copia esta línea en las claves autorizadas del sitio
keys-show-public = Mostrar clave pública
keys-name-taken = Ya existe una clave con este nombre.
keys-no-name = La clave necesita un nombre.
keys-done = La clave { $name } está en el almacén.

commands-title = Comandos personalizados
commands-command = Comando
commands-menu = Menú (niveles separados por /)
commands-shortcut = Atajo
commands-add = Añadir un comando
commands-unsupported = "{ $step }" en un comando personalizado aún no está disponible.
commands-run = Ejecutar

exit-title = ¿Salir de LightFXP?
exit-during-transfer = Hay una transferencia en curso: al salir ahora se interrumpe.
exit-with-queue = Todavía hay elementos en la cola.
exit-confirm = Salir

## Server file search

search-title = Buscar archivos en el servidor
search-site = Sitio: { $site }
search-name = Nombre
search-look-in = Buscar en
search-type = Tipo
search-type-all = Archivos y carpetas
search-type-files = Archivos
search-type-folders = Carpetas
search-size-least = Tamaño mínimo (KB)
search-size-most = Tamaño máximo (KB)
search-depth = Profundidad (0 = sin límite)
search-follow-links = Seguir los enlaces a carpetas
search-date = Modificado:
search-date-all = en cualquier momento
search-date-days = en los últimos días:
search-date-months = en los últimos meses:
search-date-between = entre
search-date-from = desde
search-date-to = hasta
search-start = Buscar
search-stop = Detener
search-looking = Buscando en { $folder }
search-ended = { $found } encontrados en { $folders } carpetas
search-ended-stopped = Detenida: { $found } encontrados en { $folders } carpetas
search-unreadable = { $count } carpetas no se pudieron listar
search-bad-number = Los tamaños, la profundidad y las cantidades deben ser números enteros.
search-bad-date = Las fechas se escriben como AAAA-MM-DD.
search-no-site = Conecta primero un panel a un sitio.
search-go-to = Ir a la carpeta
search-column-folder = Carpeta

## Schedule of the queue

schedule-title = Programar la cola
schedule-about = La cola se inicia sola en el momento indicado, siempre que LightFXP esté en ejecución.
schedule-start = Iniciar el
schedule-at = a las
schedule-on-complete = Al completar la transferencia
schedule-as-preferences = Como indican las preferencias
schedule-stop = Detener la cola si no se ha completado el
schedule-set = Programar
schedule-remove = Quitar la programación
schedule-in-force = La cola se inicia el { $date } a las { $time }
schedule-in-force-stop = y se detiene el { $date } a las { $time } si no ha terminado
schedule-none = Sin programación: la cola se inicia cuando la inicias.
schedule-bad-moment = Las fechas se escriben como AAAA-MM-DD y las horas como HH:MM.
schedule-stop-before-start = La cola no puede detenerse antes de iniciarse.

## View and edit

action-view = Ver
action-edit = Editar
menu-tools-edits = Archivos en edición…
menu-tools-clipboard = Monitor de direcciones copiadas
clipboard-title = Dirección copiada
clipboard-ask = Se ha copiado la dirección de un sitio y ambos paneles están en uso. ¿Conectar el panel derecho a esa dirección? Se dejará el sitio que muestra ahora.
clipboard-connect = Conectar el panel derecho
clipboard-ignore = Ignorar
clipboard-taken = Dirección copiada: { $address }
clipboard-queued = Dirección copiada: { $name } añadido a la cola
clipboard-not-found = Dirección copiada: { $name } no está
edits-title = Archivos en edición
edits-none = Ningún archivo de un sitio está abierto para verlo o editarlo.
edits-state-fetching = Obteniendo
edits-state-unchanged = Abierto
edits-state-changed = Modificado aquí
edits-state-uploading = Subiendo
edits-state-uploaded = Subido
edits-state-failed = Fallido
edits-upload = Subir
edits-open = Abrir
edits-forget = Olvidar
edits-history = Editados antes
edits-clear-history = Vaciar
edits-changed-title = Archivo modificado
edits-changed-question = { $name } se ha guardado. ¿Subirlo a { $site }?
edits-not-now = Ahora no
edits-site-gone = El panel ya no muestra { $site }: vuelve a conectarlo para subir.
edits-open-failed = No se pudo abrir: { $reason }
text-read-only = Solo lectura
text-not-text = No es texto: se muestra como se puede y no es editable aquí.
text-too-large = Demasiado grande para mostrarlo aquí.
text-unreadable = No se pudo leer el archivo.

## Space used on a server

menu-tools-space = Espacio usado en el servidor…
space-title = Espacio usado en el servidor
space-start-in = Empezar en
space-calculate = Calcular
space-total = { $files } archivos en { $folders } carpetas: { $size }
space-stopped = Detenido antes del final: las cifras son de lo que se ha contado.
space-files-here = (archivos en esta carpeta)
space-column-files = Archivos
space-column-folders = Carpetas
space-no-folder = Indica en qué carpeta empezar.
search-busy = Ya hay una búsqueda en curso en este sitio: espera a que termine o detenla.

## Queues kept as files

queue-restore-title = Cola de la última vez
queue-restore-question =
    { $count ->
        [one] La última vez quedó un elemento en la cola. ¿Volver a ponerlo?
       *[other] La última vez quedaron { $count } elementos en la cola. ¿Volver a ponerlos?
    }
queue-restore-yes = Restaurar
queue-restore-delete = Eliminarlos
queue-restore-later = Ahora no
queue-restore-delete-question = ¿Eliminar la cola que quedó de la última vez? No se puede deshacer.
queue-delete-saved-question = ¿Eliminar la cola guardada { $name }? No se puede deshacer.
queue-delete-saved-go = Eliminar
queue-save-title = Guardar cola
queue-save-name = Nombre
queue-save-empty = La cola está vacía: no hay nada que guardar.
queue-save-no-folder = Este perfil no se guarda en disco: no hay dónde guardar una cola.
queue-save-bad-name = Un nombre se compone de letras, cifras, espacios, puntos, guiones y guiones bajos.
queue-saved =
    { $count ->
        [one] Un elemento guardado como { $name }
       *[other] { $count } elementos guardados como { $name }
    }
queue-load-title = Cargar cola
queue-load-none = No hay colas guardadas.
queue-load-go = Cargar

## End of the queue, and the welcome of a site

completion-title = Cola completada
completion-question = { $action } en { $seconds } segundos.
completion-now = Hacerlo ahora
login-message-title = Mensaje de { $site }
