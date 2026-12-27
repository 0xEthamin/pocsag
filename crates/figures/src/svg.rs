//! SVG text of a figure: title, legend, drawing, then the two blocks of notes.

/// Width of a figure.
pub(crate) const WIDTH: f64 = 760.0;

/// Width of a figure for half a screen.
const NARROW: f64 = 540.0;

/// Left and right margin of the texts.
const MARGIN: f64 = 20.0;

/// Longest line of small text, in characters.
const LINE: usize = 122;

/// Longest line of a title, in characters.
const TITLE_LINE: usize = 88;

/// Longest text of a legend, in characters.
const LEGEND_TEXT: usize = 60;

/// Colour of the main texts.
pub(crate) const INK: &str = "#191919";

/// Colour of the secondary texts and of the thresholds.
pub(crate) const MUTED: &str = "#666666";

/// Colour of the grid.
pub(crate) const GRID: &str = "#e4e4e4";

/// Colour of the received DAB+ power and of blocking.
pub(crate) const BLUE: &str = "#257de0";

/// Colour of the unwanted emissions and of the total interference.
pub(crate) const ORANGE: &str = "#f47230";

/// Colour of the side opposite to the POCSAG transmitter.
pub(crate) const VIOLET: &str = "#6a4ce2";

/// Colour of the selectivity term.
pub(crate) const AQUA: &str = "#00b894";

/// Appends `text` to `out` with the XML special characters escaped. A question
/// mark replaces the characters that XML 1.0 forbids.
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
            '\t' | '\n' | '\r' => out.push(' '),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => out.push('?'),
            other => out.push(other),
        }
    }
}

/// Side of a text that its abscissa fixes.
#[derive(Clone, Copy)]
pub(crate) enum Anchor
{
    Start,
    Middle,
    End,
}

/// Key of a legend.
#[derive(Clone, Copy)]
pub(crate) enum Key
{
    /// Line, solid or dashed.
    Line
    {
        /// The line is dashed.
        dashed: bool,
    },
    /// Filled square with this opacity.
    Fill(f64),
}

/// Legend entry: key, colour and text.
pub(crate) type Item<'a> = (Key, &'a str, &'a str);

/// Destination of a figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style
{
    /// Whole document: title, assumptions, validity flags, colours of the report.
    Report,
    /// Drawing alone, in the colours of the page, which shows the texts elsewhere.
    Screen,
    /// Same as [`Style::Screen`], for half the width of a screen.
    HalfScreen,
}

impl Style
{
    /// Returns the width of the figure.
    pub(crate) fn width(self) -> f64
    {
        if self == Self::HalfScreen { NARROW } else { WIDTH }
    }
}

/// Colours of the page, in place of those of the report.
const SCREEN: [(&str, &str); 4] =
    [(BLUE, ON_SCREEN.0), (ORANGE, ON_SCREEN.1), (VIOLET, ON_SCREEN.1), (AQUA, "#757575")];

/// Colours of blocking and of the interference in the page.
pub(crate) const ON_SCREEN: (&str, &str) = ("#4a90e2", "#d0021b");

/// Figure under construction. `y` is the bottom of what it holds.
pub(crate) struct Figure
{
    pub(crate) style: Style,
    title: String,
    body: String,
    pub(crate) y: f64,
}

impl Figure
{
    /// Starts a figure of the report with its title and a line of context.
    pub(crate) fn new(title: &str, subtitle: &str) -> Self
    {
        Self::styled_for(Style::Report, title, subtitle)
    }

    /// Starts a figure. The title and the context show in the report only.
    pub(crate) fn styled_for(style: Style, title: &str, subtitle: &str) -> Self
    {
        let mut figure = Self { style, title: title.to_owned(), body: String::new(), y: 0.0 };
        if style != Style::Report
        {
            return figure;
        }
        figure.y = 8.0;
        for line in wrap(title, TITLE_LINE)
        {
            figure.y += 20.0;
            figure.styled(MARGIN, figure.y, Anchor::Start, 16.0, "bold", INK, &line);
        }
        figure.paragraph(subtitle);
        figure.y += 8.0;
        figure
    }

    /// Appends SVG elements.
    pub(crate) fn push(&mut self, elements: &str)
    {
        self.body.push_str(elements);
        self.body.push('\n');
    }

    /// Writes a text.
    pub(crate) fn text(&mut self, x: f64, y: f64, anchor: Anchor, colour: &str, text: &str)
    {
        self.styled(x, y, anchor, 12.0, "normal", colour, text);
    }

    /// Writes a text of a given size and weight, over a white halo.
    #[allow(clippy::too_many_arguments)]
    fn styled
    (
        &mut self,
        x: f64,
        y: f64,
        anchor: Anchor,
        size: f64,
        weight: &str,
        colour: &str,
        text: &str,
    )
    {
        let anchor = match anchor
        {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
            Anchor::End => "end",
        };
        self.body.push_str(&format!(
            "<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" font-size=\"{size}\" \
             font-weight=\"{weight}\" fill=\"{colour}\" stroke=\"#ffffff\" stroke-width=\"3\" \
             stroke-linejoin=\"round\" paint-order=\"stroke\">",
        ));
        escape_into(text, &mut self.body);
        self.body.push_str("</text>\n");
    }

    /// Writes a segment.
    pub(crate) fn line(&mut self, from: (f64, f64), to: (f64, f64), colour: &str, dashed: bool)
    {
        self.path(&format!("M{:.1} {:.1}L{:.1} {:.1}", from.0, from.1, to.0, to.1), colour, dashed);
    }

