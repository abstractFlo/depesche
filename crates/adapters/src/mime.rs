use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use depesche_application::ports::{File, MessageFormat, OutgoingMessage, ParsedMessage};
use depesche_application::view::MessageBody;
use depesche_application::{Error, Result};
use depesche_domain::address::EmailAddress;
use depesche_domain::message::{Attachment, Envelope};
use lettre::message::header::ContentType;
use lettre::message::{Attachment as OutgoingAttachment, Mailbox, MultiPart, SinglePart};
use mail_parser::{AddressList, Message, MessageParser, MessagePart, PartKind, html_to_text, text_to_html};

const PREVIEW_LENGTH: usize = 200;

pub struct Mime;

impl MessageFormat for Mime {
    fn parse(&self, source: &[u8], received_at: i64) -> ParsedMessage {
        let Some(message) = MessageParser::new().parse(source) else {
            return ParsedMessage { envelope: Envelope { date: received_at, ..Envelope::default() }, ..ParsedMessage::default() };
        };
        let root = message.root();
        let text = root.text_bodies().collect::<Vec<_>>().join("\n");
        ParsedMessage { envelope: envelope_of(&message, received_at), preview: preview_of(&text), attachments: attachments_of(&message), text }
    }

    fn body(&self, source: &[u8]) -> MessageBody {
        let Some(message) = MessageParser::new().parse(source) else {
            return MessageBody { html: None, text: String::from_utf8_lossy(source).into_owned(), has_remote_images: false };
        };
        let html = html_of(&message).map(|html| clean(&html, inline_images(&message), Purpose::Reading));
        MessageBody {
            has_remote_images: html.as_deref().is_some_and(has_remote_images),
            html,
            text: message.root().text_bodies().collect::<Vec<_>>().join("\n"),
        }
    }

    fn quote(&self, source: &[u8]) -> String {
        let message = MessageParser::new().parse(source);
        match message.as_ref().and_then(|message| Some(clean(&html_of(message)?, inline_images(message), Purpose::Quoting))) {
            Some(html) => html,
            None => self.to_html(&self.body(source).text),
        }
    }

    fn attachment(&self, source: &[u8], index: u32) -> Option<File> {
        let message = MessageParser::new().parse(source)?;
        let part = message.root().attachments().nth(index as usize)?;
        Some(File { name: name_of(&part, index), media_type: media_type_of(&part), content: content_of(&part).into_owned() })
    }

    fn build(&self, message: &OutgoingMessage) -> Result<Vec<u8>> {
        let from = mailbox(&message.from)?;
        let message_id = format!("<{}@{}>", uuid::Uuid::new_v4(), from.email.domain());
        // Who gets the message is decided when it is sent, so this envelope is never used.
        let envelope = lettre::address::Envelope::new(Some(from.email.clone()), vec![from.email.clone()]).map_err(invalid)?;
        let mut builder = lettre::Message::builder().envelope(envelope).from(from).subject(&message.subject).message_id(Some(message_id)).date_now();
        for recipient in &message.to {
            builder = builder.to(mailbox(recipient)?);
        }
        for recipient in &message.cc {
            builder = builder.cc(mailbox(recipient)?);
        }
        if let Some(last) = message.references.last() {
            builder = builder.in_reply_to(format!("<{last}>")).references(message.references.iter().map(|id| format!("<{id}>")).collect::<Vec<_>>().join(" "));
        }

        let body = body_part(message)?;
        let built = if message.files.is_empty() {
            builder.multipart(body)
        } else {
            let mut mixed = MultiPart::mixed().multipart(body);
            for file in &message.files {
                mixed = mixed.singlepart(OutgoingAttachment::new(file.name.clone()).body(file.content.clone(), content_type(&file.media_type)));
            }
            builder.multipart(mixed)
        };
        Ok(built.map_err(invalid)?.formatted())
    }

