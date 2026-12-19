// byc_tools — Developer tooling

//
// Depends on: byc_core, byc_frontend
//
// Responsibilities:
//   - LSP (Language Server Protocol) implementation
//   - Code formatter (by fmt)
//   - Code completion
//   - Diagnostics
//   - Refactoring tools

pub mod completion;
pub mod formatter;
pub mod lsp;
pub mod package;
