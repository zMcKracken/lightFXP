# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

action-ok = OK
action-cancel = Abbrechen
action-connect = Verbinden
action-disconnect = Trennen
action-abort = Abbrechen

pane-local = Lokal
pane-queue = Warteschlange
pane-status = Status

queue-items =
    { $count ->
        [one] { $count } Element in der Warteschlange
       *[other] { $count } Elemente in der Warteschlange
    }
