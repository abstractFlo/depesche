use std::fmt::Debug;
use std::time::Duration;

use async_imap::error::StatusResponse;
use async_imap::extensions::idle::IdleResponse;
use async_imap::types::{Fetch, Flag, Name, NameAttribute};
use async_imap::{Client, Session};
use async_trait::async_trait;
use base64::Engine;
use base64::prelude::BASE64_STANDARD_NO_PAD;
use depesche_application::ports::{FetchedMessage, FlagChange, Flags, MailServer, MailSession, OpenedFolder, RemoteFolder, Watch};
use depesche_application::{Error, Result};
use depesche_domain::account::{AccountProfile, Security};
use depesche_domain::folder::FolderRole;
use futures::TryStreamExt;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio::time::{Instant, timeout};

use crate::bounded::Bounded;
use crate::tls::encrypt;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Long enough for one large message over a slow line.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(180);
/// Servers end an IDLE after 30 minutes, and routers forget silent connections earlier than that.
const IDLE_RENEWAL: Duration = Duration::from_secs(9 * 60);

trait Connection: AsyncRead + AsyncWrite + Unpin + Debug + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Debug + Send> Connection for T {}
type Stream = Box<dyn Connection>;

pub struct Imap;

#[async_trait]
impl MailServer for Imap {
    async fn connect(&self, account: &AccountProfile, password: &str) -> Result<Box<dyn MailSession>> {
        let session = timeout(CONNECT_TIMEOUT, sign_in(account, password)).await.map_err(|_| timed_out())??;
        Ok(Box::new(session))
    }
}

async fn sign_in(account: &AccountProfile, password: &str) -> Result<ImapSession> {
    let server = &account.incoming;
    let tcp = TcpStream::connect((server.host.as_str(), server.port)).await.map_err(|error| Error::Network(error.to_string()))?;
    let client = match server.security {
        Security::Tls => greeted(Box::new(Bounded::new(encrypt(tcp, &server.host).await?))).await?,
        Security::None => greeted(Box::new(Bounded::new(tcp))).await?,
        Security::StartTls => {
            let mut plain = Client::new(Bounded::new(tcp));
            read_greeting(&mut plain).await?;
            plain.run_command_and_check_ok("STARTTLS", None).await.map_err(failed)?;
            Client::new(Box::new(Bounded::new(encrypt(plain.into_inner().into_inner(), &server.host).await?)) as Stream)
        }
    };
    let mut session = client.login(&server.username, password).await.map_err(|(error, _)| match error {
        async_imap::error::Error::No(reason) | async_imap::error::Error::Bad(reason) => Error::Authentication(server_text(&reason)),
        error => failed(error),
    })?;
    let capabilities = session.capabilities().await.map_err(failed)?;
    let (can_move, can_idle, has_uidplus) = (capabilities.has_str("MOVE"), capabilities.has_str("IDLE"), capabilities.has_str("UIDPLUS"));
    Ok(ImapSession { session: Some(session), can_move, can_idle, has_uidplus })
}

async fn greeted(stream: Stream) -> Result<Client<Stream>> {
    let mut client = Client::new(stream);
    read_greeting(&mut client).await?;
    Ok(client)
}

async fn read_greeting<T: AsyncRead + AsyncWrite + Unpin + Debug + Send>(client: &mut Client<T>) -> Result<()> {
    match client.read_response().await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(Error::Network("the server closed the connection".to_owned())),
        Err(error) => Err(Error::Network(error.to_string())),
    }
}

struct ImapSession {
    /// Away only while it idles, or for good when that failed.
    session: Option<Session<Stream>>,
    can_move: bool,
    can_idle: bool,
    has_uidplus: bool,
}

impl ImapSession {
    fn session(&mut self) -> Result<&mut Session<Stream>> {
        self.session.as_mut().ok_or_else(|| Error::Network("the connection was lost".to_owned()))
    }
}

/// Runs a command with a time limit and tells its errors apart.
async fn run<T>(command: impl Future<Output = async_imap::error::Result<T>>) -> Result<T> {
    timeout(COMMAND_TIMEOUT, command).await.map_err(|_| timed_out())?.map_err(failed)
}

#[async_trait]
impl MailSession for ImapSession {
    async fn folders(&mut self) -> Result<Vec<RemoteFolder>> {
        let session = self.session()?;
        let names: Vec<Name> = run(async { session.list(Some(""), Some("*")).await?.try_collect().await }).await?;
        let mut folders: Vec<_> = names.iter().filter(|name| !name.attributes().contains(&NameAttribute::NoSelect)).map(describe).collect();
        // a role belongs to one folder: the one with the best reason for it
        let mut taken = Vec::new();
        for best in [Reason::Server, Reason::Name, Reason::PrefixedName] {
            for (folder, reason) in &mut folders {
                if *reason == best && folder.role != FolderRole::Other {
                    if taken.contains(&folder.role) { folder.role = FolderRole::Other } else { taken.push(folder.role) }
                }
            }
        }
        let mut folders: Vec<_> = folders.into_iter().map(|(folder, _)| folder).collect();
        folders.sort_by_key(|folder| (position(folder.role), folder.remote_name.to_lowercase()));
        Ok(folders)
    }

