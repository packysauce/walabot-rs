# libusb-spy

An `LD_PRELOAD` interposer that records every libusb transfer the Walabot SDK makes, labelled
with the API call that caused it. It is the instrument that produces the interposer log
(`docs/protocol.md`), and nothing links the vendor blob.

## Invocation

```sh
make                     # build libusb-spy.so
WALABOT_SPY_LOG=/tmp/walabot-spy.jsonl \
  LD_PRELOAD=$PWD/libusb-spy.so \
  /path/to/your-walabot-app
```

- `WALABOT_SPY_LOG` sets the output path. Default: `walabot-spy.jsonl` (in the working
  directory). The file is opened in append mode; each line is flushed immediately.
- The shim must come **before** libusb in the load order — that is what `LD_PRELOAD` does and
  what makes `dlsym(RTLD_NEXT, ...)` reach the real symbols.

## What gets logged

One JSON object per transfer. See the "interposer log" section of `docs/protocol.md` for the
field-by-field contract. In short: `t` (monotonic ns), `api` (the Walabot call that caused it,
`null` if none), `dir` (`in`/`out`), `ep` (endpoint, `0` for control), `len`, `ret`, `status`,
`hex` (first 32 bytes).

The shim wraps and forwards `libusb_bulk_transfer`, `libusb_control_transfer`,
`libusb_claim_interface`, `libusb_release_interface` and `libusb_reset_device`. Only the two
transfer calls produce a log line; the other three are forwarded transparently so the device
lifecycle is never perturbed, but they are not transfers.

Attribution work by wrapping the Walabot entry points as `weak` symbols
(`Walabot_SetProfile`, `Walabot_SetArena*`, `Walabot_SetDynamicImageFilter`, `Walabot_Trigger`,
`Walabot_GetRawImageSlice`, `Walabot_GetSignal`, `Walabot_GetAntennaLocation`, `Walabot_Start`,
`Walabot_StartCalibration`, `Walabot_ConnectAny`, `Walabot_Disconnect`). Each sets the label
then forwards to the real symbol. They are `weak` so the shim loads — and still logs, with
`api:null` — even when the SDK is absent.

## The transparency rule

The shim must be invisible to the host process:

- It never changes a return value: every wrapper returns exactly what the real call returned.
- It never changes an argument passed through.
- It never throws, aborts, or exits; a failed log open or a missing symbol is silent and
  non-fatal (`-12` / `LIBUSB_ERROR_NOT_SUPPORTED` is returned only when there is no real libusb
  to forward to at all, which cannot happen under `LD_PRELOAD`).

`usbmon` still runs alongside in the lab as the independent check that nothing bypassed libusb.

## Self-test

```sh
make test
```

Builds `libusb-spy.so` and a `test/` harness (`fake-libusb.c` implements the wrapped symbols;
`test-spy.c` loads the shim, calls through it, and asserts the calls reached the fake and that
one JSONL line per transfer appeared). Exits non-zero on any failed assertion. Run it again
with `make clean && make test` to drop stale artifacts.
