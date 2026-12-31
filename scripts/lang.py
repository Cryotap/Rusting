"""Writes crates/launcher/lang/lang.json from en.txt, using the chat translator.

Run it after changing the launcher's wording: python3 scripts/lang.py <engine>
"""
import gzip, json, pathlib, subprocess, sys, tempfile, urllib.request

BASE = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/"
LANGS = "es fr de it pt nl pl ru uk tr cs sv da nb fi ro hu el ja ko zh ar hi id vi".split()
ORDER = ["tiny", "base-memory", "base"]
MARK = "7531"
NAMES = ("Rusting", "Minecraft", "Microsoft", "Java", "Mojang", "Hypixel", "Stripe", "Fabric")

engine = pathlib.Path(sys.argv[1]).resolve()
here = pathlib.Path(__file__).resolve().parent.parent / "crates/launcher/lang"
english = [l for l in (here / "en.txt").read_text(encoding="utf-8").splitlines() if l]
models = json.load(urllib.request.urlopen(BASE + "db/models.json"))["models"]
# short button words lose their meaning without context, so these are set by hand
words = json.loads((here / "words.json").read_text(encoding="utf-8"))
out = {}
for lang in LANGS:
    found = [m for m in models.get("en-" + lang, []) if str(m.get("releaseStatus")).startswith("Release")]
    if not found:
        print("MISSING", lang)
        continue
    best = min(found, key=lambda m: ORDER.index(m["architecture"]) if m["architecture"] in ORDER else 9)
    with tempfile.TemporaryDirectory() as tmp:
        names = {}
        for kind, f in best["files"].items():
            data = urllib.request.urlopen(BASE + f["path"]).read()
            name = f["path"].rsplit("/", 1)[1]
            if name.endswith(".gz"):
                name, data = name[:-3], gzip.decompress(data)
            (pathlib.Path(tmp) / name).write_bytes(data)
            names[kind] = name
        source = names.get("srcVocab", names.get("vocab"))
        target = names.get("trgVocab", names.get("vocab"))
        (pathlib.Path(tmp) / "config.yml").write_text(
            f"relative-paths: true\nmodels: [{names['model']}]\nvocabs: [{source}, {target}]\n"
            f"shortlist: [{names['lexicalShortlist']}, false]\nbeam-size: 4\nnormalize: 1.0\nword-penalty: 0\n"
            "max-length-break: 128\nmini-batch-words: 1024\nworkspace: 256\nmax-length-factor: 2.0\n"
            "skip-cost: true\ncpu-threads: 1\nquiet: true\nquiet-translation: true\n"
            "gemm-precision: int8shiftAlphaAll\n")
        table = {}
        # one line at a time, so no sentence can borrow from its neighbour
        for line in english:
            done = subprocess.run([engine, "--model-config-paths", "config.yml"], cwd=tmp, check=True,
                                  input=line.replace("{}", MARK) + "\n", capture_output=True, encoding="utf-8").stdout.strip()
            done = done.replace(MARK, "{}")
            # a translation that lost the gap is no use
            # nor is one that turned a product name into a word
            kept = all(n in done for n in NAMES if n in line)
            if done and done != line and kept and done.count("{}") == line.count("{}"):
                table[line] = done
        table.update(words.get(lang, {}))
        out[lang] = table
        print(lang, len(table), "of", len(english), flush=True)
(here / "lang.json").write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
