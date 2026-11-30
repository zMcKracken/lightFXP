# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

## Menus

menu-session = Сеанс
menu-session-quick-connect = Быстрое подключение…
menu-session-new = Новый сеанс
menu-session-exit = Выход
tray-show = Показать LightFXP
menu-sites = Сайты
menu-sites-manager = Менеджер сайтов…
menu-sites-key-manager = Менеджер ключей…
menu-sites-import = Импорт сайтов…
menu-queue = Очередь
menu-queue-transfer = Передать очередь
menu-queue-load = Загрузить очередь…
menu-queue-save = Сохранить очередь…
menu-queue-clear = Очистить очередь
menu-commands = Команды
menu-commands-raw = Прямая команда…
menu-commands-edit = Изменить команды…
menu-tools = Инструменты
menu-tools-compare = Сравнить папки
menu-tools-find = Поиск файлов на сервере…
menu-tools-sync-browsing = Синхронный просмотр
menu-tools-schedule = Расписание…
menu-tools-preferences = Настройки…
menu-view = Вид
menu-view-theme-dark = Тёмная тема
menu-view-theme-light = Светлая тема
menu-view-language = Язык
menu-view-status = Окно состояния
menu-view-queue = Окно очереди
menu-view-raw = Строка прямых команд
menu-view-graph = График передачи
menu-view-left-tree = Дерево папок слева
menu-view-right-tree = Дерево папок справа
tree-expand = Показать папки в { $name }
tree-collapse = Скрыть папки в { $name }
menu-more = Ещё
log-view-session = Сеанс
log-view-transfers = Передачи и ошибки
graph-now = Скорость сейчас: { $speed }. Верх графика: { $top }.
graph-hint = { $speed }, { $seconds } с назад
menu-help = Справка
menu-help-about = О программе { -brand }
menu-help-updates = Проверить обновления…
updates-title = Обновления
updates-checking = Поиск более новой версии…
updates-available = Доступна LightFXP { $version }. Это версия { $running }.
updates-latest = Это последняя версия ({ $running }).
updates-failed = Не удалось проверить обновления: { $reason }
updates-open = Открыть страницу загрузки

## Actions

action-ok = ОК
action-cancel = Отмена
action-connect = Подключиться
action-disconnect = Отключиться
action-abort = Прервать
action-refresh = Обновить
action-transfer = Передать
action-queue = В очередь
action-save = Сохранить
action-close = Закрыть

## Toolbar

toolbar-quick-connect-hint = хост:порт или адрес ftp://, ftpes://, sftp://
transfer-mode = Режим передачи
transfer-mode-auto = Авто
transfer-mode-binary = Двоичный
transfer-mode-ascii = ASCII

## File panes

pane-local = Локальный
pane-queue = Очередь
pane-status = Состояние
pane-not-connected = Нет подключения
pane-secure = Зашифрованное соединение ({ $protocol })
pane-insecure = Незашифрованное соединение
pane-path-hint = Путь к папке
pane-summary = Папок: { $folders } · Файлов: { $files } · { $size }
pane-selected = Выбрано: { $count } · { $size }
column-name = Имя
column-size = Размер
column-modified = Изменён
column-permissions = Права
column-owner = Владелец

## Queue

queue-items =
    { $count ->
        [one] { $count } элемент в очереди
        [few] { $count } элемента в очереди
       *[many] { $count } элементов в очереди
    }
queue-column-route = Маршрут
queue-column-progress = Ход
queue-kind-download = Загрузка
queue-kind-upload = Отправка
queue-kind-fxp = С сайта на сайт
queue-state-pending = Ожидание
queue-state-done = Готово
queue-state-failed = Ошибка

## Status bar

status-idle = Простой
status-transferring = Передача { $name }, { $speed }

## Live session

