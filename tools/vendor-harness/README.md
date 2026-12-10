# vendor-harness

The abandoned Walabot SDK, running on any machine, with no Walabot attached.

```bash
tools/vendor-harness/run.sh        # build once, then run the probe
tools/vendor-harness/run.sh bash   # shell in the same image
```

Exit code 0 means the vendor library loaded and Initialised. That is the whole claim.

## What works

Measured, on an arm64 Mac through Docker's `linux/arm/v7` emulation:

| call | result |
| --- | --- |
| `Init()` | OK — `1.2.0_b49aa759bf65888ffeb5cb4d08b237999cb0f4dd` |
| `SetSettingsFolder("/var/lib/walabot")` | OK |
| `GetStatus()` | `(1, 0.0)` — `STATUS_INITIALIZED` |
| `ConnectAny()` | `WalabotError: No available devices have been found` |

The `ConnectAny` failure is the useful result: the library walked its USB path and found
no instrument, which means everything above it is genuinely executing rather than
short-circuiting.

## What it is not

**It is not a simulator.** There is a `Vayyar::Recording::RecorderSim` class in the
binary and a `VITData/AntennaSims/` folder convention with `Input_*.mat` files, but
nothing in the public API reaches it. Dropping a `VITData/AntennaSims/Input_1.mat` next
to the settings folder changes no behaviour. Whatever drives `RecorderSim` is internal to
Vayyar's own test harness, and the public entry points (`SetAdvancedParameter` accepts
only `DielectricConstant` and `ConfidenceFactor`) do not expose it. If that path is
reachable it needs the DWARF/register layer, not this shim.

So: **no phasors without hardware.** What this harness buys is the ability to check our
own understanding of the vendor API — argument orders, enum values, error strings, the
settings-folder layout — on any machine, in seconds, against the real library.

## How it works, and why these are the pieces

The deb is `armhf`, so it needs emulation. Three things had to be true:

1. **The right install layout.** The library opens `globals.db` from a settings folder
   and wants the *parent*: `/var/lib/walabot`, not `/var/lib/walabot/DB`. Passing `DB/`
   gives `Internal error: Type 1`, which reads like a corrupt database and is not.
2. **`libusb-1.0.so.0`.** The deb ships `libusb-1.0.so` (the development name); the
   library's `DT_NEEDED` wants `.so.0`. The Debian package provides the runtime name.
3. **Six Raspberry Pi firmware libraries.** `libbrcmGLESv2`, `libbrcmEGL`,
   `libopenmaxil`, `libbcm_host`, `libvcos`, `libvchiq_arm` — this is the Pi build. They
   are display/firmware glue on the imaging path's periphery, so the image ships empty
   stubs with the right SONAMEs and lazy binding ignores the unused symbols.

The deb itself is **not** in this repo. The Dockerfile fetches it from the third-party
repo that still has a copy and refuses to build if the sha256 moves:

```
walabot-maker.deb   9,827,184 bytes
sha256   f372e0c162ad8237678ae060c81933f2685e29fc99167c5804b730d6ab43dec0
source   jonmendenhall/walabotRCCar
```

## Why keep it

The vendor blob is meant to be a one-time oracle (see [../../docs/plan.md](../../docs/plan.md)).
This harness is how the oracle gets consulted without a Raspberry Pi on the desk — and it
is the fallback if the hardware dies before M0.3's capture is recorded.
