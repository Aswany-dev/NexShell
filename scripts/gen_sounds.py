#!/usr/bin/env python3
"""Generate 10 subtle, warm, developer-grade UI sound cues as local 16-bit PCM WAV files."""

from __future__ import annotations

import math
import struct
import wave
from pathlib import Path

SAMPLE_RATE = 44100
OUT_DIR = Path(__file__).resolve().parent.parent / "frontend" / "public" / "sounds"


def synth_tone(
    notes: list[tuple[float, float, float, float]],
    duration: float,
    gain: float = 0.25,
) -> bytes:
    """notes: list of (start_sec, length_sec, freq_hz, rel_amp)."""
    total_samples = int(SAMPLE_RATE * duration)
    buf = [0.0] * total_samples

    for start, length, freq, amp in notes:
        s_idx = int(start * SAMPLE_RATE)
        n_len = int(length * SAMPLE_RATE)
        attack = max(1, int(0.006 * SAMPLE_RATE))
        for i in range(n_len):
            idx = s_idx + i
            if idx >= total_samples:
                break
            t = i / SAMPLE_RATE
            env = (i / attack) if i < attack else math.exp(-5.2 * (i - attack) / max(1, n_len - attack))
            # Soft fundamental + gentle warm second harmonic
            sample = math.sin(2 * math.pi * freq * t) * 0.86 + math.sin(4 * math.pi * freq * t) * 0.14
            buf[idx] += sample * env * amp * gain

    peak = max((abs(x) for x in buf), default=1.0)
    norm = min(1.0, 0.85 / peak) if peak > 0.85 else 1.0
    frames = bytearray()
    for x in buf:
        clamped = max(-1.0, min(1.0, x * norm))
        frames.extend(struct.pack("<h", int(clamped * 32767)))
    return bytes(frames)


def save_wav(filename: str, pcm_bytes: bytes) -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    path = OUT_DIR / filename
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        wf.writeframes(pcm_bytes)


def main() -> None:
    # Subtle soft marimba/tick for successful command
    save_wav(
        "cmd-success.wav",
        synth_tone([(0.0, 0.055, 587.33, 0.8)], 0.065, gain=0.14),
    )
    # Gentle plucked confirmation for XP
    save_wav(
        "xp-reward.wav",
        synth_tone([(0.0, 0.075, 783.99, 0.9)], 0.085, gain=0.16),
    )
    # Muffled low double tap for errors (never harsh or jarring)
    save_wav(
        "error.wav",
        synth_tone(
            [(0.0, 0.055, 220.0, 0.9), (0.045, 0.075, 185.0, 0.7)],
            0.13,
            gain=0.18,
        ),
    )
    # Soft rising major third for correct quiz answer
    save_wav(
        "answer-correct.wav",
        synth_tone(
            [(0.0, 0.11, 523.25, 0.8), (0.055, 0.12, 659.25, 0.95)],
            0.18,
            gain=0.20,
        ),
    )
    # Warm resonant triad for lesson completion
    save_wav(
        "lesson-complete.wav",
        synth_tone(
            [
                (0.0, 0.18, 523.25, 0.75),
                (0.07, 0.20, 659.25, 0.85),
                (0.14, 0.24, 783.99, 1.0),
            ],
            0.39,
            gain=0.22,
        ),
    )
    # Confident 4-note resolution for challenge completion
    save_wav(
        "challenge-complete.wav",
        synth_tone(
            [
                (0.0, 0.16, 440.0, 0.7),
                (0.07, 0.18, 554.37, 0.8),
                (0.14, 0.20, 659.25, 0.9),
                (0.21, 0.28, 880.0, 1.0),
            ],
            0.50,
            gain=0.22,
        ),
    )
    # Crisp two-tone chime for achievement unlock
    save_wav(
        "achievement.wav",
        synth_tone(
            [(0.0, 0.16, 659.25, 0.8), (0.085, 0.24, 987.77, 0.95)],
            0.33,
            gain=0.21,
        ),
    )
    # Uplifting harmonic arpeggio for level up
    save_wav(
        "level-up.wav",
        synth_tone(
            [
                (0.0, 0.18, 523.25, 0.7),
                (0.075, 0.20, 659.25, 0.8),
                (0.15, 0.22, 783.99, 0.9),
                (0.23, 0.34, 1046.50, 1.0),
            ],
            0.58,
            gain=0.24,
        ),
    )
    # Warm fifth for new learning milestone / daily goal
    save_wav(
        "milestone.wav",
        synth_tone(
            [(0.0, 0.22, 440.0, 0.75), (0.06, 0.26, 659.25, 0.95)],
            0.33,
            gain=0.20,
        ),
    )
    # Calm two-pulse chime for update notification
    save_wav(
        "update-available.wav",
        synth_tone(
            [(0.0, 0.11, 587.33, 0.75), (0.10, 0.16, 783.99, 0.85)],
            0.27,
            gain=0.16,
        ),
    )

    total = sum(p.stat().st_size for p in OUT_DIR.glob("*.wav"))
    print(f"Generated {len(list(OUT_DIR.glob('*.wav')))} local WAV sounds ({total / 1024:.1f} KB) in {OUT_DIR}")


if __name__ == "__main__":
    main()
