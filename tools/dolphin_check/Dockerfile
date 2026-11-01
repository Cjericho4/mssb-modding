# Headless Dolphin for tools/dolphin_check: Xvfb, Mesa (llvmpipe OpenGL), xdotool for input,
# numpy/Pillow for comparing frame dumps.
FROM debian:trixie
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      dolphin-emu xvfb xauth xdotool libgl1-mesa-dri python3-numpy python3-pil \
    && rm -rf /var/lib/apt/lists/*
