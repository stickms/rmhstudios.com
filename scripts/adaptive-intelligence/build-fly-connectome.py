#!/usr/bin/env python3
"""
Build the fly brain data for /adaptive-intelligence/fly from the open FlyWire release.

What it does, in order:

1. Downloads, into .cache/fly/ (gitignored), and checks against the md5 Zenodo publishes:
     - proofread_connections_783.feather (852 MB) and proofread_root_ids_783.npy from Zenodo record 10676866,
       "FlyWire Whole-brain Connectome Connectivity Data" v783, CC BY 4.0 (Dorkenwald et al., Nature 2024);
     - flywire_annotations v3.2.0 (12 MB zip) from Zenodo record 23037340, CC BY 4.0 (Schlegel et al., Nature 2024).
   A file already in .cache/fly/ with the right md5 is not fetched again, so the script is re-runnable offline.
2. Aggregates synapses per (pre, post) pair across neuropils. With no threshold this gives 15,091,983 pairs and
   54,492,922 synapses among 138,639 neurons, the network of Shiu et al. (Nature 2024), whose model keeps every pair.
   The site ships pairs with at least --min-syn synapses (default 5, the threshold Dorkenwald et al. 2024 use for a
   connection: 2,700,513 pairs), because the whole network does not fit the page's download budget. Every neuron
   with a connection in the unthresholded table is kept, so indices and counts match the published model.
3. Gives each presynaptic neuron one sign, as Shiu et al. do: each row's top neurotransmitter prediction votes with
   its synapse count, and a neuron whose GABA plus glutamate votes exceed half of its synapses is inhibitory; every
   other neuron (acetylcholine, dopamine, octopamine, serotonin) is excitatory. Shiu et al. vote per presynaptic site
   on the per-synapse table; this file has per-connection averages, so the vote is per row (see --compare-shiu).
4. Orders neurons by super class, main input neuropil, side and cell type (so delta-coded targets stay small), and
   writes:
     public/adaptive-intelligence/fly/fly-brain-783.bin.gz   the graph (CSR) and per-neuron class, neuropil, position
     public/adaptive-intelligence/fly/fly-brain-783.json     the named neurons the page drives and reads, by index
     lib/adaptive-intelligence/fly/dataset.ts                sizes and counts the page shows before it downloads

Binary layout (little endian, then gzip -9):
    "FLYW" u32 version  u32 N  u32 E  u32 minSyn  u32 bytesDegrees  u32 bytesTargets  u32 bytesWeights
    degrees   N unsigned LEB128 varints (out-degree per neuron, CSR rows in neuron order)
    targets   E varints: per row, the first target index, then the gap to the next (targets sorted ascending)
    weights   E varints: synapse count of each pair (the sign is the presynaptic neuron's)
    inhib     ceil(N/8) bytes, bit i set when neuron i is inhibitory
    class     N bytes, index into json.classes (FlyWire super class)
    neuropil  N bytes, index into json.neuropils (the neuropil holding most of the neuron's input synapses)
    pos       2N bytes, x then y of the neuron's anchor point, front view, quantised to 0..255 over json.box

Named neurons come from two primary sources and are cited in the JSON: root ids written in the published model's
own notebooks (github.com/philshiu/Drosophila_brain_model, MIT; sugar GRNs, Johnston's organ neurons, MN9, aDN1,
aDN2, aBN1), each checked to exist in v783, and cell types in the v3.2.0 annotations (both sides of each type).

Usage:
    pip install pyarrow numpy
    python3 scripts/adaptive-intelligence/build-fly-connectome.py              # writes the three files
    python3 scripts/adaptive-intelligence/build-fly-connectome.py --min-syn 1 --out .cache/fly/full   # experiments
    python3 scripts/adaptive-intelligence/build-fly-connectome.py --compare-shiu path/to/Connectivity_783.parquet
"""
from __future__ import annotations

import argparse
import csv
import gzip
import hashlib
import io
import json
import struct
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
import pyarrow.feather as feather

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".cache" / "fly"
PUBLIC = ROOT / "public" / "adaptive-intelligence" / "fly"
DATASET_TS = ROOT / "lib" / "adaptive-intelligence" / "fly" / "dataset.ts"