    fn sanitize(&self, html: &str) -> String {
        clean(html, InlineImages::default(), Purpose::Reading)
    }

    fn to_text(&self, html: &str) -> String {
        html_to_text(html)
    }

    fn to_html(&self, text: &str) -> String {
        let html = text_to_html(text);
        // the converter writes a whole document, of which only the content is wanted
        let body = html.split_once("<body>").map_or(html.as_str(), |(_, rest)| rest);
        body.split_once("</body>").map_or(body, |(content, _)| content).to_owned()
    }
}

// ---- reading ----

fn envelope_of(message: &Message<'_>, received_at: i64) -> Envelope {
    let headers = message.root().headers();
    let mut references: Vec<String> = headers.references().into_iter().flat_map(|ids| ids.iter()).map(str::to_owned).collect();
    for id in headers.in_reply_to().into_iter().flat_map(|ids| ids.iter()) {
        if !references.iter().any(|known| known == id) {
            references.push(id.to_owned());
        }
    }
    Envelope {
        message_id: headers.message_id().map(str::to_owned),
        references,
        from: addresses(headers.from()).into_iter().next(),
        reply_to: addresses(headers.reply_to()),
        to: addresses(headers.to()),
        cc: addresses(headers.cc()),
        subject: headers.subject().unwrap_or_default().trim().to_owned(),
        date: headers.date().map(|date| date.to_timestamp()).filter(|date| *date > 0).unwrap_or(received_at),
    }
}

fn addresses(list: Option<AddressList<'_>>) -> Vec<EmailAddress> {
    list.into_iter().flat_map(|list| list.mailboxes()).filter_map(|mailbox| Some(EmailAddress::new(mailbox.name(), mailbox.address()?))).collect()
}

fn preview_of(text: &str) -> String {
    let written = text.lines().map(str::trim).filter(|line| !line.starts_with('>') && *line != "--");
    let words = written.flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ");
    words.chars().take(PREVIEW_LENGTH).collect()
}

fn html_of(message: &Message<'_>) -> Option<String> {
    let parts: Vec<_> = message.root().html_body().filter(|part| matches!(part.kind(), PartKind::Html)).filter_map(|part| part.text()).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

/// The attachments worth listing: pictures the text shows already are not.
fn attachments_of(message: &Message<'_>) -> Vec<Attachment> {
    let html = html_of(message).unwrap_or_default();
    let ends = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>');
    let shown: HashSet<&str> = html.split("cid:").skip(1).filter_map(|rest| rest.split(ends).next()).collect();
    let is_shown = |part: &MessagePart<'_>| part.content_id().is_some_and(|id| shown.contains(bare(id)));
    (0..)
        .zip(message.root().attachments())
        .filter(|(_, part)| !is_shown(part))
        .map(|(index, part)| Attachment {
            index,
            name: name_of(&part, index),
            media_type: media_type_of(&part),
            size: u32::try_from(content_of(&part).len()).unwrap_or(u32::MAX),
        })
        .collect()
}

fn content_of<'m>(part: &MessagePart<'m>) -> Cow<'m, [u8]> {
    match part.nested() {
        Some(message) => Cow::Borrowed(message.source_bytes()),
        None => part.decoded(),
    }
}

fn name_of(part: &MessagePart<'_>, index: u32) -> String {
    let subject = || part.nested().map(|message| format!("{}.eml", message.headers().subject().unwrap_or("Nachricht")));
    let name = part.attachment_name().map(str::to_owned).or_else(subject).unwrap_or_else(|| format!("Anhang {}", index + 1));
    // the sender chose the name, and it must stay a name: no folders, nothing Windows cannot store
    file_name(&name, index)
}

