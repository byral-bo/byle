// byc_mir — Mid-level IR and optimization

// Retained analysis/lowering helpers are extension points for the MIR pipeline.
//
// Depends on: byc_core
//
// Responsibilities:
//   - MIR definition
//   - AST to MIR lowering
//   - Optimization passes
//   - Control flow analysis

pub mod borrow_analysis;
pub mod lower;
pub mod mir;
pub mod optimize;
pub mod ssa;