queue-kind-copy = Локальная копия
action-up = Родительская папка
action-delete = Удалить
action-rename = Переименовать
action-new-folder = Новая папка
action-show-hidden = Показывать скрытые файлы
action-copy-url = Копировать URL
pane-connect = Подключить
pane-connect-hint = Выберите, что показывает эта панель: файлы этого компьютера или сайт. Если в каждой панели открыт сайт, файлы передаются напрямую с одного сайта на другой (FXP).
pane-show-local = Файлы этого компьютера
pane-no-sites = Сохранённых сайтов пока нет
about-description = Клиент FTP, FTPS, SFTP и передачи с сайта на сайт (FXP)
about-version = Версия { $version }
about-licence = Свободное программное обеспечение: его можно распространять и изменять на условиях GNU General Public License версии 3 или более поздней. Никаких гарантий не предоставляется.
files-delete-one = Удалить { $name }?
files-delete-many = Удалить выбранные элементы ({ $count })?
files-delete-note = Папки удаляются вместе со всем содержимым.
files-delete-bin = Они попадут в корзину этого компьютера.
files-rename-label = Новое имя
files-new-folder-label = Имя папки
raw-command-hint = Прямая команда для активной панели
toolbar-password-hint = Пароль
certificate-title = Неизвестный сертификат
certificate-question = Сервер { $host } предъявил сертификат, которому нет доверия.
certificate-reason = Причина: { $reason }
certificate-fingerprint = Отпечаток SHA-256
certificate-trust = Доверять и подключиться
encryption-title = Устаревшее шифрование
encryption-question = Сервер { $host } предлагает только шифрование, которое больше не считается безопасным.
encryption-explanation = У него нет ни версий протокола, ни шифров, общих с теми, что LightFXP использует по умолчанию. Устаревший модуль (OpenSSL) всё ещё может подключиться к нему со старыми версиями TLS и шифрами, которые хуже защищают то, что передаётся по соединению.
encryption-kept = Выбор сохраняется вместе с сайтом: Менеджер сайтов, TLS, минимальная версия протокола.
encryption-once = Выбор действует только для этого соединения.
encryption-accept = Всё равно подключиться
hostkey-title = Неизвестный ключ хоста
hostkey-question = SFTP-сервер { $host } предъявил ключ хоста, который раньше не встречался.
hostkey-changed-title = Ключ хоста изменился
hostkey-changed-text = Ключ хоста { $host } не совпадает с принятым ранее. Возможно, соединение перехватывают, поэтому ничего не было отправлено. Если сайт действительно сменил ключ, забудьте старый в менеджере сайтов и подключитесь снова.
status-address-invalid = Неверный адрес сайта: { $reason }

menu-queue-stop = Остановить после текущей передачи
queue-kind-action = Действие
queue-state-skipped = Пропущено
queue-remove = Удалить из очереди
queue-move-top = В начало
queue-move-up = Выше
queue-move-down = Ниже
queue-move-bottom = В конец
queue-open-source = Открыть исходную папку
queue-open-target = Открыть папку назначения
queue-reset = Повторить
queue-mark-failed = Пометить как неудавшийся
queue-reset-all-failed = Повторить все неудавшиеся
queue-clear-failed = Удалить все неудавшиеся
queue-confirm-remove =
    { $count ->
        [one] Удалить этот элемент из очереди?
        [few] Удалить { $count } элемента из очереди?
       *[other] Удалить { $count } элементов из очереди?
    }
queue-confirm-clear = Удалить всё из очереди?
ask-title = Файл уже существует
ask-question = { $name } уже есть в месте назначения.
ask-source = Источник: { $size }
ask-target = Назначение: { $size }
ask-timeout = Без ответа будет перезаписан через { $seconds } с.
ask-overwrite = Перезаписать
ask-resume = Докачать
ask-rename = Переименовать старый
ask-skip = Пропустить

