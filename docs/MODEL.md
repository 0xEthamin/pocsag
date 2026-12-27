# Physical model

Status: model choices fixed, implemented in `crates/physics`.

Conventions: powers in dBm, gains in dBi, attenuations in dB counted positive
and subtracted, `log` in base 10. The sign `(+)` is a power sum done in linear
units.

## Scope

Compatibility of a DAB+ transmitter (VHF Band III, block 5A) with POCSAG
paging receivers at 173.925 MHz. Parameter values and their sources are in
`ASSUMPTIONS.md`. The checks against the course case study are in
`VERIFICATION.md`.

## Interference mechanisms

| Symbol | Meaning |
|---|---|
| P_c | conducted power of the DAB+ transmitter |
| G_net | DAB+ antenna gain minus feeder loss |
| a | horizontal pattern attenuation towards the receiver |
| L(d) | path loss at distance d |
| P_dab | received DAB+ power, `P_c + G_net - a - L(d)` |
| B_rx | POCSAG channel bandwidth, 25 kHz |
| W | wanted signal level in the ETSI tests, -107 dBm for the two blocking levels used |
| R | required C/I |

### 1. Unwanted emissions

DAB+ power radiated inside the POCSAG channel. No receiver filter can remove
it. With M(df) the mask level in dBm per 4 kHz at the antenna port:

    I_oob = M(df) + 10 log(B_rx / 4 kHz) + G_net - a - L(d)

- Conducted power from 25 W to 1 kW: `M = P_c + m`, m being the relative mask
  in dBc.
- Above 1 kW: M is the absolute limit in dBm and no longer depends on P_c.

The mask is interpolated linearly in dB between its points and read at the
channel centre. Integrating it over the 25 kHz gives 64.51 dB of adjacent
channel leakage ratio (ACLR) instead of 64.52 dB. The tool flags the study when
this gap exceeds 0.1 dB, the tolerance of the case study, or when the channel
leaves the mask: a 200 kHz channel gives 6.8 dB. The mask is a limit: a real
transmitter may radiate less.

### 2. Adjacent channel selectivity

DAB+ in-band power leaking through the receiver filter:

    I_sel = P_dab - S
    I_tot = I_oob (+) I_sel

S is not the ETSI selectivity figure. At the limit of the adjacent channel
test, the unwanted level is `W + ACS`. At the limit of the co-channel test, it
is `W - R`. Both tests use the same wanted level, the same unwanted modulation
and the same 80 % message acceptance, so the filtered signal of the first is
equivalent to the co-channel signal of the second:

    W + ACS - S = W - R      hence      S = ACS + R

Using S = ACS with a required C/I of R would count R twice. When the user
edits R, S follows.

**Selectivity curve.** The ACS can depend on the offset: the input is a list of
points (offset from the channel centre, ACS), and `S(f) = ACS(f) + R` at each
offset. The curve is linear in dB between two points and symmetric around the
channel. The end values hold outside the points. The rejection of the block is
the mean of the leaked power, for a constant power density over the bandwidth B
of the block (**assumption**):

    S = -10 log( (1/B) * integral over the block of 10^(-S(f) / 10) df )

The integral has a closed form on each segment. The default is one point, the
ETSI value at 25 kHz. S is then the same at any offset. The tool flags the study
when the block starts closer to the channel than the first point, or inside the
channel.

### 3. Blocking and desensitization

The receiver is considered blocked when

    P_dab > P_blk

The standards measure P_blk at one wanted level, W. They do not say how the
limit moves for a stronger wanted signal. Two behaviours fit that single
point:

- absolute threshold (overload): P_blk holds for any C. This is the default,
  and it is the cautious choice for a wanted signal stronger than W,
- proportional limit: `P_dab <= C + (P_blk - W)`. For the baseline receiver
  this is `P_dab <= C + 70 dB`. The selectivity condition `C - I_sel >= R` is
  `P_dab <= C + 60 dB`, which is stricter. The proportional limit would
  thus never act for the two receivers of the scenarios. The ratio of ERMES pagers,
  56 dB (`ASSUMPTIONS.md`), would be stricter than the selectivity condition. In
  the reference case the C/I would still fail first, but at 4 kW blocking would.
  At 1 kW it gives 3736 m for a wanted signal at -107 dBm, still less
  than the 3977 m of the C/I.