/// Makes a file name of what the sender wrote: one Windows can store, whose ending the reader sees.
fn file_name(name: &str, index: u32) -> String {
    const LONGEST: usize = 120;
    const DEVICES: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];
    // these turn the writing direction or are invisible: "rechnung\u{202E}fdp.exe" reads as "rechnungexe.pdf"
    let is_hidden = |c: char| matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
    let clean: String = name.chars().filter(|c| !is_hidden(*c)).map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(['.', ' ']);
    if clean.is_empty() {
        return format!("Anhang {}", index + 1);
    }
    let stem = clean.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    let is_port = |port: &str| stem.strip_prefix(port).is_some_and(|number| number.chars().count() == 1 && !number.starts_with('0'));
    let clean = if DEVICES.contains(&stem.as_str()) || is_port("com") || is_port("lpt") { format!("_{clean}") } else { clean.to_owned() };
    let length = clean.chars().count();
    if length <= LONGEST {
        return clean;
    }
    let start: String = clean.chars().take(LONGEST / 2).collect();
    let end: String = clean.chars().skip(length - LONGEST / 2).collect();
    format!("{start}…{end}")
}

fn media_type_of(part: &MessagePart<'_>) -> String {
    part.content_type().map_or_else(
        || "application/octet-stream".to_owned(),
        |content_type| format!("{}/{}", content_type.ctype(), content_type.subtype().unwrap_or("octet-stream")).to_lowercase(),
    )
}

fn bare(content_id: &str) -> &str {
    content_id.trim().trim_start_matches('<').trim_end_matches('>')
}

/// Pictures sent along with the HTML, as data URLs by their Content-ID.
#[derive(Default)]
struct InlineImages {
    /// And whether the HTML has shown them yet.
    urls: HashMap<String, (String, AtomicBool)>,
    repeated: AtomicUsize,
}

impl InlineImages {
    /// Every place that shows a picture holds its own copy, and a small message can have thousands of places for a large one.
    const MOST_REPEATED: usize = 16 << 20;

    fn place(&self, id: &str) -> Option<String> {
        let (url, is_shown) = self.urls.get(id)?;
        let is_repeated = is_shown.swap(true, Ordering::Relaxed);
        let fits = !is_repeated || self.repeated.fetch_add(url.len(), Ordering::Relaxed) + url.len() <= Self::MOST_REPEATED;
        fits.then(|| url.clone())
    }
}

fn inline_images(message: &Message<'_>) -> InlineImages {
    let urls = message
        .parts()
        .filter_map(|part| {
            let media_type = media_type_of(&part);
            let id = bare(part.content_id()?).to_owned();
            media_type
                .starts_with("image/")
                .then(|| (id, (format!("data:{media_type};base64,{}", BASE64_STANDARD.encode(part.decoded())), AtomicBool::new(false))))
        })
        .collect();
    InlineImages { urls, repeated: AtomicUsize::new(0) }
}

// ---- making HTML safe ----

#[derive(Clone, Copy, PartialEq)]
enum Purpose {
    /// Alone in a frame, where the sender's rules reach nothing else.
    Reading,
    /// Below the user's own text, in a message that other programs show. What the sender wrote must not change that text.
    Quoting,
}

/// What a quoted element may set for itself. Nothing here moves it out of its place.
const QUOTED_LOOKS: &[&str] = &[
    "background",
    "background-color",
    "border",
    "border-bottom",
    "border-collapse",
    "border-color",
    "border-left",
    "border-radius",
    "border-right",
    "border-spacing",
    "border-style",
    "border-top",
    "border-width",
    "color",
    "direction",
    "display",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "height",
    "letter-spacing",
    "line-height",
    "list-style",
    "list-style-type",
    "max-height",
    "max-width",
    "min-width",
    "overflow",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "text-align",
    "text-decoration",
    "text-transform",
    "vertical-align",
    "white-space",
    "width",
    "word-break",
];

