pub mod model;
pub mod platform;
pub mod render;
pub mod scrape;

#[cfg(not(target_arch = "wasm32"))]
pub mod ai;
#[cfg(not(target_arch = "wasm32"))]
pub mod config;
#[cfg(not(target_arch = "wasm32"))]
pub mod overlay;

pub use model::{Answer, Config, Question};
