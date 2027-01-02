"""Makes what the television in the house plays: a short tune and a news reader, going round.

    python3 tools/television.py <folder with vits-piper-* voices>     (needs the same as speak.py)

Writes client/street/voices/television.ogg. Voices: see client/street/voices/SPOKEN.txt. The
tune is made here, note by note.
"""
import pathlib, subprocess, sys, tempfile, wave
import numpy as np
from speak import load

ROOT = pathlib.Path(__file__).resolve().parent.parent
RATE = 22050
NEWS = [
    (0, "Good evening. Here is the local news."),
    (0, "Residents report some noise in the street. The city council says it is probably roadworks."),
    (1, "And now the weather. Tomorrow will be sunny, with scattered brick fragments in the afternoon."),
    (1, "House prices in the area fell again today. Mostly the houses."),
    (0, "Experts advise everybody to stay at home, and away from the walls."),
    (0, "That was the news. Stay tuned."),
]
TUNE = [(0, 1), (4, 1), (7, 1), (12, 2), (11, 1), (7, 1), (9, 1), (5, 2), (4, 1), (2, 1), (7, 1), (0, 3)]
BEAT = 0.19


def note(half, seconds):
    t = np.arange(int(seconds * RATE)) / RATE
    f = 392.0 * 2 ** (half / 12)
    tone = sum(np.sin(2 * np.pi * f * k * t) * 0.6 ** k for k in (1, 2, 3, 5))
    low = np.sin(2 * np.pi * f / 4 * t) * 0.5
    return (tone + low) * np.exp(-t * 3.2) * np.minimum(t * 200, 1) * np.minimum((seconds - t) * 60, 1)


def main(folder):
    quiet = lambda s: np.zeros(int(s * RATE))
    tune = np.concatenate([note(h, n * BEAT) for h, n in TUNE])
    readers = [load(folder, "en_US-john-medium"), load(folder, "en_US-bryce-medium")]
    out = [tune * 0.5 / np.abs(tune).max(), quiet(0.5)]
    for who, text in NEWS:
        a = readers[who].generate(text, sid=0, speed=1.0)
        x = np.array(a.samples)
        x = np.interp(np.arange(0, len(x), a.sample_rate / RATE), np.arange(len(x)), x)
        # A small loudspeaker: hardly any bass, and never very quiet.
        x = np.tanh(x / np.sqrt(np.mean(x * x)) * 0.35)
        out += [x * 0.8, quiet(0.45)]
    x = np.concatenate(out + [quiet(0.6)])
    with tempfile.TemporaryDirectory() as d:
        raw = pathlib.Path(d) / "tv.wav"
        with wave.open(str(raw), "wb") as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
            w.writeframes((np.clip(x, -1, 1) * 30000).astype("<i2").tobytes())
        to = ROOT / "client/street/voices/television.ogg"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", raw, "-af", "highpass=f=160,lowpass=f=8500", "-c:a", "libvorbis", "-q:a", "3", to], check=True)
    print(f"{len(x) / RATE:.1f} s")


if __name__ == "__main__":
    main(sys.argv[1])
