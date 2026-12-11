# La guía del menú Ayuda: temas generales y, después, una explicación para cada opción
# de las preferencias y de los sitios.

menu-help-guide = Guía
help-title = Guía de LightFXP
help-search = Buscar en la guía
help-nothing-found = Nada en la guía coincide con la búsqueda.
help-topics = Temas
help-options = Opciones, sección por sección
help-site-options-note = Estos son los valores de los que parte cada sitio. En el Gestor de sitios, cada uno de ellos puede cambiarse para un solo sitio; un sitio que deja una opción en «Global» sigue lo que se establece aquí.

## Temas generales

help-topic-start = Primeros pasos
help-topic-start-p1 = La ventana tiene dos paneles, uno al lado del otro. Cada panel muestra los archivos de este equipo o los archivos de un sitio. Debajo están la cola, con lo que espera a ser transferido, y la ventana de estado, con el diálogo entre el programa y los sitios.
help-topic-start-p2 = Para conectar, escribe una dirección en la barra superior (por ejemplo ftp://host, ftpes://host para FTP con cifrado, ftps://host para TLS implícito, sftp://host) y pulsa Conectar. Los sitios que usas a menudo se guardan en el Gestor de sitios, con su contraseña en un almacén cifrado. Cada panel tiene además un botón Conectar con los sitios guardados, de modo que cualquiera de los dos paneles puede mostrar un sitio.
help-topic-start-p3 = Haz doble clic en una carpeta para entrar en ella; la fila ".." de la parte superior lleva de vuelta a la carpeta superior. La ruta del panel también se puede escribir. El botón derecho del ratón sobre un archivo abre el menú con todo lo que se puede hacer con él. Un clic en el encabezado de una columna ordena la lista por esa columna; otro clic invierte el orden.

help-topic-transfers = Transferir archivos
help-topic-transfers-p1 = Selecciona archivos o carpetas en un panel y elige Transferir: van a la carpeta que muestra el otro panel. Entre este equipo y un sitio eso es una subida o una descarga; entre dos sitios es una transferencia de sitio a sitio. Encolar los añade a la cola sin iniciar la transferencia.
help-topic-transfers-p2 = También se puede arrastrar una fila de un panel al otro, y se pueden soltar archivos sobre la ventana desde el gestor de archivos del sistema. Lo que hace soltar o hacer doble clic se elige en Acciones.
help-topic-transfers-p3 = Cuando un archivo ya está en el destino, deciden las reglas de transferencia de archivos: sobrescribir, reanudar, omitir o preguntar, según los tamaños y las fechas de los dos archivos. Una transferencia que falla se vuelve a intentar tantas veces como indiquen las preferencias.

help-topic-fxp = Transferencias de sitio a sitio (FXP)
help-topic-fxp-p1 = Con un sitio en cada panel, los archivos viajan directamente de un servidor al otro sin pasar por este equipo. Un servidor escucha y el otro se conecta a él; el programa prueba la disposición que piden las opciones del sitio y, si se rechaza, la contraria.
help-topic-fxp-p2 = Los datos entre los dos servidores pueden cifrarse cuando al menos uno de ellos puede actuar como cliente TLS (SSCN o CPSV, como pueden hacerlo glftpd, ProFTPD y DrFTPD). Cuando ninguno puede, la transferencia se rechaza, salvo que el sitio permita que vaya sin cifrar.
help-topic-fxp-p3 = El método «Indirecto», en cambio, pasa los datos por este equipo: es más lento, pero funciona entre dos sitios cualesquiera, también los de SFTP.

help-topic-queue = La cola
help-topic-queue-p1 = La cola se procesa desde arriba, un elemento cada vez. Los elementos se pueden mover, quitar, reintentar o marcar como fallidos desde su menú. La cola se puede guardar con un nombre y volver a cargar, y se conserva de una ejecución a la siguiente si las preferencias así lo indican.
help-topic-queue-p2 = Cola > Programación fija un día y una hora para que la cola se inicie sola, y qué hacer cuando haya terminado. Cuando se completa una transferencia, el programa también puede desconectar, salir, o suspender o apagar el equipo.

help-topic-tools = Herramientas
help-topic-tools-p1 = Comparar carpetas selecciona en cada panel lo que el otro no tiene. Navegación sincronizada hace que ambos paneles entren y salgan de las carpetas a la vez. Buscar archivos en el servidor busca nombres, tamaños y fechas bajo una carpeta de un sitio, y Espacio usado en el servidor suma lo que contiene una carpeta.
help-topic-tools-p2 = Ver y Editar abren un archivo de un sitio con un programa de este equipo; un archivo que se ha editado se envía de vuelta cuando se guarda. El menú Comandos contiene comandos propios para enviar a un sitio, y la línea de comandos directos, debajo de la ventana de estado, envía cualquier cosa que se escriba.

help-topic-security = Contraseñas y cifrado
help-topic-security-p1 = Las contraseñas, las claves privadas y las contraseñas de proxy se guardan en un almacén cifrado con una contraseña maestra; nada secreto se escribe en los archivos de configuración. La contraseña maestra puede guardarse en el almacén de credenciales del sistema para que no se pida en cada inicio.
help-topic-security-p2 = Un certificado o una clave de host SSH que no se conoce se muestra con su huella y debe aprobarse una vez; después se recuerda con el sitio. Una clave de host que cambia nunca se acepta sin avisar.
help-topic-security-p3 = A los sitios que solo ofrecen cifrado antiguo (TLS 1.0 y 1.1, o cifrados antiguos) solo se accede después de que lo aceptes, y la elección se guarda con el sitio.

help-topic-settings = Preferencias y opciones de los sitios
help-topic-settings-p1 = Herramientas > Preferencias contiene lo que se aplica a todo el programa. Cualquier opción se puede encontrar con el cuadro de búsqueda de la parte superior de esa ventana, y cada sección se puede devolver a sus valores originales.
help-topic-settings-p2 = Lo que concierne a la conexión con un servidor se establece por sitio en el Gestor de sitios. La sección «Valores predeterminados de los sitios» de las preferencias da los valores que usa un sitio cuando deja una opción en «Global».
help-topic-settings-p3 = El resto de esta guía explica cada opción, en el orden de las preferencias.

## Secciones

help-section-general = Elecciones básicas: quién eres para los sitios anónimos, adónde van las descargas, el idioma y si la cola se conserva entre ejecuciones.
help-section-behaviour = Cómo se comporta la ventana: qué hace al iniciarse y al conectar, el icono de la bandeja y pequeñas costumbres del teclado.
help-section-actions = Qué hacen un doble clic, la tecla Intro y un arrastre en cada lista, y qué ocurre cuando se copia la dirección de un archivo en otro lugar del equipo.
help-section-confirmations = Qué acciones piden confirmación antes de llevarse a cabo.
help-section-updates = Si el programa busca una versión más reciente y con qué frecuencia. Solo te avisa: nunca descarga ni reemplaza nada por sí solo.
help-section-logging = Qué se escribe en archivos de registro en disco, dónde y cuánto se conserva.
help-section-sounds = Un archivo de sonido (WAV) para cada cosa que puede ocurrir mientras no estás mirando la ventana.
help-section-view_edit = Qué programas abren los archivos de un sitio para verlos y editarlos, y qué ocurre cuando se guarda un archivo editado.
help-section-connection = Ajustes de red que se aplican a todas las conexiones, sobre todo para el modo activo (PORT), en el que el servidor se conecta de vuelta a este equipo.
help-section-ident = El pequeño servicio Ident que algunos servidores consultan cuando te conectas, para conocer un nombre de usuario.
help-section-proxies = Servidores proxy por los que pueden pasar las conexiones, y el que se usa cuando un sitio no elige ninguno.
help-section-sftp = Los algoritmos de cifrado que se ofrecen a los servidores SFTP.
help-section-transfer = Cómo se realizan las transferencias: texto o binario, reintentos, qué hacer cuando todo ha terminado, compresión y velocidad.
help-section-filters = Qué archivos se dejan fuera, cuáles van primero, cuáles se envían como texto y cuáles se muestran en color.
help-section-rules = Qué hacer cuando un archivo que se va a transferir ya está en su destino, y cómo se tratan las transferencias reanudadas y las fechas de los archivos.
help-section-interface = Cómo se distribuye la ventana y cuáles de sus partes se muestran.
help-section-colours = Colores de las listas, la ventana de estado y la barra de progreso. Un valor vacío deja el color del tema.
help-section-file_browser = Cómo se ordenan y se dibujan las listas de archivos, y cómo se hacen las eliminaciones locales.
help-section-fonts = El tamaño del texto en cada parte de la ventana. Solo se usa el tamaño indicado; el tipo de letra es el del programa.
help-section-graph = El gráfico de la velocidad de transferencia durante los últimos minutos: cuándo se actualiza y cómo se dibuja.
help-section-site = Lo que rige la conexión con un servidor: listado, conexiones de datos, mantenimiento de la conexión, cifrado, detalles de la transferencia.

## General

help-general-anonymous_email = La dirección de correo electrónico que se envía como contraseña al iniciar sesión de forma anónima en un sitio. Los servidores solo la piden por costumbre; cualquier dirección sirve.
help-general-status_line_limit = Cuántas líneas conserva la ventana de estado. Las líneas más antiguas se descartan cuando se alcanza el límite.
help-general-quick_connect_history = Cuántas direcciones escritas en la barra de conexión se recuerdan. Cero no conserva ninguna.
help-general-default_download_folder = La carpeta de este equipo que se muestra cuando se inicia el programa. Vacío usa tu carpeta personal.
help-general-use_last_working_folder = Iniciar en la carpeta de este equipo que se mostraba la última vez que se cerró el programa, en lugar de la carpeta de descarga predeterminada.
help-general-restore_queue_dialog = Cuando la última ejecución dejó elementos en la cola, preguntar al iniciar si se vuelven a poner, en lugar de restaurarlos sin preguntar.
help-general-autosave_queue_on_change = Guardar la cola en disco cada vez que cambia, para que no se pierda nada si el programa o el equipo se detienen de forma inesperada.
help-general-autosave_queue_on_exit = Guardar la cola cuando se cierra el programa. Con esta opción y la anterior desactivadas, la cola no se conserva de una ejecución a la siguiente.
help-general-language = El idioma del programa. Cambia al instante, sin reiniciar.
help-general-unlock_from_keyring = Guardar la contraseña maestra del almacén en el almacén de credenciales del sistema (el anillo de claves en Linux, Keychain en macOS, Credential Manager en Windows), para que el almacén se abra solo cuando has iniciado sesión.

## Opciones

help-behaviour-minimize_to_tray = Cuando la ventana se minimiza, deja la barra de tareas y pasa a ser un icono en la bandeja del sistema; un clic en el icono la trae de vuelta. En Wayland un programa no puede ocultar su propia ventana: allí el icono permanece visible mientras esta opción está activada, y un clic trae la ventana al frente. Si el escritorio no tiene bandeja, no ocurre nada.
help-behaviour-tab_switches_lists = La tecla Tab pasa de una lista de archivos a la otra, como en las versiones antiguas de FlashFXP, en lugar de recorrer todos los controles de la ventana.
help-behaviour-extended_tray_tooltip = El icono de la bandeja indica además qué se está transfiriendo, a qué velocidad y cuántos elementos esperan en la cola.
help-behaviour-activate_on_connect = Traer la ventana al frente cuando una conexión a un sitio se establece correctamente.
help-behaviour-popup_login_messages = Mostrar en una ventana propia lo que un sitio dice al iniciar sesión (su mensaje de bienvenida).
help-behaviour-open_site_manager_on_startup = Abrir el Gestor de sitios en cuanto se inicia el programa.
help-behaviour-start_with_transfer_status = Iniciar con la ventana de estado en la vista que muestra solo transferencias y errores, en lugar de todo el diálogo con los sitios.
help-behaviour-remember_last_site = Cuando se abre el Gestor de sitios, seleccionar el último sitio al que se conectó.
help-behaviour-enter_folder_after_create = Después de crear una carpeta nueva, entrar en ella.
help-behaviour-semicolon_separates_raw_commands = En la línea de comandos directos, un punto y coma separa varios comandos que se envían uno tras otro. Desactívalo para enviar comandos que contienen un punto y coma.
help-behaviour-quick_connect_in_history = Recordar las direcciones escritas en la barra de conexión, para poder elegirlas de nuevo.
help-behaviour-reveal_password = Mostrar la contraseña de un sitio sin ocultar mientras su campo está seleccionado en el Gestor de sitios. De lo contrario, permanece oculta.
help-behaviour-screen_reader_caption = Poner el nombre del sitio antes del nombre del programa en el título de la ventana, que es lo que los lectores de pantalla anuncian primero.
help-behaviour-single_colour_icon = Mantener el icono de la ventana siempre igual. Cuando está desactivado, el icono lleva un punto que indica qué está haciendo el programa: rojo sin conexión, naranja conectando, azul conectado, verde transfiriendo. No todos los sistemas lo muestran.

## Acciones

help-actions-drag_drop = Qué ocurre cuando se arrastran archivos de un panel al otro: transferirlos al momento, añadirlos a la cola o nada.
help-actions-drag_from_system = Qué ocurre con los archivos que se sueltan sobre la ventana desde el gestor de archivos del sistema: transferirlos al panel en el que caen, encolarlos o nada.
help-actions-local_to_local = Qué hace un arrastre cuando ambos paneles muestran carpetas de este equipo: mover los archivos o copiarlos.
help-actions-double_click_local = Qué hace un doble clic en un archivo de este equipo: abrirlo, transferirlo, encolarlo, verlo o editarlo. En una carpeta siempre se entra.
help-actions-double_click_remote = Qué hace un doble clic en un archivo de un sitio: transferirlo, encolarlo, verlo o editarlo, o nada. En una carpeta siempre se entra.
help-actions-double_click_queue = Qué hace un doble clic en un elemento de la cola, como mostrar su carpeta de origen o de destino en los paneles.
help-actions-enter_local = Qué hace la tecla Intro con el archivo seleccionado en una lista de este equipo.
help-actions-enter_remote = Qué hace la tecla Intro con el archivo seleccionado en una lista de un sitio.
help-actions-clipboard_monitor = Vigilar el portapapeles en busca de direcciones de archivos de un sitio (ftp://, ftpes://, ftps://, sftp://). Cuando se copia una en cualquier lugar del equipo, el programa se conecta, va a la carpeta y pone el archivo en la cola. Activado, desactivado o como se dejó con el interruptor del menú Herramientas. El portapapeles solo se lee mientras esta opción está activada.
help-actions-clipboard_auto_transfer = Iniciar al momento la transferencia de una dirección copiada, en lugar de solo añadirla a la cola.

## Confirmaciones

help-confirmations-delete = Preguntar antes de eliminar archivos o carpetas.
help-confirmations-move_items = Preguntar antes de mover archivos o carpetas arrastrándolos.
help-confirmations-clear_queue = Preguntar antes de vaciar la cola.
help-confirmations-delete_queue_items = Preguntar antes de quitar elementos de la cola.
help-confirmations-exit_with_queue = Preguntar antes de cerrar el programa mientras hay elementos esperando en la cola.
help-confirmations-exit_during_transfer = Preguntar antes de cerrar el programa mientras hay una transferencia en curso.
help-confirmations-save_site_changes = En el Gestor de sitios, preguntar si se guarda un sitio que se ha modificado antes de salir de él. Cuando está desactivado, los cambios se guardan sin preguntar.
help-confirmations-delete_saved_queue = Preguntar antes de eliminar una cola guardada de la lista de colas.

## Actualizaciones

help-updates-check_automatically = Buscar por sí solo una versión más reciente. Solo aparece una ventana cuando hay una; Ayuda > Buscar actualizaciones lo comprueba en cualquier momento.
help-updates-check_every_days = Cuántos días pasan entre una búsqueda automática y la siguiente, de 1 a 30.
help-updates-channel = Qué versiones cuentan: solo las estables, o también las versiones beta.
help-updates-web_proxy = Cómo llega la búsqueda a la web: directamente, según la configuración del sistema (las variables de proxy habituales) o a través del proxy indicado más abajo.
help-updates-web_proxy_address = El nombre de host o la dirección del proxy web que se usa para la búsqueda.
help-updates-web_proxy_port = El puerto de ese proxy web.
help-updates-web_proxy_user = El nombre de usuario para ese proxy web, si lo pide.

## Registro

help-logging-enabled = Escribir archivos de registro en disco. Nada de lo que sigue tiene efecto mientras esta opción está desactivada.
help-logging-session_folders = Dar a cada ejecución del programa una carpeta propia para sus registros, en lugar de añadirlos a los mismos archivos.
help-logging-keep_logs = Cuántos registros se conservan en disco; a partir de ahí se eliminan los más antiguos. Cero los conserva todos.
help-logging-limit_megabytes = El tamaño máximo que puede alcanzar un registro de sesión, en megabytes. Cero no pone límite.
help-logging-folder = Dónde se escriben los registros. Vacío usa la carpeta de registros que está junto a la configuración.
help-logging-session = Registrar el diálogo con los sitios: comandos enviados y respuestas recibidas. Las contraseñas nunca se escriben.
help-logging-uploads = Llevar un registro de las subidas.
help-logging-downloads = Llevar un registro de las descargas.
help-logging-site_to_site = Llevar un registro de las transferencias de sitio a sitio.
help-logging-successful = En los registros de transferencias, escribir los archivos que se transfirieron.
help-logging-failed = En los registros de transferencias, escribir los archivos que fallaron, con el motivo.
help-logging-skipped = En los registros de transferencias, escribir los archivos que se omitieron, con el motivo.
help-logging-summary = Al final de cada cola, escribir una línea con cuántos archivos se transfirieron, fallaron y se omitieron.

## Eventos de sonido

help-sounds-enabled = Reproducir los sonidos elegidos más abajo. Con esta opción desactivada, el programa permanece en silencio sean cuales sean los archivos establecidos.
help-sounds-connect = El archivo WAV que se reproduce cuando un panel se conecta a un sitio. Vacío para que no haya sonido.
help-sounds-disconnect = El archivo WAV que se reproduce cuando un panel se desconecta de un sitio porque tú lo has pedido.
help-sounds-connection_lost = El archivo WAV que se reproduce cuando se descubre que una conexión se ha perdido.
help-sounds-queue_complete = El archivo WAV que se reproduce cuando la cola llega a su fin.
help-sounds-error = El archivo WAV que se reproduce cuando algo no se puede hacer.
help-sounds-file_exists = El archivo WAV que se reproduce cuando un archivo que se va a transferir ya está en el destino y se te pregunta qué hacer.
help-sounds-keep_alive_sent = El archivo WAV que se reproduce cada vez que se envía a un sitio un comando para mantener la conexión.
help-sounds-transfer_error = El archivo WAV que se reproduce cuando falla un elemento de la cola.
help-sounds-schedule_start = El archivo WAV que se reproduce cuando se inicia una cola programada.
help-sounds-schedule_end = El archivo WAV que se reproduce cuando una cola programada se detiene porque se le ha acabado el tiempo.
help-sounds-search_completed = El archivo WAV que se reproduce cuando termina una búsqueda en un servidor.
help-sounds-space_calculated = El archivo WAV que se reproduce cuando se ha terminado de sumar el espacio usado en un servidor.
help-sounds-edit_uploaded = El archivo WAV que se reproduce cuando un archivo editado aquí se ha enviado de vuelta a su sitio.

## Ver y editar archivos

help-view_edit-viewer = El programa que abre un archivo para verlo. Vacío usa el programa que el sistema asocia con el archivo; "internal" usa la ventana de texto integrada; cualquier otra cosa es un programa que se ejecuta, donde %f representa el archivo.
help-view_edit-editor = El programa que abre un archivo para editarlo, elegido de la misma manera que el visor.
help-view_edit-on_save = Qué ocurre cuando su editor guarda un archivo de un sitio que se está editando: subirlo al momento, preguntar antes o solo marcarlo como modificado.
help-view_edit-show_active_edits = Abrir la lista de archivos en edición cada vez que se abre un archivo para editarlo.
help-view_edit-remember_history = Recordar los archivos de sitios que se editaron últimamente, para poder abrirlos de nuevo desde la lista.
help-view_edit-backup_before_upload = La primera vez que un archivo editado se envía de vuelta, conservar en el sitio una copia del original con otro nombre.
help-view_edit-temporary_folder = Dónde se guardan los archivos de los sitios mientras se ven o se editan. Vacío usa la carpeta temporal del sistema. Las copias se eliminan cuando se cierra el programa.

## Conexión

help-connection-quality_of_service = Marcar los paquetes de todas las conexiones como datos masivos, para que los routers que lo tienen en cuenta puedan dejar pasar primero el tráfico interactivo (llamadas, juegos).
help-connection-limit_active_ports = En modo activo, escuchar solo en puertos del intervalo indicado más abajo. Es necesario cuando un cortafuegos o un router solo reenvía algunos puertos a este equipo.
help-connection-active_port_minimum = El puerto más bajo que se usa para el modo activo cuando el intervalo está limitado.
help-connection-active_port_maximum = El puerto más alto que se usa para el modo activo cuando el intervalo está limitado.
help-connection-active_address = La dirección que se comunica a los servidores en modo activo, en lugar de la de este equipo. Normalmente es la dirección pública de tu router, cuando este equipo está detrás de uno.
help-connection-active_address_only_when_needed = Usar esa dirección solo en las conexiones que un router no puede corregir por sí mismo: las cifradas y las que van a un puerto distinto del 21. Las conexiones sin cifrar al puerto 21 normalmente las reescribe el router.
help-connection-listing_cache_megabytes = Cuánta memoria pueden ocupar los listados de las carpetas ya visitadas. Cuando se llena, se olvidan los más antiguos.

## Ident

help-ident-enabled = Responder a las consultas Ident en este equipo. Algunos servidores le preguntan quién se está conectando, y esperan o rechazan la conexión cuando no hay respuesta.
help-ident-only_while_connecting = Responder solo mientras se establece una conexión, y permanecer cerrado el resto del tiempo.
help-ident-user = El nombre de usuario que se da en la respuesta.
help-ident-system = El nombre del sistema operativo que se da en la respuesta, normalmente UNIX.
help-ident-port = El puerto en el que escucha el servicio. El estándar es el 113, que en muchos sistemas solo puede abrir un administrador.

## Proxy

help-proxies-profiles = Los servidores proxy por los que pueden pasar las conexiones: SOCKS 4, 4a y 5, HTTP CONNECT y los tipos de proxy FTP de FlashFXP. Sus contraseñas se guardan en el almacén.
help-proxies-default_profile = El proxy que usan las direcciones escritas en la barra de conexión y los sitios que dejan la elección a las preferencias. Ninguno conecta directamente.

## Cifrado SFTP

help-sftp-ciphers = Los cifrados que se ofrecen a los servidores SFTP, en orden de preferencia. Los nombres que el programa no conoce se ignoran; una lista vacía usa los predeterminados.
help-sftp-macs = Los algoritmos de integridad (MACs) que se ofrecen a los servidores SFTP, en orden de preferencia.
help-sftp-no_compression_on_local_network = No comprimir las conexiones SFTP con servidores de la red local, donde la compresión solo cuesta tiempo.

## Transferencia

help-transfer-mode = Cómo se envían los archivos: Binario los envía byte a byte, ASCII convierte los finales de línea de los archivos de texto, Automático elige ASCII para los nombres de archivo indicados en Filtros y binario para todo lo demás.
help-transfer-smart_mode = En modo Automático, cuando un sitio rechaza una transferencia de texto, el archivo se vuelve a enviar en binario y esa conexión se queda en binario.
help-transfer-on_complete = Qué hace el programa cuando la cola ha terminado: nada, desconectar, salir, o suspender el equipo, hibernarlo, cerrar la sesión o apagarlo.
help-transfer-retry_failed_before_completing = Antes de llevar a cabo esa acción, dar un intento más a las transferencias que fallaron.
help-transfer-confirm_completion_action = Mostrar una cuenta atrás antes de llevar a cabo esa acción, para poder cancelarla.
help-transfer-retry_at_bottom = Una transferencia que ha fallado va al final de la cola antes de volver a intentarse, para no retrasar a las demás.
help-transfer-retry_uploads = Cuántas veces más se intenta una subida que ha fallado. Cero no reintenta.
help-transfer-retry_downloads = Cuántas veces más se intenta una descarga que ha fallado. Cero no reintenta.
help-transfer-retry_site_to_site = Cuántas veces más se intenta una transferencia de sitio a sitio que ha fallado. Cero no reintenta.
help-transfer-check_free_space = Antes de una descarga, comprobar que el disco tiene espacio para el archivo, y no iniciarla cuando no lo tiene.
help-transfer-flash_on_complete = Hacer que la ventana pida atención en la barra de tareas cuando la cola ha terminado.
help-transfer-remove_empty_folder_on_failure = Cuando han fallado todas las subidas a una carpeta nueva, eliminar la carpeta que se creó para ellas y que quedó vacía.
help-transfer-follow_symbolic_links = Cuando se transfiere una carpeta, entrar también en las carpetas a las que apuntan los enlaces. Desactivado, los enlaces se dejan fuera.
help-transfer-close_unused_connections = Mientras un elemento usa solo uno de los dos sitios conectados, cerrar la conexión con el otro. Se vuelve a abrir cuando hace falta.
help-transfer-remove_failed_from_queue = Sacar de la cola las transferencias que fallaron, en lugar de dejarlas allí marcadas como fallidas.
help-transfer-stalled_seconds = Cuando no se mueven datos durante este número de segundos, la transferencia se detiene y se reinicia desde donde estaba. Cero espera indefinidamente.
help-transfer-no_mode_z_on_local_network = No comprimir las transferencias con servidores de la red local.
help-transfer-mode_z_level = Cuánto se comprimen los datos en MODE Z, de 1 (lo más rápido) a 9 (lo más pequeño).
help-transfer-no_speed_limit_on_local_network = No aplicar los límites de velocidad a los servidores de la red local.
help-transfer-disk_buffer_kilobytes = Qué cantidad de una descarga se acumula en memoria antes de escribirse en disco, de 32 a 2048 KB. Los valores mayores escriben con menos frecuencia.
help-transfer-measure_local_folders = Sumar el tamaño de una carpeta de este equipo mientras espera en la cola, para que la cola pueda mostrar cuánto hay por enviar antes de que se abra la carpeta.
help-transfer-run_after_transfer = Un programa que se inicia después de cada archivo transferido. Vacío no inicia nada.
help-transfer-run_after_transfer_arguments = Lo que se pasa a ese programa; %f representa el archivo que se transfirió.
help-transfer-caption_transfer = El título de la ventana mientras se sube o se descarga un archivo. Puede contener variables como el nombre del archivo, el porcentaje completado y la velocidad.
help-transfer-caption_site_to_site = El título de la ventana durante una transferencia de sitio a sitio.

## Filtros

help-filters-ascii = Los nombres de archivo (con comodines, como *.txt) que el modo Automático envía como texto.
help-filters-skiplist = Nombres que nunca se transfieren: archivos, carpetas o ambos, con comodines. En las listas se muestran con el color de los elementos omitidos.
help-filters-skiplist_enabled = Aplicar la lista de omisión. Desactivado, nada se omite por su nombre.
help-filters-skip_empty_files = No transferir archivos de 0 bytes.
help-filters-skip_empty_folders = No crear en el destino las carpetas que no contienen nada.
help-filters-skipped_colour = El color con el que las listas muestran lo que la lista de omisión deja fuera.
help-filters-skip_when = Cuándo se aplica la lista de omisión: a lo que se encuentra dentro de las carpetas que se transfieren, a lo que eliges a mano o a ambas cosas.
help-filters-priority = Nombres que se transfieren antes que el resto de su carpeta, en este orden: por ejemplo, *.sfv y *.nfo primero.
help-filters-highlights = Nombres que se muestran en las listas con un color propio, con comodines.
help-filters-highlights_enabled = Aplicar los resaltados.
help-filters-selective = Conjuntos de máscaras de archivo con nombre. Una transferencia puede limitarse a un conjunto, de modo que solo se envíen los archivos que coinciden.

## Reglas de transferencia de archivos

help-rules-rules = Qué hacer cuando un archivo ya está en su destino. Cada regla compara los tamaños y las fechas de los dos archivos, para un tipo de transferencia, e indica sobrescribir, reanudar, omitir o preguntar. Se aplica la primera regla que coincide.
help-rules-no_match = Qué hacer cuando ninguna regla coincide.
help-rules-on_error = Qué hacer con un archivo cuya transferencia falla: reintentar, omitirlo o preguntar.
help-rules-ask_timeout_seconds = Cuando el programa pregunta qué hacer con un archivo existente y nadie responde en este número de segundos, el archivo se sobrescribe. Cero espera una respuesta.
help-rules-rollback_kb = Cuando se reanuda una descarga, retroceder este número de kilobytes y obtenerlos de nuevo, por si el final del archivo parcial está dañado.
help-rules-resume_binary_only = Reanudar solo los archivos transferidos en modo binario. Los archivos de texto se envían de nuevo desde el principio, porque su tamaño difiere de un sistema a otro.
help-rules-request_size_and_date = Antes de cada transferencia, pedir al servidor el tamaño y la fecha exactos del archivo en lugar de fiarse del listado.
help-rules-preserve_date_upload = Dar a los archivos subidos la fecha que tienen en este equipo, cuando el servidor lo permite.
help-rules-preserve_date_download = Dar a los archivos descargados la fecha que tienen en el sitio.
help-rules-preserve_date_site_to_site = Después de una transferencia de sitio a sitio, dar al archivo la fecha que tiene en el sitio de origen, cuando el destino lo permite.

## Interfaz

help-interface-theme = Oscuro, claro o el que usa el sistema.
help-interface-panes = Los dos paneles de archivos, uno al lado del otro o uno encima del otro.
help-interface-queue_and_status = La cola y la ventana de estado, una al lado de la otra o una encima de la otra.
help-interface-folder_tree = El árbol de carpetas, al lado de la lista de archivos o encima de ella.
help-interface-queue_position = La cola y la ventana de estado, debajo de los paneles de archivos o encima de ellos.
help-interface-graph_position = Dónde se dibuja el gráfico de velocidad: en la parte inferior de la ventana, debajo de la ventana de estado o debajo de la cola.
help-interface-list_style = Cómo se dibujan las listas de archivos: detalles con todas las columnas, solo nombres, o iconos grandes con filas más altas.
help-interface-break_menu_at = Cuántos sitios muestra el menú Conectar de un panel antes de que el resto pase a «Más».
help-interface-speed_format = La unidad en la que se muestran las velocidades, o Automático para elegir la que mejor se ajusta.
help-interface-size_format = La unidad en la que se muestran los tamaños, o Automático para elegir la que mejor se ajusta.
help-interface-show_left_tree = Mostrar el árbol de carpetas del panel izquierdo.
help-interface-show_right_tree = Mostrar el árbol de carpetas del panel derecho.
help-interface-show_status = Mostrar la ventana de estado.
help-interface-show_queue = Mostrar la cola.
help-interface-show_raw_command_line = Mostrar la línea, debajo de la ventana de estado, donde se pueden escribir comandos y enviarlos a un sitio.
help-interface-show_graph = Mostrar el gráfico de velocidad.
help-interface-log_timestamps = Poner la hora delante de cada línea de la ventana de estado.
help-interface-log_side_tags = Poner delante de cada línea de la ventana de estado una etiqueta que indica a qué panel pertenece: [L] o [R].

## Colores

help-colours-list_text = El color de los nombres en las listas de archivos.
help-colours-list_background = El fondo de las listas de archivos.
help-colours-list_background_offline = El fondo de un panel que no está conectado.
help-colours-bar_active = El color del título del panel activo.
help-colours-bar_normal = El color del título del otro panel.
help-colours-log_command = En la ventana de estado, los comandos enviados.
help-colours-log_reply_left = En la ventana de estado, las respuestas del sitio del panel izquierdo.
help-colours-log_reply_right = En la ventana de estado, las respuestas del sitio del panel derecho.
help-colours-log_error = En la ventana de estado, los errores.
help-colours-log_info = En la ventana de estado, las notas del programa.
help-colours-log_queue_completed = En la ventana de estado, la línea que indica que una cola ha terminado.
help-colours-log_url = En la ventana de estado, las direcciones.
help-colours-log_background = El fondo de la ventana de estado.
help-colours-progress_existing = En la barra de progreso, la parte que un archivo reanudado ya tenía.
help-colours-progress_new = En la barra de progreso, la parte que se transfiere ahora.
help-colours-progress_blend = Mezclar el color de la barra de progreso con el del tema, para que no destaque demasiado.

## Explorador de archivos

help-file_browser-sort_local = La columna por la que se ordenan las listas de este equipo cuando se abren.
help-file_browser-sort_local_descending = Ordenar las listas de este equipo del último al primero.
help-file_browser-sort_remote = La columna por la que se ordenan las listas de los sitios cuando se abren.
help-file_browser-sort_remote_descending = Ordenar las listas de los sitios del último al primero.
help-file_browser-autosize_file_columns = Dar a las columnas de las listas de archivos el ancho de su contenido. Desactivado, conservan el ancho que les das.
help-file_browser-autosize_queue_columns = Dar a las columnas de la cola el ancho de su contenido.
help-file_browser-folders_first = Mostrar las carpetas antes que los archivos, sea cual sea el orden.
help-file_browser-links_after_folders = Mostrar los enlaces a carpetas justo después de las carpetas, en lugar de entre los archivos.
help-file_browser-full_row_select = Marcar toda la fila de lo seleccionado, no solo su nombre.
help-file_browser-grid_lines = Dibujar una línea debajo de cada fila de las listas.
help-file_browser-tree_auto_expand = En el árbol de carpetas, una carpeta a la que vas se abre para mostrar las carpetas que contiene.
help-file_browser-tree_double_click = En el árbol de carpetas, un clic solo selecciona una carpeta y dos van a ella. Desactivado, un clic va a ella.
help-file_browser-show_hidden_local = Mostrar los archivos y las carpetas ocultos de este equipo. También está en el menú del botón derecho del ratón.
help-file_browser-show_hidden_remote = Mostrar en los sitios los archivos cuyo nombre empieza por un punto. También está en el menú del botón derecho del ratón.
help-file_browser-folders_in_selection_size = Debajo de cada lista, contar el tamaño de las carpetas seleccionadas en el total de la selección (el tamaño que el listado da para la carpeta en sí, no para lo que contiene).
help-file_browser-delete_to_bin = Lo que se elimina en un panel de este equipo va a la papelera del sistema en lugar de eliminarse definitivamente.

## Fuentes

help-fonts-application = El tamaño del texto de los menús, los botones y las ventanas.
help-fonts-file_list = El tamaño del texto de las listas de archivos y de los árboles de carpetas.
help-fonts-status = El tamaño del texto de la ventana de estado.
help-fonts-queue = El tamaño del texto de la cola.
help-fonts-graph = El tamaño de las cifras del gráfico.

## Gráfico

help-graph-clear_on_connect = Empezar el gráfico de nuevo cada vez que se conecta un sitio.
help-graph-monitor = Cuándo se toma una lectura de la velocidad, una vez por segundo: todo el tiempo, solo durante una transferencia o solo mientras hay conexión.
help-graph-scale = Dónde se escriben las cifras de la escala: a la izquierda, a la derecha, a ambos lados o en ninguna parte.
help-graph-no_hint = No mostrar la velocidad bajo el puntero cuando pasa sobre el gráfico.
help-graph-grid = Las líneas que cruzan el gráfico: ninguna, sólidas o punteadas.
help-graph-kind = Cómo se dibuja la velocidad: una línea, un área rellena o un área rellena con sombra.
help-graph-maximum_kbps = La velocidad que representa la parte superior del gráfico. Cero deja que el gráfico elija una cifra redonda por encima de la lectura más alta.
help-graph-colour_transfer = El color de la línea o del área de la velocidad.
help-graph-colour_text = El color de las cifras.
help-graph-colour_grid = El color de las líneas de la cuadrícula.
help-graph-colour_border = El color del borde.
help-graph-colour_graph_background = El fondo de la zona de trazado en sí.
help-graph-colour_background = El fondo que rodea la zona de trazado.

## Valores predeterminados de los sitios

help-site-list_command = El comando que pide a un servidor el contenido de una carpeta. Automático elige el mejor que ofrece el servidor: MLSD donde existe, STAT -L en glftpd (no necesita conexión de datos) y, si no, LIST.
help-site-list_parameters = Lo que se añade al comando LIST, como -al para ver los archivos ocultos. Algunos servidores lo ignoran o lo rechazan.
help-site-cache_directories = Recordar el listado de las carpetas ya visitadas en un sitio, para que al volver a una no se pregunte de nuevo al servidor. Actualizar siempre pregunta.
help-site-cache_refresh_on_transfer = Cuando llega un archivo a una carpeta que un panel está mostrando, volver a listar esa carpeta al momento.
help-site-cache_expiry_minutes = Durante cuánto tiempo se da por bueno un listado recordado. Cero lo conserva hasta que termina la conexión.
help-site-character_encoding = Cómo se leen los nombres de archivo del sitio: UTF-8, la codificación local de 8 bits, o Automático, que pide UTF-8 al servidor cuando lo ofrece.
help-site-use_feat = Preguntar al servidor qué puede hacer (FEAT) después de iniciar sesión. Desactívalo solo para servidores que fallan con ese comando.
help-site-data_mode = Cómo se establecen las conexiones de datos. Pasivo: este equipo se conecta al servidor, lo que funciona detrás de la mayoría de los routers. Activo: el servidor se conecta de vuelta a este equipo.
help-site-passive_address = A qué dirección van las conexiones pasivas: la que anuncia el servidor, la dirección del propio sitio, o Automático, que usa la dirección del sitio cuando el servidor anuncia una a la que no se puede llegar desde aquí.
help-site-use_active_address = En modo activo, comunicar a este sitio la dirección establecida en Conexión en lugar de la de este equipo.
help-site-resume_support = Si las transferencias interrumpidas pueden continuarse en este sitio. Automático lo averigua consultando al servidor.
help-site-resume_uploads_with_appe = Continuar una subida interrumpida con el comando APPE, que añade al final del archivo, en lugar de REST y STOR. Para servidores que no aceptan REST en las subidas.
help-site-pret = Anunciar cada transferencia con PRET antes de pedir una conexión de datos. Lo necesitan los servidores con máquinas de transferencia separadas, como DrFTPD; Automático lo envía donde el servidor lo ofrece.
help-site-mode_z_list = Comprimir los listados de carpetas (MODE Z) cuando el servidor puede.
help-site-mode_z_upload = Comprimir las subidas cuando el servidor puede.
help-site-mode_z_download = Comprimir las descargas cuando el servidor puede.
help-site-mode_z_site_to_site = Comprimir las transferencias de sitio a sitio cuando ambos servidores pueden.
help-site-connect_timeout_seconds = Cuánto tiempo se espera a que el servidor responda antes de abandonar la conexión.
help-site-retry_delay_seconds = Cuánto tiempo se espera antes de intentar conectar de nuevo.
help-site-retry_count = Cuántas veces más se intenta una conexión que ha fallado. Cero abandona al primer fallo.
help-site-bind_address = La dirección de este equipo desde la que salen las conexiones, cuando tiene varias. Vacío deja que el sistema elija.
help-site-ident_user = El nombre de usuario que el servicio Ident da a este sitio, en lugar del de las preferencias.
help-site-send_buffer = El tamaño del búfer de envío del sistema para las conexiones con este sitio. Predeterminado deja el propio del sistema.
help-site-receive_buffer = El tamaño del búfer de recepción del sistema para las conexiones con este sitio. Predeterminado deja el propio del sistema.
help-site-keep_alive = Mientras una conexión está inactiva, enviar al sitio un comando de vez en cuando para que no te desconecte por inactividad.
help-site-keep_alive_command = El comando que se envía para seguir conectado: NOOP, PWD, un listado o un cambio de carpeta.
help-site-keep_alive_interval_seconds = Cuántos segundos pasan entre un comando para mantener la conexión y el siguiente.
help-site-keep_alive_stop_after_minutes = Dejar de enviar comandos para mantener la conexión después de este número de minutos sin hacer nada, y dejar que el sitio desconecte. Cero no para nunca.
help-site-noop_during_transfer = Enviar NOOP por la conexión de comandos mientras se mueve un archivo, para los routers que cierran una conexión que permanece en silencio durante las transferencias largas. No recomendado: algunos servidores lo gestionan mal.
help-site-noop_during_transfer_interval_seconds = Cuántos segundos pasan entre esos NOOP.
help-site-secure_listing = Cifrar la conexión de datos de los listados de carpetas, cuando la conexión con el sitio está cifrada.
help-site-secure_transfers = Cifrar la conexión de datos de las subidas y las descargas, cuando la conexión con el sitio está cifrada.
help-site-secure_site_to_site = Cifrar los datos que viajan entre dos sitios.
help-site-allow_clear_site_to_site = Cuando ninguno de los dos sitios puede cifrar una transferencia de sitio a sitio, enviar los datos sin cifrar en lugar de rechazar la transferencia.
help-site-check_data_certificate = Comprobar que el certificado de cada conexión de datos es el del sitio. Desactívalo solo para servidores que usan un certificado distinto para los datos.
help-site-clear_command_channel = Después del inicio de sesión cifrado, volver a enviar los comandos sin cifrar (CCC), para que un router intermedio pueda leer adónde van las conexiones de datos. El inicio de sesión y los datos siguen cifrados. Un servidor que se niega lo mantiene todo cifrado.
help-site-tls_ciphers = Una lista de cifrados en la notación de OpenSSL, para servidores antiguos que necesitan unos concretos. Al establecerla, el sitio usa el motor TLS heredado.
help-site-tls_minimum_version = La versión de TLS más antigua que se acepta de este sitio. Las versiones anteriores a la 1.2 ya no son seguras y usan el motor TLS heredado.
help-site-download_limit_kbps = La velocidad máxima a la que pueden ir las descargas de este sitio, en KB por segundo. Cero no pone límite.
help-site-upload_limit_kbps = La velocidad máxima a la que pueden ir las subidas a este sitio, en KB por segundo. Cero no pone límite.
help-site-case_conversion_upload = Cambiar las mayúsculas y minúsculas de los nombres de archivo al subirlos: todo en minúsculas, todo en mayúsculas, la primera letra en mayúscula o como están.
help-site-case_conversion_download = Cambiar las mayúsculas y minúsculas de los nombres de archivo al descargarlos.
help-site-case_conversion_site_to_site = Cambiar las mayúsculas y minúsculas de los nombres de archivo en las transferencias de sitio a sitio.
help-site-site_to_site_method = Directo envía los datos de un servidor directamente al otro. Indirecto los pasa por este equipo: es más lento, pero funciona entre dos sitios cualesquiera.
help-site-source_uses_active_mode = Cuando este sitio es el origen de una transferencia de sitio a sitio, es el que se conecta al otro (PORT) en lugar de escuchar.
help-site-target_uses_passive_mode = Cuando este sitio es el destino de una transferencia de sitio a sitio, es el que escucha (PASV) en lugar de conectarse.
help-site-use_skiplist = Aplicar la lista de omisión a este sitio.
help-site-skiplist = Nombres que se omiten solo en este sitio, además de la lista de omisión general.
help-site-transfer_rules = Reglas de transferencia de archivos solo para este sitio, que se prueban antes que las generales.
help-site-synchronized_browsing = Activar la navegación sincronizada en cuanto se conecta este sitio: los dos paneles entran y salen entonces de las carpetas a la vez.
help-site-http_url = La dirección web que corresponde a la raíz web del sitio. Con ella, «Copiar URL» da la dirección web de los archivos que están bajo esa carpeta.
help-site-http_root_path = La carpeta del sitio que muestra la dirección web anterior.
help-site-sftp_compression = Comprimir la conexión SFTP. Ayuda en las líneas lentas y cuesta tiempo en las rápidas.
help-site-sftp_ciphers = Cifrados solo para este sitio, en orden de preferencia, en lugar de los de las preferencias.
help-site-sftp_macs = Algoritmos de integridad solo para este sitio, en orden de preferencia.
help-site-sftp_server = El programa que se inicia en el servidor para SFTP, en lugar de su subsistema estándar. Para servidores en los que sftp-server está en un lugar poco habitual o debe ejecutarse mediante sudo.
help-site-kill_ghost_logins = Cuando glftpd rechaza un inicio de sesión porque la cuenta está conectada demasiadas veces, iniciar sesión de nuevo como "!user", lo que hace que el servidor cierre las conexiones de esa cuenta que se han quedado bloqueadas.
