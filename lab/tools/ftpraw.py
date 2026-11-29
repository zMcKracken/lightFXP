"""Minimal raw-socket FTP/FTPS client that records the exact command/reply transcript.
Only what the lab needs: control channel, AUTH TLS / implicit TLS, one client-side data transfer."""
import os, re, socket, ssl

TIMEOUT = float(os.environ.get("FTP_TIMEOUT", "12"))
CA = os.environ.get("LAB_CA", "/lab/certs/ca.crt")

def tls_context(minv=None, maxv=None, legacy=False):
    c = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    c.check_hostname = False
    if os.path.exists(CA): c.load_verify_locations(CA)
    else: c.verify_mode = ssl.CERT_NONE
    if legacy:
        c.set_ciphers("ALL:@SECLEVEL=0"); c.minimum_version = ssl.TLSVersion.TLSv1
    if minv: c.minimum_version = minv
    if maxv: c.maximum_version = maxv
    return c

class Ftp:
    def __init__(self, name, host, port, log=None, implicit=False, ctx=None):
        self.name, self.host, self.log, self.ctx = name, host, log if log is not None else [], ctx
        self.sock = socket.create_connection((host, port), TIMEOUT)
        self.tls = False
        if implicit:
            self.sock = self.ctx.wrap_socket(self.sock, server_hostname=host); self.tls = True
        self.buf = b""
        self.banner = self.resp()

    # --- control channel
    def _line(self):
        while b"\n" not in self.buf:
            d = self.sock.recv(4096)
            if not d: raise EOFError("control connection closed")
            self.buf += d
        line, self.buf = self.buf.split(b"\n", 1)
        return line.rstrip(b"\r").decode("utf-8", "replace")
    def resp(self):
        lines = [self._line()]
        if re.match(r"^\d{3}-", lines[0]):
            code = lines[0][:3]
            while not re.match("^" + code + " ", lines[-1]): lines.append(self._line())
        text = "\n".join(lines)
        self.log.append(f"{self.name} < " + text.replace("\n", f"\n{self.name} < "))
        return int(lines[-1][:3]), text
    def send(self, line):
        self.log.append(f"{self.name} > " + ("PASS ****" if line.startswith("PASS ") else line))
        self.sock.sendall(line.encode() + b"\r\n")
    def cmd(self, line):
        self.send(line)
        try: return self.resp()
        except (OSError, EOFError) as e:
            self.log.append(f"{self.name} ! {e!r}"); return 0, repr(e)
    def auth_tls(self):
        code, text = self.cmd("AUTH TLS")
        if code != 234: raise RuntimeError("AUTH TLS refused: " + text)
        self.sock = self.ctx.wrap_socket(self.sock, server_hostname=self.host); self.tls = True
        self.log.append(f"{self.name} # control TLS: {self.sock.version()} {self.sock.cipher()[0]}")
    def login(self, user, pw):
        code, text = self.cmd("USER " + user)
        if code == 331: code, text = self.cmd("PASS " + pw)
        if code not in (230, 202): raise RuntimeError("login failed: " + text)
    def close(self):
        try:
            self.sock.settimeout(2); self.sock.sendall(b"QUIT\r\n"); self.sock.recv(200)
        except (OSError, ValueError): pass
        try: self.sock.close()
        except OSError: pass

    # --- client-side data transfer (passive), used to seed/verify files
    def pasv(self, command="PASV"):
        code, text = self.cmd(command)
        m = re.search(r"(\d+),(\d+),(\d+),(\d+),(\d+),(\d+)", text)
        if code != 227 or not m: raise RuntimeError(command + " failed: " + text)
        g = m.groups(); return ".".join(g[:4]), int(g[4]) * 256 + int(g[5]), ",".join(g)
    def transfer(self, command, payload=None, prot_p=False, pret=False, reuse=True):
        """STOR (payload given) or RETR/LIST (returns bytes) over a passive data connection."""
        if pret: self.cmd("PRET " + command)
        host, port, _ = self.pasv()
        raw = socket.create_connection((host, port), TIMEOUT)
        self.send(command); code, text = self.resp()
        if code not in (125, 150): raw.close(); raise RuntimeError(command + " refused: " + text)
        d = raw
        if prot_p:
            d = self.ctx.wrap_socket(raw, server_hostname=self.host, session=self.sock.session if reuse else None)
            self.log.append(f"{self.name} # data TLS: {d.version()} reused={d.session_reused}")
        out = b""
        if payload is not None: d.sendall(payload)
        else:
            while True:
                b = d.recv(65536)
                if not b: break
                out += b
        if prot_p:
            try: d.unwrap()
            except (OSError, ssl.SSLError): pass
        d.close()
        code, text = self.resp()
        if code not in (226, 250): raise RuntimeError(command + " failed: " + text)
        return out

def open_session(name, tls=False, implicit=False, log=None, **ctxkw):
    from servers import SERVERS
    s = SERVERS[name]
    ctx = tls_context(legacy=s.get("legacy", False), **ctxkw) if (tls or implicit) else None
    f = Ftp(name, s["host"], s["iport"] if implicit else s["port"], log=log, implicit=implicit, ctx=ctx)
    if tls and not implicit: f.auth_tls()
    f.login(s["user"], s["pw"])
    f.pret = s.get("pret", False)
    return f
