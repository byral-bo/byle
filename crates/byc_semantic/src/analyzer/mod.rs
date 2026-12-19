// byc_semantic::analyzer — Top-level semantic analysis orchestrator
//
// Coordinates the full semantic analysis pipeline:
//   1. Scope resolution & symbol table construction
//   2. Type checking & inference
//   3. Contract validation
//   4. Diagnostics reporting

use byc_core::ast::{Decl, Program};
use byc_core::diagnostic::DiagnosticReporter;
use byc_core::source_map::SourceMap;

use crate::contracts::ContractChecker;
use crate::type_checker::TypeChecker;

pub struct SemanticAnalyzer {
    pub type_checker: TypeChecker,
    pub contract_checker: ContractChecker,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self {
            type_checker: TypeChecker::new(),
            contract_checker: ContractChecker::new(),
        }
    }

    pub fn with_source(mut self, source_map: SourceMap, name: String) -> Self {
        self.type_checker = std::mem::take(&mut self.type_checker).with_source(source_map, name);
        self
    }

    pub fn analyze(&mut self, program: &Program) {
        let mut normalized_program = program.clone();
        byc_core::ast::normalize_contract_only_bases(&mut normalized_program.declarations);
        let program = &normalized_program;
        // Phase 1: Register contracts
        for decl in &program.declarations {
            if let Decl::Contract(c) = decl {
                self.contract_checker.register_contract(c);
            }
        }

        // Phase 2: Type checking
        self.type_checker.check_program(program);

        // Phase 3: Contract validation
        let classes: Vec<byc_core::ast::ClassDecl> = program
            .declarations
            .iter()
            .filter_map(|decl| match decl {
                Decl::Class(class) => Some(class.clone()),
                Decl::AbstractClass(class) => Some(byc_core::ast::ClassDecl {
                    name: class.name.clone(),
                    is_final: false,
                    type_params: class.type_params.clone(),
                    parent: class.parent.clone(),
                    contracts: class.contracts.clone(),
                    members: class.members.clone(),
                    span: class.span,
                }),
                _ => None,
            })
            .collect();
        if !classes.is_empty() {
            for class in &classes {
                self.contract_checker.register_class(class);
            }
            let class_refs: Vec<&byc_core::ast::ClassDecl> = classes.iter().collect();
            self.contract_checker
                .check_all_classes(&class_refs, &mut self.type_checker.reporter);
        }
    }

    pub fn has_errors(&self) -> bool {
        self.type_checker.has_errors()
    }

    pub fn reporter(&self) -> &DiagnosticReporter {
        &self.type_checker.reporter
    }

    pub fn emit_diagnostics(&self) {
        self.type_checker.emit_diagnostics();
    }
}

impl Default for SemanticAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}