The tool flags the study when the offset between the two centre frequencies is
outside the range of the blocking test (`ASSUMPTIONS.md`).

### Which mechanism limits

With `ACIR = P_dab - I_tot`, the C/I criterion fails when
`P_dab > C + ACIR - R`. Blocking trips first only if

    C > P_blk - ACIR + R

This is -91.9 dBm in the reference case. Below that wanted level, the C/I
limits, mostly through unwanted emissions (3.5 dB above the selectivity part).
In the reference geometry the wanted signal stays above -88.6 dBm within 3977 m
of the DAB+ tower, so blocking limits there if the threshold is absolute.

## Propagation models

Log-distance model, used for all results:

    L(d) = 20 log(4 pi d0 / lambda) + 10 gamma log(d / d0)

Valid for d >= d0 (100 m). Below d0 the tool flags the result. It also flags
points where the wanted signal is below the receiver sensitivity: the pager
fails there without any DAB+ signal. The model has no
terrain, no fading and no antenna height. Both transmitters use the same d0
and gamma.

**Antenna heights.** The tool accepts the heights of the three antennas above
flat ground. They are optional and empty by default. For each link the tool then
shows the elevation angle, the length of the line between the antennas, and the
loss that this length would add to the ground distance:

    elevation = atan((h_tx - h_rx) / d)
    added loss = 10 gamma log(sqrt(d^2 + (h_tx - h_rx)^2) / d)

The tool **does not apply** this loss. Heights change no level, no distance and
no map. The course model has no height term. With the length in place of the
ground distance, raising the DAB+ antenna above the receiver would always reduce
the received DAB+ power. The course gives no reason to expect this of a real
mast. The elevation helps the user to read a vertical pattern
and to enter the vertical attenuation, one value for all distances. The angle
depends on the distance, so this value holds near one distance only.

Free space is the case gamma = 2. It is given for comparison. It lowers the
loss of both links, so it is optimistic for POCSAG coverage and pessimistic
for blocking.

## Protection criteria

1. `C / I_tot >= R`, for two wanted levels:
   - case A: C computed from the POCSAG transmitter at the receiver position,
   - case B: C = W, a pager at the edge of its coverage. The criterion becomes
     a maximum interference level, `I_tot <= W - R = -115 dBm`. This case does
     not occur in the reference geometry. It describes another site, or a
     wanted signal with additional loss.
2. `P_dab <= P_blk`.

**I/N option.** The user can replace criterion 1 with a limit relative to the
thermal noise of the receiver:

    N = -174 dBm/Hz + 10 log(B_rx) + NF
    I_tot - N <= (I/N)max

It does not depend on C, so cases A and B give the same contour. No source gives
NF or (I/N)max for a paging receiver. The tool has no default for them, and the
criterion stays unavailable until the user enters both. S keeps the required C/I
of the receiver, because the co-channel test defines it.

## Protection distance and exclusion area

**C/I, case A.** Let D be the distance between the two transmitters and E_i,
E_c the EIRP of the total interference and of POCSAG. Without antenna pattern
the contour is a circle that is not centred on the DAB+ tower:

    r = 10^((R + E_i - E_c) / (10 gamma))      (r < 1)
    towards the POCSAG transmitter:  D r / (1 + r)
    on the opposite side:            D r / (1 - r)

The protection distance is the larger one. The case study only considers the
segment between the two sites, which gives the smaller one.

**C/I, case B, and blocking.** The contour is a circle centred on the tower:

    d = d0 10^((E - L(d0) - P_max) / (10 gamma))

with E the EIRP concerned and P_max the maximum level (-115 dBm or P_blk). The
same circle applies to the I/N option, with `P_max = N + (I/N)max`.

**Exclusion area.** Set of points where at least one criterion fails, with the
criterion that fails at each point. On the map the pattern attenuation applies
to the DAB+ link, interpolated linearly in dB between two azimuths. Where both
criteria fail, the lowest margin names the limiting mechanism.

**Map coordinates.** The map is a plane tangent to the WGS 84 ellipsoid at the
DAB+ tower. With phi its latitude, M and N the radii of curvature along the
meridian and across it:

    east = N cos(phi) (lon - lon0)      north = M (lat - lat0)

The scales of the tower apply everywhere. The east coordinate is 0.2 % too long
10 km to the north of Metz.