import-title = Импорт из FlashFXP
import-folder = Папка данных FlashFXP (та, где лежит Sites.dat)
import-look = Просмотреть
import-go = Импортировать
import-found = Найдено: сайтов — { $sites }, быстрых подключений — { $quick }, очередей — { $queues }.
import-done = Импортировано сайтов: { $sites }. Паролей в хранилище: { $passwords }.
import-no-vault = Паролей не импортировано: { $passwords }. Хранилище заблокировано или не создано. Разблокируйте его и повторите импорт.
import-left-out = Пропущено: { $name } ({ $reason })
import-not-understood = { $file }: настройки пока не распознаны и не импортированы: { $names }
import-queue-saved = Очередь { $name } сохранена среди очередей.
import-warning = FlashFXP хранит пароли в виде, который может прочитать кто угодно. Когда всё перенесено, удалите копию его файлов.

proxy-password-title = Пароль прокси
proxy-password-question = Прокси { $proxy } запрашивает пароль.

keys-title = Менеджер ключей
keys-empty = Ключей пока нет.
keys-locked = Ключи хранятся в хранилище: разблокируйте или создайте его, чтобы управлять ими.
keys-name = Название
keys-kind = Тип
keys-generate = Создать
keys-import = Импортировать
keys-file = Файл ключа
keys-passphrase = Парольная фраза файла, если есть
keys-public = Открытый ключ: скопируйте эту строку в разрешённые ключи сайта
keys-show-public = Показать открытый ключ
keys-name-taken = Ключ с таким названием уже есть.
keys-no-name = Ключу нужно название.
keys-done = Ключ { $name } сохранён в хранилище.

commands-title = Пользовательские команды
commands-command = Команда
commands-menu = Меню (уровни через /)
commands-shortcut = Сочетание клавиш
commands-add = Добавить команду
commands-unsupported = «{ $step }» в пользовательской команде пока недоступно.
commands-run = Выполнить

exit-title = Выйти из LightFXP?
exit-during-transfer = Идёт передача: при выходе она будет прервана.
exit-with-queue = В очереди ещё остались элементы.
exit-confirm = Выйти

## Server file search

search-title = Поиск файлов на сервере
search-site = Сайт: { $site }
search-name = Имя
search-look-in = Искать в
search-type = Тип
search-type-all = Файлы и папки
search-type-files = Файлы
search-type-folders = Папки
search-size-least = Размер не менее (КБ)
search-size-most = Размер не более (КБ)
search-depth = Глубина (0 = без ограничения)
search-follow-links = Переходить по ссылкам на папки
search-date = Изменён:
search-date-all = когда угодно
search-date-days = за последние дни:
search-date-months = за последние месяцы:
search-date-between = между
search-date-from = с
search-date-to = по
search-start = Искать
search-stop = Остановить
search-looking = Поиск в { $folder }
search-ended = Найдено { $found } в { $folders } папках
search-ended-stopped = Остановлено: найдено { $found } в { $folders } папках
search-unreadable = Не удалось получить список { $count } папок
search-bad-number = Размеры, глубина и количества должны быть целыми числами.
search-bad-date = Даты записываются как ГГГГ-ММ-ДД.
search-no-site = Сначала подключите панель к сайту.
search-go-to = Перейти в папку
search-column-folder = Папка

## Schedule of the queue

schedule-title = Запланировать очередь
schedule-about = Очередь запускается сама в указанный момент, если LightFXP в это время работает.
schedule-start = Запустить
schedule-at = в
schedule-on-complete = По завершении передачи
schedule-as-preferences = Как указано в настройках
schedule-stop = Остановить очередь, если она не завершена к
schedule-set = Запланировать
schedule-remove = Удалить расписание
schedule-in-force = Очередь запустится { $date } в { $time }
schedule-in-force-stop = и будет остановлена { $date } в { $time }, если не завершится
schedule-none = Расписания нет: очередь запускается, когда вы её запускаете.
schedule-bad-moment = Даты записываются как ГГГГ-ММ-ДД, а время как ЧЧ:ММ.
schedule-stop-before-start = Очередь нельзя остановить раньше, чем она запущена.

