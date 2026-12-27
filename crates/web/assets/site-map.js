// <site-map>: the Leaflet map as a custom element.
//
// The Rust page sets attributes and calls no JavaScript.
//   data-sites  JSON array of {id, name, lat, lon}
//   data-zone   SVG of the excluded area, with the corners that it covers
//   data-view   JSON {corners, fills} of the view to show
//   data-fixed  present if the user cannot move the sites
//
// When the user moves a site, the element writes "id latitude longitude" to its
// data-moved attribute and fires a "change" event.
//
// Two embedded images of Metz work offline. IGN tiles cover them when the
// browser is online, with more detail and the rest of France.
"use strict";

(() =>
{
  // Corners of the images, written by tools/basemap/fetch.py.
  const BOUNDS = [[49.075, 6.06], [49.16, 6.25]];
  // The line of the sites continues behind the tower, as on the ruler.
  const BEHIND = 0.81;
  const CREDIT = "&copy; IGN, Licence Ouverte 2.0. Site: &copy; OpenStreetMap contributors";
  const TILES = "https://data.geopf.fr/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0"
    + "&STYLE=normal&TILEMATRIXSET=PM&TILEMATRIX={z}&TILEROW={y}&TILECOL={x}";

  function background(image, layer, format)
  {
    const options = { pane: "tilePane", attribution: CREDIT };
    return L.layerGroup([
      L.imageOverlay(`assets/basemap/${image}`, BOUNDS, options),
      L.tileLayer(`${TILES}&LAYER=${layer}&FORMAT=${format}`, { ...options, maxZoom: 18, zIndex: 2 }),
    ]);
  }

  class SiteMap extends HTMLElement
  {
    static observedAttributes = ["data-sites", "data-zone", "data-view"];

    connectedCallback()
    {
      this.map = L.map(this, { zoomSnap: 0.25, scrollWheelZoom: false });
      // The wheel scrolls the page until the user clicks the map.
      this.map.on("focus", () => this.map.scrollWheelZoom.enable());
      this.map.on("blur", () => this.map.scrollWheelZoom.disable());
      const plan = background("plan.jpg", "GEOGRAPHICALGRIDSYSTEMS.PLANIGNV2", "image/png");
      const aerial = background("aerial.jpg", "ORTHOIMAGERY.ORTHOPHOTOS", "image/jpeg");
      plan.addTo(this.map);
      L.control.layers({ "Plan": plan, "Aerial": aerial }).addTo(this.map);
      L.control.scale({ imperial: false }).addTo(this.map);
      this.sites = L.featureGroup().addTo(this.map);
      this.map.createPane("axis").style.zIndex = 450;
      this.fit();
      // The container changes size with the layout. The view follows until the
      // user moves the map.
      this.map.on("dragstart zoomstart", () => this.held ||= !this.fitting);
      this.observer = new ResizeObserver(() => this.fit());
      this.observer.observe(this);
      this.drawZone();
      this.drawSites();
    }

    fit()
    {
      this.map.invalidateSize({ animate: false });
      if (this.held || !this.clientWidth)
      {
        return;
      }
      const { corners, fills } = JSON.parse(this.dataset.view);
      const cover = fills ? this.map.getBoundsZoom(BOUNDS, true) : 0;
      const zoom = Math.max(this.map.getBoundsZoom(corners), cover);
      this.fitting = true;
      this.map.setView(L.latLngBounds(corners).getCenter(), zoom, { animate: false });
      this.fitting = false;
    }

    disconnectedCallback()
    {
      this.observer.disconnect();
      this.map.remove();
      this.map = null;
      this.zone = null;
    }

    attributeChangedCallback(name, before, after)
    {
      if (!this.map || before === after)
      {
        return;
      }
      switch (name)
      {
        case "data-zone": this.drawZone(); break;
        case "data-sites": this.drawSites(); break;
        default:
          this.held = false;
          this.fit();
      }
    }

    drawZone()
    {
      this.zone?.remove();
      this.zone = null;
      if (this.dataset.zone)
      {
        const parsed = new DOMParser().parseFromString(this.dataset.zone, "image/svg+xml");
        const drawing = document.importNode(parsed.documentElement, true);
        this.zone = L.svgOverlay(drawing, JSON.parse(drawing.dataset.bounds)).addTo(this.map);
      }
    }

    drawSites()
    {
      this.sites.clearLayers();
      const sites = JSON.parse(this.dataset.sites || "[]");
      const draggable = this.dataset.fixed === undefined;
      this.drawLine(sites);
      for (const site of sites)
      {
        const label = document.createElement("span");
        label.textContent = site.name;
        const pin = document.createElement("div");
        pin.className = `site-pin ${site.id}`;
        const icon = L.divIcon({ html: pin, className: "", iconSize: [18, 18] });
        const marker = L.marker([site.lat, site.lon], { icon, draggable, alt: site.name });
        const direction = site.id === "pocsag" ? "left" : "right";
        const offset = direction === "left" ? [-10, 0] : [10, 0];
        marker.bindTooltip(label, { permanent: true, direction, offset });
        marker.on("dragend", () => this.report(site.id, marker.getLatLng()));
        marker.addTo(this.sites);
      }
    }

    drawLine(sites)
    {
      const [dab, pocsag] = ["dab", "pocsag"].map((id) => sites.find((site) => site.id === id));
      if (dab && pocsag)
      {
        const behind = [
          dab.lat - BEHIND * (pocsag.lat - dab.lat), dab.lon - BEHIND * (pocsag.lon - dab.lon),
        ];
        const style = { color: "#1e1e1e", weight: 2, dashArray: "6 6", interactive: false };
        L.polyline([behind, [pocsag.lat, pocsag.lon]], { ...style, pane: "axis" })
          .addTo(this.sites);
      }
    }

    // About one metre of resolution.
    report(id, { lat, lng })
    {
      this.dataset.moved = `${id} ${lat.toFixed(5)} ${lng.toFixed(5)}`;
      this.dispatchEvent(new Event("change", { bubbles: true }));
    }
  }

  customElements.define("site-map", SiteMap);
})();