    async fn open(&mut self, folder: &str) -> Result<OpenedFolder> {
        let session = self.session()?;
        let mailbox = run(session.select(folder)).await?;
        Ok(OpenedFolder { uid_validity: mailbox.uid_validity.unwrap_or_default(), accepts_keywords: mailbox.permanent_flags.contains(&Flag::MayCreate) })
    }

    async fn create_folder(&mut self, folder: &str) -> Result<()> {
        let session = self.session()?;
        run(session.create(folder)).await?;
        // other programs show only folders that are subscribed to; this one shows it either way
        match self.set_subscribed(folder, true).await {
            Err(Error::Refused(_)) => Ok(()),
            result => result,
        }
    }

    async fn set_subscribed(&mut self, folder: &str, on: bool) -> Result<()> {
        let session = self.session()?;
        if on { run(session.subscribe(folder)).await } else { run(session.unsubscribe(folder)).await }
    }

    async fn delete_folder(&mut self, folder: &str) -> Result<()> {
        let session = self.session()?;
        run(session.delete(folder)).await
    }

    async fn uids(&mut self) -> Result<Vec<u32>> {
        let session = self.session()?;
        Ok(run(session.uid_search("ALL")).await?.into_iter().collect())
    }

    async fn message_ids(&mut self, uids: &[u32]) -> Result<Vec<(u32, String)>> {
        let session = self.session()?;
        let fetched: Vec<Fetch> = run(async { session.uid_fetch(uid_set(uids), "(UID ENVELOPE)").await?.try_collect().await }).await?;
        let message_id = |fetch: &Fetch| Some(String::from_utf8_lossy(fetch.envelope()?.message_id.as_deref()?).trim().trim_matches(['<', '>']).to_owned());
        Ok(fetched.iter().filter_map(|fetch| Some((fetch.uid?, message_id(fetch)?))).collect())
    }

    async fn fetch(&mut self, uids: &[u32]) -> Result<Vec<FetchedMessage>> {
        let session = self.session()?;
        let mut stream = run(session.uid_fetch(uid_set(uids), "(UID FLAGS INTERNALDATE BODY.PEEK[])")).await?;
        let mut messages = Vec::new();
        // the limit is for each message, not for all of them together
        let problem = loop {
            match run(stream.try_next()).await {
                Ok(Some(fetch)) => messages.extend(message_of(&fetch)),
                Ok(None) => break None,
                Err(error) => break Some(error),
            }
        };
        drop(stream);
        match problem {
            None => Ok(messages),
            Some(error) if messages.is_empty() => Err(error),
            Some(_) => {
                // what arrived is kept, and the next command reports the lost connection
                self.session = None;
                Ok(messages)
            }
        }
    }

    async fn flags(&mut self, first: u32, last: u32) -> Result<Vec<(u32, Flags)>> {
        let session = self.session()?;
        let fetched: Vec<Fetch> = run(async { session.uid_fetch(format!("{first}:{last}"), "(UID FLAGS)").await?.try_collect().await }).await?;
        Ok(fetched.iter().filter_map(|fetch| Some((fetch.uid?, flags_of(fetch)))).collect())
    }

    async fn set_flag(&mut self, uid: u32, change: &FlagChange) -> Result<()> {
        let (name, on) = match change {
            FlagChange::Seen(on) => ("\\Seen", *on),
            FlagChange::Flagged(on) => ("\\Flagged", *on),
            FlagChange::Answered => ("\\Answered", true),
            FlagChange::Keyword { name, on } => (name.as_str(), *on),
        };
        self.store(&uid.to_string(), &format!("{}FLAGS ({name})", if on { '+' } else { '-' })).await
    }

    async fn move_to(&mut self, uids: &[u32], folder: &str) -> Result<()> {
        let set = uid_set(uids);
        let can_move = self.can_move;
        let session = self.session()?;
        if can_move {
            return run(session.uid_mv(&set, folder)).await;
        }
        run(session.uid_copy(&set, folder)).await?;
        self.remove(uids).await
    }

    async fn delete(&mut self, uids: &[u32]) -> Result<()> {
        self.remove(uids).await
    }

    async fn append(&mut self, folder: &str, source: &[u8]) -> Result<()> {
        let session = self.session()?;
        run(session.append(folder, Some("(\\Seen)"), None, source)).await
    }

