# **ESP32-web-server**

in `Carggo.toml`:  

```bash
esp32-web-server = { git = "https://github.com/QuackHack-McBlindy/esp32-web-server", branch = "main" }
``` 


## **Usage**


```rust
#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_net::{Config, Stack, StackResources};
use embassy_web_server::{Response, WebServer};
use esp_hal::init;
use esp_wifi::wifi::{WifiDevice, WifiStaDevice};
// ... other imports

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // ... initialise WiFi, get stack (Stack<'static>) ...

    // Define your request handler
    async fn my_handler(request: &[u8]) -> Response<'static> {
        // Simple routing: if GET /, serve index
        if request.starts_with(b"GET / ") || request.starts_with(b"GET / HTTP/") {
            Response::html("<h1>Hello from my app!</h1>")
        } else {
            Response::not_found()
        }
    }

    let server = WebServer::<1024, 1024>::new(stack, 80);
    server.serve(&spawner, my_handler).await;
}
``` 
