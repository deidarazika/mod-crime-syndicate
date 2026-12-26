#!/usr/bin/env python3
"""Upscale embedded base64 WebP assets inside Crime Syndicate's phone_ui.html
to produce a companion-only `phone_ui_hd.html` without touching the in-game DLL.

Supports:
  - Pillow Lanczos fallback (default, zero external binaries)
  - Optional Real-ESRGAN (`--realesrgan <path-to-realesrgan-ncnn-vulkan>`)
"""

import argparse
import base64
import io
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

DATA_URI_RE = re.compile(r"data:image/webp;base64,([A-Za-z0-9+/=]+)")


def upscale_with_pillow(raw_bytes: bytes, scale: int, quality: int) -> bytes:
    from PIL import Image

    with Image.open(io.BytesIO(raw_bytes)) as img:
        has_alpha = img.mode in ("RGBA", "LA") or (
            img.mode == "P" and "transparency" in img.info
        )
        converted = img.convert("RGBA" if has_alpha else "RGB")
        new_size = (max(1, converted.width * scale), max(1, converted.height * scale))
        upscaled = converted.resize(new_size, Image.Resampling.LANCZOS)
        buf = io.BytesIO()
        upscaled.save(buf, format="WEBP", quality=quality, method=6)
        return buf.getvalue()


def upscale_with_realesrgan(
    raw_bytes: bytes,
    scale: int,
    quality: int,
    realesrgan_bin: str,
    model: str,
) -> bytes:
    from PIL import Image

    with tempfile.TemporaryDirectory() as tmpdir:
        in_png = Path(tmpdir) / "in.png"
        out_png = Path(tmpdir) / "out.png"

        with Image.open(io.BytesIO(raw_bytes)) as img:
            img.convert("RGBA").save(in_png, format="PNG")

        cmd = [
            realesrgan_bin,
            "-i",
            str(in_png),
            "-o",
            str(out_png),
            "-s",
            str(scale),
            "-n",
            model,
        ]
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)

        with Image.open(out_png) as out_img:
            buf = io.BytesIO()
            out_img.save(buf, format="WEBP", quality=quality, method=6)
            return buf.getvalue()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Generate high-DPI phone_ui_hd.html for Syndicate Companion"
    )
    parser.add_argument("--input", required=True, help="Path to src/phone_ui.html")
    parser.add_argument("--output", required=True, help="Path to write phone_ui_hd.html")
    parser.add_argument("--scale", type=int, default=2, choices=[2, 3, 4], help="Upscale factor")
    parser.add_argument("--quality", type=int, default=90, help="Output WebP quality (1-100)")
    parser.add_argument(
        "--min-bytes",
        type=int,
        default=128,
        help="Skip tiny inline images smaller than this byte count",
    )
    parser.add_argument(
        "--realesrgan",
        default=None,
        help="Optional path to realesrgan-ncnn-vulkan executable",
    )
    parser.add_argument(
        "--model",
        default="realesrgan-x4plus-anime",
        help="Real-ESRGAN model name when --realesrgan is specified",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    in_path = Path(args.input)
    out_path = Path(args.output)

    if not in_path.is_file():
        print(f"error: input file not found: {in_path}", file=sys.stderr)
        return 1

    try:
        import PIL  # noqa: F401
    except ImportError:
        print("error: Pillow is required. Install with: pip install pillow", file=sys.stderr)
        return 1

    html = in_path.read_text(encoding="utf-8")
    total_found = 0
    total_upscaled = 0

    def replace_match(match: re.Match[str]) -> str:
        nonlocal total_found, total_upscaled
        total_found += 1
        b64_in = match.group(1)
        try:
            raw = base64.b64decode(b64_in)
        except Exception:
            return match.group(0)

        if len(raw) < args.min_bytes:
            return match.group(0)

        try:
            if args.realesrgan:
                out_bytes = upscale_with_realesrgan(
                    raw, args.scale, args.quality, args.realesrgan, args.model
                )
            else:
                out_bytes = upscale_with_pillow(raw, args.scale, args.quality)
        except Exception as exc:
            print(f"warn: skipped asset #{total_found}: {exc}", file=sys.stderr)
            return match.group(0)

        total_upscaled += 1
        b64_out = base64.b64encode(out_bytes).decode("ascii")
        return f"data:image/webp;base64,{b64_out}"

    hd_html = DATA_URI_RE.sub(replace_match, html)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(hd_html, encoding="utf-8")

    in_mb = in_path.stat().st_size / (1024 * 1024)
    out_mb = out_path.stat().st_size / (1024 * 1024)
    mode = f"Real-ESRGAN ({args.model})" if args.realesrgan else "Pillow Lanczos"
    print(
        f"Done ({mode}, {args.scale}x): upscaled {total_upscaled}/{total_found} WebP assets "
        f"| {in_mb:.2f} MB -> {out_mb:.2f} MB | wrote {out_path}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
