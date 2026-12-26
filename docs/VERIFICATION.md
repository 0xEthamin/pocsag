# Verification

How the numbers produced by the tool are checked.

## Independent oracle

`tools/oracle/case_study.py` recomputes the reference case in plain Python,
with no code shared with the Rust implementation. Run it with:

```sh
python3 -I tools/oracle/case_study.py
```

The Rust test suite asserts the same values (tolerance 0.1 dB and 1 m).

## Reference case: course case study (Y. Ziade, ISEP, EMC course)

DAB+ block 5A at 174.928 MHz, EIRP 69.15 dBm. POCSAG at 173.925 MHz, 20 W,
2.15 dBi. DAB+ tower and POCSAG transmitter 4.2 km apart, receiver on the
segment at distance x from the DAB+ tower. Log-distance path loss with
d0 = 100 m and gamma = 4. Receive antenna 0 dBi, no loss.

| Quantity | Oracle | Case study |
|---|---|---|
| Wavelength at 173.925 MHz | 1.7237 m | |
| 20 log(lambda / (4 pi d0)) | -57.26 dB | |
| POCSAG EIRP | 45.16 dBm | 45.15 dBm (slide 11) |
| DAB+ EIRP in the 25 kHz POCSAG channel | +4.61 dBm | -3.35 dBm (slide 11), see below |
| I(100 m) | -52.65 dBm | about -52.5 dBm (slide 13) |
| C(100 m) | -76.61 dBm | about -76.5 dBm (slide 13) |
| x where C/I = 0 dB | 370.9 m | 370 m (slide 13) |
| x where I = -111 dBm (sensitivity) | 2876 m | about 3 km (slide 13) |

### Discrepancy on slide 11

Slide 11 states `69.15 dBm - 72.5 dB + 7.96 = -3.35 dBm`. The arithmetic
gives +4.61 dBm: the result omits the +7.96 dB bandwidth correction
(10 log(25 kHz / 4 kHz)). The curves of slide 13 match +4.61 dBm, not
-3.35 dBm. The tool reproduces slide 13.

### Rounded mask level

The case study rounds the interpolated mask level at the POCSAG offset to
-72.5 dB. Linear interpolation between the EN 302 077 points gives -72.48 dB,
so the tool computes an in-band EIRP of 4.63 dBm instead of 4.61 dBm. The
0.02 dB difference moves the C/I = 0 dB point by less than 1 m and stays
within the test tolerance.

## Test coverage

To be completed when the implementation exists: golden tests, property
tests, line coverage and mutation testing results.