/// Keeps what a message needs for its looks. Scripts, forms and frames go, and with them everything that acts by itself.
/// The view adds a second fence: a frame without scripts and with its own content policy.
fn clean(html: &str, images: InlineImages, purpose: Purpose) -> String {
    const LAYOUT: &[&str] =
        &["align", "background", "bgcolor", "border", "cellpadding", "cellspacing", "color", "dir", "face", "height", "size", "style", "valign", "width"];
    if is_too_deep(html) {
        return Mime.to_html(&html_to_text(html));
    }
    let mut cleaner = ammonia::Builder::default();
    match purpose {
        Purpose::Reading => cleaner.add_tags(["style"]).add_generic_attributes(["class"]).clean_content_tags(["script", "title"].into()),
        Purpose::Quoting => cleaner.clean_content_tags(["script", "style", "title"].into()).filter_style_properties(QUOTED_LOOKS.iter().copied().collect()),
    };
    cleaner
        .add_tags(["font"])
        .add_generic_attributes(LAYOUT)
        .add_tag_attributes("blockquote", ["type"])
        .url_schemes(["cid", "data", "http", "https", "mailto", "tel"].into())
        .url_relative(ammonia::UrlRelative::Deny)
        .attribute_filter(move |element, attribute, value| {
            if !matches!(attribute, "href" | "src" | "background" | "cite") {
                return Some(Cow::Borrowed(value));
            }
            let Some((scheme, rest)) = value.split_once(':') else { return Some(Cow::Borrowed(value)) };
            // browsers read "DATA:", " data:" and "da\nta:" as the same scheme
            let scheme: String = scheme.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
            match scheme.to_ascii_lowercase().as_str() {
                "cid" => images.place(rest).map(Cow::Owned),
                "data" => (element == "img" && rest.starts_with("image/")).then_some(Cow::Borrowed(value)),
                _ => Some(Cow::Borrowed(value)),
            }
        })
        .clean(html)
        .to_string()
}

/// Whether elements lie deeper in each other than browsers go. The cleaner's time grows with the square of the depth.
fn is_too_deep(html: &str) -> bool {
    const DEEPEST: usize = 512;
    /// An end inside a comment or an attribute ends nothing, so the depth counted here can be too small. This limits the
    /// time if none of the ends were real: the cleaner looks through all open elements for each tag.
    const MOST_WORK: usize = 2_000_000_000;
    /// They hold nothing, or end by themselves where the next one starts.
    const FLAT: &[&str] = &[
        "area", "base", "br", "col", "dd", "dt", "embed", "hr", "img", "input", "li", "link", "meta", "option", "p", "source", "tbody", "td", "tfoot", "th",
        "thead", "tr", "track", "wbr",
    ];
    let mut open: HashMap<String, usize> = HashMap::new();
    let mut depth = 0;
    let (mut tags, mut starts) = (0_usize, 0_usize);
    for tag in html.split('<').skip(1) {
        tags += 1;
        let (is_end, tag) = tag.strip_prefix('/').map_or((false, tag), |tag| (true, tag));
        let name = tag.split(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>').next().unwrap_or_default().to_ascii_lowercase();
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || FLAT.contains(&name.as_str()) {
            continue;
        }
        let count = open.entry(name).or_default();
        if !is_end {
            *count += 1;
            depth += 1;
            starts += 1;
        } else if *count > 0 {
            // an end without a start closes nothing
            *count -= 1;
            depth -= 1;
        }
        if depth > DEEPEST {
            return true;
        }
    }
    tags.saturating_mul(starts) > MOST_WORK
}

/// Rather says so once too often: the view blocks them either way, and only this tells the user. Expects cleaned HTML.
fn has_remote_images(html: &str) -> bool {
    let html = html.to_lowercase();
    let after = |start: &'static str, end: &'static str| html.split(start).skip(1).filter_map(move |rest| rest.split_once(end)).map(|(inside, _)| inside);
    let is_remote = |css: &str| {
        let css = without_escapes(&css.replace("&quot;", "\"")).to_lowercase();
        let is_own = |target: &str| {
            let target = target.trim_start_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'');
            ["data:", "cid:", "#"].iter().any(|own| target.starts_with(own))
        };
        css.contains("@import") || css.contains("image-set(") || css.split("url(").skip(1).any(|target| !is_own(target))
    };
    ["src=\"http", "background=\"http"].iter().any(|sign| html.contains(sign)) || after("style=\"", "\"").chain(after("<style", "</style")).any(is_remote)
}