## View and edit

action-view = Просмотр
action-edit = Изменить
menu-tools-edits = Редактируемые файлы…
menu-tools-clipboard = Отслеживание скопированных адресов
clipboard-title = Адрес скопирован
clipboard-ask = Скопирован адрес сайта, а обе панели заняты. Подключить правую панель к этому адресу? Сайт, который она показывает сейчас, будет оставлен.
clipboard-connect = Подключить правую панель
clipboard-ignore = Пропустить
clipboard-taken = Адрес скопирован: { $address }
clipboard-queued = Скопированный адрес: { $name } добавлен в очередь
clipboard-not-found = Скопированный адрес: { $name } не найден
edits-title = Редактируемые файлы
edits-none = Ни один файл сайта не открыт для просмотра или изменения.
edits-state-fetching = Получение
edits-state-unchanged = Открыт
edits-state-changed = Изменён здесь
edits-state-uploading = Отправка
edits-state-uploaded = Отправлен
edits-state-failed = Ошибка
edits-upload = Отправить
edits-open = Открыть
edits-forget = Забыть
edits-history = Редактировались ранее
edits-clear-history = Очистить
edits-changed-title = Файл изменён
edits-changed-question = Файл { $name } сохранён. Отправить его на { $site }?
edits-not-now = Не сейчас
edits-site-gone = Панель больше не показывает { $site }: подключите её снова, чтобы отправить.
edits-open-failed = Не удалось открыть: { $reason }
text-read-only = Только чтение
text-not-text = Это не текст: показан как есть и здесь не редактируется.
text-too-large = Слишком большой, чтобы показать здесь.
text-unreadable = Не удалось прочитать файл.

## Space used on a server

menu-tools-space = Занятое место на сервере…
space-title = Занятое место на сервере
space-start-in = Начать в
space-calculate = Подсчитать
space-total = Файлов: { $files }, папок: { $folders }, размер: { $size }
space-stopped = Остановлено до конца: показано то, что успели подсчитать.
space-files-here = (файлы в этой папке)
space-column-files = Файлы
space-column-folders = Папки
space-no-folder = Укажите, с какой папки начать.
search-busy = На этом сайте уже идёт поиск: дождитесь его окончания или остановите.

## Queues kept as files

queue-restore-title = Очередь с прошлого раза
queue-restore-question =
    { $count ->
        [one] В прошлый раз в очереди остался { $count } элемент. Вернуть его?
        [few] В прошлый раз в очереди осталось { $count } элемента. Вернуть их?
       *[other] В прошлый раз в очереди осталось { $count } элементов. Вернуть их?
    }
queue-restore-yes = Восстановить
queue-restore-delete = Удалить
queue-restore-later = Не сейчас
queue-restore-delete-question = Удалить очередь, оставшуюся с прошлого раза? Это нельзя отменить.
queue-delete-saved-question = Удалить сохранённую очередь { $name }? Это нельзя отменить.
queue-delete-saved-go = Удалить
queue-save-title = Сохранить очередь
queue-save-name = Имя
queue-save-empty = Очередь пуста: сохранять нечего.
queue-save-no-folder = Этот профиль не хранится на диске: очередь сохранить некуда.
queue-save-bad-name = Имя состоит из букв, цифр, пробелов, точек, дефисов и подчёркиваний.
queue-saved =
    { $count ->
        [one] { $count } элемент сохранён как { $name }
        [few] { $count } элемента сохранено как { $name }
       *[other] { $count } элементов сохранено как { $name }
    }
queue-load-title = Загрузить очередь
queue-load-none = Сохранённых очередей нет.
queue-load-go = Загрузить

## End of the queue, and the welcome of a site

completion-title = Очередь завершена
completion-question = { $action } через { $seconds } с.
completion-now = Выполнить сейчас
login-message-title = Сообщение от { $site }
