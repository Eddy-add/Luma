"""Export a silent reference clip from Luma's own diagnostic renderer.

Run with Python 3 and FFmpeg (libx264). Neither tool is used by Luma itself.
The first two cycles run in real time. The third slows each transition by 4x.
"""
import argparse
from pathlib import Path
import subprocess
import tempfile

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--wine", help="Wine loader for cross-testing")
    args = parser.parse_args()
    render = ([args.wine] if args.wine else []) + [str(args.binary.resolve())]
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        def sample(t):
            name = f"motion-{t:04d}.png"
            if not (root / name).is_file():
                subprocess.run([*render, "--render", "motion", name, f"ms={t}"],
                               cwd=work, check=True, timeout=60)
                print(name, flush=True)
            return (root / name).read_bytes()

        idle = sample(1100)
        opened = sample(300)
        rise = [sample(round(i*1000/60)) for i in range(16)]
        fall = [sample(900+round(i*1000/60)) for i in range(10)]
        if len(set(rise)) < 12 or len(set(fall)) < 8:
            raise RuntimeError("Too many duplicate frames")
        frames = []
        for factor in (1, 1, 4):
            frames.extend([idle] * 24)
            frames.extend(image for image in rise for _ in range(factor))
            frames.extend([opened] * 38)
            frames.extend(image for image in fall for _ in range(factor))
        frames.extend([idle]*18)
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-n",
                        "-f", "image2pipe", "-vcodec", "png", "-framerate", "60", "-i", "-",
                        "-an", "-c:v", "libx264", "-threads", "3", "-pix_fmt", "yuv420p",
                        "-crf", "15", "-movflags", "+faststart", str(args.output.resolve())],
                       input=b"".join(frames), check=True)
        print(f"Encoded {len(frames)} frames at 60 fps")

if __name__ == "__main__":
    main()
