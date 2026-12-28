//! Parses embedded structured-text fragments with the main compiler's parser.

use plc_ast::ast::{AstNode, AstStatement, CompilationUnit, LinkageType, ReferenceAccess, ReferenceExpr};
use plc_ast::literals::{Array, AstLiteral};
use plc_ast::mut_visitor::{AstVisitorMut, WalkerMut};
use plc_ast::provider::IdProvider;
use plc_diagnostics::diagnostics::Diagnostic;
use plc_lexer::{Token, TokenClass};
use plc_parser::expressions_parser;
use plc_source::source_location::{SourceLocation, SourceLocationFactory};
use plc_source::{SourceCode, SourceContainer};

use crate::model::{Pou, PouKind};

// Moves every node of a parsed tree to one location.
struct Relocate(SourceLocation);

impl AstVisitorMut for Relocate {
    fn visit(&mut self, node: &mut AstNode) {
        node.location = self.0.clone();

        // The walker walks the operand of `(foo)` without visiting it, and skips
        // the name of `.foo` and the elements of `[foo]`.
        match &mut node.stmt {
            AstStatement::ParenExpression(operand) => self.visit(operand),
            AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Global(name), .. }) => {
                self.visit(name);
                node.walk(self)
            }
            AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => {
                self.visit(elements)
            }
            _ => node.walk(self),
        }
    }
}

pub fn parse_expression(text: &str, ids: IdProvider) -> AstNode {
    let factory = SourceLocationFactory::internal(text);
    let mut session = plc_lexer::lex_with_ids(text, ids, factory);

    expressions_parser::parse_expression(&mut session)
}

// Whether `text` is a single operator keyword that names a builtin function, e.g. `AND`.
pub fn is_operator_function(text: &str) -> bool {
    let session = plc_lexer::lex_with_ids(text, IdProvider::default(), SourceLocationFactory::internal(text));
    session.token.classes().contains(&TokenClass::OperatorFunction) && session.peek() == Token::End
}

// Whether `text` is exactly one expression: it parses without errors, nothing
// follows it, and it is no list such as `a, b`, assignment such as `a := 1`, or
// array literal part such as `1..5` or `3(1)`.
pub fn is_expression(text: &str) -> bool {
    let mut session =
        plc_lexer::lex_with_ids(text, IdProvider::default(), SourceLocationFactory::internal(text));
    let node = expressions_parser::parse_expression(&mut session);

    let statement = matches!(
        node.get_stmt(),
        AstStatement::ExpressionList(_)
            | AstStatement::Assignment(_)
            | AstStatement::OutputAssignment(_)
            | AstStatement::RefAssignment(_)
            | AstStatement::RangeStatement(_)
            | AstStatement::MultipliedStatement(_)
    );

    session.diagnostics.is_empty() && session.token == Token::End && !statement
}

// A parsed expression relocated to where the network places it, so
// diagnostics point at the diagram element rather than the parsed text.
// Every node is relocated, not only the root: the parser locates nested nodes
// within `text`, which no file contains, so diagnostics on them (e.g. an
// unresolved `foo`) would print no location at all.
pub fn parse_expression_at(text: &str, ids: IdProvider, location: &SourceLocation) -> AstNode {
    let mut node = parse_expression(text, ids);
    Relocate(location.clone()).visit(&mut node);
    node
}

// The declaration text as the IDE's text editor shows it, completed by the
// closing keyword the export omits; text locations count lines within it.
pub fn declaration(pou: &Pou) -> String {
    let end_keyword = match pou.kind() {
        PouKind::Function => "END_FUNCTION",
        PouKind::FunctionBlock => "END_FUNCTION_BLOCK",
        PouKind::Program => "END_PROGRAM",
    };

    format!("{}\n{end_keyword}", pou.content().declaration().unwrap_or_default())
}

pub fn parse_interface(
    pou: &Pou,
    source: &SourceCode,
    ids: IdProvider,
) -> (CompilationUnit, Vec<Diagnostic>) {
    // Parse the completed declaration like any ST source.
    let declaration = SourceCode { source: declaration(pou), path: source.path.clone() };
    let factory = SourceLocationFactory::for_source(&declaration);
    let session = plc_lexer::lex_with_ids(&declaration.source, ids, factory);

    plc_parser::parse(session, LinkageType::Internal, source.get_location_str())
}
