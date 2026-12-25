#!/usr/bin/env bash
# Starts the local services. Keys are created on first use and stay in the ignored .env.local file.
set -euo pipefail
cd "$(dirname "$0")"
[ -f .env.local ] || python3 -I - <<'P'
import base64, json, os, subprocess, tempfile, time
b = lambda raw: base64.urlsafe_b64encode(raw).rstrip(b"=").decode()
der = subprocess.run(["openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-outform", "DER"],
                     check=True, capture_output=True).stdout
d, point = der[7:39], der[-64:]
os.makedirs("issuer/.well-known", exist_ok=True)
key = {"kty": "EC", "crv": "P-256", "alg": "ES256", "use": "sig", "kid": "dev", "key_ops": ["sign", "verify"],
       "d": b(d), "x": b(point[:32]), "y": b(point[32:])}
secret = b(os.urandom(48))
body = b(b'{"alg":"ES256","kid":"dev","typ":"JWT"}') + "." + b(json.dumps(
    {"role": "service_role", "aud": "authenticated", "iss": "http://localhost:55909", "exp": int(time.time()) + 10**9}).encode())
with tempfile.NamedTemporaryFile() as pem:
    pem.write(der)
    pem.flush()
    signature = subprocess.run(["openssl", "dgst", "-sha256", "-keyform", "DER", "-sign", pem.name],
                               input=body.encode(), check=True, capture_output=True).stdout
# DER holds two integers. A token needs them as 32 bytes each.
r_end = 4 + signature[3]
raw = b"".join(part.lstrip(b"\0").rjust(32, b"\0") for part in (signature[4:r_end], signature[r_end + 2:]))
admin = body + "." + b(raw)
public = {name: value for name, value in key.items() if name not in ("d", "key_ops")}
with open("issuer/jwks.json", "w") as f:
    json.dump({"keys": [public]}, f)
with open("issuer/.well-known/openid-configuration", "w") as f:
    json.dump({"issuer": "http://issuer", "jwks_uri": "http://issuer/jwks.json", "authorization_endpoint": "http://issuer/a",
               "token_endpoint": "http://issuer/t", "id_token_signing_alg_values_supported": ["ES256"],
               "response_types_supported": ["id_token"], "subject_types_supported": ["public"]}, f)
with os.fdopen(os.open(".env.local", os.O_WRONLY | os.O_CREAT, 0o600), "w") as f:
    f.write(f"GOTRUE_JWT_SECRET={secret}\nGOTRUE_JWT_KEYS={json.dumps([key], separators=(',', ':'))}\nDEV_ADMIN_TOKEN={admin}\nDEV_KEY_DER={der.hex()}\n")
P
docker compose up -d --wait
