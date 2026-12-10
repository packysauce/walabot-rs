# DSP

`crates/dsp` turns per-pair phasors into an image. It reads no device, links no vendor
library, and has no dependencies.

```
RawPhasors --calibration--> CalibratedPhasors
           --range FFT----> power per range bin
           --slow time----> power per velocity bin
           --backproject--> Image { r × theta }
```

Units are SI throughout — metres, hertz, seconds. The vendor's API speaks centimetres and
gigahertz; conversion happens at the boundary, once.

## Range

The board steps frequency (`SamplingMode = FAST_STEP_CW` for `SensorNarrow` in the shipped
device DB), so a scatterer at range *R* returns phasors whose phase advances linearly with
frequency:

```
phi(k) = -4π R f_k / c          f_k = f_start + k·df
```

That is a complex exponential at `f_beat = -2R·df/c` cycles per sample, so an FFT
concentrates it in a single bin:

```
b      = 2 R BW / c
r[b]   = c · b / (2 BW)
```

**Range resolution is `c / 2BW`** — 0.94 m at the Maker's 160 MHz sub-band. This camera is
coarse in range. The vendor's own short-range profile exists to look at a wall from a hand's
width, which is a different regime from the sensor profiles' long arena.

The transform conjugates before the FFT (a delay is a *falling* phase across the sweep) so
the positive bins are physical range, and zero-pads 4× so the peak is located more finely
than the bin spacing. That padding is interpolation, not extra resolution: the 0.94 m
figure is physics.

## Doppler

One coherent value per frame advances by `2π f_d T`, `f_d = 2v/λ`. An FFT over frames gives
a velocity axis; `velocity_of_bin` unwraps the upper half as negative (receding).

Both transforms use a hand-written radix-2 Cooley–Tukey FFT (`fft.rs`), zero-padding to a
power of two. Owning the transform keeps the crate auditable against the vendor's own.

## Beamforming

Coherent back-projection. For a candidate point `p` and pair (tx, rx):

```
path = |p − pos_tx| + |pos_rx − p|
acc += phasor[k] · exp(+j 2π f_k · path / c)
```

A scatterer genuinely at `p` produced the matching `exp(−j …)` and sums coherently; every
other cell sums to noise. No weighting, no interpolation, no GPU — the simplest correct
thing, because a back-projector that cannot put a synthetic target in the right cell is not
worth decorating.

`theta` is radians from +Z toward +X, in the XZ plane: the plane the vendor's slice view
shows. The full arena is (r, theta, phi); phi lands with the 3-D work in M5.

## What is proven, and what is not

`cargo test -p walabot-dsp` proves, against synthetic scatterers:

| claim | test |
| --- | --- |
| one scatterer lands in its cell, > 20 dB above the median | `single_scatterer_lands_in_its_cell` |
| two scatterers at different ranges resolve | `two_scatterers_at_different_ranges_resolve` |
| a moving scatterer lands in the right velocity bin | `moving_scatterer_lands_in_the_right_velocity_bin` |
| identity calibration is a no-op; a known ramp, once corrected, restores the peak | `calibration_corrects_a_known_phase_ramp` |
| non-finite input is an error, never a panic | `non_finite_input_is_an_error_not_a_panic` |

Measured on the demo (`cargo run -p walabot-dsp --example synthetic_image`):

```
                truth  recovered
range           7.495      7.500  m
theta           0.300      0.300  rad
peak SNR over median cell: 41.7 dB
```

**What is not proven:** agreement with the vendor's `GetRawImageSlice`. That needs real
phasors from a recording, which needs the device. The synthetic tests certify the
mathematics, not the vendor's conventions (its raster scaling, its window choice, its sign
conventions). When M0.3's capture lands, `walabot-check` compares the two and the thresholds
are frozen from that first real pair.

The test array is deliberately wide (1 m, 51 elements). That isolates the DSP from optics.
The real Maker18 array is about 7 cm across, so its angular resolution is
`λ/D ≈ 30°` — a property of the board, not a bug here. Real geometry comes from
`Walabot_GetAntennaLocation`, which requires a connection.
