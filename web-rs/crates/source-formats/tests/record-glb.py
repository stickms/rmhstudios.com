"""The GLBs of tests/glb.rs, written by the model channel's own writer (scripts/tf2-assets/glb.py).

    python3 record-glb.py <scripts/tf2-assets> <tests/data>
"""
import sys

sys.dont_write_bytecode = True
tools, out = sys.argv[1], sys.argv[2]
sys.path.append(tools)

import numpy as np  # noqa: E402
import glb  # noqa: E402

skeleton = {
    "names": ["bip_pelvis", "bip hand.R"],
    "parent": [-1, 0],
    "pos": np.array([[0, 0, 1], [0, 0.5, 0]]),
    "quat": np.array([[0, 0, 0, 1], [0, 0.7071068, 0, 0.7071068]]),
    "ibm": [np.eye(4), np.eye(4)],
}
mesh = {
    "pos": np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0]]),
    "nrm": np.array([[0, 0, 1]] * 3),
    "uv": np.array([[0, 0], [1, 0], [0, 1]]),
    "idx": np.array([0, 1, 2]),
    "material": 0,
    "joints": np.array([[0, 0, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0]]),
    "weights": np.array([[1, 0, 0, 0], [1, 0, 0, 0], [0.5, 0.5, 0, 0]]),
    "extras": {"slot": 0, "bodygroup": "hat", "sub": 1},
}
material = {"name": "crate", "image": 0, "alpha": "MASK", "cutoff": 0.25, "double_sided": True,
            "emissive": 1, "extras": {"shader": "vertexlitgeneric"}}
images = [{"uri": "../tex/abc.webp"}, b"webp-bytes"]
clips = [{"name": "idle", "times": [0, 0.5, 1.0], "extras": {"fps": 2, "frames": 3, "delta": False, "groundSpeed": 4.5},
          "tracks": [{"bone": 0, "path": "translation", "values": [[0, 0, 1], [0, 0, 2], [0, 0, 1]]},
                     {"bone": 1, "path": "rotation", "values": [[0, 0, 0, 1]], "times": [0]},
                     {"bone": 0, "path": "rotation", "values": [[0, 0, 0, 1], [1, 0, 0, 0]], "times": [0, 1.0]}],
          "short_rotations": True}]
extras = {
    "mdl": "models/crate.mdl",
    "source": {"eyePosition": [0, 0, 64], "hullMin": [-1, -2, 0], "hullMax": [1, 2, 3]},
    "bodyparts": [{"name": "body", "count": 1}, {"name": "hat", "count": 3}],
    "skins": [[0, -1], [0, 0]],
    "attachments": [{"name": "Muzzle", "bone": "bip hand.r", "flags": 1, "local": list(range(16))},
                    {"name": "eyes", "bone": "bip_pelvis", "local": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]}],
    "hitboxSets": [{"name": "default", "hitboxes": [{"bone": "bip_pelvis", "group": 1, "min": [-1, -1, -1], "max": [1, 1, 1]}]}],
    "poseParameters": [{"name": "move_x", "start": -1, "end": 1, "loop": 0}],
    "sequences": [{"name": "Idle", "looping": True, "delta": False, "post": False, "fps": 2, "frames": 3,
                   "clips": ["idle"], "activity": "ACT_IDLE", "actweight": 1,
                   "blend": {"groupsize": [1, 1], "params": ["move_x", None], "start": [0, 0], "end": [1, None]},
                   "layers": [{"seq": "Idle", "flags": 16, "start": None, "peak": 0, "tail": 1, "end": 1}],
                   "events": [{"frame": 1.5, "cycle": 0.5, "event": 7, "type": 0, "options": "x"}]}],
    "activities": {"ACT_IDLE": [{"seq": "Idle", "weight": 1}]},
    "weightlists": [{"bip_pelvis": 0.5}],
}
open(out + "/model.glb", "wb").write(
    glb.write_glb([mesh], [material], images, extras, skeleton, clips, compact=True))

# The anim pack: the bones in another order, and a clip frame the model does not record.
pack = {
    "names": ["bip hand.R", "bip_pelvis", "extra"],
    "parent": [1, -1, -1],
    "pos": np.zeros((3, 3)),
    "quat": np.array([[0, 0, 0, 1]] * 3),
}
pack_clips = [{"name": "run", "times": [0, 1], "tracks": [
    {"bone": 0, "path": "translation", "values": [[1, 2, 3], [4, 5, 6]]},
    {"bone": 2, "path": "rotation", "values": [[0, 0, 0, 1]]}]}]
pack_extras = {"animPack": True, "source": {"clipFrame": [0, 1, 0, 0, 0, 1, 1, 0, 0]},
               "sequences": [{"name": "run", "clips": ["run"], "looping": True, "delta": False, "post": False,
                              "fps": 30, "frames": 2}],
               "activities": {}}
open(out + "/pack.glb", "wb").write(glb.write_glb([], [], [], pack_extras, pack, pack_clips, compact=True))
