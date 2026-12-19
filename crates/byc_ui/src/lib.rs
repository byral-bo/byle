// UI generation is paused but kept as a compatibility subsystem.

pub mod app_config;
pub mod ast;
pub mod backend;
pub mod embedded_runtime;
pub mod ir;
pub mod parser;
pub mod resolver;

// Legacy modules (will be removed in future — functionality migrated to backend::web)
pub mod anim_gen;
pub mod js_gen;
pub mod style_gen;
