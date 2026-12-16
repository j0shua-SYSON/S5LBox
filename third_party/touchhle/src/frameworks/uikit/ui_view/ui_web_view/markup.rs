/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Text and table structure for local UIWebView documents. No active content,
//! external resources or network access.

pub(super) const MAX_BYTES: usize = 1 << 20;
const MAX_ROWS: usize = 4096;
const MAX_CELLS: usize = 12;
const MAX_CELL_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Style {
    #[default]
    Text,
    Heading,
    Header,
    Row,
}

#[derive(Default, Debug)]
pub(super) struct Block {
    pub style: Style,
    pub cells: Vec<String>,
    pub columns: usize,
    pub spans: Vec<Span>,
}

#[derive(Debug)]
pub(super) struct Span {
    pub start: usize,
    pub width: usize,
}

// Consume complete attributes so text inside a quoted value cannot change
// the table geometry. Invalid or missing spans occupy a single slot.
fn spans(mut attrs: &str) -> (usize, usize) {
    let mut spans = (1, 1);
    while !attrs.is_empty() {
        attrs = attrs.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        let end = attrs
            .find(|c: char| c.is_ascii_whitespace() || c == '=')
            .unwrap_or(attrs.len());
        let name = &attrs[..end];
        attrs = attrs[end..].trim_start();
        let Some(value) = attrs.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let raw;
        if let Some(quote @ ('\'' | '"')) = value.chars().next() {
            (raw, attrs) = value[1..].split_once(quote).unwrap_or(("", ""));
        } else {
            let end = value
                .find(|c: char| c.is_ascii_whitespace() || c == '/')
                .unwrap_or(value.len());
            (raw, attrs) = value.split_at(end);
        }
        let n = raw.parse::<usize>().unwrap_or(1).max(1);
        if name.eq_ignore_ascii_case("colspan") {
            spans.0 = n.min(MAX_CELLS);
        } else if name.eq_ignore_ascii_case("rowspan") {
            spans.1 = n.min(MAX_ROWS);
        }
    }
    spans
}

fn entity(code: &str) -> Option<char> {
    Some(match code {
        "amp" | "AMP" => '&',
        "lt" | "LT" => '<',
        "gt" | "GT" => '>',
        "quot" | "QUOT" => '"',
        "apos" => '\'',
        "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
        "middot" => '·',
        "times" => '×',
        "ndash" => '–',
        "mdash" => '—',
        "minus" => '−',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "laquo" => '«',
        "raquo" => '»',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "deg" => '°',
        "bull" => '•',
        _ => {
            let s = code.strip_prefix('#')?;
            let n = match s.strip_prefix('x').or_else(|| s.strip_prefix('X')) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => s.parse().ok()?,
            };
            char::from_u32(n).filter(|c| !c.is_control())?
        }
    })
}

#[derive(Default)]
struct Document {
    blocks: Vec<Block>,
    row: Block,
    current: String,
    space: bool,
    in_row: bool,
    cell: Option<(usize, usize)>,
    table_start: usize,
    occupied: [usize; MAX_CELLS],
}

impl Document {
    fn append(&mut self, mut text: &str) {
        while !text.is_empty() && self.current.len() < MAX_CELL_BYTES {
            let mut c = text.chars().next().unwrap();
            text = &text[c.len_utf8()..];
            if c == '&' {
                if let Some(end) = text.bytes().take(16).position(|b| b == b';') {
                    if let Some(decoded) = entity(&text[..end]) {
                        c = decoded;
                        text = &text[end + 1..];
                    }
                }
            }
            if c.is_whitespace() {
                self.space = true;
            } else if !c.is_control() {
                if self.space && !self.current.is_empty() {
                    self.current.push(' ');
                }
                self.space = false;
                self.current.push(c);
            }
        }
    }

    fn end_cell(&mut self) {
        if self.cell.is_some() || !self.current.is_empty() {
            let (width, height) = self.cell.take().unwrap_or((1, 1));
            let mut start = self.row.columns;
            while self.in_row && start < MAX_CELLS && self.occupied[start] > self.blocks.len() {
                start += 1;
            }
            if start < MAX_CELLS {
                let width = width.min(MAX_CELLS - start);
                self.row.columns = start + width;
                if self.in_row && height > 1 {
                    self.occupied[start..start + width].fill(self.blocks.len() + height);
                }
                self.row.spans.push(Span { start, width });
                self.row.cells.push(std::mem::take(&mut self.current));
            }
        }
        self.current.clear();
        self.space = false;
    }

    fn end_block(&mut self) {
        self.end_cell();
        if !self.row.cells.is_empty() && self.blocks.len() < MAX_ROWS {
            self.blocks.push(std::mem::take(&mut self.row));
        }
        self.row = Block::default();
        self.in_row = false;
    }

    fn end_table(&mut self) {
        self.end_block();
        let rows = &mut self.blocks[self.table_start..];
        // A full-width caption may declare more columns than the table
        // actually uses. Preserve the coordinates of every populated cell
        // without reserving space for unused trailing slots.
        let columns = rows
            .iter()
            .flat_map(|row| row.cells.iter().zip(&row.spans))
            .filter(|(text, _)| !text.is_empty())
            .map(|(_, span)| span.start + 1)
            .max()
            .unwrap_or(1);
        for row in rows {
            if matches!(row.style, Style::Header | Style::Row) {
                while row.spans.last().is_some_and(|span| span.start >= columns) {
                    row.spans.pop();
                    row.cells.pop();
                }
                row.columns = columns;
            }
        }
        self.table_start = self.blocks.len();
        self.occupied.fill(0);
    }

