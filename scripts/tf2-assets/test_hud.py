"""HUD base selection (hud.py): the game's localisation is published, captions are not; the
browser game's menus get what they read; tf/ wins over hl2/.

    python3 -B -m unittest discover -s scripts/tf2-assets -p test_hud.py
"""
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))

import hud  # noqa: E402


class SelectionTest(unittest.TestCase):
    def test_language_files_cover_every_tf2_language(self):
        files = hud.language_files()
        self.assertIn("resource/tf_english.txt", files)
        self.assertIn("resource/tf_schinese.txt", files)
        self.assertEqual(len(files), len(set(files)))
        # Mirrors TF_LANGUAGES in lib/tf2-hud/localisation.ts.
        src = open(os.path.join(os.path.dirname(__file__), "../../lib/tf2-hud/localisation.ts")).read()
        for lang in hud.LANGUAGES:
            self.assertIn("id: '%s'" % lang, src)

    def test_takes_the_materials_only_code_names(self):
        base = os.path.join(os.path.dirname(__file__), "../../public/tf2-hud/base/scripts/mod_textures.txt")
        vmts = hud.code_materials(open(base, encoding="utf-8", errors="ignore").read())
        self.assertIn("materials/sprites/crosshairs.vmt", vmts)
        # Every overlay view-elements.ts can draw is published.
        src = open(os.path.join(os.path.dirname(__file__),
                                "../../lib/tf2-game/client/custom-hud/view-elements.ts")).read()
        for name in hud.SCREEN_OVERLAYS:
            self.assertIn("materials/effects/%s.vmt" % name, vmts)
            self.assertIn(re.sub(r"_(red|blue)$", "", name), src)

    def test_skips_captions_and_item_strings_only(self):
        self.assertTrue(hud.wanted_resource("resource/tf_english.txt"))
        self.assertTrue(hud.wanted_resource("resource/ui/scoreboard.res"))
        self.assertTrue(hud.wanted_resource("resource/clientscheme.res"))
        self.assertFalse(hud.wanted_resource("resource/closecaption_english.dat"))
        self.assertFalse(hud.wanted_resource("resource/tf_proto_obj_defs_english.txt"))

    def test_menu_files_match_the_game(self):
        # The browser game's menus read these (lib/tf2-game/client/menus/source.ts menuFiles).
        src = open(os.path.join(os.path.dirname(__file__), "../../lib/tf2-game/client/menus/kb-act.ts")).read()
        self.assertIn("'hl2/scripts/kb_act.lst'", src)
        self.assertIn("scripts/kb_act.lst", hud.MENU_FILES)
        self.assertIn("cfg/user_default.scr", hud.MENU_FILES)
        files = hud.engine_language_files()
        self.assertIn("resource/gameui_english.txt", files)
        self.assertIn("resource/valve_koreana.txt", files)
        self.assertEqual(len(files), 2 * len(hud.LANGUAGES))
        store = open(os.path.join(os.path.dirname(__file__), "../../lib/tf2-hud/base-store.server.ts")).read()
        self.assertIn("lst", store)
        self.assertIn("scr", store)

    def test_tf_packs_are_searched_before_hl2(self):
        class Pak:
            def __init__(self, path, names):
                self.vpk_path = path
                self.names = names

            def __iter__(self):
                return iter(self.names)

            def __contains__(self, n):
                return n in self.names

            def __getitem__(self, n):
                class F:
                    def __init__(self, data):
                        self.data = data

                    def read(self):
                        return self.data

                return F(("%s:%s" % (self.vpk_path, n)).encode())

        class FS:
            root = "/nowhere"

            def __init__(self):
                self.paks = [Pak("/g/hl2/hl2_misc_dir.vpk", ["scripts/kb_act.lst"]),
                             Pak("/g/tf/tf2_misc_dir.vpk", ["scripts/kb_act.lst"])]
                self._index = {}

        fs = hud.game_first(FS())
        self.assertIn("/tf/", fs.paks[0].vpk_path)
        self.assertIsNone(fs._index)
        self.assertEqual(hud.read_hl2(fs, "scripts/kb_act.lst"), b"/g/hl2/hl2_misc_dir.vpk:scripts/kb_act.lst")

    def test_a_shaped_background_takes_its_mask_too(self):
        shaped = {"$basetexture": "hud\\gradient_red", "$detail": "hud\\ammo_area_mask",
                  "$distancealpha": "1", "$distancealphafromdetail": "1"}
        self.assertEqual(hud.drawn_textures(shaped), ["hud\\gradient_red", "hud\\ammo_area_mask"])
        self.assertEqual(hud.drawn_textures({"$basetexture": "a", "$detail": "noise"}), ["a"])
        self.assertEqual(hud.drawn_textures({}), [])

    def test_the_control_points_icons_come_with_the_hud(self):
        icons = ["icon_obj_red", "icon_obj_blu_locked", "icon_obj_neutral", "icon_obj_cap_red_up", "capture_highlight"]
        names = ["materials/sprites/obj_icons/%s.vmt" % n for n in icons] + ["materials/sprites/glow.vmt"]

        class FS:
            def all_names(self, prefix, suffix=""):
                return [n for n in names if n.startswith(prefix) and n.endswith(suffix)]

        self.assertEqual(hud.kept_materials(FS()), set(names[:-1]))


if __name__ == "__main__":
    unittest.main()
