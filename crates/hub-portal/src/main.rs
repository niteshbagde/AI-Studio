//! Headless portal: `hub-portal [port]`. Same server the desktop app embeds.
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut cfg = hub_portal::PortalConfig::from_env();
    if let Some(p) = std::env::args().nth(1).and_then(|a| a.parse().ok()) {
        cfg.port = p;
    }
    let listener = std::net::TcpListener::bind(("127.0.0.1", cfg.port))?;
    println!("hub-portal on http://127.0.0.1:{} root={}", cfg.port, cfg.root.display());
    let (router, handle) = hub_portal::build(cfg);
    let result = tokio::select! {
        r = hub_portal::serve_router(listener, router) => r,
        r = tokio::signal::ctrl_c() => r,
    };
    handle.shutdown();
    result
}
