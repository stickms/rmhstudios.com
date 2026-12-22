"""The signed-in Steam downloads: the Steam Guard code, and what steam-download.sh does with steamcmd's answers."""
import base64
import json
import os
import subprocess
import tempfile
import unittest

import steam_guard

HERE = os.path.dirname(os.path.abspath(__file__))
# RFC 4226 appendix D: this key, and its 31-bit values for the counters 0, 1 and 2.
KEY = b"12345678901234567890"
VALUES = [1284755224, 1094287082, 137359152]
SHARED = base64.b64encode(KEY).decode()


def in_steams_letters(value):
    return "".join(steam_guard.ALPHABET[value // 26**i % 26] for i in range(5))


class Code(unittest.TestCase):
    def test_follows_the_standard_in_steams_letters(self):
        for step, value in enumerate(VALUES):
            self.assertEqual(steam_guard.code_at(KEY, step * 30), in_steams_letters(value))
            self.assertEqual(steam_guard.code_at(KEY, step * 30 + 29.9), in_steams_letters(value))

    def test_takes_the_secret_in_every_form(self):
        b32 = base64.b32encode(KEY).decode()
        forms = [SHARED, '"%s"\n' % SHARED, b32, b32.lower(), "otpauth://totp/Steam:x?secret=%s&issuer=Steam" % b32,
                 "\ufeff" + json.dumps({"shared_secret": SHARED, "account_name": "x"}, indent=2)]
        for form in forms:
            self.assertEqual(steam_guard.parse_secret(form), KEY)

    def test_a_wrong_secret_is_named_and_not_shown(self):
        for bad in ["", "hunter2!", base64.b64encode(b"short").decode(), '{"encrypted": true}', "otpauth://totp/x"]:
            with self.assertRaises(steam_guard.BadSecret) as caught:
                steam_guard.parse_secret(bad)
            if bad:
                self.assertNotIn(bad, str(caught.exception))


# Answers each call with the next line of $ANSWERS; `ok` leaves the files. Records its sign-in.
STEAMCMD = """#!/usr/bin/env bash
echo "$*" >> "$FAKE/calls"
n=$(wc -l < "$FAKE/calls")
answer=$(sed -n "${n}p" "$FAKE/answers")
if [ "$answer" = ok ]; then mkdir -p "$2/a"; touch "$2/a/one.vpk" "$2/a/two.vpk"; echo "Success! App fully installed."
elif [ "$answer" = half ]; then mkdir -p "$2/a"; touch "$2/a/one.vpk"
else echo "$answer"; fi
"""


class Download(unittest.TestCase):
    def run_with(self, *answers, secret=SHARED):
        with tempfile.TemporaryDirectory() as tmp:
            fake = os.path.join(tmp, "steamcmd.sh")
            with open(fake, "w") as fh:
                fh.write(STEAMCMD)
            os.chmod(fake, 0o755)
            with open(os.path.join(tmp, "answers"), "w") as fh:
                fh.write("\n".join(answers) + "\n")
            # A closed port for the proxy: no request leaves, and the local clock is used.
            env = {**os.environ, "FAKE": tmp, "STEAMCMD": fake, "STEAM_USER": "me", "STEAM_PASS": "pw", "STEAM_RETRY_SECONDS": "0",
                   "STEAM_SHARED_SECRET": secret, "https_proxy": "http://127.0.0.1:9", "HTTPS_PROXY": "http://127.0.0.1:9"}
            done = subprocess.run([os.path.join(HERE, "steam-download.sh"), "440", os.path.join(tmp, "game"), "a/one.vpk", "a/two.vpk"],
                                  env=env, capture_output=True, text=True, timeout=120)
            with open(os.path.join(tmp, "calls")) as fh:
                return done.returncode, done.stdout, fh.read().splitlines()

    def test_signs_in_with_a_code_and_hides_it(self):
        status, out, calls = self.run_with("ok")
        self.assertEqual((status, len(calls)), (0, 1))
        self.assertRegex(calls[0], r"\+login me pw [%s]{5} \+app_update 440 validate \+quit$" % steam_guard.ALPHABET)
        code = calls[0].split()[5]
        self.assertEqual([line for line in out.splitlines() if code in line], ["::add-mask::" + code])
        self.assertNotIn(SHARED, out)

    def test_an_account_without_steam_guard_needs_no_code(self):
        status, _, calls = self.run_with("ok", secret="")
        self.assertEqual(status, 0)
        self.assertIn("+login me pw +app_update", calls[0])

    def test_tries_again_after_a_refused_code_or_half_a_download(self):
        self.assertEqual([len(x) if isinstance(x, list) else x for x in self.run_with("FAILED (Two-factor code mismatch)", "ok")[::2]], [0, 2])
        status, _, calls = self.run_with("half", "half", "half")
        self.assertEqual((status, len(calls)), (0, 3))
        self.assertEqual(self.run_with("ERROR (Timeout)", "ERROR (Timeout)", "ERROR (Timeout)")[0], 1)

    def test_stops_at_once_where_another_try_makes_it_worse(self):
        for answer in ["FAILED (Invalid Password)", "FAILED (Rate Limit Exceeded)"]:
            status, _, calls = self.run_with(answer)
            self.assertEqual((status, len(calls)), (1, 1))
        status, out, calls = self.run_with("This account is protected by a Steam Guard mobile authenticator.", secret="")
        self.assertEqual((status, len(calls)), (1, 1))
        self.assertIn("STEAM_SHARED_SECRET", out)


if __name__ == "__main__":
    unittest.main()
