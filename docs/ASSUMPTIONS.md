# Assumptions and sources

Every number the tool uses by default, with its source or its justification.
A value with no standard behind it is marked **Assumption**.

Status: model choices fixed. Real pager figures were not found in the
sources, so the receiver limits below come from standards for neighbouring
equipment types. Each reserve is stated next to the value.

## Sources

| Key | Document |
|---|---|
| CS | Y. Ziade, "RF compatibility between 2 radiocommunication systems operating on adjacent bands. Case study: POCSAG systems - DAB+", EMC course, ISEP |
| CI | Y. Ziade, "Radio Frequency Compatibility, Introduction", EMC course, ISEP |
| EN302077 | ETSI EN 302 077 V2.3.1 (2022-09), Transmitting equipment for the DAB service |
| EN300224 | ETSI EN 300 224-1 V1.3.1 (2001-01), On-site paging service, Part 1 |
| EN300113 | ETSI EN 300 113 V2.2.1 (2016-12), Land mobile service, constant or non-constant envelope modulation |

## DAB+ transmitter

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| Centre frequency, block 5A | 174.928 | MHz | CS slide 4 |
| Occupied bandwidth | 1.536 | MHz | CS slide 4 |
| EIRP, reference case | 69.15 | dBm | CS slide 7 |
| Conducted power, reference case | 60 (1 kW) | dBm | **Assumption**: top of the medium power class, the highest power for which the relative mask of CS slide 9 applies |
| Net antenna gain (feeder loss included) | 9.15 | dBi | **Assumption**: 69.15 dBm minus 60 dBm |
| Out-of-band mask, case 1 critical: offsets 0.77 / 0.97 / 1.75 / 3.0 MHz | -26 / -71 / -106 / -106 | dBc in 4 kHz | EN302077 clause 4.2.5.2, table 2 (medium power column) |
| Out-of-band mask, case 1, above 1 kW, same offsets | 34 / -11 / -46 / -46 | dBm in 4 kHz | EN302077 clause 4.2.5.2, table 2 (high power column) |
| Antenna height | none | m | not in the sources. Optional input, for information only (`MODEL.md`) |
| Vertical pattern attenuation | 0 | dB | **Assumption**: CS slide 7 gives a figure only and no antenna height, so no elevation angle can be computed |
| Horizontal pattern attenuation, distance curves | 0 | dB | **Assumption**: CS slides 11 to 13 use the full EIRP |
| Horizontal pattern attenuation, map | table below | dB | CS slide 7 |

The relative (dBc) mask applies to medium power transmitters (25 W to
1 kW per OFDM block). Low and high power transmitters use absolute limits
in dBm at the antenna port (EN302077 clause 4.2.5.2). The two columns of
table 2 agree at 1 kW.

Horizontal pattern (CS slide 7), attenuation in dB, stored positive:

| Azimuth (deg) | +0 | +10 | +20 | +30 | +40 | +50 | +60 | +70 | +80 |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 0.6 | 0.2 | 0.0 | 0.1 | 0.4 | 0.8 | 1.2 | 1.6 | 1.8 |
| 90 | 1.9 | 1.8 | 1.5 | 1.2 | 0.8 | 0.4 | 0.2 | 0.1 | 0.2 |
| 180 | 0.6 | 1.4 | 2.6 | 4.0 | 5.6 | 7.0 | 8.1 | 8.6 | 8.7 |
| 270 | 8.7 | 8.7 | 8.5 | 7.9 | 6.9 | 5.4 | 3.9 | 2.5 | 1.4 |

**Assumptions** on this table: azimuth 0 is true north (the slide draws the
azimuths clockwise and does not name the north). Between two azimuths, the
attenuation is interpolated linearly in dB.

## POCSAG system

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| Frequency | 173.925 | MHz | CS slide 6 |
| Channel bandwidth | 25 | kHz | CS slide 6 |
| Transmitter power | 20 | W | CS slide 6 |
| Transmit antenna gain | 2.15 | dBi | CS slide 6 |
| Receiver sensitivity | -111 | dBm | CS slide 6 |
| Receive antenna gain, losses | 0 | dBi | **Assumption**: implicit in CS slides 11 to 13 |
| Adjacent channel selectivity, ACS | 70 | dB | EN300224 clause 8.2.6.3, table 9: 25 kHz spacing, normal conditions, wanted signal at -107 dBm |
| Selectivity curve | one point: 70 dB at 25 kHz | | the ACS above. The standards give no other offset below 1 MHz |
| Equivalent filter rejection S | 78 | dB | ACS plus the required C/I (derivation in `MODEL.md`). **Assumption**: flat from 25 kHz to the far edge of the DAB+ block. Kept for the second receiver |
| Blocking level, baseline receiver | -37 | dBm | EN300224 clause 8.2.12.3: 70 dB above a wanted signal at -107 dBm, unmodulated carrier at +/-1 MHz within 10 % (clause 8.2.12.2) |
| Blocking level, second receiver | -23 | dBm | EN300113 clause 8.9.3: unmodulated carrier from 1 MHz to 10 MHz (clause 8.9.2), wanted signal at -107 dBm |

Reserves on the receiver figures:

- EN300224 clause 8.2 covers on-site paging base station receivers. Pocket
  pagers (clause 8.1) only have a spurious emission limit. Applying clause 8.2
  to a fire service pager is an **Assumption**.
