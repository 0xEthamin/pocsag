"""Independent oracle: course case study (slides 11-13), then three scenarios
and mitigations.

Usage: python3 -I case_study.py [OUTPUT_DIR]

Prints the results. With OUTPUT_DIR (an existing directory outside this
repository), also writes them there as CSV files. Values and sources:
docs/ASSUMPTIONS.md.
"""
import csv
import math
import pathlib
import sys

C0 = 299_792_458.0
F_POCSAG = 173.925e6
D0 = 100.0
GAMMA = 4.0
D_TX_TX = 4200.0

lam = C0 / F_POCSAG
ref = 20 * math.log10(lam / (4 * math.pi * D0))
eirp_pocsag = 10 * math.log10(20e3) + 2.15
eirp_dab_in_band = 69.15 - 72.5 + 10 * math.log10(25 / 4)


def rx(eirp, d):
    return eirp + ref + 10 * GAMMA * math.log10(D0 / d)


def bisect(f, lo, hi, tol=1e-6):
    flo = f(lo)
    while hi - lo > tol:
        mid = 0.5 * (lo + hi)
        if (f(mid) > 0) == (flo > 0):
            lo, flo = mid, f(mid)
        else:
            hi = mid
    return 0.5 * (lo + hi)


print(f"lambda              {lam:.4f} m")
print(f"20log(l/4pi d0)     {ref:.2f} dB")
print(f"EIRP POCSAG         {eirp_pocsag:.2f} dBm")
print(f"EIRP DAB in 25 kHz  {eirp_dab_in_band:.2f} dBm")
print(f"I(100 m)            {rx(eirp_dab_in_band, 100):.2f} dBm")
print(f"C(100 m)            {rx(eirp_pocsag, D_TX_TX - 100):.2f} dBm")
x0 = bisect(lambda x: rx(eirp_pocsag, D_TX_TX - x) - rx(eirp_dab_in_band, x), 100, 4100)
print(f"C/I = 0 dB at x     {x0:.1f} m")
xs = bisect(lambda x: rx(eirp_dab_in_band, x) + 111, 100, 20000)
print(f"I = -111 dBm at x   {xs:.0f} m")
print(f"P_dab total @ 1 km  {rx(69.15, 1000):.2f} dBm")

# --- Values sourced from the ETSI standards (see docs/ASSUMPTIONS.md) ---
print("--- standards ---")
x8 = bisect(lambda x: rx(eirp_pocsag, D_TX_TX - x) - rx(eirp_dab_in_band, x) - 8, 100, 4100)
print(f"C/I = 8 dB at x     {x8:.0f} m  (EN 300 224 8.3.3, EN 300 113 table 11)")
# EN 300 224 9.12: blocking 70 dB above a wanted signal of +6 dBuV emf.
# 6 dBuV emf = 0 dBuV across 50 ohm = -107 dBm.
p_blk_224 = -107 + 70
x_blk_224 = bisect(lambda x: rx(69.15, x) - p_blk_224, 10, 20000)
print(f"blocking 224        {p_blk_224} dBm -> radius {x_blk_224:.0f} m")
p_blk_113 = -23
x_blk_113 = bisect(lambda x: rx(69.15, x) - p_blk_113, 10, 20000)
print(f"blocking 113        {p_blk_113} dBm -> radius {x_blk_113:.0f} m")


def interp(f, pts):
    for (f0, a0), (f1, a1) in zip(pts, pts[1:]):
        if f0 <= f <= f1:
            return a0 + (a1 - a0) * (f - f0) / (f1 - f0)
    raise ValueError(f)


df = 174.928 - 173.925
for name, pts in [("case1", [(0.77, -26), (0.97, -71), (1.75, -106), (3.0, -106)]),
                  ("case3", [(0.77, -26), (0.97, -71), (2.2, -126), (3.0, -126)]),
                  ("case4", [(0.77, -26), (0.97, -78), (2.2, -126), (3.0, -126)])]:
    print(f"mask {name} at {df:.3f} MHz  {interp(df, pts):.2f} dBc/4kHz")

