"""Downloads the two background images of Metz from the IGN Geoplateforme.

Usage: python3 -I fetch.py OUTPUT_DIR

Data: BD ORTHO and Plan IGN, (c) IGN, Licence Ouverte 2.0.
"""
import math
import pathlib
import sys
import urllib.parse
import urllib.request

# Corners in degrees, repeated in crates/web/assets/site-map.js
# and crates/figures/src/map.rs.
SOUTH, WEST, NORTH, EAST = 49.075, 6.06, 49.16, 6.25
WIDTH = 4096
RADIUS = 6378137.0


def mercator(lat, lon):
    """EPSG:3857 coordinates in metres."""
    y = RADIUS * math.log(math.tan(math.pi / 4 + math.radians(lat) / 2))
    return RADIUS * math.radians(lon), y


def main(args):
    if len(args) != 1:
        sys.exit("usage: fetch.py OUTPUT_DIR")
    x0, y0 = mercator(SOUTH, WEST)
    x1, y1 = mercator(NORTH, EAST)
    height = round(WIDTH * (y1 - y0) / (x1 - x0))
    for name, layer in [("plan", "GEOGRAPHICALGRIDSYSTEMS.PLANIGNV2"),
                        ("aerial", "ORTHOIMAGERY.ORTHOPHOTOS")]:
        query = urllib.parse.urlencode({
            "SERVICE": "WMS", "VERSION": "1.3.0", "REQUEST": "GetMap", "STYLES": "",
            "CRS": "EPSG:3857", "BBOX": f"{x0},{y0},{x1},{y1}", "LAYERS": layer,
            "WIDTH": WIDTH, "HEIGHT": height, "FORMAT": "image/jpeg"})
        with urllib.request.urlopen(f"https://data.geopf.fr/wms-r/wms?{query}", timeout=60) as reply:
            if reply.headers.get_content_type() != "image/jpeg":
                sys.exit(f"{name}: the server sent no image")
            data = reply.read()
        pathlib.Path(args[0], f"{name}.jpg").write_bytes(data)
        print(f"{name}.jpg {WIDTH}x{height} {len(data)} bytes")


main(sys.argv[1:])
