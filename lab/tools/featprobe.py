#!/usr/bin/env python3
"""Feature probe (ftplib based): FEAT, a list of optional commands, listings, CCC.
usage: featprobe.py probe SERVER [SERVER ...]   |   featprobe.py tls SERVER [...]"""
import ftplib, ssl, socket, sys, time, os, io, re, itertools, random

CA = os.environ.get("LAB_CA")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from servers import SERVERS
TO = 15

def ctx(minv=None, maxv=None, legacy=False):
    c = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    c.check_hostname = False
    if CA: c.load_verify_locations(CA)
    else: c.verify_mode = ssl.CERT_NONE
    if legacy:
        c.set_ciphers("ALL:@SECLEVEL=0")
        c.minimum_version = ssl.TLSVersion.TLSv1
    if minv: c.minimum_version = minv
    if maxv: c.maximum_version = maxv
    return c

class ImplicitFTP(ftplib.FTP_TLS):
    def connect(self, host="", port=0, timeout=-999, source_address=None):
        if host: self.host = host
        if port: self.port = port
        if timeout != -999: self.timeout = timeout
        s = socket.create_connection((self.host, self.port), self.timeout)
        self.af = s.family
        self.sock = self.context.wrap_socket(s, server_hostname=self.host)
        self.file = self.sock.makefile("r", encoding=self.encoding)
        self.welcome = self.getresp()
        return self.welcome

def connect(name, tls=False, implicit=False, **ck):
    s = SERVERS[name]; user = s.get("user", "tester"); pw = s.get("pw", "tester")
    if implicit:
        f = ImplicitFTP(context=ctx(**ck), timeout=TO); f.connect(s["host"], s["iport"]); f.login(user, pw)
    elif tls:
        f = ftplib.FTP_TLS(context=ctx(**ck), timeout=TO); f.connect(s["host"], s["port"]); f.auth(); f.login(user, pw)
    else:
        f = ftplib.FTP(timeout=TO); f.connect(s["host"], s["port"]); f.login(user, pw)
    f.lab = name
    return f

def cmd(f, c):
    try:
        return f.sendcmd(c).replace("\n", " | ")
    except ftplib.all_errors as e:
        return "ERR " + str(e).replace("\n", " | ")

def short(s, n=150): return s if len(s) <= n else s[:n] + "…"

def probe(name, tls):
    print(f"\n=== PROBE {name} tls={tls}")
    try:
        t0 = time.time(); f = connect(name, tls=tls); dt = time.time() - t0
    except Exception as e:
        print("  CONNECT/LOGIN FAILED:", repr(e)); return
    print(f"  login ok in {dt:.2f}s; banner: {short(f.welcome.replace(chr(10),' | '),120)}")
    if tls: print("  ctrl TLS:", f.sock.version(), f.sock.cipher()[0])
    print("  FEAT:", cmd(f, "FEAT"))
    print("  SYST:", cmd(f, "SYST"))
    fn = "p%06d.bin" % random.randrange(10**6)
    try:
        if tls: f.prot_p()
        f.storbinary("STOR " + fn, io.BytesIO(os.urandom(4096)))
        print("  upload(PASV) ok", fn)
    except Exception as e: print("  upload FAILED", repr(e))
    tests = ["PRET LIST", "PRET RETR " + fn, "SSCN", "SSCN ON", "SSCN OFF", "CPSV", "ABOR", "SITE XDUPE 3", "XDUPE 3", "STAT -l", "STAT -la /",
             "MLST " + fn, "MDTM " + fn, "MFMT 20200102030405 " + fn, "MDTM 20200102030405 " + fn, "SITE UTIME " + fn + " 20200102030405 20200102030405 20200102030405 UTC",
             "SIZE " + fn, "XCRC " + fn, "XMD5 " + fn, "XSHA1 " + fn, "HASH " + fn, "MODE Z", "MODE S", "EPSV", "ABOR", "CEPR ON", "CLNT labprobe", "OPTS UTF8 ON", "OPTS MLST type;size;modify;",
             "REST 100", "REST 0", "ALLO 100", "NOOP", "LANG", "HOST lab.test", "PWD", "XPWD", "SITE HELP", "SITE WHO", "SITE NEW", "SITE DUPE test", "SITE CHMOD 644 " + fn,
             "SITE INVITE nick", "SITE IDLE 100", "SITE STAT", "SITE SYMLINK a b", "SITE CPFR " + fn, "AVBL", "THMB", "COMB", "RMDA x", "DSIZ /", "SPSV", "LPSV", "HELP"]
    for c in tests:
        print(f"  {c!r:42} -> {short(cmd(f, c))}")
    for lc in ("MLSD", "LIST", "LIST -al", "NLST"):
        try:
            lines = []; f.retrlines(lc, lines.append); print(f"  {lc} ok, {len(lines)} lines; first: {short(lines[0],110) if lines else ''}")
        except Exception as e: print(f"  {lc} FAILED {short(repr(e))}")
    try:
        f.set_pasv(False); lines = []; f.retrlines("LIST", lines.append); print("  LIST active(PORT) ok", len(lines)); f.set_pasv(True)
    except Exception as e: print("  LIST active(PORT) FAILED", short(repr(e))); f.set_pasv(True)
    cmd(f, "DELE " + fn)
    try: f.quit()
    except Exception: pass
    if tls:
        try:
            f = connect(name, tls=True); r = cmd(f, "CCC"); print("  CCC ->", short(r))
            f.close()
        except Exception as e: print("  CCC test error", repr(e))

