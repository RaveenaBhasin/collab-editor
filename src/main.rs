use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use anyhow::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// #[tokio::main] expands to create runtime and block on main
//   What does this macro do?
//  Creates multi-threaded Tokio runtime, runs main() on it
#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    // Shared counter for connected clients (demonstrates Arc)
    let client_count = Arc::new(AtomicUsize::new(0));

    // Bind to TCP port - this is async I/O
    let listener = TcpListener::bind("127.0.0.1:8080").await?;
    tracing::info!("Server listening on 127.0.0.1:8080");

    // Main accept loop
    loop {
        // Accept new connection - yields here until client connects
        //   What happens at .await?
        //  Task yields, Tokio can run other tasks, wakes when ready
        let (socket, addr) = listener.accept().await?;

        tracing::info!("New connection from {}", addr);

        // Clone Arc for the spawned task
        let count: Arc<AtomicUsize> = client_count.clone();

        // Spawn independent task for this client
        //   Why spawn instead of just calling handle_client?
        //  So we can accept new clients while handling this one
        tokio::spawn(async move {
            // Increment client count
            count.fetch_add(1, Ordering::SeqCst);
            let current = count.load(Ordering::SeqCst);
            tracing::info!("Total clients: {}", current);

            // Handle the client
            if let Err(e) = handle_client(socket).await {
                tracing::error!("Error handling client: {}", e);
            }

            // Decrement on disconnect
            count.fetch_sub(1, Ordering::SeqCst);
        });
    }
}



// Handle individual client connection
async fn handle_client(mut socket: TcpStream) -> Result<()> {
    let mut buf = vec![0u8; 1024];

    loop {
        // Read from socket - async I/O
        //   Why AsyncReadExt instead of std::io::Read?
        //  std::io blocks entire thread; AsyncReadExt yields at .await
        let n = socket.read(&mut buf).await?;

        // Client disconnected
        if n == 0 {
            tracing::info!("Client disconnected");
            break;
        }

        // Echo back
        socket.write_all(&buf[..n]).await?;
    }

    Ok(())
}