/// Reads the escapes of CSS, which can hide a word: `\\75 rl(` is `url(`.
fn without_escapes(css: &str) -> String {
    let mut result = String::with_capacity(css.len());
    let mut rest = css;
    while let Some((before, escaped)) = rest.split_once('\\') {
        result.push_str(before);
        let digits = escaped.bytes().take(6).take_while(u8::is_ascii_hexdigit).count();
        rest = &escaped[digits..];
        if let Ok(code) = u32::from_str_radix(&escaped[..digits], 16) {
            result.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            rest = rest.strip_prefix(|c: char| c.is_ascii_whitespace()).unwrap_or(rest);
        }
    }
    result.push_str(rest);
    result
}

// ---- writing ----

fn body_part(message: &OutgoingMessage) -> Result<MultiPart> {
    let text = SinglePart::plain(message.text.clone());
    let Some(html) = &message.html else {
        return Ok(MultiPart::mixed().singlepart(text));
    };
    let (html, images) = detach_images(html);
    let html = SinglePart::html(format!("<!doctype html><html><head><meta charset=\"utf-8\"></head><body>{html}</body></html>"));
    let alternative = MultiPart::alternative().singlepart(text);
    if images.is_empty() {
        return Ok(alternative.singlepart(html));
    }
    let mut related = MultiPart::related().singlepart(html);
    for (id, media_type, content) in images {
        related = related.singlepart(OutgoingAttachment::new_inline(id).body(content, content_type(&media_type)));
    }
    Ok(alternative.multipart(related))
}

/// Many mail programs do not show pictures written into the HTML, so they travel as parts of their own.
fn detach_images(html: &str) -> (String, Vec<(String, String, Vec<u8>)>) {
    const START: &str = "src=\"data:";
    let mut images = Vec::new();
    let mut result = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((before, after)) = rest.split_once(START) {
        result.push_str(before);
        let decoded = after.split_once('"').and_then(|(url, tail)| {
            let (media_type, data) = url.split_once(";base64,")?;
            Some((media_type, BASE64_STANDARD.decode(data).ok()?, tail))
        });
        if let Some((media_type, content, tail)) = decoded {
            let id = format!("{}@depesche", uuid::Uuid::new_v4());
            result.push_str(&format!("src=\"cid:{id}\""));
            images.push((id, media_type.to_owned(), content));
            rest = tail;
        } else {
            result.push_str(START);
            rest = after;
        }
    }
    result.push_str(rest);
    (result, images)
}

fn mailbox(address: &EmailAddress) -> Result<Mailbox> {
    let email = address.address.parse().map_err(|_| Error::InvalidAddress(address.address.clone()))?;
    Ok(Mailbox::new(address.name.clone(), email))
}

fn content_type(media_type: &str) -> ContentType {
    ContentType::parse(media_type).unwrap_or_else(|_| ContentType::parse("application/octet-stream").expect("a valid media type"))
}

