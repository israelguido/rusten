use actix_web::{App, HttpServer, Responder, get};

#[get("/")]
async fn index() -> impl Responder {
    "Olá do Actix Web!"
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8000".into());
    println!("Ouvindo na porta {port}");
    HttpServer::new(|| App::new().service(index))
        .bind(format!("0.0.0.0:{port}"))?
        .run()
        .await
}
