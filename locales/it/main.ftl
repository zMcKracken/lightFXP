# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

action-ok = OK
action-cancel = Annulla
action-connect = Connetti
action-disconnect = Disconnetti
action-abort = Interrompi

pane-local = Locale
pane-queue = Coda
pane-status = Stato

queue-items =
    { $count ->
        [one] { $count } elemento in coda
       *[other] { $count } elementi in coda
    }
