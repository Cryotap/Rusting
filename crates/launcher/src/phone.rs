//! On a phone the launcher runs inside the Android app. The app shows its
//! window, and fetches pages for it because Android ships no `curl`.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Asks the app to fetch something. `mode` is "get", "file" or "send"; secrets
/// travel over this phone's own loopback, guarded by a key only we were given.
pub fn fetch(mode: &str, url: &str, out: &str, headers: &[String], body: Option<&str>) -> Result<Vec<u8>, String> {
    let var = |name: &str| std::env::var(name).map_err(|_| "the app is not there to fetch this".to_string());
    ask(&var("RUSTING_HTTP")?, &var("RUSTING_HTTP_KEY")?, mode, url, out, headers, body)
}

fn ask(
    addr: &str, key: &str, mode: &str, url: &str, out: &str, headers: &[String], body: Option<&str>,
) -> Result<Vec<u8>, String> {
    let one_line = |v: &str| v.replace(['\r', '\n'], "");
    let body = body.unwrap_or("");
    let mut message = format!("{key}\n{mode}\n{}\n{}\n{}\n", one_line(url), one_line(out), headers.len());
    for h in headers {
        message.push_str(&one_line(h));
        message.push('\n');
    }
    message.push_str(&format!("{}\n{body}", body.len()));

    let failed = |e: std::io::Error| format!("could not fetch: {e}");
    let mut stream = TcpStream::connect(addr).map_err(failed)?;
    stream.set_read_timeout(Some(Duration::from_secs(330))).map_err(failed)?;
    stream.write_all(message.as_bytes()).map_err(failed)?;
    let mut reader = BufReader::new(stream);
    let mut status = String::new();
    reader.read_line(&mut status).map_err(failed)?;
    let status = status.trim_end();
    if let Some(why) = status.strip_prefix("err ") {
        return Err(why.to_string());
    }
    let length: usize = status.strip_prefix("ok ").and_then(|n| n.parse().ok()).ok_or("the app gave no answer")?;
    let mut data = Vec::new();
    reader.take(length as u64).read_to_end(&mut data).map_err(failed)?;
    if data.len() != length {
        return Err("the answer was cut short".into());
    }
    Ok(data)
}

/// The app holds our input open for as long as it lives.
pub fn exit_with_app() {
    std::thread::spawn(|| {
        let mut rest = [0u8; 64];
        while std::io::stdin().read(&mut rest).is_ok_and(|n| n > 0) {}
        std::process::exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn asks_and_reads_the_answer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let app = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = [0u8; 256];
            let mut n = 0;
            while !got[..n].ends_with(b"2\nhi") {
                n += s.read(&mut got[n..]).unwrap();
            }
            s.write_all(b"ok 3\nyes").unwrap();
            String::from_utf8(got[..n].to_vec()).unwrap()
        });
        let answer = ask(&addr, "k", "send", "https://a/b", "", &["X: 1\r\nY".into()], Some("hi")).unwrap();
        assert_eq!(answer, b"yes");
        assert_eq!(app.join().unwrap(), "k\nsend\nhttps://a/b\n\n1\nX: 1Y\n2\nhi");
    }
}
