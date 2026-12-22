"""The trailer's sound: each line of the voice on its picture, the music lined up so its drop falls at 7.0 s and its last hit
at 35.0 s, effects on the cuts.  mix.py [picture.mp4 out.mp4]"""
import os, subprocess, sys
import numpy as np
V = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/") + "/"
SR, DUR = 48000, 41.0
def load(f):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", V + f, "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1, 2).astype(float)
N = int(DUR * SR)
music, voice, fx = (np.zeros((N, 2)) for _ in range(3))
def smooth(x, sec):
    k = int(sec * SR); c = np.cumsum(np.pad(x, (k // 2 + 1, k - k // 2 - 1))); return np.append(c[k:] - c[:-k], 0)[:len(x)] / k
def put(bus, clip, at, gain=1.0, pan=0.0):
    i = round(at * SR); clip = clip[max(0, -i):]; i = max(0, i); clip = clip[:N - i]
    bus[i:i + len(clip)] += clip * gain * np.array([1 - max(0, pan), 1 + min(0, pan)])
def faded(c, a=.01, b=.03):
    c = c.copy(); n, m = int(a * SR), int(b * SR); c[:n] *= np.linspace(0, 1, n)[:, None]; c[-m:] *= np.linspace(1, 0, m)[:, None]; return c

m = load("a2/m1.mp3"); put(music, faded(m[int(8.969 * SR):], 1.2, 1), 0)
v = load("a2/r2.mp3")
# (from, to) in the recording -> second in the trailer
LINES = [(0, 1.30, .40), (1.55, 2.60, 1.65), (2.74, 5.66, 2.90), (6.08, 7.00, 5.92), (7.22, 10.74, 9.05), (10.84, 14.80, 13.05), (14.93, 15.82, 17.05), (15.87, 17.58, 18.20),
         (17.60, 20.22, 21.05), (20.26, 22.45, 24.15), (22.50, 25.72, 27.10), (25.76, 26.48, 31.20), (26.55, 27.20, 32.20), (27.29, 28.18, 33.20), (28.29, 28.90, 35.55), (29.00, 29.82, 36.35)]
for a, b, at in LINES: put(voice, faded(v[int(a * SR):int(b * SR)]), at)
# A little compression keeps every word above the music.
env = np.abs(voice).max(1); env = np.sqrt(np.maximum(smooth(env ** 2, .03), 0))
voice *= np.minimum(1, (np.maximum(env, 1e-6) / .12) ** -.4)[:, None] * 1.9

boom, imp, w1, w2, glass, key = (load(f) for f in ["a2/boom.mp3", "audio/impact.mp3", "audio/whoosh1.mp3", "audio/whoosh2.mp3", "a2/glass.mp3", "a2/key.mp3"])
for t in (7.0, 35.0): put(fx, boom, t - .02, .8); put(fx, imp, t - .02, .35)
for i, t in enumerate((9.0, 13.0, 17.0, 21.0, 24.0, 27.0, 28.85, 31.0)): put(fx, (w1, w2)[i % 2], t - (.15, .34)[i % 2], .2, (-.3, .3)[i % 2])
for t in (1.72, 18.5, 24.5): put(fx, imp, t, .16)
for i in range(10): put(fx, glass, .40 + i * .085 - .29, .16, (i % 5 - 2) * .25)                                        # the ten cards
for t in (9.36, 9.96, 10.76, 17.75, 18.5, 19.5, 21.2, 29.8): put(fx, glass, t - .29, .5)                                 # what lifts or flips
for t in (12.0, 24.46): put(fx, key, t - .15, 1.6)                                                                       # the click, Tab
for a, n in ((15.44, 3), (15.94, 4), (16.44, 6)):
    for i in range(n): put(fx, key, a + i * .085 - .14, .55, -.3 + .1 * i)                                                # the combos' keys

# The music steps back while someone speaks.
g = smooth((np.abs(voice).max(1) > .015).astype(float), .3).clip(0, 1) ** .5
music *= (.72 * (1 - .52 * g))[:, None]
# The track's last note fades early: it is held up while the address is on screen.
t = np.arange(N) / SR; music *= 10 ** (np.interp(t, [35.6, 37.5, 40], [0, 11, 24]) / 20)[:, None]
mix = music + voice + fx * .8
mix *= np.clip((DUR - t) / 1.2, 0, 1)[:, None]
mix = np.tanh(mix * .8)
for name, bus in (("music", music), ("voice", voice), ("effects", fx * .8)): print(f"{name}: {20 * np.log10(np.sqrt((bus[bus != 0] ** 2).mean())):.1f} dB")
raw = V + "a2/mix-raw.wav"
subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-", raw], input=mix.astype(np.float32).tobytes(), check=True)
subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", raw, "-af", "loudnorm=I=-14:TP=-1.5:LRA=11", "-ar", str(SR), V + "a2/mix.wav"], check=True)
if len(sys.argv) == 3:
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", sys.argv[1], "-i", V + "a2/mix.wav", "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "256k", "-shortest", "-movflags", "+faststart", sys.argv[2]], check=True)
