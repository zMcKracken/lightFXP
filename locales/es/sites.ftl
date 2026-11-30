# SPDX-License-Identifier: GPL-3.0-or-later

sites-title = Gestor de sitios
sites-search-hint = Buscar sitios
sites-new-site = Nuevo sitio
sites-new-group = Nuevo grupo
sites-options-search-hint = Buscar opciones
sites-inherited = Heredado de { $from }
sites-legacy-warning = Este sitio usa un cifrado obsoleto que ya no se considera seguro.

## Sections

sites-section-general = General
sites-section-ftp = FTP
sites-section-tls = TLS
sites-section-transfer = Transferencia
sites-section-sftp = SFTP
sites-section-bookmarks = Marcadores

## General

sites-field-name = Nombre del sitio
sites-field-connection-type = Tipo de conexión
sites-conn-ftp = FTP (sin cifrar)
sites-conn-ftpes = FTP con TLS explícito (AUTH TLS)
sites-conn-ftps-implicit = FTP con TLS implícito
sites-conn-sftp = SFTP sobre SSH
sites-field-address = Dirección
sites-field-port = Puerto
sites-field-login-type = Tipo de acceso
sites-login-normal = Normal
sites-login-anonymous = Anónimo
sites-login-prompt = Pedir la contraseña
sites-login-key = Con clave
sites-field-user = Nombre de usuario
sites-field-password = Contraseña
sites-field-remote-path = Ruta remota
sites-field-local-path = Ruta local
sites-field-notes = Notas

## FTP

sites-field-list-command = Comando de listado
sites-list-auto = Detección automática
sites-field-data-mode = Modo de la conexión de datos
sites-data-global = Usar el ajuste global
sites-data-passive = Pasivo (PASV)
sites-data-active = Activo (PORT)

## TLS

sites-field-secure-listing = Listado de archivos cifrado
sites-field-secure-transfers = Transferencias de archivos cifradas
sites-field-secure-fxp = Transferencias de sitio a sitio cifradas

## Transfer

sites-field-fxp-method = Método de sitio a sitio
sites-fxp-direct = Directo (FXP)
sites-fxp-indirect = Indirecto (a través de este equipo)
sites-field-fxp-source-active = Como origen, usar el modo activo (PORT)
sites-field-fxp-target-passive = Como destino, usar el modo pasivo (PASV)

## Gestor de sitios con sitios guardados, y el almacén

sites-conn-ftpes-ssl = FTP con TLS explícito (AUTH SSL)
sites-login-agent = Clave guardada por un agente SSH
sites-field-addresses-hint = Una por línea: host o host:puerto
sites-field-account = Cuenta
sites-section-connection = Conexión
sites-global = Global ({ $value })
sites-custom = Personalizado
choice-yes = Sí
choice-no = No
sites-field-list-parameters = Parámetros del listado
sites-list-params-default = Ninguno
sites-list-params-hidden = Mostrar archivos ocultos (-al)
sites-list-params-custom = Parámetros personalizados
sites-field-passive-address = Dirección en modo pasivo
sites-passive-auto = Detección automática
sites-passive-site = Siempre la dirección del sitio
sites-passive-announced = Como lo anuncia el servidor
sites-field-appe = Usar APPE para reanudar subidas
sites-field-use-feat = Preguntar al servidor sus funciones (FEAT)
sites-field-pret = Enviar PRET antes de las transferencias
sites-pret-auto = Cuando el servidor lo necesita
sites-pret-always = Siempre
sites-pret-never = Nunca
sites-field-allow-clear-fxp = Permitir sitio a sitio sin cifrar cuando cifrar es imposible
sites-field-check-data-cert = Comprobar el certificado de las conexiones de datos
sites-field-tls-min = Versión mínima de TLS
sites-field-certificates = Certificado del servidor
sites-certificates-count = { $count } aceptados
sites-certificates-reset = Olvidar
sites-field-host-keys = Clave de host
sites-field-private-key = Clave privada
sites-field-connect-timeout = Tiempo de espera de conexión (segundos)
sites-field-retry-delay = Espera entre intentos (segundos)
sites-field-retry-count = Número de reintentos
sites-field-bind-address = Dirección IP local a usar
sites-delete = Eliminar
sites-delete-confirm = ¿Eliminar de verdad?
sites-duplicate = Duplicar
sites-none-selected = Selecciona un sitio o crea uno.
sites-saved = Guardado.
sites-unsaved = ¿Guardar los cambios de { $name }?
action-discard = Descartar
sites-group-note = Grupo: sus opciones se aplican a los sitios que contiene
sites-group-rename = Nombre del grupo
sites-error-name = Hace falta un nombre.
sites-error-address = El sitio necesita una dirección, como host o host:puerto.
sites-error-port = El puerto debe ser un número entre 1 y 65535.
sites-error-duplicate = Ese nombre ya está en uso ahí.
sites-error-storage = No se pudo guardar: { $reason }
sites-password-locked = Desbloquea el almacén para ver o guardar la contraseña
sites-password-no-vault = Crea el almacén para guardar una contraseña
vault-create-title = Crear el almacén
vault-unlock-title = Desbloquear el almacén
vault-explain = Las contraseñas se guardan cifradas bajo una única contraseña maestra. Si se olvida, no se pueden recuperar.
vault-master-password = Contraseña maestra
vault-repeat = Repítela
vault-create = Crear
vault-unlock = Desbloquear
vault-mismatch = Las dos contraseñas no coinciden.
vault-empty = La contraseña maestra no puede estar vacía.
vault-wrong = Contraseña maestra incorrecta.
password-title = Se necesita la contraseña
password-question = Contraseña para { $site }
vault-remember = Recordarla en el almacén de credenciales del sistema
