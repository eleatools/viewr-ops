/// A made-up packet: its headers, and a request.
pub fn packet() -> Vec<u8> {
    let headers = [
        2, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 20, 8, 0, // Ethernet
        69, 0, 0, 146, 0, 3, 64, 0, 64, 6, 0, 0, 192, 168, 1, 20, 198, 51, 100, 7, // IPv4
        192, 0, 0, 80, 0, 0, 17, 28, 0, 0, 8, 142, 80, 24, 250, 240, 0, 0, 0, 0, // TCP
    ];
    let request = "GET /reports/38 HTTP/1.1\r\nHost: example.com\r\nAccept: text/html\r\n\
        User-Agent: example\r\nConnection: close\r\n\r\n";
    [&headers[..], request.as_bytes()].concat()
}
