# SPDX-License-Identifier: GPL-3.0-or-later
# English is the source locale: add new messages here first.

-brand = LightFXP

app-title = { -brand }

action-ok = OK
action-cancel = Cancel
action-connect = Connect
action-disconnect = Disconnect
action-abort = Abort

pane-local = Local
pane-queue = Queue
pane-status = Status

queue-items =
    { $count ->
        [one] { $count } item in queue
       *[other] { $count } items in queue
    }
