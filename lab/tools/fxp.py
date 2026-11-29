#!/usr/bin/env python3
"""Site-to-site (FXP) transfer between two lab servers over raw sockets, printing the transcript.

usage: fxp.py SRC DST [MODE] [PASSIVE]
  MODE     plain      no TLS at all
           ctrl       TLS control channels, PROT C data (cleartext data)
           none       PROT P on both, no SSCN/CPSV (expected to fail: both ends act as TLS server)
           sscn-act   PROT P, SSCN ON sent to the active (PORT) side
           sscn-pasv  PROT P, SSCN ON sent to the passive (PASV) side
           cpsv       PROT P, CPSV instead of PASV on the passive side
  PASSIVE  dst (default: destination gets PASV, source gets PORT) or src
exit status 0 if the file arrived with the right size."""
import os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ftpraw import open_session

def fxp(src, dst, mode="plain", passive="dst", size=300_000, log=None, **ctxkw):
    log = log if log is not None else []
    tls = mode != "plain"; prot_p = mode not in ("plain", "ctrl")
    a = b = None
    try:
        a = open_session(src, tls=tls, log=log, **ctxkw); b = open_session(dst, tls=tls, log=log, **ctxkw)
        fn = "x%07d.bin" % random.randrange(10**7)
        for c in (a, b):
            c.cmd("TYPE I")
            if tls: c.cmd("PBSZ 0"); c.cmd("PROT P" if prot_p else "PROT C")
        log.append(f"# seed {fn} ({size} bytes) on {src} from the client")
        n = len(log); a.transfer("STOR " + fn, payload=os.urandom(size), prot_p=prot_p, pret=a.pret); del log[n:]
        P, A = (b, a) if passive == "dst" else (a, b)
        pcmd, acmd = ("STOR " + fn, "RETR " + fn) if passive == "dst" else ("RETR " + fn, "STOR " + fn)
        log.append(f"# FXP {src} -> {dst}, mode={mode}, passive side={P.name}, active side={A.name}")
        if mode == "sscn-act":
            if A.cmd("SSCN ON")[0] != 200: return "FAIL: active side refused SSCN ON", log
        if mode == "sscn-pasv":
            if P.cmd("SSCN ON")[0] != 200: return "FAIL: passive side refused SSCN ON", log
        if P.pret: P.cmd("PRET " + pcmd)
        code, text = P.cmd("CPSV" if mode == "cpsv" else "PASV")
        import re; m = re.search(r"(\d+),(\d+),(\d+),(\d+),(\d+),(\d+)", text)
        if code != 227 or not m: return "FAIL: passive side refused " + ("CPSV" if mode == "cpsv" else "PASV") + f" ({text[:60]})", log
        code, text = A.cmd("PORT " + ",".join(m.groups()))
        if code != 200: return f"FAIL: active side refused PORT ({text[:70]})", log
        P.send(pcmd); A.send(acmd)
        c1, t1 = safe(A)
        c2, t2 = safe(P)
        if c1 // 100 != 1 or c2 // 100 != 1:
            bad = t1 if c1 // 100 != 1 else t2
            return f"FAIL: transfer not started ({bad[:80]})", log
        c1, t1 = safe(A); c2, t2 = safe(P)
        code, text = b.cmd("SIZE " + fn)
        ok = c1 // 100 == 2 and c2 // 100 == 2 and text.split()[-1] == str(size)
        for c in (a, b): c.cmd("DELE " + fn)
        if ok: return "OK", log
        bad = t1 if c1 // 100 != 2 else (t2 if c2 // 100 != 2 else "size mismatch: " + text)
        return f"FAIL: {bad[:90]}", log
    except Exception as e:
        log.append(f"# exception {e!r}")
        return f"FAIL: {str(e)[:90]}", log
    finally:
        for c in (a, b):
            if c: c.close()

def safe(f):
    try: return f.resp()
    except Exception as e:
        f.log.append(f"{f.name} ! {e!r}"); return 0, repr(e)

if __name__ == "__main__":
    src, dst = sys.argv[1], sys.argv[2]
    mode = sys.argv[3] if len(sys.argv) > 3 else "plain"
    passive = sys.argv[4] if len(sys.argv) > 4 else "dst"
    res, log = fxp(src, dst, mode, passive)
    print("\n".join(log)); print("RESULT:", res)
    sys.exit(0 if res == "OK" else 1)
