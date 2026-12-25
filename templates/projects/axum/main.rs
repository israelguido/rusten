use axum::{Router, routing::get};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8000".into());
    let app = Router::new().route("/", get(|| async { "Olá do Axum!" }));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await?;
    println!("Ouvindo na porta {port}");
    axum::serve(listener, app).await
}
