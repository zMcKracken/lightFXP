#!/usr/bin/env python3
"""Smoke test: every FTP(S) endpoint of the lab logs in, lists, uploads and downloads. Exit 0 if all pass.
usage: smoke.py [server ...]"""
import os, ssl, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from servers import SERVERS
from ftpraw import open_session
V = ssl.TLSVersion
CASES = []
for n, s in SERVERS.items():
    if n == "legacy":
        CASES += [(n, "explicit TLS1.0", dict(tls=True, maxv=V.TLSv1)), (n, "explicit TLS1.1", dict(tls=True, minv=V.TLSv1_1, maxv=V.TLSv1_1)),
                  (n, "explicit TLS1.2 (must fail)", dict(tls=True, minv=V.TLSv1_2)), (n, "implicit TLS1.0", dict(implicit=True, maxv=V.TLSv1))]
        continue
    CASES += [(n, "plain", {}), (n, "explicit TLS1.2", dict(tls=True, maxv=V.TLSv1_2)), (n, "explicit TLS1.3", dict(tls=True, minv=V.TLSv1_3))]
    if "iport" in s: CASES.append((n, "implicit TLS", dict(implicit=True)))
want = sys.argv[1:]; bad = 0
for name, label, kw in CASES:
    if want and name not in want: continue
    log = []; f = None
    try:
        f = open_session(name, log=log, **kw); sec = bool(kw)
        f.cmd("TYPE I")
        if sec: f.cmd("PBSZ 0"); f.cmd("PROT P")
        data = os.urandom(50_000); fn = "s%06d.bin" % (os.getpid() % 10**6)
        f.transfer("STOR " + fn, payload=data, prot_p=sec, pret=f.pret)
        got = f.transfer("RETR " + fn, prot_p=sec, pret=f.pret)
        f.cmd("TYPE A"); lst = f.transfer("LIST", prot_p=sec, pret=f.pret); f.cmd("DELE " + fn)
        tlsinfo = [l.split("# ")[1] for l in log if "# control TLS" in l or "# data TLS" in l]
        ok = got == data and fn.encode() in lst
        res = ("OK   " if ok else "FAIL ") + "; ".join(dict.fromkeys(tlsinfo))
    except Exception as e:
        ok = False; res = "FAIL " + str(e)[:110]
    finally:
        if f: f.close()
    expect_fail = "must fail" in label
    if ok == expect_fail: bad += 1
    print(f"{name:>9} {label:<28} {res}" + ("   (expected failure)" if expect_fail and not ok else ""), flush=True)
sys.exit(1 if bad else 0)
