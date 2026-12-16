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
        if !self.current.is_empty() && self.row.cells.len() < MAX_CELLS {
            self.row.cells.push(std::mem::take(&mut self.current));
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

    fn tag(&mut self, name: &str, close: bool) {
        match name {
            "tr" => {
                self.end_block();
                self.in_row = !close;
                self.row.style = Style::Row;
            }
            "td" | "th" => {
                self.end_cell();
                self.in_row = true;
                if !close && name == "th" {
                    self.row.style = Style::Header;
                } else if self.row.style != Style::Header {
                    self.row.style = Style::Row;
                }
            }
            "table" | "tbody" | "thead" | "tfoot" => self.end_block(),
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
            doc.tag(&name, close);
        }
    }
    doc.end_block();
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
