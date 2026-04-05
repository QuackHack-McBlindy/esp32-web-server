#![no_std]

use core::future::Future;
use core::marker::PhantomData;
use embassy_net::tcp::{TcpSocket, Error};
use embassy_net::Stack;
use embedded_io::asynch::Write;
use heapless::String;

/// An HTTP response.
#[derive(Debug, Clone)]
pub struct Response<'a> {
    /// HTTP status code and reason (e.g. "200 OK")
    pub status: &'a str,
    /// Headers as a slice of (name, value) pairs
    pub headers: &'a [(&'a str, &'a str)],
    /// Response body (raw bytes)
    pub body: &'a [u8],
}

impl<'a> Response<'a> {
    /// Create a simple 200 OK response with text/html body.
    pub fn html(body: &'a str) -> Self {
        Self {
            status: "200 OK",
            headers: &[("Content-Type", "text/html")],
            body: body.as_bytes(),
        }
    }

    /// Create a 404 Not Found response.
    pub fn not_found() -> Self {
        Self {
            status: "404 Not Found",
            headers: &[("Content-Type", "text/plain")],
            body: b"404 Not Found",
        }
    }

    /// Write the response to a TCP socket.
    pub async fn write_to<W: Write>(&self, socket: &mut W) -> Result<(), Error> {
        // Write status line
        socket.write_all(b"HTTP/1.1 ").await?;
        socket.write_all(self.status.as_bytes()).await?;
        socket.write_all(b"\r\n").await?;

        // Write headers
        for (name, value) in self.headers {
            socket.write_all(name.as_bytes()).await?;
            socket.write_all(b": ").await?;
            socket.write_all(value.as_bytes()).await?;
            socket.write_all(b"\r\n").await?;
        }
        // End of headers
        socket.write_all(b"\r\n").await?;

        // Write body
        socket.write_all(self.body).await?;
        Ok(())
    }
}

/// A simple HTTP server.
pub struct WebServer<const RX_BUF_SIZE: usize, const TX_BUF_SIZE: usize> {
    stack: Stack<'static>,
    port: u16,
    _phantom: PhantomData<[u8; RX_BUF_SIZE]>,
}

impl<const RX: usize, const TX: usize> WebServer<RX, TX> {
    /// Create a new server on the given stack and port.
    pub fn new(stack: Stack<'static>, port: u16) -> Self {
        Self {
            stack,
            port,
            _phantom: PhantomData,
        }
    }

    /// Start serving requests. The handler function is called for each request.
    /// It receives the raw request bytes and must return a `Response`.
    ///
    /// This function never returns (loops forever).
    pub async fn serve<F, Fut>(&self, spawner: &embassy_executor::Spawner, mut handler: F) -> !
    where
        F: FnMut(&[u8]) -> Fut + Send,
        Fut: Future<Output = Response<'static>> + Send,
    {
        loop {
            // Create socket with fixed buffers (no heap allocation)
            let mut rx_buffer = [0; RX];
            let mut tx_buffer = [0; TX];
            let mut socket = TcpSocket::new(self.stack, &mut rx_buffer, &mut tx_buffer);

            // Accept a connection
            if let Err(e) = socket.accept(self.port).await {
                // Log error (you can add a callback)
                continue;
            }

            // Spawn a task to handle this connection
            let _ = spawner.spawn(handle_connection(socket, &mut handler));
        }
    }
}

/// Task that handles one connection.
#[embassy_executor::task]
async fn handle_connection<F, Fut>(mut socket: TcpSocket<'static>, handler: &'static mut F)
where
    F: FnMut(&[u8]) -> Fut + Send,
    Fut: Future<Output = Response<'static>>,
{
    // Read request (up to the available buffer size)
    let mut buf = [0; 1024]; // request buffer
    let n = match socket.read(&mut buf).await {
        Ok(n) => n,
        Err(_) => return,
    };
    if n == 0 {
        return;
    }

    // Call user handler
    let response = handler(&buf[..n]).await;

    // Write response
    let _ = response.write_to(&mut socket).await;
    // socket closed when dropped
}
