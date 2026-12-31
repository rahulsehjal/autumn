//! Requests over HTTP with WinHTTP, which is a part of Windows. It knows the
//! user's proxy and certificates, keeps connections open and speaks HTTP/2.
use anyhow::{Context, Result, bail, ensure};
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

/// Windows gives up after this long without a byte. Whoever waits decides about
/// that, because some models think for minutes.
const PATIENCE: u32 = 20 * 60 * 1000;
const CONNECT: i32 = 10_000;
/// The largest piece of an answer that is read at once.
const ROOM: usize = 32 * 1024;
/// What Windows is to tell.
const SIGNS: u32 = WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
    | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR
    | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING;

/// Where a server is, such as "https://api.example.com/v1".
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

impl Address {
    /// Read what somebody has typed. "localhost:1234" is enough.
    pub fn read(text: &str) -> Result<Self> {
        let text = text.trim().trim_matches('"').trim_end_matches('/');
        ensure!(!text.is_empty(), "the address of the server is missing");
        let (scheme, rest) = text.split_once("://").map_or((None, text), |(s, r)| (Some(s.to_lowercase()), r));
        let (place, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
        let odd = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '@' | '\\' | '"');
        ensure!(!rest.contains(odd) && place.is_ascii() && path.is_ascii(), "\"{text}\" is not the address of a server");
        // An address such as [::1]:1234 has colons in it.
        let (host, port) = match place.strip_prefix('[').and_then(|p| p.split_once(']')) {
            Some((host, port)) => (host, port.strip_prefix(':')),
            None => place.split_once(':').map_or((place, None), |(h, p)| (h, Some(p))),
        };
        ensure!(!host.is_empty(), "\"{text}\" is not the address of a server");
        // A server that listens at the older address only would be found late.
        let host = if host.eq_ignore_ascii_case("localhost") { "127.0.0.1".to_string() } else { host.to_lowercase() };
        let secure = match scheme.as_deref() {
            Some("https") => true,
            Some("http") => false,
            None => !is_near(&host),
            Some(other) => bail!("an address begins with https:// or http://, and not with {other}://"),
        };
        let port = match port {
            Some(p) => p.parse().ok().filter(|&p| p > 0).with_context(|| format!("\"{p}\" is not a port"))?,
            None if secure => 443,
            None => 80,
        };
        Ok(Self { secure, host, port, path: path.to_string() })
    }

    /// On this PC or in the network at home, where nobody pays for an answer.
    pub fn is_near(&self) -> bool {
        is_near(&self.host)
    }

    /// On this PC itself, and not only near.
    pub fn is_here(&self) -> bool {
        self.host.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
    }

    /// Nobody on the way can read what is sent.
    pub fn is_private(&self) -> bool {
        self.secure || self.is_near()
    }

    /// Without what comes after the name of the server.
    pub fn root(&self) -> Self {
        Self { path: String::new(), ..self.clone() }
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        write!(f, "{}://{host}", if self.secure { "https" } else { "http" })?;
        if self.port != if self.secure { 443 } else { 80 } {
            write!(f, ":{}", self.port)?;
        }
        write!(f, "{}", self.path)
    }
}

fn is_near(host: &str) -> bool {
    if let Ok(v4) = host.parse::<std::net::Ipv4Addr>() {
        let [a, b, ..] = v4.octets();
        // The last one is what private networks between far places use.
        return v4.is_loopback() || v4.is_private() || v4.is_link_local() || (a == 100 && (64..128).contains(&b));
    }
    if let Ok(v6) = host.parse::<std::net::Ipv6Addr>() {
        return v6.is_loopback() || v6.is_unicast_link_local() || v6.is_unique_local();
    }
    host == "localhost" || !host.contains('.') || [".local", ".lan", ".home", ".home.arpa", ".internal"].iter().any(|end| host.ends_with(end))
}