fn invalid(error: lettre::error::Error) -> Error {
    Error::Refused(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_shows_its_ending_and_can_be_stored() {
        for (sent, stored) in [
            ("Rechnung 2026.pdf", "Rechnung 2026.pdf"),
            ("rechnung\u{202E}fdp.exe", "rechnungfdp.exe"),
            ("bild.jpg                                        .exe", "bild.jpg .exe"),
            ("..\\..\\start.bat", "_.._start.bat"),
            ("aux.txt", "_aux.txt"),
            ("...", "Anhang 1"),
        ] {
            assert_eq!(file_name(sent, 0), stored);
        }
        let long = file_name(&format!("{}.exe", "a".repeat(500)), 0);
        assert!(long.ends_with(".exe") && long.chars().count() < 130);
    }

    #[test]
    fn cleaning_leaves_no_way_around() {
        let clean = |html: &str| clean(html, InlineImages::default(), Purpose::Reading);
        for link in ["data:text/html,x", " DATA:text/html,x", "da\nta:text/html,x", "javascript:x", "java\tscript:x"] {
            assert!(!clean(&format!(r#"<a href="{link}">x</a>"#)).contains(":text"), "{link}");
            assert!(!clean(&format!(r#"<a href="{link}">x</a>"#)).contains("script"), "{link}");
        }
        assert!(clean(r#"<img src="data:image/png;base64,AA">"#).contains("data:image/png"));

        // far more than browsers nest, and enough to keep the cleaner busy for a minute
        let nested = clean(&format!("{}text", "<div>".repeat(200_000)));
        assert!(nested.contains("text") && !nested.contains("<div><div>"));
        let table = format!("<table>{}</table>", "<tr><td>cell<p>text<br>".repeat(5_000));
        assert!(clean(&table).contains("<td>"));
    }

    #[test]
    fn remote_pictures_are_noticed() {
        let is_noticed = |html: &str| has_remote_images(&clean(html, InlineImages::default(), Purpose::Reading));
        for html in [
            r#"<img src="https://x.test/a.png">"#,
            r#"<p style="background: url( 'https://x.test/a.png')">"#,
            r#"<p style="background: \75 rl(//x.test/a.png)">"#,
            r#"<style>@import "https://x.test/a.css";</style>"#,
        ] {
            assert!(is_noticed(html), "{html}");
        }
        for html in [
            r#"<p>url(https://x.test) C:\temp</p>"#,
            r#"<style>v\:* { behavior: url(#default#VML) }</style>"#,
            r#"<p style="background: url(data:image/png,x)">"#,
        ] {
            assert!(!is_noticed(html), "{html}");
        }
    }

    /// A small message must not become gigabytes, and one that shows its logo a few times keeps it.
    #[test]
    fn a_repeated_picture_stays_within_bounds() {
        let message = |size: usize, places: usize| {
            let places = "<img src=\"cid:a\">".repeat(places);
            let picture = BASE64_STANDARD.encode(vec![0; size]);
            format!(
                "MIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=b\r\n\r\n--b\r\nContent-Type: text/html\r\n\r\n{places}\r\n--b\r\nContent-Type: image/png\r\nContent-ID: <a>\r\nContent-Transfer-Encoding: base64\r\n\r\n{picture}\r\n--b--\r\n"
            )
        };
        let html = |size, places| Mime.body(message(size, places).as_bytes()).html.unwrap();
        assert!(html(1 << 20, 5_000).len() < 20 << 20);
        assert_eq!(html(1_000, 40).matches("data:image/png").count(), 40);
    }

    #[test]
    fn a_quote_leaves_the_answer_alone() {
        let source =
            b"Content-Type: text/html\r\n\r\n<style>p { display: none }</style><p class=x style=\"color: red; position: fixed; margin: -9em\">text</p>";
        let quote = Mime.quote(source);
        assert!(quote.contains("text") && quote.contains("color"), "{quote}");
        for gone in ["display", "class", "position", "margin"] {
            assert!(!quote.contains(gone), "{quote}");
        }
        assert!(Mime.quote(b"Subject: a\r\n\r\n1 < 2").contains("1 &lt; 2"));
    }

    /// Otherwise one message could keep the cleaner busy for hours.
    #[test]
    fn ends_that_end_nothing_do_not_hide_the_depth() {
        assert!(is_too_deep(&"<div><!--</div>-->".repeat(100_000)));
        assert!(!is_too_deep(&"<div>text</div>".repeat(20_000)));
    }
}