CONNECTIVITY_RECORD = "10676866"
ANNOTATIONS_RECORD = "23037340"
FILES = {
    "proofread_connections_783.feather": CONNECTIVITY_RECORD,
    "proofread_root_ids_783.npy": CONNECTIVITY_RECORD,
    "flyconnectome/flywire_annotations-v3.2.0.zip": ANNOTATIONS_RECORD,
}
NAME = "fly-brain-783"
VERSION = 1

# ── neurons named by root id in the published model's notebooks (figures.ipynb, example.ipynb) ──────────────────
# Labellar sugar GRNs, "right hemisphere" in the paper's biological sides (left in the FlyWire annotations).
SUGAR_GRN = [
    720575940624963786, 720575940630233916, 720575940637568838, 720575940638202345, 720575940617000768,
    720575940630797113, 720575940632889389, 720575940621754367, 720575940621502051, 720575940640649691,
    720575940639332736, 720575940616885538, 720575940639198653, 720575940620900446, 720575940617937543,
    720575940632425919, 720575940633143833, 720575940612670570, 720575940628853239, 720575940629176663,
    720575940611875570,
]
# Johnston's organ neurons, classes JO-C/E, JO-F and JO-D/m (figure 5 of the notebook: neu_JON_CE, _F, _D_m).
JON = [
    720575940619341105, 720575940630122015, 720575940611061526, 720575940615848788, 720575940628444667,
    720575940627941431, 720575940632449619, 720575940650244342, 720575940631866508, 720575940638681845,
    720575940628978450, 720575940609522461, 720575940621442224, 720575940602506208, 720575940629022149,
    720575940627109991, 720575940630020111, 720575940615986459, 720575940618684481, 720575940620382889,
    720575940630080071, 720575940626565455, 720575940630319671, 720575940602720940, 720575940630564179,
    720575940637632419, 720575940615809349, 720575940626042149, 720575940637054835, 720575940602132509,
    720575940614188149, 720575940616951124, 720575940628101126, 720575940629055721, 720575940616589878,
    720575940622449388, 720575940614427195, 720575940625797617, 720575940638664437, 720575940618467195,
    720575940621729757, 720575940613971485, 720575940627585688, 720575940629650997, 720575940630059847,
    720575940608742409, 720575940614351477, 720575940633153375, 720575940622937528, 720575940604753437,
    720575940611783464, 720575940618599872, 720575940609541917, 720575940637410869, 720575940630070343,
    720575940621397417, 720575940614035485, 720575940610018266, 720575940626307902, 720575940634634606,
    720575940614060829, 720575940624799290, 720575940641921421, 720575940623298559, 720575940625559358,
    720575940629138959, 720575940621625597, 720575940625962568, 720575940632767383, 720575940624915230,
    720575940606239243, 720575940626956777, 720575940604973746, 720575940622222856, 720575940642517284,
    720575940629719404, 720575940616613022, 720575940604299454, 720575940615473186, 720575940622217992,
    720575940606800341, 720575940629267498, 720575940637366335, 720575940624224408, 720575940609543197,
    720575940633364179, 720575940629502009, 720575940606431189, 720575940625733960, 720575940638529525,
    720575940617524053, 720575940628935564, 720575940624308355, 720575940631170346, 720575940627704375,
    720575940625885512, 720575940614929245, 720575940647493241, 720575940618888368, 720575940625087546,
    720575940606657493, 720575940617273560, 720575940640591861, 720575940639410035, 720575940621532413,
    720575940627523584, 720575940621521917, 720575940621097398, 720575940625915338, 720575940606222428,
    720575940627868471, 720575940622179497, 720575940608297774, 720575940614026269, 720575940613012959,
    720575940628100614, 720575940606611401, 720575940628649465, 720575940610008217, 720575940623791152,
    720575940625571240, 720575940634923621, 720575940609530653, 720575940635968745, 720575940625703434,
    720575940613105311, 720575940629386819, 720575940623077389, 720575940625763015, 720575940628359017,
    720575940630834171, 720575940622892988, 720575940621289537, 720575940641395163, 720575940616064546,
    720575940628978409, 720575940652566177, 720575940627493096, 720575940619085397, 720575940635545310,
    720575940645728803, 720575940629141775, 720575940626557995, 720575940631098338, 720575940639904475,
    720575940635067034,
]
# One neuron of each pair, as the notebook names it; the annotation's cell type then gives both sides.
MN9_ID = 720575940660219265  # "flywire ID for MN9" -> cell type CB0701 in v3.2.0
ADN1_ID = 720575940616185531  # id_DN1_1 (aDN1) -> DNg62
ADN2_ID = 720575940629806974  # id_DN2_l (aDN2) -> DNge078
ABN1_ID = 720575940630907434  # id_aBN1 -> SAD093

