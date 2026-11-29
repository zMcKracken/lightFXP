"""Lab server registry (test credentials only)."""
SERVERS = {
    # name:    host (static IP on the lab network), control port, implicit-FTPS port, user, password, needs PRET
    "gl1":      dict(host="10.213.77.11", port=1337, iport=990,  user="tester", pw="tester"),
    "gl2":      dict(host="10.213.77.12", port=1337, iport=990,  user="tester", pw="tester"),
    "proftpd":  dict(host="10.213.77.21", port=21,   iport=990,  user="tester", pw="tester"),
    "pureftpd": dict(host="10.213.77.22", port=21,                user="tester", pw="tester"),
    "vsftpd":   dict(host="10.213.77.23", port=21,   iport=990,  user="tester", pw="tester"),
    "drftpd":   dict(host="10.213.77.31", port=2121,              user="drftpd", pw="drftpd", pret=True),
    "legacy":   dict(host="10.213.77.51", port=21,   iport=990,  user="tester", pw="tester", legacy=True),
}
