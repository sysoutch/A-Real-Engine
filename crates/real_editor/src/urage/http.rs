//! Talks to a program on this computer over HTTP, and to nothing else.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::Value;

const CONNECT: Duration = Duration::from_secs(3);
/// No picture or model is larger.
const LARGEST: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Nobody answers at the address.
    NotThere,
    /// The connection ended before the answer did.
    Lost,
    TooLong,
    /// It answered, but with this problem.
    Refused(u16, String),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::NotThere => f.write_str("URage Now does not answer. Start it, then try again."),
            Self::Lost => f.write_str("URage Now stopped in the middle of its work."),
            Self::TooLong => f.write_str(
                "URage Now took too long. Look in its own window whether something is stuck.",
            ),
            Self::Refused(_, problem) => f.write_str(problem),
        }
    }
}

/// Where the program listens. Only addresses of this computer are allowed, as
/// pictures and descriptions of a game are nobody else's business.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    address: SocketAddr,
    host: String,
    token: Option<String>,
}

impl Server {
    pub fn new(address: &str, token: Option<String>) -> Result<Self, String> {
        let wrong = || {
            format!(
                "{address} is not an address on this computer. It looks like http://127.0.0.1:4782."
            )
        };
        let host = address.trim().trim_end_matches('/');
        let host = host.strip_prefix("http://").unwrap_or(host);
        let (name, port) = host.rsplit_once(':').ok_or_else(wrong)?;
        let port: u16 = port.parse().map_err(|_| wrong())?;
        let ip = match name {
            "127.0.0.1" | "localhost" => Ipv4Addr::LOCALHOST.into(),
            "[::1]" => Ipv6Addr::LOCALHOST.into(),
            _ => return Err(wrong()),
        };
        // A line break would begin another header.
        let token = token.filter(|token| token.chars().all(|c| c.is_ascii_graphic()));
        Ok(Self {
            address: SocketAddr::new(ip, port),
            host: host.into(),
            token,
        })
    }

    pub fn get(&self, path: &str, longest: Duration) -> Result<Vec<u8>, Problem> {
        self.request("GET", path, None, longest)
    }

    pub fn get_json(&self, path: &str, longest: Duration) -> Result<Value, Problem> {
        read_json(&self.get(path, longest)?)
    }

    pub fn post(&self, path: &str, body: &Value, longest: Duration) -> Result<Value, Problem> {
        read_json(&self.request("POST", path, Some(body.to_string()), longest)?)
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<String>,
        longest: Duration,
    ) -> Result<Vec<u8>, Problem> {
        let stream = TcpStream::connect_timeout(&self.address, CONNECT);
        let mut stream = stream.map_err(|_| Problem::NotThere)?;
        stream.set_read_timeout(Some(longest)).ok();
        stream.set_write_timeout(Some(Duration::from_secs(60))).ok();
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept: */*\r\n",
            self.host
        );
        if let Some(token) = &self.token {
            head += &format!("x-dashboard-access-token: {token}\r\n");
        }
        if let Some(body) = &body {
            let length = body.len();
            head += &format!("Content-Type: application/json\r\nContent-Length: {length}\r\n");
        }
        head += "\r\n";
        let sent = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(body.unwrap_or_default().as_bytes()));
        sent.map_err(|_| Problem::Lost)?;
        let mut answer = Vec::new();
        let read = stream.take(LARGEST).read_to_end(&mut answer);
        use std::io::ErrorKind::{TimedOut, WouldBlock};
        match read {
            Err(error) if matches!(error.kind(), TimedOut | WouldBlock) => {
                return Err(Problem::TooLong)
            }
            // Some answers are whole although the line was cut off after them.
            _ => {}
        }
        let (status, body) = read_answer(&answer).ok_or(Problem::Lost)?;
        match status {
            200..=299 => Ok(body),
            _ => Err(Problem::Refused(status, problem_in(status, &body))),
        }
    }
}

fn read_json(bytes: &[u8]) -> Result<Value, Problem> {
    serde_json::from_slice(bytes)
        .map_err(|_| Problem::Refused(200, "URage Now gave an answer that makes no sense.".into()))
}

/// What went wrong, in the words of the program.
fn problem_in(status: u16, body: &[u8]) -> String {
    let json: Option<Value> = serde_json::from_slice(body).ok();
    let words = json.as_ref().and_then(|json| json["error"].as_str());
    match (status, words) {
        (401 | 403, _) => "URage Now does not let the editor in. Its access token belongs into \
                           the environment variable URAGE_API_TOKEN."
            .into(),
        (_, Some(words)) => {
            // Long reports are for its own log.
            let line = words.lines().next().unwrap_or_default().trim();
            line.chars().take(300).collect()
        }
        _ => format!("URage Now answered with the error {status}."),
    }
}

/// The status and the content of an answer, if it is whole.
fn read_answer(bytes: &[u8]) -> Option<(u16, Vec<u8>)> {
    let end = bytes.windows(4).position(|part| part == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&bytes[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let mut length = None;
    let mut chunked = false;
    for line in lines {
        let (name, value) = line.split_once(':')?;
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse::<usize>().ok(),
            "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
            _ => {}
        }
    }
    let body = &bytes[end + 4..];
    let body = match (chunked, length) {
        (true, _) => join_chunks(body)?,
        (_, Some(length)) => body.get(..length)?.to_vec(),
        _ => body.to_vec(),
    };
    Some((status, body))
}

fn join_chunks(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut whole = Vec::new();
    loop {
        let end = rest.windows(2).position(|part| part == b"\r\n")?;
        let size = std::str::from_utf8(&rest[..end]).ok()?;
        let size = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        rest = &rest[end + 2..];
        if size == 0 {
            return Some(whole);
        }
        whole.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size.checked_add(2)?..)?;
    }
}

/// Text as a part of an address.
pub fn in_address(text: &str) -> String {
    let mut safe = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                safe.push(byte as char)
            }
            _ => safe += &format!("%{byte:02X}"),
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_asked() {
        for good in [
            "http://127.0.0.1:4782",
            "localhost:80/",
            " http://[::1]:4782 ",
        ] {
            assert!(Server::new(good, None).is_ok(), "{good}");
        }
        for bad in [
            "http://example.com:4782",
            "127.0.0.1",
            "https://127.0.0.1:4782",
            "127.0.0.1.example.com:80",
            "http://127.0.0.1:4782/other",
            "",
        ] {
            assert!(Server::new(bad, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn answers_are_read_whole_or_not_at_all() {
        let plain = b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc";
        assert_eq!(read_answer(plain), Some((200, b"abc".to_vec())));
        assert_eq!(read_answer(&plain[..plain.len() - 1]), None);
        let parts =
            b"HTTP/1.1 500 No\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nab\r\n1\r\nc\r\n0\r\n\r\n";
        assert_eq!(read_answer(parts), Some((500, b"abc".to_vec())));
        assert_eq!(read_answer(&parts[..parts.len() - 9]), None);
        let huge = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nab";
        assert_eq!(read_answer(huge), None);
        assert_eq!(in_address("a b&c.glb"), "a%20b%26c.glb");
    }
}