# ===========================================================================
# Three scenarios: reference, DAB+ power, receiver profile.
# Values and sources: docs/ASSUMPTIONS.md.
# ===========================================================================
REPO = pathlib.Path(__file__).resolve().parents[2]


def output_dir(args):
    """Output directory from the command line, or None to print only."""
    if not args:
        return None
    if len(args) > 1:
        sys.exit("usage: case_study.py [OUTPUT_DIR]")
    out = pathlib.Path(args[0]).resolve()
    if out == REPO or REPO in out.parents:
        sys.exit(f"refused: {out} is inside the repository")
    if not out.is_dir():
        sys.exit(f"not a directory: {out}")
    return out


OUT = output_dir(sys.argv[1:])

# Sourced values
MASK_CASE1_DBC = [(0.77, -26), (0.97, -71), (1.75, -106), (3.0, -106)]   # EN 302 077 table 2, medium
MASK_CASE1_HIGH = [(0.77, 34), (0.97, -11), (1.75, -46), (3.0, -46)]     # idem, high power, dBm
MASK_CASE3_DBC = [(0.77, -26), (0.97, -71), (2.2, -126), (3.0, -126)]    # table 4, medium
MASK_CASE4_DBC = [(0.77, -26), (0.97, -78), (2.2, -126), (3.0, -126)]    # table 5, medium
PR = 8.0            # EN 300 224 8.3.3, pagers, worst allowed co-channel ratio
ACS = 60.0          # EN 300 224 8.2.3, wide area pagers, 25 kHz, normal conditions
ACS_EXTREME = 55.0  # idem, extreme conditions
ACS_BASE = 70.0     # EN 300 224 table 10, base stations. EN 300 113 table 12: same ratio
W_TEST = -107.0     # wanted level of the base station and land mobile tests
BLK_224 = W_TEST + 70.0   # EN 300 224 9.12.3, base stations
BLK_113 = -23.0           # EN 300 113 8.9.3
# TBR 7 7.1 j), ERMES pagers: 84 dBuV/m, received by an antenna of 0 dBi, rounded.
# The wanted signal of this test is 28 dBuV/m (-94 dBm), not -107 dBm.
BLK_TBR7 = -38.0
SENS = -111.0       # case study slide 6
BW_TERM = 10 * math.log10(25 / 4)

# P (dBm) = E (dBuV/m) - 20 log f (MHz) - 77.2, for 0 dBi
FIELD_TBR7 = 84.0 - 20 * math.log10(F_POCSAG / 1e6) - 77.2
assert abs(FIELD_TBR7 - BLK_TBR7) < 0.05

# Assumptions
G_NET = 9.15        # dBi, antenna gain minus feeder loss
S_REF = ACS + PR    # selectivity, flat over the DAB+ block


def db_sum(*levels):
    return 10 * math.log10(sum(10 ** (v / 10) for v in levels))


def loss(d, gamma=GAMMA):
    return -ref + 10 * gamma * math.log10(d / D0)


def oob_eirp(p_cond, relative=MASK_CASE1_DBC, offset=df):
    """Unwanted EIRP in 25 kHz. Relative mask up to 1 kW, absolute above."""
    if not 10 * math.log10(25e3) < p_cond <= 10 * math.log10(4e6) + 1e-9:
        raise ValueError("conducted power outside the studied classes")
    if p_cond <= 60.0:
        level = p_cond + interp(offset, relative)
    elif relative is MASK_CASE1_DBC:
        level = interp(offset, MASK_CASE1_HIGH)
    else:
        raise ValueError("high power column only coded for case 1")
    return level + BW_TERM + G_NET


def ci_radii(eirp_i, ratio, gamma=GAMMA, sites=D_TX_TX):
    """Near side (towards the POCSAG site) and far side radii of C/I = ratio.

    The contour is a circle (Apollonius). Closed form checked by bisection.
    """
    r = 10 ** ((ratio + eirp_i - eirp_pocsag) / (10 * gamma))
    assert r < 1
    near, far = sites * r / (1 + r), sites * r / (1 - r)

    def margin(x, d_c):
        return (eirp_pocsag - loss(d_c, gamma)) - (eirp_i - loss(x, gamma)) - ratio
    assert abs(bisect(lambda x: margin(x, sites - x), 1, sites - 1) - near) < 0.01
    assert abs(bisect(lambda x: margin(x, sites + x), 1, 1e6) - far) < 0.01
    return near, far


