"""Prints a track's loudness per half second, its tempo and the beat phase: the trailer's cuts are placed on that grid."""
import subprocess, sys
import numpy as np
SR = 22050
for f in sys.argv[1:]:
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", f, "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, np.float32); hop = 220
    n = len(x) // hop - 5
    win = np.hanning(1024); S = np.stack([np.abs(np.fft.rfft(np.pad(x[i*hop:i*hop+1024], (0, max(0, 1024-len(x[i*hop:i*hop+1024])))) * win)) for i in range(n)])
    flux = np.maximum(np.diff(np.log1p(8 * S), axis=0), 0).sum(1); flux -= flux.mean()
    fps = SR / hop
    best = max(((sum(flux[(np.arange(p, len(flux), 60 * fps / b)).astype(int)].mean() for _ in [0]), b, p / fps) for b in np.arange(100, 160.1, .25) for p in range(int(60 * fps / b))), key=lambda t: t[0])
    print(f, f"{len(x)/SR:.2f}s", "bpm %.2f phase %.3f score %.1f" % (best[1], best[2], best[0]))
    rms = [20 * np.log10(np.sqrt((x[i:i+SR//2] ** 2).mean()) + 1e-6) for i in range(0, len(x) - SR//2, SR//2)]
    low = [20 * np.log10(S[int(i*fps/2):int((i+1)*fps/2), 1:6].mean() + 1e-6) for i in range(len(rms))]
    print(" ".join(f"{i/2:.0f}:{r:.0f}/{l:.0f}" if i % 2 == 0 else f"{r:.0f}/{l:.0f}" for i, (r, l) in enumerate(zip(rms, low))))
    top = np.argsort(flux)[::-1]; pk = []
    for t in top:
        if all(abs(t - u) > fps * .4 for u in pk): pk.append(t)
        if len(pk) == 14: break
    print("hits", sorted(round(p / fps, 2) for p in pk))
