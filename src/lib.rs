//! VibeLint — a local, offline reviewer for codebases after a coding session.

mod ai;
pub mod api;
pub mod badge;
mod cancel;
pub mod card;
pub mod cli;
pub mod clone_hash;
pub mod config;
pub mod discover;
pub mod git;
pub mod health;
pub mod html;
pub mod js;
pub mod langs;
pub mod mcp;
pub mod model;
mod paths;
pub mod pipeline;
pub mod render;
pub mod report;
pub mod roast;
pub mod rules;
pub mod rust;
pub mod text;
pub mod treesitter;
