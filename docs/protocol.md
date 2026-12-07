# Protocol notes

Everything here is either read from the captured fixtures or defined below as a contract
between two pieces of *our* code. Nothing here is a guess about the vendor blob.

## Interposer log

The interposer log is the protocol script: every libusb bulk/control transfer the Walabot
SDK makes, in call order, labelled with the API call that caused it. It is produced by
`tools/libusb-spy` and consumed by the `walabot-replay` crate. This file is the contract
between the two.

One JSON object per line. Fields, in the order the shim emits them:

| field | type | meaning |
| --- | --- | --- |
| `t` | integer | monotonic timestamp, nanoseconds (`CLOCK_MONOTONIC`) |
| `api` | string \| null | the Walabot API call that caused this transfer (`null` when unattributed) |
| `dir` | `"in"` \| `"out"` | transfer direction |
| `ep` | integer | endpoint as passed to libusb (`0x01`…`0x0f` out, `0x81`…`0x8f` in, `0` for control) |
| `len` | integer | requested length |
| `ret` | integer | the wrapped function's own return value |
| `status` | integer | bytes actually transferred (`0` on error) |
| `hex` | string | first 32 bytes of the payload, lowercase hex, possibly empty |

Example:

```json
{"t":1809581731374879,"api":null,"dir":"out","ep":1,"len":64,"ret":0,"status":64,"hex":"1122"}
{"t":1809581731392930,"api":"Walabot_Trigger","dir":"in","ep":129,"len":4096,"ret":0,"status":4096,"hex":"5a5a"}
```

Rust side: `walabot_proto::transfer::{Transfer, Dir, parse_jsonl_line, read_jsonl}`. The
parser understands exactly this shape (string / integer / `null` values) and nothing else —
it is a strict subset of JSON so the contract has no wiggle room.

The log is additive only: the shim appends one line per transfer and flushes each line.
`libusb_claim_interface`, `libusb_release_interface` and `libusb_reset_device` are wrapped
and forwarded transparently but do **not** produce a line — a line is a transfer, not a
lifecycle event.
