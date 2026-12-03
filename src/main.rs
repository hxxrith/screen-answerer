use clap::{Parser, Subcommand};
use screen_answerer::ai::AiClient;
use screen_answerer::config;
use screen_answerer::model::{Config, Placement};
use screen_answerer::render;
use screen_answerer::scrape::{DomScraper, PageSnapshot, Scraper};
use std::io::{self, BufRead, Read, Write};

#[derive(Parser)]
#[command(name = "screen-answerer", version, about = "Fast multi-platform screen answerer")]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show or create configuration
    Config {
        #[arg(long)]
        init: bool,
    },
    /// Answer questions from a JSON snapshot file (or stdin with -)
    Answer {
        #[arg(short, long)]
        file: Option<String>,
        #[arg(long)]
        platform: Option<String>,
        #[arg(long, value_name = "inline|edge")]
        placement: Option<String>,
        /// Write the answer dock to an HTML file at the screen edge
        #[arg(long)]
        dock: bool,
    },
    /// Interactive REPL: paste a page snapshot JSON, get an answer plan
    Repl,
}

fn parse_platform(s: &str) -> screen_answerer::model::PlatformId {
    match s.to_ascii_lowercase().as_str() {
        "netacad" => screen_answerer::model::PlatformId::Netacad,
        "wayground" | "quizizz" => screen_answerer::model::PlatformId::Wayground,
        "googleform" | "forms" => screen_answerer::model::PlatformId::Googleform,
        _ => screen_answerer::model::PlatformId::Custom,
    }
}

fn parse_placement(s: &str) -> Placement {
    if s.eq_ignore_ascii_case("inline") {
        Placement::Inline
    } else {
        Placement::Edge
    }
}

fn read_snapshot(file: Option<String>) -> anyhow::Result<PageSnapshot> {
    let text = match file {
        Some(path) if path != "-" => std::fs::read_to_string(path)?,
        _ => {
            let mut buf = String::new();
            io::stdin().lock().read_to_string(&mut buf)?;
            buf
        }
    };
    Ok(serde_json::from_str(&text)?)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn".into()),
        )
        .init();

    let cli = Cli::parse();
    let mut cfg: Config = config::load().unwrap_or_default();

    match cli.cmd {
        Command::Config { init } => {
            if init {
                config::save(&cfg)?;
                println!("created {}", config::path().display());
            } else {
                println!("{}", toml::to_string_pretty(&cfg)?);
                println!("\npath: {}", config::path().display());
            }
        }
        Command::Answer { file, platform, placement, dock } => {
            if let Some(p) = platform {
                cfg.override_platform = Some(parse_platform(&p));
            }
            if let Some(p) = placement {
                cfg.placement = Some(parse_placement(&p));
            }
            let snapshot = read_snapshot(file)?;
            let platform = cfg
                .override_platform
                .unwrap_or_else(|| screen_answerer::platform::detect(
                    &snapshot.url.split("//").nth(1).unwrap_or(&snapshot.url).split('/').next().unwrap_or(""),
                ));

            let scraper = DomScraper::new(cfg.clone());
            let questions = scraper.scrape(&snapshot).await?;
            if questions.is_empty() {
                println!("no questions found");
                return Ok(());
            }
            eprintln!("found {} question(s), asking {}...", questions.len(), cfg.ai.model);
            let client = AiClient::new(cfg.ai.clone())?;
            let answers = client
                .answer_batch(&questions, platform.label())
                .await?;
            let plan = render::build_plan(
                platform,
                screen_answerer::platform::effective_placement(platform, cfg.placement),
                &cfg.edge_side,
                cfg.edge_width,
                &questions,
                &answers,
            );
            println!("{}", serde_json::to_string_pretty(&plan)?);
            if dock && plan.placement == Placement::Edge {
                let p = screen_answerer::overlay::write_edge_html(&plan)?;
                eprintln!("dock written: {}", p.display());
            }
        }
        Command::Repl => {
            println!("screen-answerer REPL. Paste a snapshot JSON line, or 'quit'.");
            let stdin = io::stdin();
            let client = AiClient::new(cfg.ai.clone())?;
            for line in stdin.lock().lines() {
                let line = line?;
                let line = line.trim();
                if line.is_empty() || line == "quit" || line == "exit" {
                    break;
                }
                let snapshot: PageSnapshot = match serde_json::from_str(line) {
                    Ok(s) => s,
                    Err(e) => {
                        println!("invalid JSON: {e}");
                        continue;
                    }
                };
                let platform = cfg.override_platform.unwrap_or_else(|| {
                    screen_answerer::platform::detect(
                        &snapshot.url.split("//").nth(1).unwrap_or(&snapshot.url).split('/').next().unwrap_or(""),
                    )
                });
                let scraper = DomScraper::new(cfg.clone());
                let questions = match scraper.scrape(&snapshot).await {
                    Ok(q) => q,
                    Err(e) => { println!("scrape error: {e}"); continue; }
                };
                let answers = match client.answer_batch(&questions, platform.label()).await {
                    Ok(a) => a,
                    Err(e) => { println!("AI error: {e}"); continue; }
                };
                let plan = render::build_plan(
                    platform,
                    screen_answerer::platform::effective_placement(platform, cfg.placement),
                    &cfg.edge_side,
                    cfg.edge_width,
                    &questions,
                    &answers,
                );
                println!("{}", serde_json::to_string_pretty(&plan)?);
                io::stdout().flush()?;
            }
        }
    }
    Ok(())
}