def tlsmatrix(name, implicit=False):
    V = ssl.TLSVersion
    for label, kw in (("TLS1.0", dict(minv=V.TLSv1, maxv=V.TLSv1, legacy=True)), ("TLS1.1", dict(minv=V.TLSv1_1, maxv=V.TLSv1_1, legacy=True)),
                      ("TLS1.2", dict(minv=V.TLSv1_2, maxv=V.TLSv1_2)), ("TLS1.3", dict(minv=V.TLSv1_3, maxv=V.TLSv1_3))):
        try:
            f = connect(name, tls=True, implicit=implicit, **kw); f.prot_p()
            v = f.sock.version(); cph = f.sock.cipher()[0]
            # data connection: does the server resume our session, and does it work when we do NOT offer one?
            res = []
            for offer in (True, False):
                try:
                    f.voidcmd("TYPE A"); conn = None
                    host, port = f.makepasv(); raw = socket.create_connection((host, port), TO)
                    resp = f.sendcmd("LIST")
                    conn = f.context.wrap_socket(raw, server_hostname=f.host, session=f.sock.session if offer else None)
                    data = b""
                    while True:
                        b = conn.recv(8192)
                        if not b: break
                        data += b
                    reused = conn.session_reused
                    try: conn.unwrap()
                    except Exception: pass
                    conn.close(); f.voidresp()
                    res.append(f"offer_session={offer}: ok reused={reused}")
                except Exception as e:
                    res.append(f"offer_session={offer}: FAIL {short(repr(e),90)}")
                    try: f.close()
                    except Exception: pass
                    try: f = connect(name, tls=True, implicit=implicit, **kw); f.prot_p()
                    except Exception: break
            print(f"  {name} {'implicit ' if implicit else ''}{label}: ctrl ok {v} {cph}; data LIST: " + "; ".join(res))
            try: f.close()
            except Exception: pass
        except Exception as e:
            print(f"  {name} {'implicit ' if implicit else ''}{label}: FAIL {short(repr(e),120)}")

def get2(f):
    """read one response without raising"""
    try: return f.getresp().replace("\n", " | ")
    except ftplib.all_errors as e: return "ERR " + str(e).replace("\n", " | ")

