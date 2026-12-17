//! VibeLint — a local, offline reviewer for codebases after a coding session.

pub mod cli;
pub mod clone_hash;
pub mod config;
pub mod discover;
pub mod git;
pub mod js;
pub mod model;
mod paths;
pub mod pipeline;
pub mod render;
pub mod report;
pub mod rules;
pub mod rust;
pub mod text;
