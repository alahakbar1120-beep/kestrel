mod api;
mod app;
mod commands;
mod config;
mod scripts;
mod tools;
mod ui;

use app::App;
use config::Config;


#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // load config
    let mut cfg = Config::load().unwrap_or_default();

    // theme flag
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--theme" {
            if let Some(v) = args.get(i + 1) {
                cfg.theme = Some(v.clone());
                i += 1;
            }
        }
        i += 1;
    }

    // first run: ask key if missing
    if cfg.api_key.is_none() || cfg.api_key.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
        // check env
        if std::env::var("GROQ_API_KEY").is_err() {
            println!("Введите API-ключ Groq (ввод скрыт):");
            // read password-like
            let key = rpassword::prompt_password("").unwrap_or_default();
            if !key.is_empty() {
                cfg.api_key = Some(key);
                let _ = cfg.save();
            }
        }
    }

    // model default
    if cfg.model.is_none() {
        cfg.model = Some("llama-3.3-70b-versatile".to_string());
    }

    let app = App::new(cfg)?;
    app::run(app)?;
    Ok(())
}

