//! SVG figures and CSV tables.
//!
//! The web page and the exporter call the same functions, so the report shows
//! the curves of the tool. Functions return text and write no file.

/// Appends `text` to `out` with the XML special characters escaped.
pub fn escape_into(text: &str, out: &mut String)
{
    for character in text.chars()
    {
        match character
        {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn escapes_markup()
    {
        let mut out = String::new();
        escape_into("<a b=\"c\"> & d", &mut out);
        assert_eq!(out, "&lt;a b=&quot;c&quot;&gt; &amp; d");
    }
}
