#!/usr/bin/env python3
"""Prints an identity token like Google's, for local tests: id-token.py <name> <nonce>."""
import base64, hashlib, json, os, subprocess, sys, tempfile, time

name, nonce = sys.argv[1:3]
here = os.path.dirname(os.path.abspath(__file__))
settings = dict(line.rstrip("\n").split("=", 1) for line in open(os.path.join(here, ".env.local")))
b = lambda raw: base64.urlsafe_b64encode(raw).rstrip(b"=").decode()
now = int(time.time())
body = b(b'{"alg":"ES256","kid":"dev","typ":"JWT"}') + "." + b(json.dumps({
    "iss": "http://issuer", "aud": "dev-client", "sub": f"dev-{name}", "email": f"{name}@example.test",
    "email_verified": True, "iat": now, "exp": now + 3600,
    "nonce": hashlib.sha256(nonce.encode()).hexdigest()}).encode())
with tempfile.NamedTemporaryFile() as key:
    key.write(bytes.fromhex(settings["DEV_KEY_DER"]))
    key.flush()
    der = subprocess.run(["openssl", "dgst", "-sha256", "-keyform", "DER", "-sign", key.name],
                         input=body.encode(), check=True, capture_output=True).stdout
end = 4 + der[3]
print(body + "." + b(b"".join(p.lstrip(b"\0").rjust(32, b"\0") for p in (der[4:end], der[end + 2:]))))