def fxp(src, dst, mode="plain", passive="dst", pret=False, size=200_000, verbose=False, **ck):
    """mode: plain | none (PROT P, no SSCN/CPSV) | sscn-act | sscn-pasv | cpsv"""
    tls = mode != "plain"
    log = []
    a = b = None
    try:
        a = connect(src, tls=tls, **ck); b = connect(dst, tls=tls, **ck)
        fn = "x%06d.bin" % random.randrange(10**6); payload = os.urandom(size)
        if tls: a.prot_p()
        a.storbinary("STOR " + fn, io.BytesIO(payload))
        for c in (a, b):
            c.voidcmd("TYPE I")
            if tls and c is b: c.prot_p()
        P, A = (b, a) if passive == "dst" else (a, b)
        pcmd, acmd = (("STOR " + fn, "RETR " + fn) if passive == "dst" else ("RETR " + fn, "STOR " + fn))
        if mode == "sscn-act": log.append(f"{A.lab} SSCN ON: " + cmd(A, "SSCN ON"))
        if mode == "sscn-pasv": log.append(f"{P.lab} SSCN ON: " + cmd(P, "SSCN ON"))
        if pret:
            log.append(f"{P.lab} PRET: " + cmd(P, "PRET " + pcmd))
        r = cmd(P, "CPSV" if mode == "cpsv" else "PASV"); log.append(f"{P.lab} {'CPSV' if mode=='cpsv' else 'PASV'}: {r}")
        m = re.search(r"(\d+),(\d+),(\d+),(\d+),(\d+),(\d+)", r)
        if not m or r.startswith("ERR"): return "FAIL(pasv) " + short(r, 80), log
        r = cmd(A, "PORT " + ",".join(m.groups())); log.append(f"{A.lab} PORT: {r}")
        if r.startswith("ERR"): return "FAIL(port) " + short(r, 80), log
        P.putcmd(pcmd); A.putcmd(acmd)
        r1 = get2(A); log.append(f"{A.lab} {acmd.split()[0]}: {r1}")
        r2 = get2(P); log.append(f"{P.lab} {pcmd.split()[0]}: {r2}")
        ok1 = r1[:1] == "1"; ok2 = r2[:1] == "1"
        f1 = get2(A) if ok1 else r1; f2 = get2(P) if ok2 else r2
        if ok1: log.append(f"{A.lab} final: {f1}")
        if ok2: log.append(f"{P.lab} final: {f2}")
        if not (ok1 and ok2):
            # unblock whichever side is still waiting
            for c in (A, P):
                try: c.close()
                except Exception: pass
            return "FAIL(start) " + short((r1 if not ok1 else r2), 90), log
        sz = cmd(b, "SIZE " + fn); log.append(f"{dst} SIZE: {sz}")
        good = f1[:1] == "2" and f2[:1] == "2" and sz.split()[-1] == str(size)
        for c in (a, b): cmd(c, "DELE " + fn)
        return ("OK" if good else "FAIL(xfer) " + short(f1 if f1[:1] != "2" else (f2 if f2[:1] != "2" else sz), 90)), log
    except Exception as e:
        return "FAIL(exc) " + short(repr(e), 100), log
    finally:
        for c in (a, b):
            try:
                if c: c.close()
            except Exception: pass

if __name__ == "__main__":
    what = sys.argv[1]
    if what == "probe":
        for n in sys.argv[2:]:
            probe(n, False); probe(n, True)
    elif what == "tls":
        for n in sys.argv[2:]:
            tlsmatrix(n)
            if "iport" in SERVERS[n]: tlsmatrix(n, implicit=True)
    elif what == "fxp":
        names = sys.argv[2].split(","); modes = sys.argv[3].split(","); verbose = len(sys.argv) > 4
        pretset = set(os.environ.get("PRET", "drftpd").split(","))
        for s_, d_ in itertools.permutations(names, 2):
            for mode in modes:
                for passive in ("dst", "src"):
                    res, log = fxp(s_, d_, mode, passive, pret=((d_ if passive == "dst" else s_) in pretset))
                    print(f"{s_:>9} -> {d_:<9} {mode:<9} passive={passive}: {res}")
                    if verbose or (os.environ.get("VFAIL") and not res.startswith("OK")):
                        for l in log: print("        ", short(l, 200))