# ── cell types read from the annotations, with the paper that names each behaviour ───────────────────────────────
TYPES = {
    "p9": ("DNp09", "Bidaye et al. 2020 (P9, forward walking; DNp09 in FlyWire)"),
    "dna01": ("DNa01", "Rayshubskiy et al. 2020 (steering)"),
    "dna02": ("DNa02", "Rayshubskiy et al. 2020 (steering)"),
    "mdn": ("MDN", "Bidaye et al. 2014 (moonwalker, backward walking)"),
    "gf": ("DNp01", "von Reyn et al. 2014 (giant fiber, takeoff)"),
    "lc4": ("LC4", "von Reyn et al. 2017 (looming)"),
    "lplc2": ("LPLC2", "Ache et al. 2019 (looming)"),
}

CLASS_ORDER = [
    "sensory", "sensory_ascending", "ascending", "central", "visual_projection", "visual_centrifugal", "optic",
    "descending", "motor", "endocrine", "unknown",
]


def log(*a: object) -> None:
    print(*a, file=sys.stderr, flush=True)


def md5(path: Path) -> str:
    h = hashlib.md5()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 22), b""):
            h.update(chunk)
    return h.hexdigest()


def fetch() -> dict[str, Path]:
    CACHE.mkdir(parents=True, exist_ok=True)
    out: dict[str, Path] = {}
    meta: dict[str, dict] = {}
    for key, record in FILES.items():
        local = CACHE / key.split("/")[-1]
        try:
            if record not in meta:
                with urllib.request.urlopen(f"https://zenodo.org/api/records/{record}", timeout=60) as r:
                    meta[record] = json.load(r)
            entry = next(f for f in meta[record]["files"] if f["key"] == key)
            want = entry["checksum"].split(":", 1)[1]
            url = entry["links"]["self"]
        except OSError as err:
            if local.exists():
                log(f"offline ({err}); using {local.name} unchecked")
                out[key] = local
                continue
            raise
        if local.exists() and md5(local) == want:
            log(f"have {local.name}")
        else:
            log(f"downloading {key} ({entry['size'] / 1e6:.0f} MB)")
            tmp = local.with_suffix(local.suffix + ".part")
            with urllib.request.urlopen(url, timeout=120) as r, tmp.open("wb") as f:
                while chunk := r.read(1 << 22):
                    f.write(chunk)
            got = md5(tmp)
            if got != want:
                raise SystemExit(f"md5 mismatch for {key}: {got} != {want}")
            tmp.replace(local)
        out[key] = local
    return out


def read_annotations(zip_path: Path) -> dict[int, dict[str, str]]:
    with zipfile.ZipFile(zip_path) as z:
        name = next(n for n in z.namelist() if n.endswith("Supplemental_file1_neuron_annotations.tsv"))
        with z.open(name) as f:
            rows = csv.DictReader(io.TextIOWrapper(f, "utf-8"), delimiter="\t")
            return {int(r["root_id"]): r for r in rows}


