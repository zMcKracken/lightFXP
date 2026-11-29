# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

action-ok = ОК
action-cancel = Отмена
action-connect = Подключиться
action-disconnect = Отключиться
action-abort = Прервать

pane-local = Локальный
pane-queue = Очередь
pane-status = Состояние

queue-items =
    { $count ->
        [one] { $count } элемент в очереди
        [few] { $count } элемента в очереди
       *[many] { $count } элементов в очереди
    }