def level_radius(eirp, level, gamma=GAMMA):
    """Distance where a received level is reached."""
    return D0 * 10 ** ((eirp + ref - level) / (10 * gamma))


def run(name, p_cond, blk, s=S_REF, gamma=GAMMA, relative=MASK_CASE1_DBC, a=0.0, ratio=PR,
        offset=df, sites=D_TX_TX):
    eirp = p_cond + G_NET - a
    oob = oob_eirp(p_cond, relative, offset) - a
    sel = eirp - s
    tot = db_sum(oob, sel)
    near, far = ci_radii(tot, ratio, gamma, sites)
    oob_near, oob_far = ci_radii(oob, ratio, gamma, sites)
    r_blk = level_radius(eirp, blk, gamma)
    edge = level_radius(tot, W_TEST - ratio, gamma)

    def wanted(d_c):
        return eirp_pocsag - loss(d_c, gamma)
    in_band = "unwanted emissions" if oob > sel else "selectivity"
    c_far = wanted(sites + max(far, r_blk))
    return {
        "case": name, "p_cond_dbm": p_cond, "eirp_dbm": eirp, "blk_dbm": blk,
        "s_db": s, "gamma": gamma, "ratio_db": ratio,
        "oob_eirp_dbm": oob, "sel_eirp_dbm": sel, "tot_eirp_dbm": tot,
        "oob_minus_sel_db": oob - sel, "acir_db": eirp - tot,
        "i_oob_1km_dbm": oob - loss(1000, gamma), "i_sel_1km_dbm": sel - loss(1000, gamma),
        "p_dab_1km_dbm": eirp - loss(1000, gamma),
        "oob_near_m": oob_near, "oob_far_m": oob_far,
        "ci_near_m": near, "ci_far_m": far, "blk_m": r_blk,
        # same criterion with the wanted signal at the test level, -107 dBm
        "edge_ci_m": edge,
        # wanted level above which the absolute blocking threshold trips first
        "c_cross_dbm": blk - (eirp - tot) + ratio,
        "limit_near": "blocking" if r_blk > near else in_band,
        "limit_far": "blocking" if r_blk > far else in_band,
        "limit_edge_c": "blocking" if r_blk > edge else in_band,
        # wanted level in the reference geometry, without interference
        "c_near_dbm": wanted(sites - near), "c_far_dbm": wanted(sites + far),
        "c_at_tower_dbm": wanted(sites),
        "c_min_within_edge_dbm": wanted(sites + edge),
        "coverage": "yes" if c_far >= SENS else "wanted signal below sensitivity",
    }


