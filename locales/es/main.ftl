# SPDX-License-Identifier: GPL-3.0-or-later

-brand = LightFXP

app-title = { -brand }

action-ok = Aceptar
action-cancel = Cancelar
action-connect = Conectar
action-disconnect = Desconectar
action-abort = Abortar

pane-local = Local
pane-queue = Cola
pane-status = Estado

queue-items =
    { $count ->
        [one] { $count } elemento en cola
       *[other] { $count } elementos en cola
    }