    async fn find(&mut self, message_id: &str) -> Result<Option<u32>> {
        if message_id.contains(|c: char| c.is_control() || c == '"' || c == '\\') {
            return Ok(None);
        }
        let session = self.session()?;
        let found: Vec<u32> = run(session.uid_search(format!("HEADER Message-ID \"{message_id}\""))).await?.into_iter().collect();
        if found.is_empty() {
            return Ok(None);
        }
        // the search also finds longer Message-IDs that contain this one
        Ok(self.message_ids(&found).await?.into_iter().filter(|(_, id)| id == message_id).map(|(uid, _)| uid).max())
    }

    async fn watch(&mut self, inbox: &str, call: &Notify, limit: Duration) -> Result<Watch> {
        if !self.can_idle {
            return Ok(tokio::select! {
                () = call.notified() => Watch::Called,
                () = tokio::time::sleep(limit) => Watch::TimedOut,
            });
        }
        self.open(inbox).await?;
        let end = Instant::now() + limit;
        loop {
            let remaining = end.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(Watch::TimedOut);
            }
            let mut idle = self.session.take().ok_or_else(|| Error::Network("the connection was lost".to_owned()))?.idle();
            run(idle.init()).await?;
            let outcome = {
                // dropping `interrupt` would end the wait at once
                let (news, _interrupt) = idle.wait_with_timeout(remaining.min(IDLE_RENEWAL));
                tokio::select! {
                    response = news => match response.map_err(failed)? {
                        IdleResponse::NewData(_) => Some(Watch::News),
                        IdleResponse::Timeout => None,
                        IdleResponse::ManualInterrupt => return Err(Error::Network("the connection was lost".to_owned())),
                    },
                    () = call.notified() => Some(Watch::Called),
                }
            };
            self.session = Some(run(idle.done()).await?);
            if let Some(outcome) = outcome {
                return Ok(outcome);
            }
        }
    }
}

impl ImapSession {
    async fn remove(&mut self, uids: &[u32]) -> Result<()> {
        let set = uid_set(uids);
        if self.has_uidplus {
            self.store(&set, "+FLAGS (\\Deleted)").await?;
            let session = self.session()?;
            return run(async { session.uid_expunge(&set).await?.try_collect::<Vec<_>>().await }).await.map(drop);
        }
        // EXPUNGE takes every marked message, so those another program marked lose their mark for that moment
        let session = self.session()?;
        let others: Vec<u32> = run(session.uid_search("DELETED")).await?.into_iter().filter(|uid| !uids.contains(uid)).collect();
        if !others.is_empty() {
            self.store(&uid_set(&others), "-FLAGS (\\Deleted)").await?;
        }
        self.store(&set, "+FLAGS (\\Deleted)").await?;
        let session = self.session()?;
        run(async { session.expunge().await?.try_collect::<Vec<_>>().await }).await?;
        if !others.is_empty() {
            self.store(&uid_set(&others), "+FLAGS (\\Deleted)").await?;
        }
        Ok(())
    }

    async fn store(&mut self, uids: &str, query: &str) -> Result<()> {
        let session = self.session()?;
        run(async { session.uid_store(uids, query).await?.try_collect::<Vec<_>>().await }).await?;
        Ok(())
    }
}

fn message_of(fetch: &Fetch) -> Option<FetchedMessage> {
    Some(FetchedMessage {
        uid: fetch.uid?,
        flags: flags_of(fetch),
        received_at: fetch.internal_date().map_or(0, |date| date.timestamp().as_second()),
        source: fetch.body()?.to_vec(),
    })
}

fn uid_set(uids: &[u32]) -> String {
    uids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

/// Why a folder is taken for the trash, the archive and so on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reason {
    /// The server says so.
    Server,
    Name,
    /// Its name without an "INBOX." that is only part of the name.
    PrefixedName,
}

