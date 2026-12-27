//! Files exchanged with the browser.

use leptos::prelude::*;
use leptos::task::spawn_local;
use scenarios::{MAX_BYTES, Scenario};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, File, HtmlAnchorElement, Url};

/// Reads a scenario file and passes the result to `done`. A file larger than a
/// scenario is not read.
pub(crate) fn load(file: &File, done: impl FnOnce(Result<Scenario, String>) + 'static)
{
    let limit = u32::try_from(MAX_BYTES).unwrap_or(u32::MAX);
    if file.size() > f64::from(limit)
    {
        done(Err(format!("the file is larger than {MAX_BYTES} bytes")));
        return;
    }
    let text = JsFuture::from(file.text());
    spawn_local(async move
    {
        let text = text.await.ok().and_then(|text| text.as_string());
        done(match text
        {
            Some(text) => scenarios::parse(&text).map_err(|error| error.to_string()),
            None => Err("the browser cannot read the file".to_owned()),
        });
    });
}

/// Gives a scenario to the user as a file.
pub(crate) fn save(scenario: &Scenario) -> Result<(), String>
{
    let text = scenarios::write(scenario).map_err(|error| error.to_string())?;
    start_download(&file_name(&scenario.title, "toml"), &text)
        .map_err(|_| "the browser refuses the download".to_owned())
}

/// Builds a file name from a title: ASCII letters, digits and hyphens.
pub(crate) fn file_name(title: &str, extension: &str) -> String
{
    let safe = title.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), " ");
    let words: Vec<_> = safe.split_whitespace().collect();
    let stem = if words.is_empty() { "scenario".to_owned() } else { words.join("-") };
    format!("{stem}.{extension}")
}

/// Makes the browser download a text.
pub(crate) fn download(name: &str, text: &str)
{
    // Without its file, the content stays in the page.
    let _ = start_download(name, text);
}

/// Starts a download. Errors: the reason of the browser.
fn start_download(name: &str, text: &str) -> Result<(), JsValue>
{
    let blob = Blob::new_with_str_sequence(&js_sys::Array::of1(&text.into()))?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = document().create_element("a")?.dyn_into()?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    Url::revoke_object_url(&url)
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_title_gives_a_safe_file_name()
    {
        assert_eq!(file_name("2. DAB+ power", "toml"), "2-dab-power.toml");
        assert_eq!(file_name("../../etc/passwd", "csv"), "etc-passwd.csv");
        assert_eq!(file_name("\u{e9}\u{202e}", "toml"), "scenario.toml");
    }
}
