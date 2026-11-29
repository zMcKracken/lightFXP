#!/usr/bin/env python3
"""Send raw commands to a lab server and print the transcript. usage: rawcmd.py SERVER [--tls|--implicit] "CMD" ["CMD" ...]"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ftpraw import open_session
name = sys.argv[1]; args = sys.argv[2:]
tls = "--tls" in args; implicit = "--implicit" in args
log = []; f = open_session(name, tls=tls, implicit=implicit, log=log); del log[:]
for c in [a for a in args if not a.startswith("--")]: f.cmd(c)
print("\n".join(log)); f.close()
