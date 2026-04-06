#![no_std]
#![no_main]
#![feature(type_alias_impl_trait)]

use core::future::Future;
use core::marker::PhantomData;
use embassy_net::tcp::{Error, TcpSocket};
use embassy_net::Stack;
use embedded_io_async::Write;
use heapless::String;

// ---------- Response and WebServer (fixed) ----------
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

    pub async fn write_to<W: Write>(&self, socket: &mut W) -> Result<(), Error> {
        socket.write_all(b"HTTP/1.1 ").await?;
        socket.write_all(self.status.as_bytes()).await?;
        socket.write_all(b"\r\n").await?;
        for (name, value) in self.headers {
            socket.write_all(name.as_bytes()).await?;
            socket.write_all(b": ").await?;
            socket.write_all(value.as_bytes()).await?;
            socket.write_all(b"\r\n").await?;
        }
        socket.write_all(b"\r\n").await?;
        socket.write_all(self.body).await?;
        Ok(())
    }
}

pub struct WebServer<const RX_BUF_SIZE: usize, const TX_BUF_SIZE: usize> {
    stack: Stack<'static>,
    port: u16,
    _phantom: PhantomData<[u8; RX_BUF_SIZE]>,
}

impl<const RX: usize, const TX: usize> WebServer<RX, TX> {
    pub fn new(stack: Stack<'static>, port: u16) -> Self {
        Self {
            stack,
            port,
            _phantom: PhantomData,
        }
    }

    // Handler is a function pointer (or any Fn that is 'static + Copy)
    pub async fn serve(&self, spawner: &embassy_executor::Spawner, handler: fn(&[u8]) -> Response<'static>) -> ! {
        loop {
            let mut rx_buffer = [0; RX];
            let mut tx_buffer = [0; TX];
            let mut socket = TcpSocket::new(self.stack, &mut rx_buffer, &mut tx_buffer);
            if let Err(e) = socket.accept(self.port).await {
                continue;
            }
            // Spawn task, move the handler (function pointer is Copy)
            spawner.spawn(handle_connection(socket, handler)).unwrap();
        }
    }
}

#[embassy_executor::task]
async fn handle_connection(mut socket: TcpSocket<'static>, handler: fn(&[u8]) -> Response<'static>) {
    let mut buf = [0; 1024];
    let n = match socket.read(&mut buf).await {
        Ok(n) => n,
        Err(_) => return,
    };
    if n == 0 {
        return;
    }
    let response = handler(&buf[..n]);
    let _ = response.write_to(&mut socket).await;
}