def varints(a: np.ndarray) -> bytes:
    """Unsigned LEB128 for a non-negative integer array, vectorised."""
    a = a.astype(np.uint64)
    nb = np.ones(len(a), np.int64)
    for k in (7, 14, 21, 28):
        nb += a >= (1 << k)
    buf = np.zeros(int(nb.sum()), np.uint8)
    pos = np.concatenate([[0], np.cumsum(nb)[:-1]])
    x = a.copy()
    for k in range(5):
        m = nb > k
        if not m.any():
            break
        cont = (nb[m] > k + 1).astype(np.uint8) << 7
        buf[pos[m] + k] = (x[m] & 0x7F).astype(np.uint8) | cont
        x[m] >>= 7
    return buf.tobytes()


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--min-syn", type=int, default=5, help="keep pairs with at least this many synapses (default 5)")
    ap.add_argument("--out", type=Path, default=None, help="write the two data files here instead of public/")
    ap.add_argument("--compare-shiu", type=Path, default=None, help="Connectivity_783.parquet of the published model")
    args = ap.parse_args()
    out_dir = args.out or PUBLIC
    write_ts = args.out is None

    paths = fetch()
    ann = read_annotations(paths["flyconnectome/flywire_annotations-v3.2.0.zip"])
    log(f"annotations: {len(ann)} neurons")

    cols = ["gaba_avg", "ach_avg", "glut_avg", "oct_avg", "ser_avg", "da_avg"]
    t = feather.read_table(
        paths["proofread_connections_783.feather"],
        columns=["pre_pt_root_id", "post_pt_root_id", "neuropil", "syn_count", *cols],
    )
    pre = t.column("pre_pt_root_id").to_numpy()
    post = t.column("post_pt_root_id").to_numpy()
    sc = t.column("syn_count").to_numpy().astype(np.int64)
    log(f"connections: {len(pre)} rows, {sc.sum()} synapses")

    proofread = np.sort(np.load(paths["proofread_root_ids_783.npy"]).astype(np.int64))
    ids = np.unique(np.concatenate([pre, post]))  # neurons with at least one connection
    assert np.isin(ids, proofread).all()
    n = len(ids)
    pi = np.searchsorted(ids, pre)
    qi = np.searchsorted(ids, post)

    # sign: per-row top transmitter votes with its synapse count
    nt = np.stack([t.column(c).to_numpy() for c in cols], 1)
    top = nt.argmax(1)
    inh_row = (top == 0) | (top == 2)  # GABA, glutamate
    votes = np.bincount(pi, weights=sc * inh_row, minlength=n)
    total = np.bincount(pi, weights=sc, minlength=n)
    inhib = votes > 0.5 * total
    del nt, top, inh_row

    # main input neuropil per neuron
    npil = t.column("neuropil").dictionary_encode().combine_chunks()
    np_names = [str(x) for x in npil.dictionary.to_pylist()]
    np_idx = npil.indices.to_numpy()
    m = len(np_names)
    acc = np.bincount(qi * m + np_idx, weights=sc, minlength=n * m).reshape(n, m)
    out_acc = np.bincount(pi * m + np_idx, weights=sc, minlength=n * m).reshape(n, m)
    has_in = acc.sum(1) > 0
    main_np = np.where(has_in, acc.argmax(1), out_acc.argmax(1))
    del acc, out_acc

    # aggregate pairs across neuropils
    key = pi.astype(np.int64) * n + qi
    order = np.argsort(key, kind="stable")
    k = key[order]
    uniq, start = np.unique(k, return_index=True)
    w = np.add.reduceat(sc[order], start)
    ep = (uniq // n).astype(np.int64)
    eq = (uniq % n).astype(np.int64)
    log(f"pairs: {len(w)}, synapses {w.sum()}, neurons {n}")
    all_pairs, all_syn = int(len(w)), int(w.sum())

    if args.compare_shiu:
        import pyarrow.parquet as pq

        s = pq.read_table(args.compare_shiu, columns=["Presynaptic_ID", "Postsynaptic_ID", "Connectivity", "Excitatory"])
        sp = np.searchsorted(ids, s.column("Presynaptic_ID").to_numpy())
        sq = np.searchsorted(ids, s.column("Postsynaptic_ID").to_numpy())
        sw = s.column("Connectivity").to_numpy()
        se = s.column("Excitatory").to_numpy() == 1
        same_pairs = len(sw) == len(w) and np.array_equal(np.sort(sp * n + sq), uniq)
        agree_syn = (sw * ((~inhib[sp]) == se)).sum() / sw.sum()
        u, first = np.unique(sp, return_index=True)
        agree_n = ((~inhib[u]) == se[first]).mean()
        log(f"published model: same pairs {same_pairs}; sign agrees for {agree_n:.4f} of neurons, {agree_syn:.4f} of synapses")

    keep = w >= args.min_syn
    ep, eq, w = ep[keep], eq[keep], w[keep]
    log(f"kept {len(w)} pairs with >= {args.min_syn} synapses ({w.sum()} synapses)")

    # per-neuron annotations
    classes = list(CLASS_ORDER)
    cls = np.zeros(n, np.int64)
    side = np.zeros(n, np.int64)
    ctype = []
    xs = np.zeros(n)
    ys = np.zeros(n)
    has_pos = np.zeros(n, bool)
    for i, rid in enumerate(ids.tolist()):
        r = ann.get(rid)
        sclass = (r or {}).get("super_class") or "unknown"
        if sclass not in classes:
            classes.append(sclass)
        cls[i] = classes.index(sclass)
        side[i] = {"left": 0, "center": 1, "right": 2}.get((r or {}).get("side", ""), 1)
        ctype.append((r or {}).get("cell_type") or "")
        if r and r.get("pos_x") and r.get("pos_y"):
            xs[i], ys[i], has_pos[i] = float(r["pos_x"]), float(r["pos_y"]), True

    # new order: class, main neuropil, side, cell type, root id
    type_rank = {tname: j for j, tname in enumerate(sorted(set(ctype)))}
    tr = np.array([type_rank[c] for c in ctype])
    perm = np.lexsort((ids, tr, side, main_np, cls))  # perm[new] = old
    inv = np.empty(n, np.int64)
    inv[perm] = np.arange(n)  # inv[old] = new

    ep2, eq2 = inv[ep], inv[eq]
    o = np.lexsort((eq2, ep2))
    ep2, eq2, w2 = ep2[o], eq2[o], w[o]
    deg = np.bincount(ep2, minlength=n)
    first = np.r_[True, ep2[1:] != ep2[:-1]] if len(ep2) else np.zeros(0, bool)
    gaps = np.where(first, eq2, eq2 - np.r_[0, eq2[:-1]])

    b_deg = varints(deg)
    b_tgt = varints(gaps)
    b_w = varints(w2)
    inhib_new = inhib[perm]
    b_inh = np.packbits(inhib_new.astype(np.uint8), bitorder="little").tobytes()
    b_cls = cls[perm].astype(np.uint8).tobytes()
    b_np = main_np[perm].astype(np.uint8).tobytes()
    assert len(np_names) < 256 and len(classes) < 256

    x0, x1 = xs[has_pos].min(), xs[has_pos].max()
    y0, y1 = ys[has_pos].min(), ys[has_pos].max()
    qx = np.where(has_pos, np.round((xs - x0) / (x1 - x0) * 255), 0).astype(np.uint8)
    qy = np.where(has_pos, np.round((ys - y0) / (y1 - y0) * 255), 0).astype(np.uint8)
    pos = np.stack([qx[perm], qy[perm]], 1).reshape(-1).tobytes()

    header = b"FLYW" + struct.pack("<7I", VERSION, n, len(w2), args.min_syn, len(b_deg), len(b_tgt), len(b_w))
    raw = header + b_deg + b_tgt + b_w + b_inh + b_cls + b_np + pos
    out_dir.mkdir(parents=True, exist_ok=True)
    bin_path = out_dir / f"{NAME}.bin.gz"
    with bin_path.open("wb") as f:
        # mtime=0: the same inputs always give the same bytes
        with gzip.GzipFile(fileobj=f, mode="wb", compresslevel=9, mtime=0) as g:
            g.write(raw)
    log(f"wrote {bin_path} ({bin_path.stat().st_size} bytes, {len(raw)} raw)")

    # ── named sets, by new index ──
    by_type: dict[str, list[int]] = {}
    for old, c in enumerate(ctype):
        by_type.setdefault(c, []).append(old)

    def idx(old_list: list[int]) -> list[int]:
        return sorted(int(inv[o]) for o in old_list)

    id_set = set(ids.tolist())

    def from_ids(root_ids: list[int]) -> tuple[list[int], int]:
        present = [int(np.searchsorted(ids, r)) for r in root_ids if r in id_set]
        return idx(present), len(root_ids) - len(present)

    def typed(cell_type: str) -> dict[str, list[int]]:
        olds = by_type.get(cell_type, [])
        if not olds:
            raise SystemExit(f"cell type {cell_type} is not in the annotations")
        sides = {"left": [], "right": []}
        for o in olds:
            s = ann[int(ids[o])].get("side", "")
            if s in sides:
                sides[s].append(o)
        return {"left": idx(sides["left"]), "right": idx(sides["right"])}

    def type_of(root_id: int) -> str:
        return ann[root_id]["cell_type"]

    sugar, sugar_missing = from_ids(SUGAR_GRN)
    jon, jon_missing = from_ids(JON)
    named = {
        "sugar": {"idx": sugar, "missing": sugar_missing, "source": "Shiu et al. 2024, figures.ipynb neu_sugar"},
        "jon": {"idx": jon, "missing": jon_missing, "source": "Shiu et al. 2024, figures.ipynb neu_JON_CE + neu_JON_F + neu_JON_D_m"},
        "mn9": {"type": type_of(MN9_ID), **typed(type_of(MN9_ID)), "source": f"Shiu et al. 2024, MN9 = {MN9_ID}"},
        "adn1": {"type": type_of(ADN1_ID), **typed(type_of(ADN1_ID)), "source": f"Shiu et al. 2024 / Hampel et al. 2015, aDN1 = {ADN1_ID}"},
        "adn2": {"type": type_of(ADN2_ID), **typed(type_of(ADN2_ID)), "source": f"Shiu et al. 2024 / Hampel et al. 2015, aDN2 = {ADN2_ID}"},
        "abn1": {"type": type_of(ABN1_ID), **typed(type_of(ABN1_ID)), "source": f"Shiu et al. 2024 / Hampel et al. 2015, aBN1 = {ABN1_ID}"},
    }
    for key2, (cell_type, src) in TYPES.items():
        named[key2] = {"type": cell_type, **typed(cell_type), "source": src}

    meta = {
        "version": VERSION,
        "file": f"{NAME}.bin.gz",
        "bytes": bin_path.stat().st_size,
        "rawBytes": len(raw),
        "neurons": n,
        "edges": int(len(w2)),
        "synapses": int(w2.sum()),
        "allPairs": all_pairs,
        "allSynapses": all_syn,
        "minSyn": args.min_syn,
        "inhibitory": int(inhib.sum()),
        "classes": classes,
        "neuropils": np_names,
        "box": {"x": [float(x0), float(x1)], "y": [float(y0), float(y1)], "unit": "FlyWire voxel (4 x 4 x 40 nm)"},
        "named": named,
        "sources": {
            "connectivity": "Zenodo 10676866 v783, proofread_connections_783.feather, CC BY 4.0 (Dorkenwald et al. 2024)",
            "annotations": "Zenodo 23037340, flywire_annotations v3.2.0, CC BY 4.0 (Schlegel et al. 2024)",
            "model": "Shiu et al. 2024, Nature 634, 210-219; github.com/philshiu/Drosophila_brain_model (MIT)",
        },
    }
    json_path = out_dir / f"{NAME}.json"
    json_path.write_text(json.dumps(meta, separators=(",", ":")) + "\n")
    log(f"wrote {json_path} ({json_path.stat().st_size} bytes)")
    for k2, v in named.items():
        log(f"  {k2}: {v.get('type', '')} " + (f"{len(v['idx'])} ({v['missing']} missing)" if "idx" in v else f"L{len(v['left'])} R{len(v['right'])}"))

    if write_ts:
        DATASET_TS.parent.mkdir(parents=True, exist_ok=True)
        DATASET_TS.write_text(
            "/**\n"
            " * The fly brain data file, as the page announces it before the reader downloads it. Written by\n"
            " * scripts/adaptive-intelligence/build-fly-connectome.py; run it again rather than editing these numbers.\n"
            " */\n"
            "export const FLY_DATASET = {\n"
            f"  url: '/adaptive-intelligence/fly/{NAME}.bin.gz',\n"
            f"  metaUrl: '/adaptive-intelligence/fly/{NAME}.json',\n"
            f"  bytes: {bin_path.stat().st_size},\n"
            f"  metaBytes: {json_path.stat().st_size},\n"
            f"  neurons: {n},\n"
            f"  edges: {len(w2)},\n"
            f"  synapses: {int(w2.sum())},\n"
            f"  allPairs: {all_pairs},\n"
            f"  allSynapses: {all_syn},\n"
            f"  minSyn: {args.min_syn},\n"
            f"  inhibitory: {int(inhib.sum())},\n"
            "} as const;\n"
        )
        log(f"wrote {DATASET_TS}")


if __name__ == "__main__":
    main()
