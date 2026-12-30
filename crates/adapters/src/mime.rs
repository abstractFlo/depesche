use std::borrow::Cow;
use std::collections::HashMap;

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
        let html = html_of(&message).map(|html| clean(&html, inline_images(&message)));
        MessageBody {
            has_remote_images: html.as_deref().is_some_and(has_remote_images),
            html,
            text: message.root().text_bodies().collect::<Vec<_>>().join("\n"),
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
        clean(html, HashMap::new())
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
    let is_shown = |part: &MessagePart<'_>| part.content_id().is_some_and(|id| html.contains(&format!("cid:{}", bare(id))));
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
    let name: String = name.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    name.trim().trim_matches('.').to_owned()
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
fn inline_images(message: &Message<'_>) -> HashMap<String, String> {
    message
        .parts()
        .filter_map(|part| {
            let media_type = media_type_of(&part);
            let id = bare(part.content_id()?).to_owned();
            media_type.starts_with("image/").then(|| (id, format!("data:{media_type};base64,{}", BASE64_STANDARD.encode(part.decoded()))))
        })
        .collect()
}

// ---- making HTML safe ----

/// Keeps what a message needs for its looks. Scripts, forms and frames go, and with them everything that acts by itself.
/// The view adds a second fence: a frame without scripts and with its own content policy.
fn clean(html: &str, images: HashMap<String, String>) -> String {
    const LAYOUT: &[&str] = &[
        "align",
        "background",
        "bgcolor",
        "border",
        "cellpadding",
        "cellspacing",
        "class",
        "color",
        "dir",
        "face",
        "height",
        "size",
        "style",
        "valign",
        "width",
    ];
    ammonia::Builder::default()
        .add_tags(["font", "style"])
        .clean_content_tags(["script", "title"].into())
        .add_generic_attributes(LAYOUT)
        .add_tag_attributes("blockquote", ["type"])
        .url_schemes(["cid", "data", "http", "https", "mailto", "tel"].into())
        .url_relative(ammonia::UrlRelative::Deny)
        .attribute_filter(move |element, attribute, value| match value.split_once(':') {
            Some(("cid", id)) => images.get(id).map(|image| Cow::Owned(image.clone())),
            Some(("data", rest)) if attribute != "style" => (element == "img" && rest.starts_with("image/")).then_some(Cow::Borrowed(value)),
            _ => Some(Cow::Borrowed(value)),
        })
        .clean(html)
        .to_string()
}

fn has_remote_images(html: &str) -> bool {
    let html = html.to_lowercase();
    ["src=\"http", "background=\"http", "url(http", "url('http", "url(\"http", "url(&quot;http"].iter().any(|sign| html.contains(sign))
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
