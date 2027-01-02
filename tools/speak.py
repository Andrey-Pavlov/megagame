"""Lets computer voices speak tools/lines.txt and makes soldiers of them: louder, higher and
rougher for a shout, shaking for pain, slow and breathy for the dying.

    pip install "sherpa-onnx<1.13" numpy         and ffmpeg
    python3 tools/speak.py <folder with vits-piper-* voices> [folder with a whisper model]

With the second one (sherpa-onnx-whisper-base) it listens to what it made and keeps the clearest take.

Voices, from https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models :
en_US-john, en_US-bryce (recordings: public domain), ru_RU-denis, ru_RU-dmitri (CC0).
Writes client/street/voices/spoken_*.ogg, one file per voice with all lines in a row, and
client/street/words.gd, which says where each line begins.
"""
import difflib, pathlib, re, subprocess, sys, tempfile, wave
import numpy as np
import sherpa_onnx

ROOT = pathlib.Path(__file__).resolve().parent.parent
RATE = 22050
VOICES = dict(en=["en_US-john-medium", "en_US-bryce-medium"], ru=["ru_RU-denis-medium", "ru_RU-dmitri-medium"])
GAP = 0.3


def lines():
    out, now = {}, None
    for raw in (ROOT / "tools/lines.txt").read_text(encoding="utf-8").splitlines():
        raw = raw.strip()
        if raw.startswith("["):
            now = out.setdefault(raw.strip("[]"), {})
        elif raw and not raw.startswith("#"):
            k, v = (s.strip() for s in raw.split("=", 1))
            now[k] = v if k == "how" else [s.strip() for s in v.split("|")]
    return out


def load(folder, name):
    d = next(pathlib.Path(folder).glob(f"**/vits-piper-{name}"))
    m = sherpa_onnx.OfflineTtsVitsModelConfig(model=str(d / f"{name}.onnx"), lexicon="", data_dir=str(d / "espeak-ng-data"), tokens=str(d / "tokens.txt"), noise_scale=0.8, noise_scale_w=0.9)
    return sherpa_onnx.OfflineTts(sherpa_onnx.OfflineTtsConfig(model=sherpa_onnx.OfflineTtsModelConfig(vits=m, num_threads=2)))


def slow(rng, n, hertz):
    k = max(int(n / RATE * hertz) + 3, 4)
    return np.interp(np.linspace(0, 1, n), np.linspace(0, 1, k), rng.standard_normal(k))


def higher(x, ratio):
    """Plays it quicker, by a ratio that may change on the way."""
    at = np.cumsum(ratio)
    return np.interp(at[at < len(x) - 1], np.arange(len(x)), x)


def loudness(x, seconds=0.02):
    w = int(seconds * RATE)
    return np.sqrt(np.convolve(x * x, np.ones(w) / w, "same")) + 1e-5


