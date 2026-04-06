#![no_std]

use core::marker::PhantomData;
use embassy_net::driver::Driver;
use embassy_net::tcp::{Error, TcpSocket};
use embassy_net::Stack;
use embedded_io_async::Write;

#[derive(Debug, Clone)]
pub struct Response<'a> {
    pub status: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
}

impl<'a> Response<'a> {
    pub fn html(body: &'a str) -> Self {
        Self {
            status: "200 OK",
            headers: &[("Content-Type", "text/html")],
            body: body.as_bytes(),
        }
    }

    pub fn not_found() -> Self {
        Self {
            status: "404 Not Found",
            headers: &[("Content-Type", "text/plain")],
            body: b"404 Not Found",
        }
    }

    pub async fn write_to<W: Write>(&self, socket: &mut W) -> Result<(), Error>
    where
        <W as embedded_io_async::ErrorType>::Error: Into<Error>,
    {
        socket.write_all(b"HTTP/1.1 ").await.map_err(Into::into)?;
        socket.write_all(self.status.as_bytes()).await.map_err(Into::into)?;
        socket.write_all(b"\r\n").await.map_err(Into::into)?;
        for (name, value) in self.headers {
            socket.write_all(name.as_bytes()).await.map_err(Into::into)?;
            socket.write_all(b": ").await.map_err(Into::into)?;
            socket.write_all(value.as_bytes()).await.map_err(Into::into)?;
            socket.write_all(b"\r\n").await.map_err(Into::into)?;
        }
        socket.write_all(b"\r\n").await.map_err(Into::into)?;
        socket.write_all(self.body).await.map_err(Into::into)?;
        Ok(())
    }
}

pub struct WebServer<D: Driver, const RX: usize, const TX: usize> {
    stack: Stack<D>,
    port: u16,
    _phantom: PhantomData<[u8; RX]>,
}

impl<D: Driver, const RX: usize, const TX: usize> WebServer<D, RX, TX> {
    pub fn new(stack: Stack<D>, port: u16) -> Self {
        Self {
            stack,
            port,
            _phantom: PhantomData,
        }
    }

    /// Serve requests forever, handling one connection at a time.
    pub async fn serve(&self, handler: fn(&[u8]) -> Response<'static>) -> ! {
        loop {
            let mut rx_buffer = [0; RX];
            let mut tx_buffer = [0; TX];
            let mut socket = TcpSocket::new(&self.stack, &mut rx_buffer, &mut tx_buffer);
            if let Err(e) = socket.accept(self.port).await {
                continue;
            }

            let mut buf = [0; 1024];
            let n = match socket.read(&mut buf).await {
                Ok(n) => n,
                Err(_) => continue,
            };
            if n == 0 {
                continue;
            }

            let response = handler(&buf[..n]);
            let _ = response.write_to(&mut socket).await;
        }
    }
}
