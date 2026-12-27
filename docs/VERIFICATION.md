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

### Sensitivity distance

The rounding has a larger effect further away. The unwanted emissions reach
-111 dBm at 2876.4 m with the rounded level of slide 11 and at 2879.6 m with the
interpolated level. `case_study.rs` checks the 2876.4 m within 1 m with the
input of slide 11, and checks the 3.2 m difference separately.

## Test coverage

| Check | Place |
|---|---|
| Case study, tolerance 0.1 dB and 1 m | `crates/physics/tests/case_study.rs` |
| Each column of the three scenarios, of eleven variants of the first, of the mitigations and of the distance curves, against the oracle | `crates/scenarios/tests/reference.rs` |
| Selectivity curve, I/N limit and distance, elevation, against the oracle, on test inputs without source | `crates/scenarios/tests/reference.rs` |
| Selectivity integral against a sum of 200 000 slices, for curves that rise, dip or step | `crates/physics/src/selectivity.rs` |
| Exported tables, byte for byte against `crates/export/tests/golden`: no change of the tool moves a number of the report unnoticed | `crates/export/tests/golden.rs` |
| Distances of the numerical solver against the closed forms of `MODEL.md`, at three powers | `crates/physics/src/protection.rs` |
| Exported tables of the tool, as written on disk, against the tables of the oracle, cell by cell. The three validity tables have no counterpart | `crates/export/tests/oracle.rs` |
| Distance and azimuth between the two sites against the Vincenty formula, within 1 m and 0.05 degrees | `crates/physics/src/geo.rs` |
| Exclusion area of the map against the contours of the line of sites, 40 401 cells | `crates/physics/src/grid.rs` |
| Loss, mask and margins monotonic over sweeps of distance and offset | next to the code |

The oracle writes values rounded to two decimals (four in
`reference.csv`, three in `map.csv`, whose tolerance is given below). The
tests require the tool to match them within 0.01 (0.0001), so both programs
agree beyond the tolerance of the case study. A column without counterpart in
the tool fails the test. Four rows of `reference.csv` are context for the report
and are not compared: the two block edges, the ERP and the thermal noise.

The oracle integrates the exclusion areas of the map over azimuth and distance,
with its own copy of the antenna pattern. The tool adds up square cells of 25 m, or
50 m when the area leaves the map of Metz. The place of the grid moves the second
decimal of an area, so the tool gives one decimal. Both agree within this rounding plus 0.1 %.

Line coverage of `physics` and `scenarios` is 100 %. `cargo mutants`
injects 371 faults that compile. The tests detect 370. The last one replaces `>`
with `>=` in `EmissionMask::level_at`. It cannot change a result: no `f64` power
is exactly 1e-9 dB above the limit of a power class.
