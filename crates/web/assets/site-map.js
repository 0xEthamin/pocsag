// <site-map>: the Leaflet map as a custom element.
//
// The Rust page sets attributes and calls no JavaScript.
//   data-sites  JSON array of {id, name, lat, lon, color}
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
  const CREDIT = "&copy; IGN, Licence Ouverte 2.0";
  const TILES = "https://data.geopf.fr/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0"
    + "&STYLE=normal&TILEMATRIXSET=PM&TILEMATRIX={z}&TILEROW={y}&TILECOL={x}";

  function background(image, layer, format)
  {
    return L.layerGroup([
      L.imageOverlay(`assets/basemap/${image}`, BOUNDS, { attribution: CREDIT }),
      L.tileLayer(`${TILES}&LAYER=${layer}&FORMAT=${format}`, { maxZoom: 18, attribution: CREDIT }),
    ]);
  }

  class SiteMap extends HTMLElement
  {
    static observedAttributes = ["data-sites"];

    connectedCallback()
    {
      this.map = L.map(this);
      const plan = background("plan.jpg", "GEOGRAPHICALGRIDSYSTEMS.PLANIGNV2", "image/png");
      const aerial = background("aerial.jpg", "ORTHOIMAGERY.ORTHOPHOTOS", "image/jpeg");
      plan.addTo(this.map);
      L.control.layers({ "Plan": plan, "Aerial": aerial }).addTo(this.map);
      L.control.scale({ imperial: false }).addTo(this.map);
      this.sites = L.featureGroup().addTo(this.map);
      this.draw();
      this.map.fitBounds(this.sites.getLayers().length ? this.sites.getBounds().pad(0.4) : BOUNDS);
    }

    disconnectedCallback()
    {
      this.map.remove();
      this.map = null;
    }

    attributeChangedCallback()
    {
      if (this.map)
      {
        this.draw();
      }
    }

    draw()
    {
      this.sites.clearLayers();
      for (const site of JSON.parse(this.dataset.sites || "[]"))
      {
        const label = document.createElement("span");
        label.textContent = site.name;
        const pin = document.createElement("div");
        pin.className = "site-pin";
        pin.style.cssText = `width: 20px; height: 20px; background: ${site.color}`;
        const icon = L.divIcon({ html: pin, className: "", iconSize: [20, 20] });
        const marker = L.marker([site.lat, site.lon], { icon, draggable: true, alt: site.name });
        marker.bindTooltip(label, { permanent: true, direction: "right", offset: [12, 0] });
        marker.on("dragend", () => this.report(site.id, marker.getLatLng()));
        marker.addTo(this.sites);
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