pub struct Request {
    pub to: Address,
    /// What is added to the address, such as "/models?limit=100".
    pub path: String,
    pub headers: Vec<(&'static str, String)>,
    /// Without one, something is only asked for.
    pub body: Option<Vec<u8>>,
}

/// A part of an answer.
#[derive(Debug, PartialEq)]
pub enum Part {
    /// How the server has taken it.
    Head(u16),
    Data(Vec<u8>),
    End,
}

/// Why there is no answer, as Windows numbers it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fault(pub u32);

impl Fault {
    /// Nobody was there, so that nothing has been sent either.
    pub fn is_absent(self) -> bool {
        matches!(self.0, ERROR_WINHTTP_CANNOT_CONNECT | ERROR_WINHTTP_NAME_NOT_RESOLVED)
    }
}

impl std::error::Error for Fault {}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self.0 {
            ERROR_WINHTTP_CANNOT_CONNECT => "nobody answers at this address",
            ERROR_WINHTTP_NAME_NOT_RESOLVED => "there is no server with this name",
            ERROR_WINHTTP_TIMEOUT => "the server did not answer in time",
            ERROR_WINHTTP_CONNECTION_ERROR | ERROR_WINHTTP_INVALID_SERVER_RESPONSE => "the connection broke off",
            ERROR_WINHTTP_SECURE_FAILURE => "the connection is not safe",
            other => return write!(f, "the connection failed (Windows error {other})"),
        })
    }
}

/// What Windows tells about a request, on a thread of its own.
enum Sign {
    Sent,
    Head,
    /// So many bytes can be read.
    There(u32),
    Read(u32),
    Broken(u32),
}

/// Belongs to an open request, and lives as long as Windows may use it.
struct Shared {
    signs: Sender<Sign>,
    body: Vec<u8>,
    room: Vec<u8>,
}

/// A request that has been sent, and its answer.
pub struct Exchange {
    request: *mut c_void,
    connection: *mut c_void,
    shared: *mut Shared,
    signs: Receiver<Sign>,
    over: bool,
}

// Windows allows using a request on any thread, and here only one uses it at a
// time. The room for the answer is read only while Windows does not write there.
unsafe impl Send for Exchange {}

impl Drop for Exchange {
    fn drop(&mut self) {
        // This stops the answer too. `Shared` goes with the last sign.
        unsafe {
            let _ = WinHttpCloseHandle(self.request);
            let _ = WinHttpCloseHandle(self.connection);
        }
    }
}

unsafe extern "system" fn on_sign(_: *mut c_void, context: usize, status: u32, info: *mut c_void, length: u32) {
    let shared = context as *mut Shared;
    if shared.is_null() {
        return;
    }
    let sign = unsafe {
        match status {
            // The last one that there is for a request.
            WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING => return drop(Box::from_raw(shared)),
            WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE => Sign::Sent,
            WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => Sign::Head,
            WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE => Sign::There(*info.cast::<u32>()),
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE => Sign::Read(length),
            WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => Sign::Broken((*info.cast::<WINHTTP_ASYNC_RESULT>()).dwError),
            _ => return,
        }
    };
    let _ = unsafe { &(*shared).signs }.send(sign);
}

