mod application;
mod domain;
mod infrastructure;
mod presentation;

use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let state = application::App::from_env().await?;
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
    println!("Ticket site listening on :8080");
    let background = state.clone();
    tokio::spawn(async move {
        let mut clock = tokio::time::interval(std::time::Duration::from_secs(15));
        loop {
            clock.tick().await;
            if let Err(error) = background.publish_if_due().await {
                tracing::error!(?error, "scheduled seat publication failed");
            }
        }
    });
    axum::serve(
        listener,
        presentation::router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = terminate.recv() => {},
                _ = tokio::signal::ctrl_c() => {},
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