    fn tag(&mut self, name: &str, close: bool, attrs: &str) {
        match name {
            "tr" => {
                self.end_block();
                self.in_row = !close;
                if !close {
                    self.row.style = Style::Row;
                }
            }
            "td" | "th" => {
                self.end_cell();
                self.in_row = true;
                if !close {
                    self.cell = Some(spans(attrs));
                }
                if !close && name == "th" {
                    self.row.style = Style::Header;
                } else if self.row.style != Style::Header {
                    self.row.style = Style::Row;
                }
            }
            "table" => self.end_table(),
            "tbody" | "thead" | "tfoot" => self.end_block(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "caption" => {
                if self.in_row {
                    self.space = true;
                } else {
                    self.end_block();
                    if !close {
                        self.row.style = Style::Heading;
                    }
                }
            }
            "p" | "div" | "li" | "hr" | "br" | "dt" | "dd" | "section" | "pre" | "blockquote" => {
                if self.in_row {
                    self.space = true;
                } else {
                    self.end_block();
                    if !close && name == "li" {
                        self.append("• ");
                    }
                }
            }
            _ => {}
        }
    }
}

fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, b) in s.bytes().enumerate() {
        match (quote, b) {
            (None, b'>') => return Some(i),
            (None, b'\'' | b'"') => quote = Some(b),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    None
}

pub(super) fn parse(mut html: &str) -> Vec<Block> {
    if html.len() > MAX_BYTES {
        return Vec::new();
    }
    let mut doc = Document::default();
    while !html.is_empty() && doc.blocks.len() < MAX_ROWS {
        let Some(start) = html.find('<') else {
            doc.append(html);
            break;
        };
        doc.append(&html[..start]);
        html = &html[start + 1..];
        if html.starts_with("!--") {
            let Some((_, rest)) = html.split_once("-->") else {
                break;
            };
            html = rest;
            continue;
        }
        if !html.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            doc.append("<");
            continue;
        }
        let Some(end) = tag_end(html) else {
            doc.append("<");
            doc.append(html);
            break;
        };
        let tag = html[..end].trim();
        html = &html[end + 1..];
        let close = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split([' ', '/', '\t', '\r', '\n'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !close
            && !tag.ends_with('/')
            && matches!(
                name.as_str(),
                "head" | "title" | "script" | "style" | "template" | "iframe" | "object" | "svg"
            )
        {
            let marker = format!("</{name}");
            let Some(pos) = html
                .as_bytes()
                .windows(marker.len())
                .position(|w| w.eq_ignore_ascii_case(marker.as_bytes()))
            else {
                break;
            };
            let Some((_, rest)) = html[pos..].split_once('>') else {
                break;
            };
            html = rest;
        } else {
            doc.tag(&name, close, &tag.trim_start_matches('/')[name.len()..]);
        }
    }
    doc.end_table();
    doc.blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_page_code_and_preserves_table_structure() {
        let rows = parse(
            "<HEAD><title>A</title><script> a < b </script></HEAD>\
            <h1 x='>'>Stats &amp; times</h1><!-- end -->\
            <STYLE>body {color: red}</STYLE><table><tr><th>Task<th>Rate</tr>\
            <tr><td><a href='#'>Run</a><br>two<td>8&nbsp;M&#x42;/s</tr></table>\
            <script>document.write('wrong')</script><p>OK &#128077;</p>",
        );
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].style, Style::Heading);
        assert_eq!(rows[0].cells, ["Stats & times"]);
        assert_eq!(rows[1].style, Style::Header);
        assert_eq!(rows[1].cells, ["Task", "Rate"]);
        assert_eq!(rows[2].style, Style::Row);
        assert_eq!(rows[2].cells, ["Run two", "8 MB/s"]);
        assert_eq!(rows[3].cells, ["OK 👍"]);
    }

    #[test]
    fn preserves_empty_and_spanning_cells_across_sections() {
        let rows = parse(
            "<table><thead><tr><th>Name<th>Value<th>Total</tr></thead>\
            <tbody><tr><td colspan='3'>Heading</tr><tr><td>A<td>1<td ROWSPAN = 2>3</tr>\
            <tr><td>B<td>2</tr><tr><td></td><td>4</td></tr></tbody></table>\
            <table><tr><td>A<td>B</tr></table>",
        );
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[1].spans[0].width, 3);
        assert_eq!(rows[3].columns, 3);
        assert_eq!(rows[3].spans[1].start, 1);
        assert_eq!(rows[4].cells, ["", "4"]);
        assert_eq!(rows[5].columns, 2);
        let rows = parse(
            "<table><tr><th>Label<th>Rate<th>Total</tr>\
            <tr><td colspan=4>Caption</tr><tr><td>A<td>1<td>2<td></tr></table>",
        );
        assert_eq!(rows[0].columns, 3);
        assert_eq!(rows[2].cells, ["A", "1", "2"]);
        let rows = parse("<tr><td rowspan=2>A<td>B</tr><tr><td>C</tr>");
        assert_eq!(rows[1].spans[0].start, 1);
        assert_eq!(
            spans(" title='colspan=4' colspan=-3 rowspan='9999999'"),
            (1, MAX_ROWS)
        );
    }

    #[test]
    fn handles_bad_markup_and_bounds_document_size() {
        let rows = parse("1 < 2 &unknown; &#xD800;<li>map <b>é</b></li><script>bad");
        assert_eq!(rows[0].cells, ["1 < 2 &unknown; &#xD800;"]);
        assert_eq!(rows[1].cells, ["• map é"]);
        assert!(parse(&"x".repeat(MAX_BYTES + 1)).is_empty());
        assert_eq!(parse(&"item<br>".repeat(MAX_ROWS + 1)).len(), MAX_ROWS);
        assert_eq!(
            parse(&"a".repeat(MAX_CELL_BYTES + 5))[0].cells[0].len(),
            MAX_CELL_BYTES
        );
    }
}
