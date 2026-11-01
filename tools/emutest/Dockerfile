# Headless Dolphin for tools/emutest: Qt dolphin-emu (the only binary that plays .dtm movies) in
# Xvfb, OpenGL on Mesa llvmpipe, numpy/Pillow for frame and pixel checks. The base image and the
# Dolphin package are pinned: goldens are only valid for this exact emulator build. Every other
# package version (Mesa/llvmpipe included) is listed in /etc/emutest-packages.txt; each session
# records that list's hash and the image ID is part of the golden key.
FROM debian:trixie@sha256:2dc419c6d7fe3dad0a2f9fd469c34cc90b0f9ba642d8fde837fe3d7d34a0e7f1
ARG DOLPHIN_VERSION=2503+dfsg-1+deb13u1
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      dolphin-emu=${DOLPHIN_VERSION} xvfb xauth libgl1-mesa-dri python3 python3-numpy python3-pil \
    && rm -rf /var/lib/apt/lists/* \
    && test "$(dpkg-query -W -f='${Version}' dolphin-emu)" = "${DOLPHIN_VERSION}" \
    && dpkg-query -W -f='${Package} ${Version}\n' > /etc/emutest-packages.txt
LABEL org.mssb.dolphin-version=${DOLPHIN_VERSION}