def dump(fname, rows, digits=2):
    if OUT is None:
        return
    with open(OUT / fname, "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0]))
        w.writeheader()
        for row in rows:
            w.writerow({k: f"{v:.{digits}f}" if isinstance(v, float) else v for k, v in row.items()})


P250, P1K, P4K = (10 * math.log10(w * 1e3) for w in (250, 1000, 4000))
scenarios = [
    run("S1 reference", P1K, BLK_224),
    run("S2 250 W", P250, BLK_224),
    run("S2 1 kW", P1K, BLK_224),
    run("S2 4 kW", P4K, BLK_224),
    run("S3 EN 300 224", P1K, BLK_224),
    run("S3 EN 300 113 blocking", P1K, BLK_113),
]
sensitivity = [
    run("reference", P1K, BLK_224),
    run("S = 78 dB (base station selectivity)", P1K, BLK_224, s=ACS_BASE + PR),
    run("S = 63 dB (extreme conditions)", P1K, BLK_224, s=ACS_EXTREME + PR),
    run("EN 300 113 blocking, S = 78 dB", P1K, BLK_113, s=ACS_BASE + PR),
    run("EN 300 113 blocking, S = 92 dB", P1K, BLK_113, s=BLK_113 - W_TEST + PR),
    run("gamma 3.7", P1K, BLK_224, gamma=3.7),
    run("gamma 6.5", P1K, BLK_224, gamma=6.5),
    run("mask case 4", P1K, BLK_224, relative=MASK_CASE4_DBC),
    run("pattern -1.8 dB (azimuth 100)", P1K, BLK_224, a=1.8),
    run("TBR 7 blocking (ERMES pager)", P1K, BLK_TBR7),
    run("blocking derated 13 dB (OFDM peaks)", P1K, BLK_224 - 13.0),
    run("required C/I 0 dB", P1K, BLK_224, s=ACS, ratio=0.0),
]
# Mitigations, each applied to the reference case. Block 5B: case study slide 4.
mitigations = [
    run("reference", P1K, BLK_224),
    run("mask case 3", P1K, BLK_224, relative=MASK_CASE3_DBC),
    run("mask case 4", P1K, BLK_224, relative=MASK_CASE4_DBC),
    run("EN 300 113 blocking", P1K, BLK_113),
    run("POCSAG site at 2.1 km", P1K, BLK_224, sites=2100.0),
    run("DAB+ at 250 W", P250, BLK_224),
    run("DAB+ block 5B", P1K, BLK_224, offset=176.640 - 173.925),
    run("EN 300 113 blocking, mask case 4", P1K, BLK_113, relative=MASK_CASE4_DBC),
    run("EN 300 113 blocking, 250 W", P250, BLK_113),
]

# Inputs of the tool that the report does not use. The values below are TEST
# INPUTS, not receiver data: they have no source.
CURVE = [(0.025, 70.0), (0.5, 80.0), (1.2, 95.0)]    # offset in MHz, ACS in dB
NOISE_FIGURE, I_OVER_N = 9.0, -6.0


def acs_over_block(points, slices=200_000):
    """Mean ACS over the DAB+ block, in linear power, by brute force."""
    total = 0.0
    for i in range(slices):
        f = df - 0.768 + 1.536 * (i + 0.5) / slices
        value = points[0][1] if f < points[0][0] else (
            points[-1][1] if f > points[-1][0] else interp(f, points))
        total += 10 ** (-value / 10)
    return -10 * math.log10(total / slices)


def option_rows():
    """Selectivity curve, I/N criterion, elevation of an antenna."""
    s = acs_over_block(CURVE) + PR
    curved = run("curve", P1K, BLK_224, s=s)
    limit = -174 + 10 * math.log10(25e3) + NOISE_FIGURE + I_OVER_N
    tot = scenarios[0]["tot_eirp_dbm"]
    slant = math.sqrt(565.0 ** 2 + (120.0 - 1.5) ** 2)
    return [{"quantity": q, "value": v} for q, v in [
        ("curve S", s), ("curve C/I near", curved["ci_near_m"]), ("curve C/I far", curved["ci_far_m"]),
        ("noise I limit", limit), ("noise distance", level_radius(tot, limit)),
        ("elevation at 565 m", math.degrees(math.asin((120.0 - 1.5) / slant))),
        ("slant loss at 565 m", 40 * math.log10(slant / 565.0))]]


# Case study lock (slides 11 and 13): 0.1 dB and 1 m
for got, want, tol in [(ref, -57.26, 0.1), (eirp_dab_in_band, 4.61, 0.1),
                       (rx(eirp_dab_in_band, 100), -52.6, 0.1),
                       (rx(eirp_pocsag, 4100), -76.6, 0.1), (x0, 371, 1), (xs, 2876.4, 1)]:
    assert abs(got - want) <= tol, (got, want)
assert abs(oob_eirp(P1K) - 4.61) < 0.1
assert abs(ci_radii(oob_eirp(P1K), 0)[0] - 371) < 1
# Both mask columns agree at the 1 kW class boundary
assert abs(60 + interp(df, MASK_CASE1_DBC) - interp(df, MASK_CASE1_HIGH)) < 1e-9
# Mask integrated over the 25 kHz channel against the centre value
n = 10000
steps = [df - 0.0125 + 0.025 * (i + 0.5) / n for i in range(n)]
integ = 10 * math.log10(sum(10 ** (interp(f, MASK_CASE1_DBC) / 10) for f in steps) / n) + BW_TERM
centre = interp(df, MASK_CASE1_DBC) + BW_TERM

reference = [{"quantity": q, "value": v, "unit": u} for q, v, u in [
    ("wavelength at 173.925 MHz", lam, "m"),
    ("loss at 100 m", -ref, "dB"), ("slide 11 in-band EIRP recomputed", eirp_dab_in_band, "dBm"),
    ("in-band EIRP, unrounded mask", oob_eirp(P1K), "dBm"),
    ("ACLR in 25 kHz, centre value", -centre, "dB"), ("ACLR in 25 kHz, integrated", -integ, "dB"),
    ("I at 100 m", rx(eirp_dab_in_band, 100), "dBm"), ("C at x = 100 m", rx(eirp_pocsag, 4100), "dBm"),
    ("C/I = 0 dB near side", x0, "m"), ("C/I = 0 dB far side", ci_radii(eirp_dab_in_band, 0)[1], "m"),
    ("I = -111 dBm", xs, "m"),
    ("free space loss at 1 km", loss(1000, 2), "dB"), ("log-distance loss at 1 km", loss(1000), "dB"),
    ("block edge offsets from POCSAG, low", 174.160 - 173.925, "MHz"),
    ("block edge offsets from POCSAG, high", 175.696 - 173.925, "MHz"),
    ("mask case 4 at offset", interp(df, MASK_CASE4_DBC), "dBc"),
    ("mask case 1 at offset", interp(df, MASK_CASE1_DBC), "dBc"),
    ("mask case 4 below case 1 at offset",
     interp(df, MASK_CASE1_DBC) - interp(df, MASK_CASE4_DBC), "dB"),
    ("DAB+ ERP", 69.15 - 2.15, "dBm"), ("thermal noise in 25 kHz, NF 0", -174 + 10 * math.log10(25e3), "dBm"),
]]
curve = []
for i in range(161):
    x = 100 * 10 ** (i / 100)
    if x > 4100:
        break
    s1 = scenarios[0]
    c = eirp_pocsag - loss(D_TX_TX - x)
    curve.append({"x_m": x, "c_dbm": c, "i_oob_dbm": s1["oob_eirp_dbm"] - loss(x),
                  "i_sel_dbm": s1["sel_eirp_dbm"] - loss(x), "p_dab_dbm": s1["eirp_dbm"] - loss(x),
                  "ci_db": c - (s1["tot_eirp_dbm"] - loss(x))})

# ===========================================================================
# Exclusion areas on the map of Metz, by integration over azimuth and distance.
# ===========================================================================
SITE_DAB, SITE_POCSAG = (49.1214, 6.1293), (49.1133, 6.1862)
PATTERN = [0.6, 0.2, 0.0, 0.1, 0.4, 0.8, 1.2, 1.6, 1.8, 1.9, 1.8, 1.5, 1.2, 0.8, 0.4, 0.2, 0.1, 0.2,
           0.6, 1.4, 2.6, 4.0, 5.6, 7.0, 8.1, 8.6, 8.7, 8.7, 8.7, 8.5, 7.9, 6.9, 5.4, 3.9, 2.5, 1.4]


def vincenty(start, end):
    """Distance in metres and azimuth in radians on the WGS 84 ellipsoid."""
    a, f = 6378137.0, 1 / 298.257223563
    b = a * (1 - f)
    u1, u2 = (math.atan((1 - f) * math.tan(math.radians(p[0]))) for p in (start, end))
    su1, cu1, su2, cu2 = math.sin(u1), math.cos(u1), math.sin(u2), math.cos(u2)
    dlon = lon = math.radians(end[1] - start[1])
    for _ in range(100):
        sl, cl = math.sin(lon), math.cos(lon)
        ss = math.hypot(cu2 * sl, cu1 * su2 - su1 * cu2 * cl)
        cs = su1 * su2 + cu1 * cu2 * cl
        sigma = math.atan2(ss, cs)
        sa = cu1 * cu2 * sl / ss
        ca2 = 1 - sa * sa
        cm = cs - 2 * su1 * su2 / ca2
        k = f / 16 * ca2 * (4 + f * (4 - 3 * ca2))
        lon = dlon + (1 - k) * f * sa * (
            sigma + k * ss * (cm + k * cs * (2 * cm * cm - 1)))
    u = ca2 * (a * a - b * b) / (b * b)
    ka = 1 + u / 16384 * (4096 + u * (-768 + u * (320 - 175 * u)))
    kb = u / 1024 * (256 + u * (-128 + u * (74 - 47 * u)))
    ds = kb * ss * (cm + kb / 4 * (cs * (2 * cm * cm - 1)
                    - kb / 6 * cm * (4 * ss * ss - 3) * (4 * cm * cm - 3)))
    return b * ka * (sigma - ds), math.atan2(cu2 * sl, cu1 * su2 - su1 * cu2 * cl)


SITES_M, SITES_AZ = vincenty(SITE_DAB, SITE_POCSAG)


def areas(row, wanted_level=None, rays=360, step=10.0, reach=5000.0):
    """Areas in km2 where the criteria fail, and by lowest margin."""
    total = {"excluded_km2": 0.0, "blocking_limits_km2": 0.0, "emissions_limit_km2": 0.0,
             "blocking_fails_km2": 0.0, "ci_fails_km2": 0.0, "selectivity_limits_km2": 0.0}
    leak = row["oob_eirp_dbm"] > row["sel_eirp_dbm"]
    interference = "emissions_limit_km2" if leak else "selectivity_limits_km2"
    for i in range(rays):
        az = 360 * (i + 0.5) / rays
        low, part = int(az // 10), az % 10 / 10
        a = PATTERN[low] * (1 - part) + PATTERN[(low + 1) % 36] * part
        turn = math.cos(math.radians(az) - SITES_AZ)
        for j in range(int(reach / step)):
            r = (j + 0.5) * step
            cell = r * step * 2 * math.pi / rays / 1e6
            c = wanted_level
            if c is None:
                c = eirp_pocsag - loss(math.sqrt(r * r + SITES_M ** 2 - 2 * r * SITES_M * turn))
            ci = c - (row["tot_eirp_dbm"] - a - loss(r)) - row["ratio_db"]
            blk = row["blk_dbm"] - (row["eirp_dbm"] - a - loss(r))
            total["blocking_fails_km2"] += cell * (blk < 0)
            total["ci_fails_km2"] += cell * (ci < 0)
            if min(ci, blk) < 0:
                assert r < reach - step
                total["excluded_km2"] += cell
                total["blocking_limits_km2" if blk < ci else interference] += cell
    return total


exclusion = [{"case": row["case"], "wanted": label, **areas(row, level)}
             for row in scenarios for label, level in (("A", None), ("B", W_TEST))]
print("--- map ---")
print(f"sites               {SITES_M:.1f} m, azimuth {math.degrees(SITES_AZ):.2f} deg")
for row in exclusion:
    print("  ".join(v if isinstance(v, str) else f"{v:6.2f}" for v in row.values()))

dump("options.csv", option_rows(), digits=4)
dump("map.csv", exclusion, digits=3)
dump("reference.csv", reference, digits=4)
dump("scenarios.csv", scenarios)
dump("sensitivity.csv", sensitivity)
dump("mitigations.csv", mitigations)
dump("s1_curves.csv", curve)
print("--- scenarios ---")
for row in scenarios + sensitivity + mitigations:
    print(f"{row['case']:<36} oob {row['oob_eirp_dbm']:6.2f}  oob-sel {row['oob_minus_sel_db']:5.2f}  "
          f"C/I {row['ci_near_m']:5.0f}/{row['ci_far_m']:5.0f} m  blk {row['blk_m']:5.0f} m  "
          f"edge {row['edge_ci_m']:5.0f} m  Cx {row['c_cross_dbm']:6.1f}  {row['limit_near']} | {row['limit_far']} | {row['limit_edge_c']} | {row['coverage']}")
