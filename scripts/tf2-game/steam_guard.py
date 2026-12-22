#!/usr/bin/env python3
"""Prints the Steam Guard code of the account whose authenticator secret is $STEAM_SHARED_SECRET.

The secret is the `shared_secret` of a Steam Desktop Authenticator .maFile (base64), the whole .maFile, an
otpauth:// URI, or base32. The code is the one the Steam app shows: a time-based code (RFC 6238, 30 seconds,
SHA-1) written in Steam's own 26 characters. It goes by Steam's clock, and near the end of a code's 30 seconds
it waits for the next one, so that the code is still good when steamcmd sends it.

Only the code goes to stdout; the secret is never printed. Standard library only.
"""
import base64
import binascii
import hashlib
import hmac
import json
import os
import struct
import sys
import time
import urllib.parse
import urllib.request

ALPHABET = "23456789BCDFGHJKMNPQRTVWXY"
STEP = 30
# A code with fewer seconds left than this is not used: steamcmd takes some to start and connect.
MIN_LEFT = 12
CLOCK = "https://api.steampowered.com/ITwoFactorService/QueryTime/v1/"


class BadSecret(Exception):
    """Says what is wrong with the secret, and none of it."""


def base32(text):
    text = text.replace(" ", "").upper().rstrip("=")
    return base64.b32decode(text + "=" * (-len(text) % 8))


def parse_secret(text):
    """The authenticator's key, from any of the forms people have it in."""
    text = text.strip().lstrip("\ufeff")
    try:
        if text.startswith("{"):
            shared = json.loads(text).get("shared_secret")
            if not shared:
                raise BadSecret("the .maFile has no shared_secret (is it encrypted?)")
            return base64.b64decode(shared, validate=True)
        if text.lower().startswith("otpauth:"):
            query = urllib.parse.parse_qs(urllib.parse.urlparse(text).query)
            return base32(query["secret"][0])
        text = text.strip('"')
        # 20 bytes are 28 characters in base64 and 32 in base32.
        if len(text) == 32 and not set(text.upper()) - set("ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"):
            return base32(text)
        key = base64.b64decode(text, validate=True)
    except (ValueError, KeyError, binascii.Error):
        raise BadSecret("STEAM_SHARED_SECRET is not a shared_secret, a .maFile, an otpauth:// URI or base32") from None
    if len(key) != 20:
        raise BadSecret("STEAM_SHARED_SECRET is not a shared_secret: it holds %d bytes, not 20" % len(key))
    return key


def code_at(key, now):
    mac = hmac.new(key, struct.pack(">Q", int(now // STEP)), hashlib.sha1).digest()
    at = mac[-1] & 0x0F
    value = struct.unpack(">I", mac[at:at + 4])[0] & 0x7FFFFFFF
    out = ""
    for _ in range(5):
        value, digit = divmod(value, len(ALPHABET))
        out += ALPHABET[digit]
    return out


def clock_offset():
    """Seconds Steam's clock is ahead of this machine's; 0 when it cannot be asked."""
    try:
        with urllib.request.urlopen(urllib.request.Request(CLOCK, data=b""), timeout=10) as reply:
            return int(json.load(reply)["response"]["server_time"]) - time.time()
    except Exception as error:  # noqa: BLE001 - whatever went wrong, the local clock is the next best
        print("Steam's clock could not be read (%s); using this machine's" % type(error).__name__, file=sys.stderr)
        return 0.0


def main():
    try:
        key = parse_secret(os.environ.get("STEAM_SHARED_SECRET", ""))
    except BadSecret as error:
        print("::error::%s" % error, file=sys.stderr)
        return 1
    offset = clock_offset()
    left = STEP - (time.time() + offset) % STEP
    if left < MIN_LEFT:
        time.sleep(left + 1)
    print(code_at(key, time.time() + offset))
    return 0


if __name__ == "__main__":
    sys.exit(main())
