# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

action-ok = OK
action-cancel = Annuler
action-connect = Connecter
action-disconnect = Déconnecter
action-abort = Interrompre

pane-local = Local
pane-queue = File d'attente
pane-status = État

queue-items =
    { $count ->
        [one] { $count } élément en file d'attente
       *[other] { $count } éléments en file d'attente
    }
