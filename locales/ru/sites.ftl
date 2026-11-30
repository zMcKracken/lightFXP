# SPDX-License-Identifier: GPL-3.0-or-later

sites-title = Менеджер сайтов
sites-search-hint = Поиск сайтов
sites-new-site = Новый сайт
sites-new-group = Новая группа
sites-options-search-hint = Поиск параметров
sites-inherited = Унаследовано от { $from }
sites-legacy-warning = Этот сайт использует устаревшее шифрование, которое больше не считается безопасным.

## Sections

sites-section-general = Общие
sites-section-ftp = FTP
sites-section-tls = TLS
sites-section-transfer = Передача
sites-section-sftp = SFTP
sites-section-bookmarks = Закладки

## General

sites-field-name = Название сайта
sites-field-connection-type = Тип подключения
sites-conn-ftp = FTP (без шифрования)
sites-conn-ftpes = FTP с явным TLS (AUTH TLS)
sites-conn-ftps-implicit = FTP с неявным TLS
sites-conn-sftp = SFTP через SSH
sites-field-address = Адрес
sites-field-port = Порт
sites-field-login-type = Тип входа
sites-login-normal = Обычный
sites-login-anonymous = Анонимный
sites-login-prompt = Запрашивать пароль
sites-login-key = По ключу
sites-field-user = Имя пользователя
sites-field-password = Пароль
sites-field-remote-path = Удалённый путь
sites-field-local-path = Локальный путь
sites-field-notes = Заметки

## FTP

sites-field-list-command = Команда списка
sites-list-auto = Автоопределение
sites-field-data-mode = Режим соединения данных
sites-data-global = Как в общих настройках
sites-data-passive = Пассивный (PASV)
sites-data-active = Активный (PORT)

## TLS

sites-field-secure-listing = Шифровать список файлов
sites-field-secure-transfers = Шифровать передачу файлов
sites-field-secure-fxp = Шифровать передачу с сайта на сайт

## Transfer

sites-field-fxp-method = Способ передачи с сайта на сайт
sites-fxp-direct = Прямой (FXP)
sites-fxp-indirect = Непрямой (через этот компьютер)
sites-field-fxp-source-active = Как источник использовать активный режим (PORT)
sites-field-fxp-target-passive = Как получатель использовать пассивный режим (PASV)

## Менеджер сайтов с сохранёнными сайтами и хранилище

sites-conn-ftpes-ssl = FTP с явным TLS (AUTH SSL)
sites-login-agent = Ключ в SSH-агенте
sites-field-addresses-hint = По одному в строке: хост или хост:порт
sites-field-account = Учётная запись (ACCT)
sites-section-connection = Соединение
sites-global = Общая настройка ({ $value })
sites-custom = Своё значение
choice-yes = Да
choice-no = Нет
sites-field-list-parameters = Параметры списка
sites-list-params-default = Без параметров
sites-list-params-hidden = Показывать скрытые файлы (-al)
sites-list-params-custom = Свои параметры
sites-field-passive-address = Адрес в пассивном режиме
sites-passive-auto = Определять автоматически
sites-passive-site = Всегда адрес сайта
sites-passive-announced = Как сообщает сервер
sites-field-appe = Использовать APPE для докачки на сервер
sites-field-use-feat = Запрашивать возможности сервера (FEAT)
sites-field-pret = Отправлять PRET перед передачей
sites-pret-auto = Когда это нужно серверу
sites-pret-always = Всегда
sites-pret-never = Никогда
sites-field-allow-clear-fxp = Разрешить передачу между сайтами без шифрования, если оно невозможно
sites-field-check-data-cert = Проверять сертификат соединений данных
sites-field-tls-min = Минимальная версия TLS
sites-field-certificates = Сертификат сервера
sites-certificates-count = принято: { $count }
sites-certificates-reset = Забыть
sites-field-host-keys = Ключ хоста
sites-field-private-key = Закрытый ключ
sites-field-connect-timeout = Тайм-аут соединения (секунды)
sites-field-retry-delay = Пауза между попытками (секунды)
sites-field-retry-count = Число повторных попыток
sites-field-bind-address = Локальный IP-адрес для соединения
sites-delete = Удалить
sites-delete-confirm = Точно удалить?
sites-duplicate = Дублировать
sites-none-selected = Выберите сайт или создайте новый.
sites-saved = Сохранено.
sites-unsaved = Сохранить изменения в { $name }?
action-discard = Не сохранять
sites-group-note = Группа: её настройки действуют для сайтов внутри
sites-group-rename = Название группы
sites-error-name = Нужно указать название.
sites-error-address = Сайту нужен адрес вида хост или хост:порт.
sites-error-port = Порт должен быть числом от 1 до 65535.
sites-error-duplicate = Такое название там уже есть.
sites-error-storage = Не удалось сохранить: { $reason }
sites-password-locked = Разблокируйте хранилище, чтобы увидеть или сохранить пароль
sites-password-no-vault = Создайте хранилище, чтобы сохранить пароль
vault-create-title = Создание хранилища
vault-unlock-title = Разблокировка хранилища
vault-explain = Пароли хранятся зашифрованными под одним мастер-паролем. Если его забыть, восстановить их невозможно.
vault-master-password = Мастер-пароль
vault-repeat = Повторите
vault-create = Создать
vault-unlock = Разблокировать
vault-mismatch = Пароли не совпадают.
vault-empty = Мастер-пароль не может быть пустым.
vault-wrong = Неверный мастер-пароль.
password-title = Требуется пароль
password-question = Пароль для { $site }
vault-remember = Запомнить в системном хранилище учётных данных
