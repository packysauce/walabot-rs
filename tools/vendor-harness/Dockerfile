# The vendor SDK under emulation — no hardware, no Raspberry Pi.
#
# The deb is built for armhf and links six Raspberry Pi Broadcom firmware libs
# (`libbrcmGLESv2`, `libbrcmEGL`, `libopenmaxil`, `libbcm_host`, `libvcos`,
# `libvchiq_arm`). Those are display/firmware glue; the imaging path never calls
# them, so they are stubbed with empty objects carrying the right SONAMEs. Lazy
# binding means an unresolved-and-never-called symbol is harmless, and everything
# below is proven to work — see README.md for exactly how far.
# Build with `docker build --platform linux/arm/v7` — run.sh does this. The
# platform comes from the build flag, not a pinned FROM, so the same file works
# on an arm64 Mac and an x86_64 Linux box.
FROM debian:bookworm-slim

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      python3 gcc libc6-dev libusb-1.0-0 libstdc++6 ca-certificates curl xz-utils \
 && rm -rf /var/lib/apt/lists/*

# The SDK .deb, pinned by sha256. It is not redistributable, so it is fetched
# from the third-party repo that still has a copy and refused if it changes.
ARG DEB_URL=https://raw.githubusercontent.com/jonmendenhall/walabotRCCar/HEAD/walabot-maker.deb
ARG DEB_SHA256=f372e0c162ad8237678ae060c81933f2685e29fc99167c5804b730d6ab43dec0
RUN mkdir -p /sdk \
 && curl -fsSL -o /sdk/walabot-maker.deb "$DEB_URL" \
 && echo "$DEB_SHA256  /sdk/walabot-maker.deb" | sha256sum -c - \
 && cd /sdk && ar x walabot-maker.deb && tar -xf data.tar.xz \
 && rm -f walabot-maker.deb data.tar.xz control.tar.gz debian-binary

# Install layout the library expects: /usr/lib/libWalabotAPI.so and
# /var/lib/walabot/{DB/*.db}. SetSettingsFolder wants the parent, not DB/.
RUN cp /sdk/usr/lib/libWalabotAPI.so /sdk/usr/lib/libQt5Core.so.5 /usr/lib/ \
 && mkdir -p /var/lib && cp -r /sdk/var/lib/walabot /var/lib/walabot \
 && chmod -R u+w /var/lib/walabot

# Stub the Pi firmware libs the .so declares but never calls.
RUN mkdir -p /stubs \
 && printf 'int walabot_stub(void){return 0;}\n' > /tmp/stub.c \
 && for n in brcmGLESv2 brcmEGL openmaxil bcm_host vcos vchiq_arm; do \
      gcc -shared -fPIC -o "/stubs/lib$n.so" /tmp/stub.c; \
    done \
 && rm -f /tmp/stub.c

ENV LD_LIBRARY_PATH=/stubs

COPY probe.py /probe.py

# `docker run --rm walabot-vendor` prints the report.
# `docker run --rm -it --entrypoint bash walabot-vendor` to poke around.
ENTRYPOINT ["python3", "/probe.py"]