/// What to show for a folder, and what its role comes from.
fn describe(name: &Name) -> (RemoteFolder, Reason) {
    let remote_name = name.name().to_owned();
    let readable = decode_name(&remote_name).unwrap_or_else(|| remote_name.clone());
    let mut path: Vec<&str> = match name.delimiter() {
        Some(delimiter) if !delimiter.is_empty() => readable.split(delimiter).collect(),
        _ => vec![&readable],
    };
    // some servers put every folder below the inbox, which says nothing to the user
    if path.len() > 1 && path[0].eq_ignore_ascii_case("INBOX") {
        path.remove(0);
    }
    // other programs write "INBOX.Trash" even where the dot separates nothing, as at goneo
    let unprefixed = if path.len() == 1 { without_inbox(path[0]) } else { None };
    if let Some(rest) = unprefixed {
        path[0] = rest;
    }
    let depth = u32::try_from(path.len() - 1).unwrap_or_default();
    let own_name = path.last().copied().unwrap_or_default().to_owned();

    let special = name.attributes().iter().find_map(|attribute| match attribute {
        NameAttribute::Drafts => Some(FolderRole::Drafts),
        NameAttribute::Sent => Some(FolderRole::Sent),
        NameAttribute::Archive => Some(FolderRole::Archive),
        NameAttribute::Junk => Some(FolderRole::Junk),
        NameAttribute::Trash => Some(FolderRole::Trash),
        NameAttribute::All => Some(FolderRole::All),
        _ => None,
    });
    let role = if remote_name.eq_ignore_ascii_case("INBOX") {
        FolderRole::Inbox
    } else {
        special.unwrap_or_else(|| match FolderRole::from_name(&own_name) {
            FolderRole::Inbox => FolderRole::Other,
            role if depth == 0 => role,
            _ => FolderRole::Other,
        })
    };
    let delimiter = name.delimiter().filter(|delimiter| !delimiter.is_empty()).map(str::to_owned);
    let reason = match unprefixed {
        _ if special.is_some() || role == FolderRole::Inbox => Reason::Server,
        Some(_) => Reason::PrefixedName,
        None => Reason::Name,
    };
    (RemoteFolder { remote_name, delimiter, name: own_name, depth, role }, reason)
}

fn without_inbox(name: &str) -> Option<&str> {
    let (inbox, rest) = name.split_at_checked("INBOX.".len())?;
    (inbox.eq_ignore_ascii_case("INBOX.") && !rest.is_empty()).then_some(rest)
}

/// Reads modified UTF-7 (RFC 3501, 5.1.3). `None` for a name that is none: servers and other clients get it wrong.
fn decode_name(name: &str) -> Option<String> {
    let mut readable = String::new();
    let mut rest = name;
    while let Some((plain, after)) = rest.split_once('&') {
        let (encoded, tail) = after.split_once('-')?;
        readable.push_str(plain);
        if encoded.is_empty() {
            readable.push('&');
        } else {
            let bytes = BASE64_STANDARD_NO_PAD.decode(encoded.replace(',', "/")).ok()?;
            let (units, []) = bytes.as_chunks::<2>() else { return None };
            readable.push_str(&String::from_utf16(&units.iter().map(|unit| u16::from_be_bytes(*unit)).collect::<Vec<_>>()).ok()?);
        }
        rest = tail;
    }
    readable.push_str(rest);
    Some(readable)
}

fn position(role: FolderRole) -> u8 {
    match role {
        FolderRole::Inbox => 0,
        FolderRole::Drafts => 1,
        FolderRole::Sent => 2,
        FolderRole::Archive => 3,
        FolderRole::All => 4,
        FolderRole::Junk => 5,
        FolderRole::Trash => 6,
        FolderRole::Other => 7,
    }
}

fn flags_of(fetch: &Fetch) -> Flags {
    let mut flags = Flags::default();
    for flag in fetch.flags() {
        match flag {
            Flag::Seen => flags.seen = true,
            Flag::Flagged => flags.flagged = true,
            Flag::Answered => flags.answered = true,
            Flag::Custom(keyword) => flags.keywords.push(keyword.into_owned()),
            _ => {}
        }
    }
    flags
}

fn failed(error: async_imap::error::Error) -> Error {
    use async_imap::error::Error as Imap;
    match error {
        Imap::No(reason) | Imap::Bad(reason) => Error::Refused(server_text(&reason)),
        Imap::Validate(error) => Error::Refused(error.to_string()),
        error => Error::Network(error.to_string()),
    }
}

/// The server's own words, if it gave any.
fn server_text(reason: &StatusResponse) -> String {
    reason.information().map_or_else(|| reason.to_string(), str::to_owned)
}

fn timed_out() -> Error {
    Error::Network("the server takes too long to answer".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inbox_prefix_is_not_part_of_the_name() {
        assert_eq!(without_inbox("INBOX.Trash"), Some("Trash"));
        for whole in ["INBOX", "INBOX.", "Inboxen", "Entwürfe"] {
            assert_eq!(without_inbox(whole), None, "{whole}");
        }
    }

    #[test]
    fn folder_names_are_read_or_left_as_they_are() {
        assert_eq!(decode_name("Entw&APw-rfe").as_deref(), Some("Entwürfe"));
        assert_eq!(decode_name("Messe &- Events").as_deref(), Some("Messe & Events"));
        assert_eq!(decode_name("&2D3eAA-").as_deref(), Some("😀"));
        // written by programs that do not know the encoding
        for wrong in ["Q&A-Liste", "Q&A", "&2D0-", "&AA-", "&ü-"] {
            assert_eq!(decode_name(wrong), None, "{wrong}");
        }
    }
}
