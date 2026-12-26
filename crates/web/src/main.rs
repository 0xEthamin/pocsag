//! Web user interface.

use leptos::prelude::*;

/// Sites shown when the page opens, as JSON for the map element.
/// Sources: `docs/ASSUMPTIONS.md`, section "Map".
const REFERENCE_SITES: &str = r##"[
    {"name": "DAB+ transmitter", "lat": 49.1214, "lon": 6.12926, "color": "#d00040"},
    {"name": "POCSAG transmitter", "lat": 49.1133, "lon": 6.1862, "color": "#0060c0"}
]"##;

/// Builds the page.
fn app() -> impl IntoView
{
    view!
    {
        <header>
            <h1>"DAB+ / POCSAG compatibility"</h1>
            <p>"Adjacent band study at 174 MHz"</p>
        </header>
        <main>
            <site-map data-sites=REFERENCE_SITES></site-map>
        </main>
    }
}

fn main()
{
    mount_to_body(app);
}
