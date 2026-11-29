#!/bin/sh
# Full FXP matrix, one process per source server. Usage (inside the client container): run-matrix.sh "gl1 gl2 proftpd pureftpd vsftpd" [modes]
SERVERS="${1:-gl1 gl2 proftpd pureftpd vsftpd}"; MODES="${2:-plain,none,sscn-act,sscn-pasv,cpsv}"
OUT="${OUT:-/lab/results}"; cd "$(dirname "$0")"
for s in $SERVERS; do
  ( for d in $SERVERS; do [ "$s" = "$d" ] || ONLY_SRC="$s" python3 matrix.py "$s,$d" "$MODES"; done > "$OUT/matrix-from-$s.txt" 2>&1 ) &
done
wait
cat "$OUT"/matrix-from-*.txt | grep -E '^ *[a-z0-9]+ -> '
