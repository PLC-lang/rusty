//! Helpers for tests that parse source code.

use plc_ast::{
    ast::{pre_process, AstFactory, AstNode, CompilationUnit, LinkageType},
    literals::AstLiteral,
    provider::IdProvider,
};
use plc_diagnostics::{diagnostician::Diagnostician, diagnostics::Diagnostic, reporter::DiagnosticReporter};
use plc_source::source_location::{SourceLocation, SourceLocationFactory};

use crate::{lexer, parser};

pub fn parse(src: &str) -> (CompilationUnit, Vec<Diagnostic>) {
    parser::parse(
        lexer::lex_with_ids(src, IdProvider::default(), SourceLocationFactory::internal(src)),
        LinkageType::Internal,
        "test.st",
    )
}

pub fn parse_buffered(src: &str) -> (CompilationUnit, String) {
    let mut reporter = Diagnostician::buffered();
    reporter.register_file("<internal>".to_string(), src.to_string());
    let (unit, diagnostics) = parse(src);
    reporter.handle(&diagnostics);
    (unit, reporter.buffer().unwrap_or_default())
}

pub fn parse_and_preprocess(src: &str) -> (CompilationUnit, String) {
    let mut reporter = Diagnostician::buffered();
    reporter.register_file("<internal>".to_string(), src.to_string());
    let id_provider = IdProvider::default();
    let (mut unit, diagnostic) = parser::parse(
        lexer::lex_with_ids(src, id_provider.clone(), SourceLocationFactory::internal(src)),
        LinkageType::Internal,
        "test.st",
    );
    pre_process(&mut unit, id_provider);
    reporter.handle(&diagnostic);

    (unit, reporter.buffer().unwrap_or_default())
}

/// helper function to create references
pub fn ref_to(name: &str) -> AstNode {
    AstFactory::create_member_reference(
        AstFactory::create_identifier(name, SourceLocation::internal(), 0),
        None,
        0,
    )
}

/// helper function to create literal ints
pub fn literal_int(value: i128) -> AstNode {
    AstNode::new_literal(AstLiteral::new_integer(value), 0, SourceLocation::internal())
}

/// helper function to create empty statements
pub fn empty_stmt() -> AstNode {
    AstFactory::create_empty_statement(SourceLocation::internal(), 0)
}