def act(x, how, rng):
    n = len(x)
    t = np.linspace(0, 1, n)
    if how == "weak":
        x = higher(x, 0.96 + 0.015 * slow(rng, n, 6))
        e = loudness(x)
        hiss = np.diff(rng.standard_normal(len(x) + 1)) * 0.5
        shake = 1 - 0.2 * (0.5 + 0.5 * np.sin(2 * np.pi * 6.0 * np.arange(len(x)) / RATE + slow(rng, len(x), 3)))
        x = (x * 0.85 + hiss * e * 0.45) * shake
        drive, level = 1.2, 0.45
    else:
        pain = how == "pain"
        # A shout starts high, goes up a little and falls at the end.
        arch = (1.19 if pain else 1.12) * (1 + 0.05 * np.sin(np.pi * np.minimum(t * 1.3, 1)) - 0.04 * t)
        x = higher(x, arch * (1 + (0.012 if pain else 0.004) * slow(rng, n, 9)))
        m = len(x)
        if pain:
            x = x * (1 - 0.2 * (0.5 + 0.5 * np.sin(2 * np.pi * np.cumsum(62 + 10 * slow(rng, m, 5)) / RATE)))
        # Pressed cords: the high tones grow more than the low ones.
        x = x + 1.5 * np.diff(x, prepend=0.0)
        drive, level = 2.5, 0.8
    # Quiet parts come up, loud ones are pressed flat, as in a real shout.
    e = loudness(x, 0.06)
    x = x / (e + 0.08 * e.max()) ** 0.35
    x = x / np.max(np.abs(x))
    x = np.tanh(drive * x) / np.tanh(drive)
    # The first and last moments of silence go.
    loud = np.where(loudness(x) > 0.05)[0]
    x = x[max(loud[0] - 500, 0):loud[-1] + 1500]
    fade = min(600, len(x) // 4)
    x[:60] *= np.linspace(0, 1, 60)
    x[-fade:] *= np.linspace(1, 0, fade)
    return x / np.max(np.abs(x)) * level


class Listener:
    """Hears whether the words can still be understood. Without its model every line passes."""

    def __init__(self, folder, lang):
        found = list(pathlib.Path(folder).glob("**/*-encoder.int8.onnx")) if folder else []
        self.r = None
        if found:
            w = str(found[0]).replace("-encoder.int8.onnx", "")
            self.r = sherpa_onnx.OfflineRecognizer.from_whisper(encoder=w + "-encoder.int8.onnx", decoder=w + "-decoder.int8.onnx", tokens=w + "-tokens.txt", language=lang, num_threads=2)

    def __call__(self, x, text):
        if not self.r:
            return 1.0
        x = np.concatenate([np.zeros(RATE // 4), x, np.zeros(RATE // 2)])
        x = np.interp(np.arange(0, len(x), RATE / 16000), np.arange(len(x)), x).astype(np.float32)
        s = self.r.create_stream()
        s.accept_waveform(16000, x)
        self.r.decode_stream(s)
        norm = lambda s: re.sub(r"[^a-zа-я ]", "", s.lower().replace("ё", "е")).strip()
        return difflib.SequenceMatcher(None, norm(text), norm(s.result.text)).ratio()


def main(folder, ears=None):
    all_lines = lines()
    table = {lang: {kind: [[text, []] for text in v[lang]] for kind, v in all_lines.items()} for lang in VOICES}
    for lang, voices in VOICES.items():
        hears = Listener(ears, lang)
        for v, name in enumerate(voices):
            tts = load(folder, name)
            score = []
            row, at = [np.zeros(int(0.1 * RATE))], 0.1
            for kind, l in all_lines.items():
                for i, text in enumerate(l[lang]):
                    say = text.capitalize() if text.isupper() else text
                    quick = dict(order=0.98, pain=0.92, weak=0.85)[l["how"]]
                    # Every take is a little different: the clearest of a few stays.
                    best, x = -1.0, None
                    for take in range(6):
                        a = tts.generate(say, sid=0, speed=quick * (1 - 0.04 * take))
                        assert a.sample_rate == RATE
                        one = act(np.array(a.samples), l["how"], np.random.default_rng([v, len(row), take]))
                        clear = hears(one, text)
                        if clear > best:
                            best, x = clear, one
                        if clear > 0.9:
                            break
                    score.append(best)
                    table[lang][kind][i][1].append([round(at, 3), round(len(x) / RATE, 3)])
                    row += [x, np.zeros(int(GAP * RATE))]
                    at += len(x) / RATE + int(GAP * RATE) / RATE
            x = np.concatenate(row)
            with tempfile.NamedTemporaryFile(suffix=".wav") as f:
                with wave.open(f.name, "wb") as w:
                    w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
                    w.writeframes((x * 32000).astype("<i2").tobytes())
                out = ROOT / f"client/street/voices/spoken_{lang}_{v}.ogg"
                subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", f.name, "-c:a", "libvorbis", "-q:a", "3", str(out)], check=True)
            print(out.name, f"{sum(s >= 0.8 for s in score)} of {len(score)} understood, {len(x) / RATE:.0f} s, {out.stat().st_size // 1024} KB")
    q = lambda s: '"' + s.replace('"', '\\"') + '"'
    with open(ROOT / "client/street/words.gd", "w", encoding="utf-8") as f:
        f.write("extends RefCounted\n## Made by tools/speak.py from tools/lines.txt: what is said, and for each voice where the\n## line begins in its file and how long it takes (seconds).\n\nconst WORDS := {\n")
        for lang in table:
            f.write(f"\t{lang} = {{\n")
            for kind, all_of in table[lang].items():
                f.write(f"\t\t{q(kind)}: [" + ", ".join(f"[{q(t)}, {p}]" for t, p in all_of) + "],\n")
            f.write("\t},\n")
        f.write("}\n")


if __name__ == "__main__":
    main(*sys.argv[1:3])
