mod app;
mod assets;
mod audio;
mod integrations;
mod library;
mod models;
mod storage;
mod theme;
mod ui;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("sonydy=info"))
        .init();
    log::info!("Démarrage de Sonydy...");
}
