"""Makes the voices of the battle: shouts, screams, groans and the sounds of wounds.
A model of a throat: pulses of the vocal cords, breath, and a mouth of five tones
that moves from vowel to vowel. A few human recordings from Freedoom are mixed in.

    python3 tools/voices.py <folder with Freedoom's ds*.wav>   writes client/street/voices
"""
import sys, wave, pathlib
import numpy as np

RATE = 22050
OUT = pathlib.Path(__file__).resolve().parent.parent / "client/street/voices"
V = dict(a=(800, 1200, 2600, 3400, 4300), o=(480, 850, 2450, 3300, 4200), e=(560, 1700, 2500, 3450, 4300), i=(330, 2100, 2800, 3500, 4400),
         u=(350, 750, 2250, 3200, 4100), m=(260, 1000, 2150, 3100, 4000), A=(950, 1450, 2750, 3600, 4500))


def line(points, n):
    return np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(points)), points)


def slow(rng, n, hertz):
    """A wobble that changes about this often per second."""
    k = max(int(n / RATE * hertz) + 3, 4)
    return np.interp(np.linspace(0, 1, n), np.linspace(0, 1, k), rng.standard_normal(k))


def voice(seed, seconds, pitch, vowels, loud, breath=0.15, rough=0.0, tense=0.5, shiver=0.0, wet=0.0, gulps=0.0):
    """pitch and loud: heights over time. rough: the cords rattle against each
    other, as in a scream. tense: pressed, with many high tones. wet: bubbles."""
    rng = np.random.default_rng(seed)
    n = int(seconds * RATE)
    t = np.arange(n) / RATE
    f0 = line(pitch, n) * (1 + 0.012 * slow(rng, n, 9) + 0.02 * slow(rng, n, 2.5) + 0.03 * shiver * np.sin(2 * np.pi * 6.5 * t))
    f0 *= 1 + (0.008 + 0.05 * rough) * slow(rng, n, 120)
    phase = np.cumsum(f0 / RATE)
    p = phase % 1.0
    open_part = 0.72 - 0.35 * tense
    flow = np.where(p < open_part, np.sin(np.pi * p / open_part) ** 2, 0.0)
    pulse = np.diff(flow, prepend=0.0)
    pulse *= (RATE / np.maximum(f0, 50)) * 0.12
    # Rattle: every second and third pulse is weaker, and it all shakes 70 times a second.
    odd = np.where(np.floor(phase) % 2 == 0, 1.0, 1.0 - 0.75 * rough)
    shake = 1 - 0.55 * rough * (0.5 + 0.5 * np.sin(2 * np.pi * (70 + 12 * slow(rng, n, 5)) * t))
    hiss = rng.standard_normal(n) * 0.5
    source = pulse * odd * shake * (1 - breath) + hiss * breath * (0.35 + 0.65 * flow)
    if wet:
        # Bubbles burst at random, about twenty a second.
        gate = np.ones(n)
        for at in np.cumsum(rng.exponential(1 / 22, int(seconds * 40))):
            i = int(at * RATE)
            if i < n:
                w = int(RATE * rng.uniform(0.01, 0.045))
                gate[i:i + w] *= 1 - wet * np.hanning(w)[:len(gate[i:i + w])]
        source = source * gate + wet * 0.25 * hiss * (1 - gate)
    shape = [line([V[v][k] * (1 + 0.1 * tense * (k == 0)) for v in vowels], n) for k in range(5)]
    out = np.zeros(n)
    x = np.append(0.0, np.diff(source)) * 0.6 + source * 0.5
    for k, (gain, width) in enumerate(zip((1.0, 0.75, 0.55, 0.35, 0.22), (90, 110, 150, 210, 280))):
        gain *= 1 + (k > 1) * tense
        y1 = y2 = 0.0
        y = np.empty(n)
        r = np.exp(-np.pi * width * (1 + 0.6 * tense) / RATE)
        c = 2 * r * np.cos(2 * np.pi * np.minimum(shape[k], 9000) / RATE)
        rr, g = r * r, 1 - r
        for i in range(n):
            v = g * x[i] + c[i] * y1 - rr * y2
            y2, y1 = y1, v
            y[i] = v
        out += gain * y
    env = line(loud, n)
    if gulps:
        env = env * np.clip(1.3 * np.abs(np.sin(np.pi * gulps * t + 0.4 * slow(rng, n, 3))) ** 0.7, 0, 1)
    edge = int(0.012 * RATE)
    env[:edge] *= np.linspace(0, 1, edge)
    env[-edge * 3:] *= np.linspace(1, 0, edge * 3)
    out = out / (np.sqrt(np.mean(out ** 2)) + 1e-9)
    return np.tanh(out * env * 0.55 * (1 + tense)) * 0.9


