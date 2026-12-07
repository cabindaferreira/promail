# Writes a release's SHA256SUMS.txt and SHA256SUMS.txt.minisig (minisign's prehashed format, which
# Promail's updater checks against KEYS in crates/net/src/updates/signed.rs).
#   python promail/assinar_somas.py <tag> <dir> <file>...
# The secret is PROMAIL_UPDATE_KEY: base64 of the 8-byte key id followed by the 32-byte Ed25519 seed.
import base64
import hashlib
import os
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

NAME = "Promail"  # the trusted comment is "<NAME> <tag>" (signed.rs trusted_comment, after the rebrand)


def main():
    tag, out, files = sys.argv[1], sys.argv[2], sys.argv[3:]
    raw = base64.b64decode(os.environ["PROMAIL_UPDATE_KEY"].strip())
    if len(raw) != 40:
        sys.exit("PROMAIL_UPDATE_KEY isn't a key id and a seed")
    kid, key = raw[:8], Ed25519PrivateKey.from_private_bytes(raw[8:])
    lines = []
    for f in files:
        h = hashlib.sha256()
        with open(f, "rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        lines.append(f"{h.hexdigest()}  {os.path.basename(f)}\n")
    sums = "".join(lines).encode()
    sig = key.sign(hashlib.blake2b(sums).digest())
    comment = f"{NAME} {tag}"
    glob = key.sign(sig + comment.encode())
    minisig = (
        "untrusted comment: Promail release checksums\n"
        + base64.b64encode(b"ED" + kid + sig).decode() + "\n"
        + f"trusted comment: {comment}\n"
        + base64.b64encode(glob).decode() + "\n"
    )
    with open(os.path.join(out, "SHA256SUMS.txt"), "wb") as fh:
        fh.write(sums)
    with open(os.path.join(out, "SHA256SUMS.txt.minisig"), "w", newline="\n") as fh:
        fh.write(minisig)
    sys.stdout.write(sums.decode())


if __name__ == "__main__":
    main()
