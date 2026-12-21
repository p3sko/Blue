"""Audio mix for the trailer with ffmpeg: music (opening hit, then the drop on the logo at 3.8 s), voice-over from 1 s,
music ducked under the voice, impacts, whooshes on cuts, glitches on key words. Then muxed with the video."""
import os, subprocess, sys

V = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/") + "/"
DUR = 39.0
impacts = [3.8, 33.44]
whooshes = [6.3, 13.1, 17.3, 21.35, 25.6, 26.44, 27.24, 28.68]
glitches = [8.0, 8.68, 9.32, 11.45, 15.44, 16.28, 29.4, 30.24, 31.04]

inputs = ["music.mp3", "vo2.mp3", "impact.mp3", "whoosh1.mp3", "whoosh2.mp3", "glitch1.mp3", "glitch2.mp3"]
args = ["ffmpeg", "-y", "-v", "error"]
for f in inputs: args += ["-i", V + "audio/" + f]
f = []
f.append("[0:a]asplit=3[m1][m2][m3]")
f.append("[m1]atrim=0:2.3,asetpts=PTS-STARTPTS,afade=t=out:st=1.5:d=0.8,volume=0.6[musA]")
# The drop (7.5 s in the file) lands on the logo at 3.8 s.
# The track goes quiet from 31 s to 35.5 s: the groove runs into that silence under "Tout est là",
# and the comeback hit (35.5 s in the file) lands on "LÉGER" at 28.68 s.
f.append("[m2]atrim=7.3:32.4,asetpts=PTS-STARTPTS,volume=0.55,adelay=3600|3600[musB]")
f.append(f"[m3]atrim=35.45:{35.45 + DUR - 28.63},asetpts=PTS-STARTPTS,afade=t=out:st={36.3 - 28.63}:d=2.7,volume=0.55,adelay=28630|28630[musC]")
f.append("[musA][musB][musC]amix=inputs=3:normalize=0:duration=longest[mus]")
f.append("[1:a]adelay=1000|1000,volume=1.15,acompressor=threshold=0.2:ratio=3:attack=5:release=120,asplit=2[vo][vokey]")
f.append("[vokey]apad[vokey2]")
f.append("[mus][vokey2]sidechaincompress=threshold=0.04:ratio=6:attack=20:release=350[duck]")
def scatter(idx, times, vol, label, offset=0.0):
    names = [f"{label}{i}" for i in range(len(times))]
    f.append(f"[{idx}:a]asplit={len(times)}" + "".join(f"[{n}s]" for n in names))
    for n, t in zip(names, times):
        ms = max(0, int((t + offset) * 1000))
        f.append(f"[{n}s]adelay={ms}|{ms},volume={vol}[{n}]")
    return names
fx = scatter(2, impacts, 0.9, "imp")
fx += scatter(3, whooshes[0::2], 0.45, "wa", -0.3)
fx += scatter(4, whooshes[1::2], 0.45, "wb", -0.3)
fx += scatter(5, glitches[0::2], 0.35, "ga")
fx += scatter(6, glitches[1::2], 0.35, "gb")
all_in = ["duck", "vo"] + fx
f.append("".join(f"[{n}]" for n in all_in) + f"amix=inputs={len(all_in)}:normalize=0:duration=longest,apad=whole_dur={DUR},atrim=0:{DUR},alimiter=limit=0.89,loudnorm=I=-14:TP=-1.5:LRA=11[out]")
args += ["-filter_complex", ";".join(f), "-map", "[out]", "-ar", "48000", "-c:a", "pcm_s16le", V + "audio/mix.wav"]
subprocess.run(args, check=True)
if len(sys.argv) > 1 and sys.argv[1] == "mux":
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", V + "blue_video.mp4", "-i", V + "audio/mix.wav", "-map", "0:v", "-map", "1:a",
                    "-c:v", "copy", "-c:a", "aac", "-b:a", "256k", "-shortest", "-movflags", "+faststart", V + "Blue_trailer.mp4"], check=True)
print("ok")
