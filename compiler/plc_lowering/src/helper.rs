//! Shared helpers for determining whether an expression tree is compile-time constant.

use plc::{index::Index, resolver::const_evaluator::find_member_variable};
use plc_ast::{
    ast::{
        Assignment, AstNode, AstStatement, BinaryExpression, MultipliedStatement, ReferenceAccess,
        ReferenceExpr, UnaryExpression,
    },
    literals::{Array, AstLiteral},
};

/// Returns `true` if every leaf in the expression tree can be evaluated at
/// compile time. Literals and references to constant variables (when `index`
/// and `pou_name` are provided) are considered constant. Function calls,
/// struct literal assignments, and non-constant variable references are not.
pub fn is_const_expression(node: &AstNode, index: Option<&Index>, pou_name: Option<&str>) -> bool {
    match node.get_stmt() {
        AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => {
            !holds_runtime_value(elements, index, pou_name)
        }
        AstStatement::Literal(..) => true,
        AstStatement::ExpressionList(exprs) => exprs.iter().all(|e| is_const_expression(e, index, pou_name)),
        AstStatement::MultipliedStatement(MultipliedStatement { element, .. }) => {
            is_const_expression(element, index, pou_name)
        }
        AstStatement::ParenExpression(inner) => is_const_expression(inner, index, pou_name),
        AstStatement::Identifier(..) | AstStatement::ReferenceExpr(..) => {
            // If we have an index, check whether this is a reference to a constant variable.
            index.is_some_and(|idx| is_const_reference(node, idx, pou_name))
        }
        // Everything else: function calls, struct literal assignments, etc.
        _ => false,
    }
}

/// Returns `true` if the elements of a nested array literal read a variable that is not constant
/// or call a function. Every other element stays in the declaration, where the constant
/// evaluator folds it.
fn holds_runtime_value(node: &AstNode, index: Option<&Index>, pou_name: Option<&str>) -> bool {
    match node.get_stmt() {
        AstStatement::CallStatement(..) => true,
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(target), .. }) => {
            holds_runtime_value(target, index, pou_name)
        }
        AstStatement::Identifier(..) | AstStatement::ReferenceExpr(..) => {
            !is_const_expression(node, index, pou_name)
        }
        AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => {
            holds_runtime_value(elements, index, pou_name)
        }
        AstStatement::ExpressionList(expressions) => {
            expressions.iter().any(|expression| holds_runtime_value(expression, index, pou_name))
        }
        AstStatement::MultipliedStatement(MultipliedStatement { element, .. }) => {
            holds_runtime_value(element, index, pou_name)
        }
        AstStatement::ParenExpression(inner) => holds_runtime_value(inner, index, pou_name),
        AstStatement::BinaryExpression(BinaryExpression { left, right, .. }) => {
            holds_runtime_value(left, index, pou_name) || holds_runtime_value(right, index, pou_name)
        }
        AstStatement::UnaryExpression(UnaryExpression { value, .. }) => {
            holds_runtime_value(value, index, pou_name)
        }
        AstStatement::Assignment(Assignment { right, .. }) => holds_runtime_value(right, index, pou_name),
        _ => false,
    }
}

/// Returns `true` if the node is a reference to a constant variable. The name resolves like in
/// the constant evaluator, so that both agree on what can be folded.
fn is_const_reference(node: &AstNode, index: &Index, pou_name: Option<&str>) -> bool {
    let Some(name) = node.get_flat_reference_name() else { return false };
    let base = match node.get_stmt() {
        AstStatement::ReferenceExpr(ReferenceExpr { base, .. }) => base.as_deref(),
        _ => None,
    };

    find_member_variable(base, name, pou_name, index).is_some_and(|variable| variable.is_constant())
}
