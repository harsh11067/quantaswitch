"""Speaks the lines of the demo video with Kokoro, an open model that runs offline.

    pip install kokoro-onnx soundfile
    python scripts/demo-voice.py <kokoro-v1.0.onnx> <voices-v1.0.bin> <folder>

A line has a second text where it should be spoken otherwise than it is written.
"""
import json
import pathlib
import sys

import numpy as np
import soundfile
from kokoro_onnx import Kokoro

model, voices, folder = sys.argv[1:4]
voice = sys.argv[4] if len(sys.argv) > 4 else "af_heart"
lines = json.loads((pathlib.Path(__file__).parent / "demo-lines.json").read_text())
out = pathlib.Path(folder)
out.mkdir(parents=True, exist_ok=True)
kokoro = Kokoro(model, voices)
total = 0.0
for name, texts in lines.items():
    sound, rate = kokoro.create(texts[-1].replace("QuantaSwitch", "Quanta Switch"), voice=voice, speed=1.0, lang="en-gb" if voice[0] == "b" else "en-us")
    loud = np.flatnonzero(np.abs(sound) > 0.004)
    sound = sound[max(0, loud[0] - rate // 50) : loud[-1] + rate // 12]
    soundfile.write(out / f"{name}.wav", sound, rate)
    total += len(sound) / rate
print(f"{len(lines)} lines, {total:.0f} seconds")
