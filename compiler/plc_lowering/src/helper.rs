//! Shared helpers that classify the expressions of an initializer: compile-time constants and
//! reads of the instance of a POU.

use plc::index::Index;
use plc_ast::{
    ast::{
        Assignment, AstNode, AstStatement, BinaryExpression, CallStatement, MultipliedStatement,
        ReferenceAccess, ReferenceExpr, UnaryExpression,
    },
    literals::{Array, AstLiteral},
};

/// Returns `true` if every leaf in the expression tree can be evaluated at
/// compile time. Literals and references to constant variables (when `index`
/// and `pou_name` are provided) are considered constant. Function calls,
/// struct literal assignments, and non-constant variable references are not.
pub fn is_const_expression(node: &AstNode, index: Option<&Index>, pou_name: Option<&str>) -> bool {
    match node.get_stmt() {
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

/// Returns `true` if the node is a reference to a constant variable.
fn is_const_reference(node: &AstNode, index: &Index, pou_name: Option<&str>) -> bool {
    let Some(name) = node.get_flat_reference_name() else { return false };

    // Check as POU-local member first, then as global.
    let variable =
        pou_name.and_then(|pou| index.find_member(pou, name)).or_else(|| index.find_global_variable(name));

    variable.is_some_and(|v| v.is_constant())
}

/// Returns the nodes in the expression that read the instance of `pou_name`: the references to its
/// variables that are not constant, `THIS` and `SUPER`.
pub fn find_instance_reads<'ast>(node: &'ast AstNode, index: &Index, pou_name: &str) -> Vec<&'ast AstNode> {
    let mut reads = Vec::new();
    collect_instance_reads(node, index, pou_name, &mut reads);
    reads
}

fn collect_instance_reads<'ast>(
    node: &'ast AstNode,
    index: &Index,
    pou_name: &str,
    reads: &mut Vec<&'ast AstNode>,
) {
    let mut collect = |node: &'ast AstNode| collect_instance_reads(node, index, pou_name, reads);

    match node.get_stmt() {
        AstStatement::Identifier(name)
            if index.find_member(pou_name, name).is_some_and(|variable| !variable.is_constant()) =>
        {
            reads.push(node)
        }
        AstStatement::This | AstStatement::Super(_) => reads.push(node),
        AstStatement::ReferenceExpr(ReferenceExpr { access, base }) => match (access, base) {
            (ReferenceAccess::Member(member), None) => collect(member),
            // The operand of an enum cast names a variant, the base of every cast names a type
            (ReferenceAccess::Cast(operand), Some(base)) if !is_enum_type(base, index) => collect(operand),
            (ReferenceAccess::Cast(_), Some(_)) => {}
            (ReferenceAccess::Index(element), Some(base)) => {
                collect(base);
                collect(element);
            }
            (_, Some(base)) => collect(base),
            _ => {}
        },
        AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => collect(elements),
        AstStatement::ExpressionList(expressions) => expressions.iter().for_each(collect),
        AstStatement::MultipliedStatement(MultipliedStatement { element, .. }) => collect(element),
        AstStatement::ParenExpression(inner) => collect(inner),
        AstStatement::BinaryExpression(BinaryExpression { left, right, .. }) => {
            collect(left);
            collect(right);
        }
        AstStatement::UnaryExpression(UnaryExpression { value, .. }) => collect(value),
        // The operator is a variable in a repeat count `(count)(value)` and in a call of a member
        AstStatement::CallStatement(CallStatement { operator, parameters }) => {
            collect(operator);
            parameters.iter().for_each(|parameters| collect(parameters));
        }
        // The left side names a struct member or a parameter
        AstStatement::Assignment(Assignment { right, .. })
        | AstStatement::OutputAssignment(Assignment { right, .. }) => collect(right),
        _ => {}
    }
}

fn is_enum_type(node: &AstNode, index: &Index) -> bool {
    node.get_flat_reference_name()
        .and_then(|name| index.find_effective_type_info(name))
        .is_some_and(|information| information.is_enum())
}
