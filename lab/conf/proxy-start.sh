#!/bin/sh
# Proxies for the lab, all in one container:
#   1080  SOCKS 4, 4a and 5 without authentication   (OpenSSH dynamic forwarding)
#   1081  SOCKS 5 with user name and password        (microsocks, tester/tester)
#   8888  HTTP CONNECT without authentication        (tinyproxy)
#   8889  HTTP CONNECT with Basic authentication     (tinyproxy, tester/tester)
#   2121  FTP proxy, "USER user@host:port"           (SuSE proxy-suite ftp-proxy)
set -eu

# --- SOCKS 4/4a/5: an SSH connection to ourselves with -D -------------------
mkdir -p /run/sshd /root/.ssh
useradd -m -s /bin/sh tunnel 2>/dev/null || true
[ -f /root/.ssh/tunnel ] || ssh-keygen -q -t ed25519 -N '' -f /root/.ssh/tunnel
install -d -m 700 -o tunnel -g tunnel /home/tunnel/.ssh
install -m 600 -o tunnel -g tunnel /root/.ssh/tunnel.pub /home/tunnel/.ssh/authorized_keys
ssh-keygen -A >/dev/null
/usr/sbin/sshd -p 2222 -o ListenAddress=127.0.0.1 -o PasswordAuthentication=no -o AllowTcpForwarding=yes
tries=0
until ssh -f -N -D 0.0.0.0:1080 -p 2222 -i /root/.ssh/tunnel \
        -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null \
        -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 tunnel@127.0.0.1 2>/dev/null; do
    tries=$((tries + 1)); [ "$tries" -lt 20 ] || { echo "ssh -D did not start" >&2; exit 1; }
    sleep 0.5
done

# --- SOCKS 5 with a password -------------------------------------------------
microsocks -q -p 1081 -u tester -P tester &

# --- HTTP CONNECT ----------------------------------------------------------------
# Without ConnectPort lines every port may be tunnelled to.
mkdir -p /run/tinyproxy; chown tinyproxy:tinyproxy /run/tinyproxy
for flavour in open auth; do
    port=8888; [ "$flavour" = auth ] && port=8889
    {
        echo "User tinyproxy"; echo "Group tinyproxy"; echo "Port $port"; echo "Timeout 600"
        echo "PidFile \"/run/tinyproxy/$flavour.pid\""; echo "MaxClients 50"
        echo "Allow 10.213.77.0/24"; echo "Allow 127.0.0.1"
        [ "$flavour" = auth ] && echo "BasicAuth tester tester"
    } > "/tmp/tinyproxy-$flavour.conf"
    tinyproxy -c "/tmp/tinyproxy-$flavour.conf"
done

# --- FTP proxy ---------------------------------------------------------------------
# "Magic user": USER user@host[:port] names the server to pass the login on to.
cat > /tmp/ftp-proxy.conf <<'CONF'
[-Global-]
ServerType		standalone
Listen			0.0.0.0
Port			2121
User			nobody
Group			nogroup
AllowMagicUser		yes
DestinationAddress	10.213.77.21
DestinationTransferMode	passive
PassiveMinDataPort	50800
PassiveMaxDataPort	50849
LogDestination		/tmp/ftp-proxy.log
CONF
exec ftp-proxy -d -n -f /tmp/ftp-proxy.conf
