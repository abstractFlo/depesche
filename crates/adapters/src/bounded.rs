use std::io::{Error, Result};
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// The IMAP library keeps whatever a server sends until an answer is complete, so a server could fill the memory.
#[derive(Clone, Copy, Debug)]
struct Limits {
    /// The numbers of all messages in a folder come in one line.
    line: usize,
    /// One message. Providers take 25 to 150 MB.
    literal: usize,
    /// Everything that answers one command.
    answer: usize,
}

const LIMITS: Limits = Limits { line: 16 << 20, literal: 256 << 20, answer: 1 << 30 };

/// A line that ends with `{123}` is followed by that many bytes of any kind.
#[derive(Clone, Copy, Debug)]
enum Announced {
    Nothing,
    Digits(usize),
    Size(usize),
}

/// A connection that breaks when the server sends more than an answer can need.
#[derive(Debug)]
pub struct Bounded<T> {
    inner: T,
    limits: Limits,
    answer: usize,
    line: usize,
    literal: usize,
    announced: Announced,
}

impl<T> Bounded<T> {
    pub fn new(inner: T) -> Self {
        Self { inner, limits: LIMITS, answer: 0, line: 0, literal: 0, announced: Announced::Nothing }
    }

    pub fn into_inner(self) -> T {
        self.inner
    }

    fn check(&mut self, mut received: &[u8]) -> Result<()> {
        self.answer += received.len();
        while !received.is_empty() {
            let content = self.literal.min(received.len());
            self.literal -= content;
            received = &received[content..];
            let Some((&byte, rest)) = received.split_first() else { break };
            received = rest;
            self.line += 1;
            self.announced = match (self.announced, byte) {
                (_, b'{') => Announced::Digits(0),
                (Announced::Digits(size), b'0'..=b'9') => Announced::Digits(size.saturating_mul(10).saturating_add(usize::from(byte - b'0'))),
                (Announced::Digits(size), b'}') => Announced::Size(size),
                (Announced::Size(size), b'\r') => Announced::Size(size),
                (Announced::Size(size), b'\n') => {
                    self.literal = size;
                    Announced::Nothing
                }
                _ => Announced::Nothing,
            };
            if byte == b'\n' {
                self.line = 0;
            }
            if self.line > self.limits.line || self.literal > self.limits.literal {
                return Err(Self::too_much());
            }
        }
        if self.answer > self.limits.answer { Err(Self::too_much()) } else { Ok(()) }
    }

    fn too_much() -> Error {
        Error::other("the server sends more than an answer can need")
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Bounded<T> {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<Result<()>> {
        let before = buffer.filled().len();
        ready!(Pin::new(&mut self.inner).poll_read(context, buffer))?;
        Poll::Ready(self.check(&buffer.filled()[before..]))
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Bounded<T> {
    fn poll_write(mut self: Pin<&mut Self>, context: &mut Context<'_>, content: &[u8]) -> Poll<Result<usize>> {
        // a new command
        self.answer = 0;
        Pin::new(&mut self.inner).poll_write(context, content)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Too strict, and a mailbox would never load again.
    #[test]
    fn only_what_no_answer_needs_is_refused() {
        let accepts = |answer: &str| {
            let mut connection = Bounded { limits: Limits { line: 20, literal: 50, answer: 200 }, ..Bounded::new(()) };
            // however the network cuts it
            answer.as_bytes().chunks(3).all(|part| connection.check(part).is_ok())
        };
        let message = format!("* FETCH {{40}}\r\n{})\r\n", "x".repeat(40));
        assert!(accepts(&message.repeat(3)));
        assert!(accepts(&"* 1 {5} EXISTS\r\n".repeat(10)));
        assert!(!accepts(&message.repeat(5)));
        assert!(!accepts(&"x".repeat(30)));
        assert!(!accepts("* FETCH {51}\r\n"));
    }
}