def save(name, x):
    x = x / max(np.abs(x).max(), 1e-6) * 0.92
    with wave.open(str(OUT / f"{name}.wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes((x * 32000).astype("<i2").tobytes())


def recorded(path, speed=1.0):
    """A recording, smoothed, at our rate; speed above 1 is a smaller person."""
    with wave.open(str(path)) as w:
        x = np.frombuffer(w.readframes(w.getnframes()), np.uint8).astype(float) - 128
        rate = w.getframerate()
    n = int(len(x) * RATE / rate / speed)
    y = np.interp(np.linspace(0, len(x) - 1, n), np.arange(len(x)), x)
    k = np.hanning(7); k /= k.sum()
    y = np.convolve(y - y.mean(), k, "same")
    loud = np.abs(y) > np.abs(y).max() * 0.03
    return y[loud.argmax():n - loud[::-1].argmax()]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    up, flat, fall = [0.3, 1, 1, 0.9, 0.5], [0.7, 1, 1, 0.8], [1, 0.9, 0.6, 0.3, 0.1]
    made = dict(
        # A short cry, the moment something hits.
        yelp=[voice(1, .34, [260, 430, 380, 220], "eAa", fall, .12, .35, .8), voice(2, .26, [300, 470, 300], "aA", fall, .15, .2, .85), voice(3, .42, [210, 360, 390, 240], "uAao", fall, .12, .5, .8)],
        scream=[voice(4, 1.5, [300, 520, 560, 500, 330], "AAAao", up, .12, .55, .95), voice(5, 1.1, [380, 600, 480, 280], "eAAa", flat, .15, .45, .95), voice(6, 2.0, [280, 430, 490, 520, 470, 380, 240], "aAAAAao", up, .12, .65, .9, .6), voice(7, 1.7, [350, 480, 440, 500, 420, 260], "AAeAAa", flat, .15, .7, .9, .4)],
        # Torn nerves and lost limbs: it breaks and starts again.
        shriek=[voice(8, 2.4, [400, 680, 720, 560, 700, 650, 430], "AAAeAAA", flat, .16, .75, 1., .8), voice(9, 1.9, [520, 760, 640, 720, 480, 300], "eAAAAa", up, .18, .8, 1., .5), voice(10, 2.8, [360, 610, 660, 480, 640, 690, 600, 350], "AAAAeAAa", flat, .15, .7, 1., 1., gulps=.9)],
        moan=[voice(11, 1.3, [125, 150, 135, 100], "oau", [.4, 1, .8, .3], .25, .15, .35), voice(12, 1.0, [150, 165, 115], "eao", fall, .3, .25, .4), voice(13, 1.7, [110, 140, 145, 120, 90], "uoaom", [.3, .9, 1, .6, .2], .25, .2, .3, .4), voice(14, 1.4, [170, 145, 160, 110], "aoau", [.6, 1, .8, .3], .3, .3, .45, .7)],
        grunt=[voice(15, .26, [165, 130, 95], "ou", fall, .25, .3, .6), voice(16, .2, [150, 115], "eu", fall, .3, .2, .6), voice(17, .32, [120, 150, 100], "mau", fall, .25, .35, .6)],
        gurgle=[voice(18, 1.3, [95, 120, 90], "uou", flat, .5, .5, .3, wet=.9), voice(19, 1.0, [85, 100, 75], "mo", flat, .55, .5, .3, wet=.95), voice(20, 1.6, [110, 90, 130, 80], "uaou", flat, .5, .6, .35, wet=.9)],
        muffled=[voice(21, 1.3, [240, 400, 420, 290], "mumm", up, .2, .4, .6), voice(22, 1.0, [200, 330, 240], "mm", flat, .25, .3, .5), voice(23, .8, [180, 260, 190], "mum", flat, .3, .5, .5, wet=.5)],
        shout=[voice(24, .55, [220, 290, 200, 270, 190], "eaoao", flat, .12, .25, .85), voice(25, .45, [240, 310, 230], "ae", flat, .12, .2, .85), voice(26, .7, [210, 280, 230, 300, 200], "ueoaa", flat, .12, .3, .85), voice(27, .6, [260, 230, 300, 220], "ioea", flat, .12, .2, .8)],
        # Blood in the lungs.
        cough=[voice(28, .9, [140, 110, 150, 100, 130, 90], "aoaoau", flat, .7, .5, .6, wet=.6, gulps=3.6), voice(29, .6, [150, 105, 120], "aoa", flat, .75, .4, .6, wet=.5, gulps=3.2)],
        # The wind knocked out: pulling for air.
        gasp=[voice(30, .8, [230, 290, 330], "uia", [.1, .5, 1, .8], .88, .2, .4), voice(31, 1.1, [180, 260, 210, 290], "uaue", [.1, .8, .2, .9], .9, .2, .4)],
        whimper=[voice(32, 1.1, [290, 330, 260, 280, 210], "miemu", [.3, .8, .4, .7, .2], .35, .1, .2, 1., gulps=2.6), voice(33, .9, [250, 300, 220], "mem", [.3, .9, .2], .4, .1, .2, 1., gulps=2.4), voice(34, 1.5, [230, 270, 240, 280, 200, 170], "uiemum", [.3, .7, .4, .8, .3, .1], .35, .15, .2, 1., gulps=2.1)],
        # Teeth together: pressed through the nose, and let go.
        strain=[voice(37, .8, [150, 190, 210, 160], "mimu", [.4, 1, .9, .2], .3, .5, .8, .6), voice(38, .6, [170, 220, 180], "mem", [.5, 1, .2], .35, .55, .85, .5), voice(39, 1.1, [140, 175, 200, 190, 130], "miimu", [.3, .9, 1, .7, .1], .35, .45, .8, .8, gulps=1.8)],
        # Half a lung: quick, flat, whistling.
        wheeze=[voice(40, .9, [420, 520, 380, 470], "iuiu", [.3, .9, .2, .8], .93, .1, .5, gulps=2.2), voice(41, 1.2, [380, 480, 360, 500, 350], "iuiui", [.2, .8, .15, .9, .2], .92, .15, .5, wet=.25, gulps=2.4)],
        # Crying: a broken voice in sobs, with air pulled in between.
        sob=[voice(42, 1.6, [260, 330, 240, 310, 220, 180], "ueaeua", [.3, 1, .5, .9, .4, .1], .3, .2, .35, 1., gulps=2.7), voice(43, 1.3, [300, 350, 260, 290, 210], "eaeum", [.5, 1, .6, .7, .2], .32, .25, .4, 1., gulps=3.1), voice(44, 2.1, [240, 300, 280, 340, 260, 230, 170], "uauaeum", [.2, .8, .5, 1, .6, .4, .1], .3, .2, .35, 1., gulps=2.4)],
        # The last breaths of somebody who is out.
        rattle=[voice(35, 1.6, [70, 62, 55], "oou", [.1, .6, .9, .3], .6, .7, .2, wet=.6), voice(36, 1.9, [78, 66, 72, 50], "uoao", [.1, .8, .5, .2], .65, .8, .2, wet=.7)],
    )
    if len(sys.argv) > 2 and sys.argv[1] == "only":
        # python3 tools/voices.py only sob,wheeze
        made = {k: v for k, v in made.items() if k in sys.argv[2].split(",")}
    elif len(sys.argv) > 1:
        at = pathlib.Path(sys.argv[1])
        made["scream"] += [recorded(at / "dspdiehi.wav", s) for s in (.82, .95)]
        made["yelp"] += [recorded(at / "dsplpain.wav", 1.0), recorded(at / "dspopain.wav", .92), recorded(at / "dsoof.wav", .9)]
        made["moan"] += [recorded(at / "dspodth1.wav", 1.1), recorded(at / "dspodth3.wav", 1.0)]
        made["grunt"] += [recorded(at / "dsoof.wav", .8), recorded(at / "dsnoway.wav", .9)]
        made["rattle"] += [recorded(at / "dspodth1.wav", .78), recorded(at / "dspodth2.wav", .85)]
        made["whimper"] += [recorded(at / "dspodth2.wav", 1.35)]
    for kind, all in made.items():
        for i, x in enumerate(all):
            save(f"{kind}_{i}", x)
    print(sum(len(a) for a in made.values()), "voices")


main()
