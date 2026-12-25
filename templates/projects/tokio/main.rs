use std::time::Duration;

#[tokio::main]
async fn main() {
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    loop {
        tick.tick().await;
        println!("Worker ativo");
    }
}
