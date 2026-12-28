//! HTTP fixture for two requests inside the isolated relay test.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn main() {
    assert_eq!(
        std::env::var("MOBILE_TEST_SANDBOX").as_deref(),
        Ok("isolated")
    );
    let listener = TcpListener::bind("10.107.1.1:18080").unwrap();
    for _ in 0..2 {
        let (mut stream, addr) = listener.accept().unwrap();
        assert_eq!(addr.ip().to_string(), "10.107.1.2");
        let mut lines = BufReader::new(&stream).lines();
        assert!(lines.next().unwrap().unwrap().starts_with("GET / HTTP"));
        for line in lines {
            if line.unwrap().is_empty() {
                break;
            }
        }
        stream.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 16\r\nConnection: close\r\n\r\ninbound-success\n").unwrap();
    }
}
