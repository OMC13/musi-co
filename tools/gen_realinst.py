"""Builds app/musico/realinst.json: manifests of free (CC0) real-instrument multisamples.
Run from the repo with local --no-checkout clones of the source repos in ../sl (see tools/README)."""
import json, re, subprocess, sys, os
SL = sys.argv[1] if len(sys.argv) > 1 else "/home/claude/sl"
REPOS = {
  "vsco": ("vsco-2-ce", "https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/", "VSCO 2 Community Edition · Versilian Studios · CC0"),
  "vcsl": ("vcsl", "https://raw.githubusercontent.com/sgossner/VCSL/master/", "Versilian Community Sample Library · CC0"),
  "fpclean": ("electric-guitar-FSBS-clean", "https://raw.githubusercontent.com/freepats/electric-guitar-FSBS-clean/main/", "FreePats FSBS Electric Guitar · CC0"),
  "fpjazz": ("electric-guitar-FSBS-jazz", "https://raw.githubusercontent.com/freepats/electric-guitar-FSBS-jazz/main/", "FreePats FSBS Electric Guitar · CC0"),
  "fpdist": ("electric-guitar-FSBS-dist1", "https://raw.githubusercontent.com/freepats/electric-guitar-FSBS-dist1/main/", "FreePats FSBS Electric Guitar · CC0"),
}
# id, label, family, glyph, repo, folder, must-match regex (on file name), prefer list, kind, release
INST = [
  ("violin", "Solo Violin", "Strings", "violin", "vsco", "Strings/Solo Violin/Arco Vib", r"_f\.wav$", [], "mel", 0.35),
  ("violin_pizz", "Violin Pizzicato", "Strings", "violin", "vsco", "Strings/Solo Violin/Pizz", r"_f_RR1", [], "mel", 0.2),
  ("violins", "Violin Section", "Strings", "violin", "vsco", "Strings/Violin Section/susVib", r"_v2\.wav$", [], "mel", 0.5),
  ("violas", "Viola Section", "Strings", "violin", "vsco", "Strings/Viola Section/susvib", r"", ["_v2", "_v1"], "mel", 0.5),
  ("cellos", "Cello Section", "Strings", "violin", "vsco", "Strings/Cello Section/susvib", r"_v3_1", [], "mel", 0.5),
  ("contrabass", "Contrabass", "Strings", "violin", "vsco", "Strings/Solo Contrabass/SusVib", r"", ["f", "v2", "1"], "mel", 0.4),
  ("harp", "Concert Harp", "Strings", "harp", "vsco", "Strings/Harp", r"_mf", [], "mel", 0.8),
  ("folkharp", "Folk Harp", "Strings", "harp", "vcsl", "Chordophones/Composite Chordophones/Folk Harp", r"Normal_.*_v3_RR1", [], "mel", 0.8),
  ("flute", "Flute", "Winds", "flute", "vsco", "Woodwinds/Flute/susvib", r"", [], "mel", 0.25),
  ("clarinet", "Clarinet", "Winds", "flute", "vsco", "Woodwinds/Clarinet/susLong", r"_v2_rr1", [], "mel", 0.25),
  ("oboe", "Oboe", "Winds", "flute", "vsco", "Woodwinds/Oboe/Vib", r"_v3_", [], "mel", 0.25),
  ("bassoon", "Bassoon", "Winds", "flute", "vsco", "Woodwinds/Bassoon/sus", r"", ["v2", "v3", "v1"], "mel", 0.25),
  ("tenorsax", "Tenor Saxophone", "Winds", "sax", "vcsl", "Aerophones/Reed Aerophones/Tenor Saxophone/Vibrato", r"", [], "mel", 0.25),
  ("tenorsax_nv", "Tenor Sax (straight)", "Winds", "sax", "vcsl", "Aerophones/Reed Aerophones/Tenor Saxophone/Non-Vibrato", r"_vl3_rr1", [], "mel", 0.2),
  ("saxello", "Saxello (soprano sax)", "Winds", "sax", "vcsl", "Aerophones/Reed Aerophones/Saxello/Non-Vibrato", r"_vl3_", [], "mel", 0.2),
  ("harmonica", "Harmonica", "Winds", "flute", "vcsl", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-C/Sustains/Normal", r"", [], "mel", 0.2),
  ("trumpet", "Trumpet", "Brass", "horn", "vsco", "Brass/Trumpet/sus", r"", ["v3", "v2", "v1"], "mel", 0.2),
  ("horn", "French Horn", "Brass", "horn", "vsco", "Brass/F Horn/sus", r"", ["v2", "v1"], "mel", 0.3),
  ("trombone", "Trombone", "Brass", "horn", "vsco", "Brass/Tenor Trombone/sus", r"", ["v2", "v1", "rr1"], "mel", 0.25),
  ("tuba", "Tuba", "Brass", "horn", "vsco", "Brass/Tuba/sus", r"", ["v2", "v1", "rr1"], "mel", 0.25),
  ("eguitar", "Electric Guitar · Clean", "Guitars", "guitar", "fpclean", "samples/bridge", r"_s\d_01\.flac$", [], "mel", 0.3),
  ("eguitar_jazz", "Electric Guitar · Jazz", "Guitars", "guitar", "fpjazz", "samples/bridge", r"_s\d_01\.flac$", [], "mel", 0.3),
  ("eguitar_dist", "Electric Guitar · Distorted", "Guitars", "guitar", "fpdist", "samples/bridge", r"_s\d_01\.flac$", [], "mel", 0.25),
  ("grand", "Grand Piano (Steinway)", "Keys", "piano", "vcsl", "Chordophones/Zithers/Grand Piano, Steinway B/Sus", r"_vl3_rr1", [], "mel", 0.6),
  ("upright", "Upright Piano", "Keys", "piano", "vsco", "Keys/Upright Nr1", r"_mf_RR1|_f_RR1", ["_mf_"], "mel", 0.5),
  ("vibes", "Vibraphone", "Mallets", "bars", "vcsl", "Idiophones/Struck Idiophones/Vibraphone/Soft Mallets", r"", ["rr1", "med", "_f"], "mel", 1.0),
  ("marimba", "Marimba", "Mallets", "bars", "vcsl", "Idiophones/Struck Idiophones/Marimba", r"_med_01", [], "mel", 0.8),
  ("dantranh", "Dan Tranh (zither)", "Plucked", "oud", "vcsl", "Chordophones/Zithers/Dan Tranh/Normal", r"", [], "mel", 0.8),
  ("darbuka", "Darbuka (real)", "Percussion", "drum", "vcsl", "Membranophones/Struck Membranophones/Darbuka", r"vl2_rr1|_rr1", [], "kit", 0.3),
  ("framedrum", "Frame Drum · Bendir", "Percussion", "drum", "vcsl", "Membranophones/Struck Membranophones/Frame Drum", r"rr1", [], "kit", 0.3),
  ("congas", "Congas", "Percussion", "drum", "vcsl", "Membranophones/Struck Membranophones/Conga", r"rr1", [], "kit", 0.3),
  ("orchperc", "Orchestral Percussion", "Percussion", "drum", "vsco", "Percussion", r"_v1_rr1_Sum|_v1_Sum", [], "kit", 0.4),
]
# sample sets that name notes one octave low (checked by pitch analysis)
UP12 = {"violins","violas","cellos","contrabass","folkharp","flute","clarinet","oboe","bassoon","tenorsax","tenorsax_nv","saxello","harmonica","trumpet","horn","trombone","tuba","marimba","vibes","dantranh"}
PC = {"C":0,"C#":1,"Db":1,"D":2,"D#":3,"Eb":3,"E":4,"F":5,"F#":6,"Gb":6,"G":7,"G#":8,"Ab":8,"A":9,"A#":10,"Bb":10,"B":11}
NOTE = re.compile(r"(?<![A-Za-z])([A-G](?:#|b)?)(-?\d)(?![\d])")
def tree(repo):
    out = subprocess.run(["git", "-C", os.path.join(SL, repo), "ls-tree", "-r", "--name-only", "HEAD"], capture_output=True, text=True).stdout
    return [l for l in out.splitlines() if re.search(r"\.(wav|flac)$", l, re.I)]
TREES = {k: tree(v[0]) for k, v in REPOS.items()}
def note_of(name):
    ms = [m for m in NOTE.finditer(name.rsplit(".", 1)[0])]
    if not ms: return None
    m = ms[-1] if len(ms) == 1 else ms[0]
    return (int(m.group(2)) + 1) * 12 + PC[m.group(1)]
res = {"version": 1, "sources": {k: v[2] for k, v in REPOS.items()}, "instruments": []}
for (iid, label, fam, glyph, rk, folder, must, prefer, kind, rel) in INST:
    files = [f for f in TREES[rk] if f.startswith(folder + "/") and (kind == "kit" or "/" not in f[len(folder) + 1:])]
    if must: files = [f for f in files if re.search(must, f.rsplit("/", 1)[-1])]
    if kind == "kit":
        files = sorted(set(files))[:24]
        zones = [{"n": 48 + i, "f": f, "fixed": 1} for i, f in enumerate(files)]
    else:
        by = {}
        for f in sorted(files):
            n = note_of(f.rsplit("/", 1)[-1])
            if n is None: continue
            score = next((i for i, p in enumerate(prefer) if p in f.rsplit("/", 1)[-1]), len(prefer))
            if n not in by or score < by[n][0]: by[n] = (score, f)
        off = 12 if iid in UP12 else 0
        zones = [{"n": n + off, "f": by[n][1]} for n in sorted(by)]
    if not zones: print("EMPTY", iid, file=sys.stderr); continue
    res["instruments"].append({"id": iid, "label": label, "family": fam, "glyph": glyph, "src": rk, "base": REPOS[rk][1], "kind": kind, "release": rel, "zones": zones})
    print(f"{iid:14s} {len(zones):3d} zones  {zones[0]['n']}-{zones[-1]['n']}", file=sys.stderr)
json.dump(res, open(sys.argv[2] if len(sys.argv) > 2 else "/home/claude/musi-co/app/musico/realinst.json", "w"), indent=0)
# compact copy for the web UI (zone notes only; the server maps zone index -> file)
web = [{"id": i["id"], "label": i["label"], "family": i["family"], "glyph": i["glyph"], "kind": i["kind"], "release": i["release"],
        "credit": res["sources"][i["src"]], "notes": [z["n"] for z in i["zones"]]} for i in res["instruments"]]
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "app", "musico", "web", "js", "realdata.js"), "w").write(
    "/* generated by tools/gen_realinst.py */\nconst REAL_DATA = " + json.dumps(web, separators=(",", ":")) + ";\n")