- EN300113 covers land mobile equipment, not pagers. Its adjacent channel
  limit is an unwanted level of -37 dBm (clause 8.6.3, table 12) with the
  wanted signal at -107 dBm (clause 8.3), so 70 dB: the same as EN300224. The
  second receiver differs by its blocking level only.
- S stays at 78 dB for the second receiver. If its blocking (84 dB above the
  wanted signal) came from filter leakage alone, and if this rejection held
  over the whole block, S would be 92 dB and the C/I contour would move from
  565 / 773 m to 560 / 763 m.
- The limits are minimum requirements, not measurements.
- The blocking tests use an unmodulated carrier. Comparing it with the mean
  power of the 1.536 MHz DAB+ block is an **Assumption**. EN302077 clause
  4.2.3.2 allows peaks 13 dB above the mean power.

## Propagation and geometry

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| Model | log-distance | | CS slide 12 |
| Reference distance d0 | 100 | m | CS slide 12 |
| Path loss exponent gamma | 4 | | CS slide 12 |
| DAB+ to POCSAG transmitter distance | 4.2 | km | CS slide 12 |
| Exponent range for the sensitivity study | 3.7 to 6.5 | | CI slide 22, urban macrocells |
| Frequency used for the path loss | 173.925 | MHz | CS slide 11, for both transmitters |

## Map

CS slide 10 marks the two sites on an aerial view and gives no coordinates.
Nine landmarks (bridges, stadium, large buildings) align this view with the IGN
aerial image. They agree within 25 m.

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| DAB+ transmitter | 49.1214, 6.1293 | deg | **Assumption**: OpenStreetMap way 136755667, "Tour Hertzienne", operator TDF, 70 m from marker B of CS slide 10 |
| POCSAG transmitter | 49.1133, 6.1862 | deg | **Assumption**: marker A of CS slide 10, read on the aligned view |

These positions are 4.25 km apart on the WGS 84 ellipsoid (semi-major axis
6 378 137 m, inverse flattening 298.257223563, EPSG:4326). The distance curves
and the protection distances use the 4.2 km of CS slide 12. The map uses the
positions.

## Protection criterion

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| Required C/I | 8 | dB | EN300224 clause 8.2.4.3 (co-channel rejection between -8 dB and 0 dB), least favourable end. Same bound in EN300113 table 11, up to 9.6 kbit/s |
| Interference counted in I | unwanted emissions plus selectivity | | EN300224 clauses 8.2.4 and 8.2.6. **Assumption**: DAB+ noise-like power acts as the modulated test signal |
| Wanted level, case A | C at the receiver position | dBm | CS slide 12 geometry |
| Wanted level, case B | -107 | dBm | EN300224 clauses 8.2.4.2, 8.2.6.2 and 8.2.12.2 (+6 dBuV emf), EN300113 clause 8.3 |
| Blocking criterion | received DAB+ power at or below the blocking level | | **Assumption**: absolute threshold for any wanted level. The standards test one wanted level only |

I/N and C/(I+N) need a receiver noise figure and a required C/N. Neither was
found in the sources. The tool offers I/N without default: the user enters the
noise figure and the highest I/N. The -10 dB of the course (WiFi and radar case
study, slide 8) protects a radar, not a pager. The tool does not offer C/(I+N).

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| Thermal noise density | -174 | dBm/Hz | **Assumption**: usual rounding of k T at 290 K (-173.98 dBm/Hz) |
| Power density of the DAB+ block | constant | | **Assumption**: OFDM signal. It weighs the selectivity curve over the block and has no effect on a flat one |

## Scenarios

| Scenario | Conducted power | EIRP (dBm) | Blocking level (dBm) |
|---|---|---|---|
| 1. Reference | 1 kW | 69.15 | -37 |
| 2. Power | 250 W / 1 kW / 4 kW | 63.13 / 69.15 / 75.17 | -37 |
| 3. Receiver | 1 kW | 69.15 | -37 / -23 |

The power levels are an **Assumption**: 6 dB steps around the reference with
the same antenna, one of them in the high power class.

## Mitigations

Each mitigation changes the reference case. The combinations use the same
values.

| Parameter | Value | Unit | Source or justification |
|---|---|---|---|
| Out-of-band mask, case 3: offsets 0.77 / 0.97 / 2.2 / 3.0 MHz | -26 / -71 / -126 / -126 | dBc in 4 kHz | EN302077 clause 4.2.5.2, table 4 (medium power column) |
| Out-of-band mask, case 4, same offsets | -26 / -78 / -126 / -126 | dBc in 4 kHz | EN302077 clause 4.2.5.2, table 5 (medium power column). **Assumption**: a filter brings the transmitter to this mask |
| Same, above 1 kW (preset of the page) | 34 / -18 / -66 / -66 | dBm in 4 kHz | EN302077 clause 4.2.5.2, table 5 (high power column) |
| Blocking level, better receiver | -23 | dBm | the second receiver of scenario 3 |
| DAB+ to POCSAG transmitter distance, densified network | 2.1 | km | **Assumption**: half the 4.2 km of the case study. The pager receives the closer site |
| Conducted power, reduced | 250 | W | the lowest power of scenario 2 |
| Centre frequency, block 5B | 176.640 | MHz | CS slide 4 |

With block 5B, the offset is 2.715 MHz, outside the blocking test range of
EN300224. The tool flags this study. The paired paging frequency, 169.325 MHz
(CS slide 6), is 5.603 MHz from the centre of block 5A, beyond the 3 MHz of the
mask. The tool rejects this offset, so no result exists for it.
