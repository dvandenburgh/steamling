#!/bin/bash
# Signs the NeuralScale bridge DLL so the in-game NGX loader will load it.
#
# NVIDIA's NGX loader is linked into every DLSS game, and before it loads the core DLL (our
# nvngx.dll) it checks the file carries a valid NVIDIA signature. We make a throwaway code-signing
# certificate whose subject names NVIDIA Corporation, sign the bridge with it, and ship the
# certificate so steamling-game-launch can trust it inside each game's own prefix. The private key
# never leaves this build; the certificate is trusted only in the user's prefix, and only our own
# reimplementation is ever signed or loaded, so the loader never meets a real NVIDIA binary.
#
# sbsign writes an Authenticode signature, the same kind Secure Boot uses, which is what the loader
# and Wine's WinVerifyTrust read.
#
# Usage: sign-bridge.sh NEURALSCALE_DIR   (the installed share/neuralscale tree)
set -euo pipefail

nsdir=$1
dll="${nsdir}/dll/nvngx.dll"
[ -f "${dll}" ] || { echo "sign-bridge: ${dll} is missing" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "${work}"' EXIT

# A self-signed root, and a code-signing leaf whose subject names NVIDIA Corporation.
openssl req -x509 -newkey rsa:2048 -keyout "${work}/ca.key" -out "${work}/ca.crt" \
  -days 7300 -nodes -subj "/CN=Steamling Local NGX Root" >/dev/null 2>&1
openssl req -newkey rsa:2048 -keyout "${work}/leaf.key" -out "${work}/leaf.csr" \
  -nodes -subj "/O=NVIDIA Corporation/CN=NVIDIA Corporation" >/dev/null 2>&1
cat > "${work}/ext.cnf" <<'CNF'
keyUsage=digitalSignature
extendedKeyUsage=codeSigning
CNF
openssl x509 -req -in "${work}/leaf.csr" -CA "${work}/ca.crt" -CAkey "${work}/ca.key" \
  -CAcreateserial -out "${work}/leaf.crt" -days 7300 -extfile "${work}/ext.cnf" >/dev/null 2>&1

# Sign the bridge in place; _nvngx.dll is a symlink to it, so it's covered too. The leaf goes in the
# signature and chains to the root we ship, which the prefix is told to trust.
sbsign --key "${work}/leaf.key" --cert "${work}/leaf.crt" --output "${work}/signed.dll" "${dll}" >/dev/null
cat "${work}/signed.dll" > "${dll}"

# The root certificate for the launcher to trust, by its SHA-1 thumbprint, with a registry fragment
# it merges into the prefix's trusted-root store.
openssl x509 -in "${work}/ca.crt" -outform DER -out "${work}/ca.der"
openssl x509 -in "${work}/ca.crt" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g' > "${nsdir}/ngx-ca.sha1"

python3 - "${work}/ca.der" "$(cat "${nsdir}/ngx-ca.sha1")" "${nsdir}/ngx-ca.reg" <<'PY'
import sys

der = open(sys.argv[1], "rb").read()
tp = sys.argv[2].strip()
# Wine keeps a trusted certificate as a registry Blob: one property record, id 0x20, holding the
# DER-encoded certificate.
blob = bytes([0x20, 0, 0, 0, 1, 0, 0, 0]) + len(der).to_bytes(4, "little") + der
pairs = ["%02x" % b for b in blob]
per = 25
chunks = [pairs[i:i + per] for i in range(0, len(pairs), per)]
lines = []
for i, c in enumerate(chunks):
    s = ",".join(c)
    if i == 0:
        lines.append('"Blob"=hex:' + s + (",\\" if len(chunks) > 1 else ""))
    elif i < len(chunks) - 1:
        lines.append("  " + s + ",\\")
    else:
        lines.append("  " + s)
hexval = "\n".join(lines)

out = []
for store in ("Root", "TrustedPublisher", "CA"):
    out.append(f"[Software\\\\Microsoft\\\\SystemCertificates\\\\{store}\\\\Certificates\\\\{tp}]")
    out.append(hexval)
    out.append("")
open(sys.argv[3], "w").write("\n".join(out) + "\n")
PY
