#!/usr/bin/env python3
"""Run the FXP matrix over the given servers and print one line per cell.
usage: matrix.py gl1,gl2,proftpd [plain,sscn-act,sscn-pasv,cpsv,none]   (VFAIL=1 prints transcripts of failures)"""
import itertools, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fxp import fxp
names = sys.argv[1].split(",")
modes = (sys.argv[2] if len(sys.argv) > 2 else "plain,none,sscn-act,sscn-pasv,cpsv").split(",")
pairs = list(itertools.permutations(names, 2)) if not os.environ.get("SELF") else [(n, n) for n in names]
only = os.environ.get("ONLY_SRC")
for s, d in pairs:
    if only and s != only: continue
    for mode in modes:
        for passive in ("dst", "src"):
            res, log = fxp(s, d, mode, passive)
            print(f"{s:>9} -> {d:<9} {mode:<9} passive={passive}: {res}", flush=True)
            if os.environ.get("VFAIL") and res != "OK": print("      " + "\n      ".join(log[-14:]))
