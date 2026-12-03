use crate::model::Config;
use std::path::PathBuf;

pub fn path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("screen-answerer")
        .join("config.toml")
}

pub fn load() -> anyhow::Result<Config> {
    let p = path();
    if !p.exists() {
        return Ok(Config::default());
    }
    let text = std::fs::read_to_string(&p)?;
    Ok(toml::from_str(&text)?)
}

pub fn save(cfg: &Config) -> anyhow::Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = toml::to_string_pretty(cfg)?;
    std::fs::write(p, text)?;
    Ok(())
}