    /// Writes the outline of a path. A dashed path is thinner.
    pub(crate) fn path(&mut self, data: &str, colour: &str, dashed: bool)
    {
        let style = match dashed
        {
            true => "stroke-width=\"1.5\" stroke-dasharray=\"6 4\"",
            false => "stroke-width=\"2\" stroke-linecap=\"round\"",
        };
        self.push(&format!(
            "<path d=\"{data}\" fill=\"none\" stroke=\"{colour}\" {style} \
             stroke-linejoin=\"round\"/>",
        ));
    }

    /// Writes a line of the grid.
    pub(crate) fn hairline(&mut self, from: (f64, f64), to: (f64, f64))
    {
        self.push(&format!(
            "<path d=\"M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"{GRID}\" stroke-width=\"1\"/>",
            from.0, from.1, to.0, to.1,
        ));
    }

    /// Writes a rectangle.
    pub(crate) fn rectangle(&mut self, x: f64, y: f64, size: (f64, f64), colour: &str, opacity: f64)
    {
        let (width, height) = size;
        self.push(&format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{width:.1}\" height=\"{height:.1}\" \
             fill=\"{colour}\" fill-opacity=\"{opacity}\"/>",
        ));
    }

    /// Writes a marker with a white ring.
    pub(crate) fn marker(&mut self, at: (f64, f64), colour: &str)
    {
        self.push(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"{colour}\" stroke=\"#ffffff\" \
             stroke-width=\"2\"/>",
            at.0, at.1,
        ));
    }

    /// Writes the legend under the current content.
    pub(crate) fn legend(&mut self, items: &[Item])
    {
        let mut x = MARGIN;
        self.y += 16.0;
        for (key, colour, text) in items
        {
            let text: String = text.chars().take(LEGEND_TEXT).collect();
            let width = 42.0 + text.chars().map(|_| 6.0).sum::<f64>();
            if x > MARGIN && x + width > self.style.width() - MARGIN
            {
                x = MARGIN;
                self.y += 18.0;
            }
            let y = self.y;
            match key
            {
                Key::Line { dashed } =>
                {
                    self.line((x, y - 4.0), (x + 20.0, y - 4.0), colour, *dashed);
                }
                Key::Fill(opacity) => self.rectangle(x, y - 10.0, (12.0, 12.0), colour, *opacity),
            }
            let shift = if matches!(key, Key::Fill(_)) { 17.0 } else { 26.0 };
            self.text(x + shift, y, Anchor::Start, INK, &text);
            x += width;
        }
        self.y += 8.0;
    }

    /// Writes blocks of small text, each under its heading, in the report only.
    pub(crate) fn notes(&mut self, blocks: &[(&str, &[String])])
    {
        if self.style != Style::Report
        {
            return;
        }
        for (heading, lines) in blocks
        {
            self.y += 22.0;
            self.styled(MARGIN, self.y, Anchor::Start, 12.0, "bold", INK, heading);
            for line in *lines
            {
                self.paragraph(line);
            }
        }
    }

    /// Writes a paragraph of small text under the current content.
    fn paragraph(&mut self, text: &str)
    {
        for line in wrap(text, LINE)
        {
            self.y += 15.0;
            self.styled(MARGIN, self.y, Anchor::Start, 11.5, "normal", MUTED, &line);
        }
    }

    /// Returns the SVG document.
    pub(crate) fn finish(self) -> String
    {
        if self.style != Style::Report
        {
            return self.finish_for_screen();
        }
        let height = self.y + 16.0;
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {height:.0}\" \
             width=\"{WIDTH}\" height=\"{height:.0}\" role=\"img\" \
             font-family=\"Helvetica, Arial, sans-serif\">\n<title>",
        );
        escape_into(&self.title, &mut out);
        out.push_str("</title>\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n");
        out.push_str(&self.body);
        out.push_str("</svg>\n");
        out
    }

    /// Returns the drawing for the page, which gives the size and the font.
    fn finish_for_screen(self) -> String
    {
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {:.0}\" role=\"img\">\n\
             <title>",
            self.style.width(),
            self.y + 8.0,
        );
        escape_into(&self.title, &mut out);
        out.push_str("</title>\n");
        let body = SCREEN
            .iter()
            .fold(self.body, |body, (report, screen)| body.replace(report, screen));
        out.push_str(&body);
        out.push_str("</svg>\n");
        out
    }
}

/// Splits a text into lines of at most `limit` characters, at the spaces. A
/// longer word is cut.
fn wrap(text: &str, limit: usize) -> Vec<String>
{
    let count = |text: &str| text.chars().count();
    let mut lines = vec![String::new()];
    let cut = |word: &str| -> Vec<String>
    {
        let letters: Vec<_> = word.chars().collect();
        letters.chunks(limit).map(|part| part.iter().collect()).collect()
    };
    for word in text.split_whitespace().flat_map(cut)
    {
        let full = lines
            .last()
            .is_some_and(|line| !line.is_empty() && count(line) + count(&word) >= limit);
        if full
        {
            lines.push(String::new());
        }
        if let Some(line) = lines.last_mut()
        {
            if !line.is_empty()
            {
                line.push(' ');
            }
            line.push_str(&word);
        }
    }
    lines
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
        out.clear();
        escape_into("a\u{1}b\nc", &mut out);
        assert_eq!(out, "a?b c");
    }

    #[test]
    fn wraps_at_the_spaces()
    {
        let text = "word ".repeat(60);
        let lines = wrap(&text, LINE);
        assert!(lines.len() > 1 && lines.iter().all(|line| line.len() <= LINE));
        assert_eq!(lines.join(" "), text.trim());
        assert_eq!(wrap("abcdefg", 3), ["abc", "def", "g"]);
    }
}
