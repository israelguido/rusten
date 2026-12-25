use poem::{Route, Server, listener::TcpListener};
use poem_openapi::{OpenApi, OpenApiService, param::Query, payload::PlainText};

struct Api;

#[OpenApi]
impl Api {
    /// Diz olá
    #[oai(path = "/", method = "get")]
    async fn index(&self, nome: Query<Option<String>>) -> PlainText<String> {
        PlainText(format!("Olá, {}!", nome.0.as_deref().unwrap_or("Poem")))
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8000".into());
    let api = OpenApiService::new(Api, "API", "0.1.0").server("/");
    let docs = api.swagger_ui();
    let spec = api.spec_endpoint();

    println!("Ouvindo na porta {port}, documentação em /docs");
    Server::new(TcpListener::bind(format!("0.0.0.0:{port}")))
        .run(
            Route::new()
                .nest("/docs", docs)
                .at("/openapi.json", spec)
                .nest("/", api),
        )
        .await
}
