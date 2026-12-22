"""The models TF2's menus show are part of the default list, and a list of their own (`--menus`)."""
import contextlib
import importlib.util
import io
import os
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location("model_list", os.path.join(HERE, "model-list.py"))
model_list = importlib.util.module_from_spec(spec)
spec.loader.exec_module(model_list)


class MenuList(unittest.TestCase):
    def test_only_what_the_install_has(self):
        have = model_list.MENUS[:3] + ["models/player/scout.mdl"]
        fs = mock.Mock()
        fs.names.return_value = have
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(model_list, "GameFS", return_value=fs):
            out = os.path.join(tmp, "menus.list")
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                model_list.main(["--root", "x", "--menus", "--out", out])
            with open(out) as fh:
                self.assertEqual(fh.read().split(), have[:3])

    def test_lower_case_and_once(self):
        self.assertEqual(model_list.MENUS, [m.lower() for m in model_list.MENUS])
        self.assertEqual(len(set(model_list.MENUS)), len(model_list.MENUS))


if __name__ == "__main__":
    unittest.main()