/// Connections are shared by everything that is asked for. What is near needs
/// no proxy, and must never get the user's Windows password.
fn session(near: bool) -> Result<*mut c_void> {
    static ALL: Mutex<[usize; 2]> = Mutex::new([0; 2]);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    let one = &mut all[usize::from(near)];
    if *one == 0 {
        let access = if near { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
        let new = unsafe { WinHttpOpen(w!("Autumn/1.0"), access, None, None, WINHTTP_FLAG_ASYNC) };
        ensure!(!new.is_null(), "Windows opens no connections: {}", windows::core::Error::from_thread());
        let set = |option, value: u32| unsafe { WinHttpSetOption(Some(new), option, Some(&value.to_ne_bytes())) };
        // A server could otherwise pass a key on to another one.
        set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
        unsafe { WinHttpSetTimeouts(new, CONNECT, CONNECT, 30_000, PATIENCE as i32) }?;
        set(WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, PATIENCE)?;
        if !near {
            // Windows 10 does not know all of this.
            let _ = set(WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL, WINHTTP_PROTOCOL_FLAG_HTTP2);
            let _ = set(WINHTTP_OPTION_IPV6_FAST_FALLBACK, 1);
            let _ = set(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3)
                .or_else(|_| set(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2));
        }
        *one = new as usize;
    }
    Ok(*one as *mut c_void)
}

/// Begin with a request. It goes on by itself; `next` gets the answer.
pub fn send(r: Request) -> Result<Exchange> {
    // A line break would let a value become a header of its own.
    ensure!(!r.headers.iter().any(|(_, v)| v.chars().any(char::is_control)), "a key must be one line of text");
    ensure!(!r.path.contains(|c: char| c.is_control() || c == ' '), "this name cannot be used in an address");
    let near = r.to.is_near();
    let session = session(near)?;
    let path = format!("{}{}", r.to.path, r.path);
    let headers: String = r.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
    let headers: Vec<u16> = headers.encode_utf16().collect();
    let wrong = || windows::core::Error::from_thread();
    unsafe {
        let connection = WinHttpConnect(session, &HSTRING::from(&r.to.host), r.to.port, 0);
        if connection.is_null() {
            return Err(wrong()).context("the address cannot be used");
        }
        let verb = if r.body.is_some() { w!("POST") } else { w!("GET") };
        let flags = if r.to.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = WinHttpOpenRequest(connection, verb, &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags);
        if request.is_null() {
            let e = wrong();
            let _ = WinHttpCloseHandle(connection);
            return Err(e).context("the address cannot be used");
        }
        let (tx, signs) = channel();
        let shared = Box::into_raw(Box::new(Shared { signs: tx, body: r.body.unwrap_or_default(), room: vec![0; ROOM] }));
        if let Err(e) = WinHttpSetOption(Some(request), WINHTTP_OPTION_CONTEXT_VALUE, Some(&(shared as usize).to_ne_bytes())) {
            drop(Box::from_raw(shared)); // Windows knows nothing of it
            let _ = WinHttpCloseHandle(request);
            let _ = WinHttpCloseHandle(connection);
            return Err(e.into());
        }
        WinHttpSetStatusCallback(request, Some(on_sign), SIGNS, 0);
        let exchange = Exchange { request, connection, shared, signs, over: false };
        let off = WINHTTP_DISABLE_COOKIES | if near { WINHTTP_DISABLE_AUTHENTICATION } else { 0 };
        WinHttpSetOption(Some(request), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off.to_ne_bytes()))?;
        let body = &(*shared).body;
        let (start, length) = ((!body.is_empty()).then(|| body.as_ptr().cast()), body.len() as u32);
        let headers = (!headers.is_empty()).then_some(headers.as_slice());
        WinHttpSendRequest(request, headers, start, length, length, shared as usize).map_err(fault)?;
        Ok(exchange)
    }
}

fn fault(e: windows::core::Error) -> Fault {
    Fault(e.code().0 as u32 & 0xFFFF)
}

impl Exchange {
    /// The next part of the answer, or None if nothing arrived within `wait`.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Part>> {
        let until = Instant::now() + wait;
        while !self.over {
            let sign = match self.signs.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(sign) => sign,
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(RecvTimeoutError::Disconnected) => bail!(Fault(ERROR_WINHTTP_CONNECTION_ERROR)),
            };
            unsafe {
                match sign {
                    Sign::Sent => WinHttpReceiveResponse(self.request, std::ptr::null_mut()).map_err(fault)?,
                    Sign::Head => {
                        let status = self.status()?;
                        self.look()?;
                        return Ok(Some(Part::Head(status)));
                    }
                    Sign::There(0) | Sign::Read(0) => self.over = true,
                    Sign::There(n) => {
                        let room = &mut (*self.shared).room;
                        WinHttpReadData(self.request, room.as_mut_ptr().cast(), n.min(ROOM as u32), std::ptr::null_mut()).map_err(fault)?;
                    }
                    Sign::Read(n) => {
                        let data = (&(*self.shared).room)[..n as usize].to_vec();
                        self.look()?;
                        return Ok(Some(Part::Data(data)));
                    }
                    Sign::Broken(code) => bail!(Fault(code)),
                }
            }
        }
        Ok(Some(Part::End))
    }

    /// Ask how much more there is. The answer comes as a sign.
    fn look(&self) -> Result<()> {
        Ok(unsafe { WinHttpQueryDataAvailable(self.request, std::ptr::null_mut()) }.map_err(fault)?)
    }

    fn status(&self) -> Result<u16> {
        let (mut status, mut size) = (0u32, 4u32);
        unsafe { WinHttpQueryHeaders(self.request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&raw mut status).cast()), &mut size, std::ptr::null_mut()) }?;
        Ok(status as u16)
    }

    /// What the server says beside the answer, once that has begun.
    pub fn header(&self, name: &str) -> Option<String> {
        // The address of another server can be very long.
        let mut text = vec![0u16; 16 * 1024];
        let mut size = (text.len() * 2) as u32;
        unsafe { WinHttpQueryHeaders(self.request, WINHTTP_QUERY_CUSTOM, &HSTRING::from(name), Some(text.as_mut_ptr().cast()), &mut size, std::ptr::null_mut()) }.ok()?;
        Some(String::from_utf16_lossy(&text[..size as usize / 2]).trim().to_string())
    }

    /// What time it is there, in seconds since 1970.
    fn date(&self) -> Option<u64> {
        use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows::Win32::System::Time::SystemTimeToFileTime;
        let (mut date, mut size, mut time) = (SYSTEMTIME::default(), size_of::<SYSTEMTIME>() as u32, FILETIME::default());
        unsafe {
            WinHttpQueryHeaders(self.request, WINHTTP_QUERY_DATE | WINHTTP_QUERY_FLAG_SYSTEMTIME, PCWSTR::null(), Some((&raw mut date).cast()), &mut size, std::ptr::null_mut()).ok()?;
            SystemTimeToFileTime(&date, &mut time).ok()?;
        }
        // Windows counts tenths of a millionth of a second since 1601.
        let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        (ticks / 10_000_000).checked_sub(11_644_473_600)
    }

    /// Read what is left, which nobody needs, so that the connection can be
    /// used again. Without that, it would have to be closed.
    pub fn finish(mut self) {
        std::thread::spawn(move || {
            let until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < until && !self.over && !matches!(self.next(Duration::from_millis(500)), Err(_) | Ok(None)) {}
        });
    }
}

pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    /// The seconds after which the server wants to be asked again.
    pub again: Option<String>,
    /// What time it is for the server, in seconds since 1970. The clock of a PC
    /// can be wrong.
    pub now: Option<u64>,
}

/// Whether anybody listens there. Only for this PC, where that is known at once.
pub fn answers(to: &Address) -> bool {
    use std::net::{IpAddr, SocketAddr, TcpStream};
    let Ok(ip) = to.host.parse::<IpAddr>() else { return true };
    TcpStream::connect_timeout(&SocketAddr::new(ip, to.port), Duration::from_millis(400)).is_ok()
}

/// Ask for something small and wait for it.
pub fn fetch(r: Request, limit: Duration) -> Result<Answer> {
    fetch_while(r, limit, &|| true)
}

/// The same, but `go_on` is asked all the time whether it is still wanted.
pub fn fetch_while(r: Request, limit: Duration, go_on: &dyn Fn() -> bool) -> Result<Answer> {
    const MOST: usize = 20 * 1024 * 1024;
    let until = Instant::now() + limit;
    let mut exchange = send(r)?;
    let mut answer = Answer { status: 0, body: Vec::new(), again: None, now: None };
    loop {
        match exchange.next(until.saturating_duration_since(Instant::now()).min(Duration::from_millis(100)))? {
            Some(Part::Head(status)) => (answer.status, answer.again, answer.now) = (status, exchange.header("retry-after"), exchange.date()),
            Some(Part::Data(data)) => answer.body.extend(data),
            Some(Part::End) => return Ok(answer),
            None if !go_on() => bail!("stopped by you"),
            None if Instant::now() < until => {}
            None => bail!(Fault(ERROR_WINHTTP_TIMEOUT)),
        }
        ensure!(answer.body.len() < MOST, "the answer is too long");
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};

    /// A server for one test. `serve` gets every connection.
    pub fn server(serve: impl Fn(TcpStream) + Send + 'static) -> Address {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = Address::read(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        std::thread::spawn(move || listener.incoming().flatten().for_each(&serve));
        address
    }

    /// The first line and the headers in lower case, and the body.
    pub fn request(from: &mut BufReader<TcpStream>) -> Option<(String, String)> {
        let (mut head, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            if from.read_line(&mut line).ok()? == 0 {
                return None;
            }
            if line == "\r\n" {
                break;
            }
            if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
            head += &line.to_lowercase();
        }
        let mut body = vec![0; length];
        from.read_exact(&mut body).ok()?;
        Some((head, String::from_utf8(body).unwrap()))
    }

    fn get(to: &Address, path: &str) -> Request {
        Request { to: to.clone(), path: path.into(), headers: Vec::new(), body: None }
    }

    #[test]
    fn reads_what_people_type() {
        let show = |s: &str| Address::read(s).map(|a| a.to_string()).unwrap_or_default();
        for (typed, meant) in [
            ("localhost:11434", "http://127.0.0.1:11434"),
            (" https://openrouter.ai/api/v1/ ", "https://openrouter.ai/api/v1"),
            ("api.example.com", "https://api.example.com"),
            ("192.168.1.20:1234/v1", "http://192.168.1.20:1234/v1"),
            ("https://nas:8443", "https://nas:8443"),
            ("HTTP://Example.com:80", "http://example.com"),
            ("[::1]:8080", "http://[::1]:8080"),
        ] {
            assert_eq!(show(typed), meant, "{typed}");
        }
        for bad in ["", "ftp://x", "https://me:secret@example.com", "https://", "a b", "example.com:99999", "example.com:", "https://example.com/v1?key=1"] {
            assert!(Address::read(bad).is_err(), "{bad}");
        }
        let private = |s: &str| Address::read(s).unwrap().is_private();
        assert!(private("https://example.com") && private("http://10.0.0.4") && private("http://mypc:5000") && private("100.101.1.1:80"));
        assert!(!private("http://example.com") && !private("http://8.8.8.8:1234") && !private("http://172.32.0.1"));
    }

    #[test]
    fn asks_and_uses_a_connection_again() {
        let address = server(|c| {
            let mut from = BufReader::new(c.try_clone().unwrap());
            let mut to = c;
            for turn in 1.. {
                let Some((head, body)) = request(&mut from) else { return };
                let text = format!("{turn} {} {body}", head.contains("x-key: abc"));
                write!(to, "HTTP/1.1 201 Fine\r\nRetry-After: 7\r\nContent-Length: {}\r\n\r\n{text}", text.len()).unwrap();
            }
        });
        for turn in 1..=3 {
            let r = Request { headers: vec![("x-key", "abc".into())], body: Some("héllo".into()), ..get(&address, "/a") };
            let a = fetch(r, Duration::from_secs(5)).unwrap();
            assert_eq!((a.status, a.again.as_deref()), (201, Some("7")));
            assert_eq!(String::from_utf8(a.body).unwrap(), format!("{turn} true héllo"));
        }
        assert!(send(Request { headers: vec![("x-key", "a\r\nother: b".into())], ..get(&address, "/") }).is_err());
    }

    #[test]
    fn gets_every_part_at_once_and_can_stop() {
        let (_go, wait) = channel::<()>();
        let address = server(move |mut c| {
            request(&mut BufReader::new(c.try_clone().unwrap()));
            write!(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
            for i in 0..4 {
                write!(c, "3\r\n{i:03}\r\n").unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = wait.recv(); // the answer has no end while the test runs
        });
        let mut x = send(get(&address, "/")).unwrap();
        let mut seen = String::new();
        while seen.len() < 12 {
            match x.next(Duration::from_secs(20)).unwrap().expect("a part is kept back") {
                Part::Head(status) => assert_eq!(status, 200),
                Part::Data(d) => seen += std::str::from_utf8(&d).unwrap(),
                Part::End => panic!("too early"),
            }
        }
        assert_eq!(seen, "000001002003");
        assert!(x.next(Duration::ZERO).unwrap().is_none(), "nothing more has arrived");
        let start = Instant::now();
        drop(x); // stops in the middle, without waiting
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn tells_what_is_wrong() {
        // Nobody listens there any more.
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let why = fetch(get(&Address::read(&free.to_string()).unwrap(), "/"), Duration::from_secs(8)).err().unwrap();
        assert!(why.downcast_ref::<Fault>().unwrap().is_absent(), "{why}");
        // The answer ends too early.
        let address = server(|mut c| {
            request(&mut BufReader::new(c.try_clone().unwrap()));
            let _ = write!(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nab");
        });
        let why = fetch(get(&address, "/"), Duration::from_secs(8)).err().unwrap();
        assert!(!why.downcast_ref::<Fault>().unwrap().is_absent(), "{why}");
        // It never comes.
        let address = server(|c| std::thread::sleep(Duration::from_secs(if c.nodelay().is_ok() { 3 } else { 0 })));
        let why = fetch(get(&address, "/"), Duration::from_millis(300)).err().unwrap();
        assert!(why.to_string().contains("in time"), "{why}");
    }

    #[test]
    fn follows_nobody_elsewhere() {
        let address = server(|mut c| {
            request(&mut BufReader::new(c.try_clone().unwrap()));
            let _ = write!(c, "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/other\r\nContent-Length: 0\r\n\r\n");
        });
        assert_eq!(fetch(get(&address, "/"), Duration::from_secs(5)).unwrap().status, 302);
    }
}
