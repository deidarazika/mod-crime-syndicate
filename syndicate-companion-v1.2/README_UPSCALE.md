# Upscaling Companion Assets (`phone_ui_hd.html`)

Crime Syndicate's in-game DLL keeps `src/phone_ui.html` under its **7.5 MB** cap (`phone.rs:2898`).

The **Syndicate Companion** PWA has no DLL size cap, so you can generate a crisp, 2×–4× upscaled `phone_ui_hd.html` strictly for your phone while leaving `src/phone_ui.html` completely untouched.

---

## Quick Start (Pillow / Lanczos 2× Fallback)

```powershell
pip install pillow
python tools\upscale_companion_assets.py `
  --input C:\Users\davic\mod-crime-syndicate\src\phone_ui.html `
  --output C:\Users\davic\mod-crime-syndicate\companion\phone_ui_hd.html `
  --scale 2
```

When `SyndicateCompanion.exe` starts, it automatically prefers `phone_ui_hd.html` over `phone_ui.html` whenever it sits alongside the exe, in the working directory, or in `companion/`.

---

## Optional Real-ESRGAN (Sharper 2×–4× AI Upscale)

If you have `realesrgan-ncnn-vulkan.exe` on your machine, pass `--realesrgan`:

```powershell
python tools\upscale_companion_assets.py `
  --input C:\Users\davic\mod-crime-syndicate\src\phone_ui.html `
  --output C:\Users\davic\mod-crime-syndicate\companion\phone_ui_hd.html `
  --scale 4 `
  --realesrgan C:\tools\realesrgan-ncnn-vulkan.exe `
  --model realesrgan-x4plus-anime
```

Every embedded `data:image/webp;base64,...` asset is decoded, upscaled cleanly (preserving alpha transparency), re-encoded as high-quality WebP, and written back into `phone_ui_hd.html`.

`src/phone_ui.html` is **never modified**.
