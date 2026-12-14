//! # Array Initializer Lowering
//!
//! This pass rewrites array initializer assignments whose elements cannot be
//! evaluated at compile time into sequences of indexed assignments and/or
//! canonical `WHILE TRUE` loops that the codegen backend can handle.
//!
//! ## Why this exists
//!
//! The initializer pass (`initializer.rs`) emits constructor bodies that assign
//! array literals to their targets: `self.arr := [init];`.  When every element
//! of the literal is a compile-time constant (integers, reals, bools, …) codegen
//! materializes the whole array as an anonymous global constant and copies it
//! with `memcpy` — no lowering needed.
//!
//! However, some element expressions are **not** compile-time constants:
//!
//! - **Function calls** such as `ADR(x)` produce addresses that depend on
//!   runtime memory layout.  These can never appear in a global constant.
//!
//! - **Struct literal initializers** like `(a := 5, b := 10)` are semantically
//!   constant but codegen's `generate_literal_array_value` currently cannot
//!   evaluate them inside an array context (it stack-overflows in the
//!   context-free expression generator).  This is a codegen limitation, not a
//!   fundamental one — once fixed, struct literals can be removed from the
//!   trigger list.
//!
//! For these cases the assignment must be decomposed into individual element
//! stores that the expression generator can handle one at a time.
//!
//! ## When this pass triggers
//!
//! The pass walks every implementation body looking for assignments whose RHS
//! is a `LiteralArray`.  It checks the array's element tree for non-constant
//! expressions via [`contains_non_constant_expression`]:
//!
//! | Element kind             | Constant? | Triggers lowering?                   |
//! |--------------------------|-----------|--------------------------------------|
//! | Literal (int, real, …)   | yes       | no                                   |
//! | String literal           | yes       | no                                   |
//! | Variable reference       | **no**    | **yes** — runtime value              |
//! | Function call (`ADR(x)`) | **no**    | **yes** — runtime value              |
//! | Struct literal `(a:=1)`  | **no***   | **yes** — codegen limitation         |
//!
//! *Struct literals are semantically constant but are treated as non-constant
//! because codegen's `generate_literal_array_value` cannot currently evaluate
//! them inside an array context.
//!
//! If no non-constant expression is found, the literal is left as-is for
//! codegen's memcpy path.
//!
//! ## Lowering rules
//!
//! Given `arr : ARRAY[start..end] OF T := [init];` where `init` contains
//! non-constant expressions:
//!
//! | Pattern                      | Lowered form                                       |
//! |------------------------------|----------------------------------------------------|
//! | `[N(val)]`  (N ≥ threshold)  | counted `WHILE TRUE` loop over `__idx`             |
//! | `[N(val)]`  (N < threshold)  | `arr[start] := val; arr[start+1] := val; …`        |
//! | `[v1, v2, v3]`               | `arr[start] := v1; arr[start+1] := v2; …`          |
//! | `[3(v1), v2, 2(v3)]`         | mixed — each segment lowered independently         |
//!
//! Multi-dimensional arrays are also handled:
//! - Individual assignments use computed multi-dimensional indices via
//!   [`ArrayInfo::flat_to_indices`] (e.g. flat index 5 on `ARRAY[0..2, 0..2]`
//!   becomes `arr[1, 2]`).
//! - A single `MultipliedStatement` filling the entire array uses nested
//!   counted `WHILE TRUE` loops (one per dimension).
//! - Partial multiplied segments on multi-dim arrays are unrolled to individual
//!   assignments with computed indices.
//!
//! ## Side effects
//!
//! After lowering, the pass:
//! 1. **Strips the original initializer** from the variable / user-type
//!    declaration so the data-type generator does not attempt to create a
//!    `__init` global for an expression it cannot evaluate.
//! 2. **Adds `VAR_TEMP` counter variables** (e.g. `__literal_idx`) to POUs
//!    that contain generated counted loops.

use std::collections::{BTreeSet, HashMap};

use plc::index::Index;
use plc_ast::{
    ast::{
        Assignment, AstFactory, AstNode, AstStatement, CallStatement, CompilationUnit, DataTypeDeclaration,
        MultipliedStatement, Operator, PouType, Variable, VariableBlock, VariableBlockType,
    },
    control_statements::{AstControlStatement, CaseStatement, ForLoopStatement, IfStatement, LoopStatement},
    literals::{Array, AstLiteral},
    provider::IdProvider,
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::source_location::SourceLocation;

/// The minimum multiplier count at which we emit a counted loop instead of
/// unrolling into individual assignments.
const LOOP_THRESHOLD: u32 = 32;

/// Counter variable name used by generated single-dimension loops.
const IDX_VAR: &str = "__literal_idx";

// ── Array dimension info ────────────────────────────────────────────────────

/// Information about a single dimension of an array.
pub(crate) struct DimInfo {
    pub(crate) start: i64,
    pub(crate) size: i64,
}

/// Collected dimension information for an array type.
pub(crate) struct ArrayInfo {
    pub(crate) dims: Vec<DimInfo>,
}

impl ArrayInfo {
    fn is_single_dim(&self) -> bool {
        self.dims.len() == 1
    }

    /// Total number of elements across all dimensions.
    fn total_elements(&self) -> i64 {
        self.dims.iter().map(|d| d.size).product()
    }

    /// Converts a 0-based flat index into actual multi-dimensional indices
    /// (with per-dimension start offsets applied).  Row-major order: the
    /// last dimension varies fastest.
    pub(crate) fn flat_to_indices(&self, flat: i64) -> Vec<i64> {
        let mut indices = vec![0i64; self.dims.len()];
        let mut remaining = flat;
        for i in (0..self.dims.len()).rev() {
            indices[i] = (remaining % self.dims[i].size) + self.dims[i].start;
            remaining /= self.dims[i].size;
        }
        indices
    }

    /// Returns counter variable names for multi-dim nested loops.
    fn nested_counter_names(&self, counter_name: &str) -> Vec<String> {
        (0..self.dims.len()).map(|i| format!("{counter_name}_{i}")).collect()
    }
}

// ── Lowered result ──────────────────────────────────────────────────────────

struct LoweredResult {
    statements: Vec<AstNode>,
    /// Names of counter variables needed by generated loops in this result.
    counter_names: BTreeSet<String>,
}

/// What the lowerer does with a statement.
enum Lowering {
    /// The statement is no array literal assignment that needs lowering.
    NotNeeded,
    /// The literal has more elements than its array. It stays for validation to reject it.
    TooManyElements,
    Lowered(LoweredResult),
}

// ── Public entry point ──────────────────────────────────────────────────────

/// Walks every implementation in the compilation unit and rewrites assignments whose
/// right-hand side is an array literal (`LiteralArray`) into indexed assignments
/// and/or canonical `WHILE TRUE` loops.
pub fn lower_literal_arrays(
    unit: &mut CompilationUnit,
    index: &Index,
    id_provider: &mut IdProvider,
) -> Vec<Diagnostic> {
    // Track which POUs need which counter variables for generated loops.
    let mut pou_counters: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut diagnostics = Vec::new();

    // First pass: rewrite `(CONST)(value)` call statements inside array literal
    // initializers into proper `MultipliedStatement` nodes.  The parser produces a
    // `CallStatement { operator: ParenExpression(ref), parameters: value }` for the
    // IEC 61131-3 syntax `[(NB)(value)]` because it cannot distinguish this from a
    // function call at parse time.  With the index available we can resolve the
    // constant and emit the correct AST.
    rewrite_const_multiplied_initializers(unit, index);

    for implementation in &mut unit.implementations {
        let mut counters: BTreeSet<String> = BTreeSet::new();

        implementation.statements = lower_statements(
            std::mem::take(&mut implementation.statements),
            index,
            &implementation.type_name,
            id_provider,
            &mut counters,
            &mut diagnostics,
        );

        if !counters.is_empty() {
            pou_counters.insert(implementation.name.clone(), counters);
        }
    }

    // Add VAR_TEMP counter variables to POUs that need them for generated loops.
    if !pou_counters.is_empty() {
        add_counter_variables(unit, &pou_counters);
    }

    diagnostics
}

/// Lowers the array literal assignments in a list of statements, including the statement lists
/// that these statements contain.
fn lower_statements(
    statements: Vec<AstNode>,
    index: &Index,
    pou_type_name: &str,
    id_provider: &mut IdProvider,
    counters: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<AstNode> {
    let mut lowered_statements = Vec::with_capacity(statements.len());

    for mut stmt in statements {
        if let Some(split) = split_struct_literal(&stmt, id_provider) {
            lowered_statements.extend(lower_statements(
                split,
                index,
                pou_type_name,
                id_provider,
                counters,
                diagnostics,
            ));
            continue;
        }

        match try_lower_array_assignment(&stmt, index, pou_type_name, id_provider, diagnostics) {
            Lowering::Lowered(lowered) => {
                counters.extend(lowered.counter_names);
                // An element of an array of arrays is an array literal again
                lowered_statements.extend(lower_statements(
                    lowered.statements,
                    index,
                    pou_type_name,
                    id_provider,
                    counters,
                    diagnostics,
                ));
                continue;
            }
            Lowering::TooManyElements => {
                // Validation checks a statement of a constructor only when it has a location
                if let AstStatement::Assignment(data) = stmt.get_stmt() {
                    stmt.location = data.right.get_location();
                }
            }
            Lowering::NotNeeded => {}
        }

        for nested in nested_statement_lists(&mut stmt) {
            *nested = lower_statements(
                std::mem::take(nested),
                index,
                pou_type_name,
                id_provider,
                counters,
                diagnostics,
            );
        }
        lowered_statements.push(stmt);
    }

    lowered_statements
}

/// Splits `lhs := (a := 1, b := [x, 2])` into `lhs := (a := 1)` and `lhs.b := [x, 2]` when a member
/// value is an array literal that needs lowering, directly or in a nested struct literal. A struct
/// literal changes only the members that it names, so the split keeps the result.
fn split_struct_literal(stmt: &AstNode, id_provider: &mut IdProvider) -> Option<Vec<AstNode>> {
    let AstStatement::Assignment(data) = stmt.get_stmt() else {
        return None;
    };
    let members = struct_literal_members(&data.right)?;
    if !members.iter().any(|member| member_needs_lowering(member)) {
        return None;
    }

    // Keep the other members in the struct literal
    let (lowered, mut kept): (Vec<_>, Vec<_>) =
        members.into_iter().cloned().partition(|member| member_needs_lowering(member));
    let mut statements = Vec::with_capacity(lowered.len() + 1);
    if !kept.is_empty() {
        let location = data.right.get_location();
        let list = match kept.len() {
            1 => kept.remove(0),
            _ => AstFactory::create_expression_list(kept, location.clone(), id_provider.next_id()),
        };
        let literal = AstFactory::create_paren_expression(list, location, id_provider.next_id());
        let mut assignment =
            AstFactory::create_assignment(data.left.as_ref().clone(), literal, id_provider.next_id());
        assignment.location = stmt.get_location();
        statements.push(assignment);
    }

    // Assign every other member on its own
    for member in lowered {
        let AstStatement::Assignment(Assignment { left, right }) = member.get_stmt() else {
            continue;
        };
        let name = left.get_flat_reference_name()?;
        let target = AstFactory::create_member_reference(
            AstFactory::create_identifier(name, SourceLocation::internal(), id_provider.next_id()),
            Some(data.left.as_ref().clone()),
            id_provider.next_id(),
        );
        statements.push(make_element_assignment(target, right, id_provider));
    }

    Some(statements)
}

/// Returns the member assignments of a struct literal such as `(a := 1, b := 2)`.
fn struct_literal_members(node: &AstNode) -> Option<Vec<&AstNode>> {
    let AstStatement::ParenExpression(inner) = node.get_stmt() else {
        return None;
    };
    let members = match inner.get_stmt() {
        AstStatement::ExpressionList(expressions) => expressions.iter().collect(),
        _ => vec![inner.as_ref()],
    };

    members.iter().all(|member| member.is_assignment()).then_some(members)
}

/// Returns `true` if the value of a struct literal member is an array literal with runtime
/// elements, or a struct literal that has such a member.
fn member_needs_lowering(member: &AstNode) -> bool {
    let AstStatement::Assignment(Assignment { right, .. }) = member.get_stmt() else {
        return false;
    };

    match right.get_stmt() {
        AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => {
            contains_non_constant_expression(elements)
        }
        _ => struct_literal_members(right)
            .is_some_and(|members| members.into_iter().any(member_needs_lowering)),
    }
}

/// Returns the statement lists that `stmt` contains: the bodies of a control statement, or the
/// statements that an earlier lowering grouped in an expression list.
fn nested_statement_lists(stmt: &mut AstNode) -> Vec<&mut Vec<AstNode>> {
    match stmt.get_stmt_mut() {
        AstStatement::ExpressionList(statements) => vec![statements],
        AstStatement::ControlStatement(AstControlStatement::If(IfStatement {
            blocks, else_block, ..
        }))
        | AstStatement::ControlStatement(AstControlStatement::Case(CaseStatement {
            case_blocks: blocks,
            else_block,
            ..
        })) => blocks.iter_mut().map(|block| &mut block.body).chain([else_block]).collect(),
        AstStatement::ControlStatement(AstControlStatement::ForLoop(ForLoopStatement { body, .. }))
        | AstStatement::ControlStatement(
            AstControlStatement::WhileLoop(LoopStatement { body, .. })
            | AstControlStatement::RepeatLoop(LoopStatement { body, .. }),
        ) => vec![body],
        _ => Vec::new(),
    }
}

// ── Constant-multiplier rewriting ───────────────────────────────────────────

/// Rewrites `CallStatement` nodes inside `LiteralArray` initializers that represent
/// the IEC 61131-3 constant-multiplied syntax `[(CONST)(value)]`.
///
/// The parser cannot distinguish `(NB_BOOL)(0.0033)` from a call on a parenthesized
/// expression, so it produces a `CallStatement { operator: ParenExpression(NB_BOOL),
/// parameters: 0.0033 }`.  With the index available we can resolve the constant to
/// its integer value and rewrite the node into a proper `MultipliedStatement`.
fn rewrite_const_multiplied_initializers(unit: &mut CompilationUnit, index: &Index) {
    // Rewrite in POU variable block initializers.
    for pou in &mut unit.pous {
        let pou_name = pou.name.clone();
        for block in &mut pou.variable_blocks {
            for var in &mut block.variables {
                if let Some(init) = &mut var.initializer {
                    rewrite_array_literal_elements(init, index, Some(&pou_name));
                }
            }
        }
    }
    // Rewrite in global variable block initializers (no POU context).
    for block in &mut unit.global_vars {
        for var in &mut block.variables {
            if let Some(init) = &mut var.initializer {
                rewrite_array_literal_elements(init, index, None);
            }
        }
    }
    // Rewrite in user-type initializers (no POU context).
    for udt in &mut unit.user_types {
        if let Some(init) = &mut udt.initializer {
            rewrite_array_literal_elements(init, index, None);
        }
    }
    // Rewrite in implementation body statements (assignments generated by the initializer pass).
    for implementation in &mut unit.implementations {
        // A constructor resolves the names of the type it constructs.
        let type_name = matches!(implementation.pou_type, PouType::Init)
            .then(|| find_constructed_type_name(index, &implementation.type_name))
            .flatten()
            .unwrap_or_else(|| implementation.type_name.clone());
        for stmt in &mut implementation.statements {
            if let AstStatement::Assignment(data) = stmt.get_stmt_mut() {
                rewrite_array_literal_elements(&mut data.right, index, Some(&type_name));
            }
        }
    }
}

/// If `node` is a `LiteralArray`, rewrites any constant-multiplied call statements
/// in its element tree into `MultipliedStatement` nodes.
fn rewrite_array_literal_elements(node: &mut AstNode, index: &Index, pou_name: Option<&str>) {
    if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) = node.get_stmt_mut()
    {
        rewrite_element_tree(elements, index, pou_name);
    }
}

/// Recursively walks the element tree of an array literal and rewrites
/// constant-multiplied call statements.
fn rewrite_element_tree(node: &mut AstNode, index: &Index, pou_name: Option<&str>) {
    match node.get_stmt_mut() {
        AstStatement::ExpressionList(exprs) => {
            for expr in exprs.iter_mut() {
                rewrite_element_tree(expr, index, pou_name);
            }
        }
        AstStatement::CallStatement(_) => {
            if let Some(multiplied) = try_rewrite_call_as_multiplied(node, index, pou_name) {
                *node = multiplied;
            }
        }
        _ => {}
    }
}

/// Attempts to rewrite a `CallStatement` into a `MultipliedStatement`.
/// Matches the pattern: `CallStatement { operator: ParenExpression(ref), parameters: value }`
/// where `ref` resolves to a constant integer variable in the index.
///
/// NOTE: Non-constant variables used as multipliers (e.g. `[(n)(val)]` where `n`
/// is a `VAR` rather than `VAR CONSTANT`) cannot be supported without changing
/// `MultipliedStatement.multiplier` from `u32` to `Box<AstNode>`.  For now only
/// constant integer references are rewritten; non-constant references are left as
/// `CallStatement` nodes and will produce a codegen error.
fn try_rewrite_call_as_multiplied(node: &AstNode, index: &Index, pou_name: Option<&str>) -> Option<AstNode> {
    let AstStatement::CallStatement(CallStatement { operator, parameters }) = node.get_stmt() else {
        return None;
    };
    let AstStatement::ParenExpression(inner) = operator.get_stmt() else {
        return None;
    };
    let ref_name = inner.get_flat_reference_name()?;
    let parameters = parameters.as_ref()?;

    // Look up the variable: first as a POU-local member (if we have a POU context),
    // then as a global variable.
    let variable = pou_name
        .and_then(|pou| index.find_member(pou, ref_name))
        .or_else(|| index.find_global_variable(ref_name))?;

    if !variable.is_constant() {
        return None;
    }

    // Resolve the initial value to a literal integer.
    let initial_value = index.get_initial_value(&variable.initial_value)?;
    let AstStatement::Literal(AstLiteral::Integer(value)) = initial_value.get_stmt() else {
        return None;
    };

    let multiplier = u32::try_from(*value).ok()?;
    let location = operator.get_location().span(&parameters.get_location());

    // The lowering of calls wraps a single argument in an expression list
    let element = match parameters.get_stmt() {
        AstStatement::ExpressionList(expressions) if expressions.len() == 1 => expressions[0].clone(),
        _ => parameters.as_ref().clone(),
    };

    Some(AstFactory::create_multiplied_statement(multiplier, element, location, node.get_id()))
}

// ── Counter variable insertion ──────────────────────────────────────────────

/// Adds `VAR_TEMP` counter variables to POUs that have generated counted loops.
fn add_counter_variables(unit: &mut CompilationUnit, pou_counters: &HashMap<String, BTreeSet<String>>) {
    for pou in &mut unit.pous {
        if let Some(counter_names) = pou_counters.get(&pou.name) {
            let variables: Vec<Variable> = counter_names
                .iter()
                .map(|name| Variable {
                    name: name.clone(),
                    data_type_declaration: DataTypeDeclaration::Reference {
                        referenced_type: "DINT".to_string(),
                        location: SourceLocation::internal(),
                    },
                    initializer: None,
                    address: None,
                    location: SourceLocation::internal(),
                })
                .collect();

            pou.variable_blocks.push(VariableBlock {
                variables,
                kind: VariableBlockType::Temp,
                ..Default::default()
            });
        }
    }
}

// ── Core lowering ───────────────────────────────────────────────────────────

/// Checks whether `stmt` is an assignment whose RHS is a `LiteralArray`. If so,
/// returns the resolved array type name and the lowered statements.
///
/// Only arrays whose elements contain non-constant expressions (e.g. function calls)
/// are lowered. Constant array literals are handled efficiently at codegen level via
/// memcpy from a materialized global constant.
fn try_lower_array_assignment(
    stmt: &AstNode,
    index: &Index,
    pou_type_name: &str,
    id_provider: &mut IdProvider,
    diagnostics: &mut Vec<Diagnostic>,
) -> Lowering {
    let AstStatement::Assignment(data) = stmt.get_stmt() else {
        return Lowering::NotNeeded;
    };

    let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) = data.right.get_stmt()
    else {
        return Lowering::NotNeeded;
    };

    // Only lower if the array contains non-constant expressions (function calls).
    // Constant array literals are handled at codegen via memcpy from a global.
    if !contains_non_constant_expression(elements) {
        return Lowering::NotNeeded;
    }

    let Some(array_info) = find_array_info(data.left.as_ref(), index, pou_type_name) else {
        return Lowering::NotNeeded;
    };

    // A literal with too few elements is gone after the lowering, so its warning is created here.
    let expected = array_info.total_elements();
    match count_elements(elements) {
        Some(found) if found > expected => return Lowering::TooManyElements,
        Some(found) if found < expected => diagnostics.push(Diagnostic::fewer_initial_array_values(
            indexed_variable_name(&data.left),
            expected as usize,
            found as usize,
            data.right.get_location(),
        )),
        _ => {}
    }

    Lowering::Lowered(lower_array_elements(data.left.as_ref(), elements, &array_info, id_provider))
}

/// Looks up the type of the assignment target and returns its array dimensions.
fn find_array_info(lhs: &AstNode, index: &Index, pou_type_name: &str) -> Option<ArrayInfo> {
    let lhs_type_name = find_lhs_type_name(lhs, index, pou_type_name)?;
    let type_info = index.find_effective_type_info(&lhs_type_name)?;

    let plc::typesystem::DataTypeInformation::Array { dimensions, .. } = type_info else {
        return None;
    };

    let mut dims = Vec::new();
    for dim in dimensions {
        let start = dim.start_offset.as_int_value(index).ok()?;
        let end = dim.end_offset.as_int_value(index).ok()?;
        let size = end - start + 1;
        if size <= 0 {
            return None;
        }
        dims.push(DimInfo { start, size });
    }

    Some(ArrayInfo { dims })
}

/// Returns the number of array elements that the lowering of a literal fills. Returns `None` for
/// a struct member without parentheses, such as `[x := 1]`, which validation rejects.
fn count_elements(elements: &AstNode) -> Option<i64> {
    match elements.get_stmt() {
        AstStatement::ExpressionList(expressions) => expressions.iter().map(count_element).sum(),
        _ => count_element(elements),
    }
}

fn count_element(element: &AstNode) -> Option<i64> {
    match element.get_stmt() {
        AstStatement::MultipliedStatement(MultipliedStatement { multiplier, .. }) => {
            Some(i64::from(*multiplier))
        }
        AstStatement::Assignment(_) => None,
        _ => Some(1),
    }
}

/// Returns `true` if the expression tree contains any non-constant expression
/// that cannot be evaluated at compile time, such as function calls or struct
/// literal initializers `(a := 1, b := 2)`.
fn contains_non_constant_expression(node: &AstNode) -> bool {
    !crate::helper::is_const_expression(node, None, None)
}

/// Determines the type name of the LHS of an assignment by consulting the index.
/// Handles `self.field`, `field`, and plain identifiers.
fn find_lhs_type_name(lhs: &AstNode, index: &Index, pou_type_name: &str) -> Option<String> {
    match lhs.get_stmt() {
        AstStatement::ReferenceExpr(plc_ast::ast::ReferenceExpr {
            access: plc_ast::ast::ReferenceAccess::Member(member),
            base,
        }) => {
            let member_name = member.get_flat_reference_name()?;

            if let Some(base) = base {
                // e.g. `self.arr` — resolve base type then find member
                let base_type = find_lhs_type_name(base, index, pou_type_name)?;
                let base_type_info = index.find_effective_type_info(&base_type)?;
                if let plc::typesystem::DataTypeInformation::Struct { name, .. } = base_type_info {
                    let member_entry = index.find_member(name, member_name)?;
                    Some(member_entry.get_type_name().to_string())
                } else {
                    None
                }
            } else if member_name == "self" {
                find_constructed_type_name(index, pou_type_name)
            } else {
                // Bare member reference (e.g. `arr` in function body) — the
                // initializer produces `ReferenceExpr { Member("arr"), base: None }`
                // for local/global variables. Resolve as a member of the current POU,
                // then as a global variable.
                index
                    .find_member(pou_type_name, member_name)
                    .or_else(|| index.find_global_variable(member_name))
                    .map(|v| v.get_type_name().to_string())
            }
        }
        // e.g. `arr[0]`: the element type of the array
        AstStatement::ReferenceExpr(plc_ast::ast::ReferenceExpr {
            access: plc_ast::ast::ReferenceAccess::Index(_),
            base: Some(base),
        }) => {
            let base_type = find_lhs_type_name(base, index, pou_type_name)?;
            match index.find_effective_type_info(&base_type)? {
                plc::typesystem::DataTypeInformation::Array { inner_type_name, .. } => {
                    Some(inner_type_name.to_string())
                }
                _ => None,
            }
        }
        AstStatement::Identifier(name) => {
            if name == "self" {
                Some(pou_type_name.to_string())
            } else {
                index
                    .find_member(pou_type_name, name)
                    .map(|v| v.get_type_name().to_string())
                    .or_else(|| index.find_effective_type_info(name).map(|_| name.clone()))
            }
        }
        _ => None,
    }
}

/// Returns the name of the POU/type that the constructor `pou_type_name` constructs.
/// `self` is a VAR_IN_OUT so its indexed type is a pointer (`__auto_pointer_to_tarr`).
/// Dereference through the pointer to get the actual type name (e.g. `tarr`).
fn find_constructed_type_name(index: &Index, pou_type_name: &str) -> Option<String> {
    index.find_member(pou_type_name, "self").map(|v| {
        let type_name = v.get_type_name();
        match index.find_effective_type_info(type_name) {
            Some(plc::typesystem::DataTypeInformation::Pointer { inner_type_name, .. }) => {
                inner_type_name.to_string()
            }
            _ => type_name.to_string(),
        }
    })
}

/// The core lowering: given the LHS reference, the array literal elements,
/// and the array dimension info, produces a list of statements.
fn lower_array_elements(
    lhs: &AstNode,
    elements: &AstNode,
    array_info: &ArrayInfo,
    id_provider: &mut IdProvider,
) -> LoweredResult {
    let mut statements = Vec::new();
    let mut counter_names = BTreeSet::new();
    let mut current_flat_offset: i64 = 0;

    match elements.get_stmt() {
        // [N(val)] — single multiplied segment
        AstStatement::MultipliedStatement(MultipliedStatement { multiplier, element }) => {
            let segment = lower_multiplied_segment(
                lhs,
                element,
                *multiplier,
                current_flat_offset,
                array_info,
                id_provider,
            );
            counter_names.extend(segment.counter_names);
            statements.extend(segment.statements);
        }

        // [e1, e2, ...] — expression list, may contain multiplied segments
        AstStatement::ExpressionList(expressions) => {
            for expr in expressions {
                match expr.get_stmt() {
                    AstStatement::MultipliedStatement(MultipliedStatement { multiplier, element }) => {
                        let segment = lower_multiplied_segment(
                            lhs,
                            element,
                            *multiplier,
                            current_flat_offset,
                            array_info,
                            id_provider,
                        );
                        counter_names.extend(segment.counter_names);
                        statements.extend(segment.statements);
                        current_flat_offset += i64::from(*multiplier);
                    }
                    _ => {
                        let indexed_lhs =
                            make_array_element_access(lhs, current_flat_offset, array_info, id_provider);
                        statements.push(make_element_assignment(indexed_lhs, expr, id_provider));
                        current_flat_offset += 1;
                    }
                }
            }
        }

        // Single value (unusual but valid: `[val]`)
        _ => {
            let indexed_lhs = make_array_element_access(lhs, current_flat_offset, array_info, id_provider);
            statements.push(make_element_assignment(indexed_lhs, elements, id_provider));
        }
    }

    LoweredResult { statements, counter_names }
}

/// Returns the name of the loop counter for an assignment to `lhs`. The elements of an array of
/// arrays are assigned inside the loop of the outer array, so every nesting level has its own
/// counter.
fn counter_name(lhs: &AstNode) -> String {
    match index_depth(lhs) {
        0 => IDX_VAR.to_string(),
        depth => format!("{IDX_VAR}_level{depth}"),
    }
}

/// Returns the name of the variable in a reference such as `self.values[0]`.
fn indexed_variable_name(node: &AstNode) -> &str {
    match node.get_stmt() {
        AstStatement::ReferenceExpr(plc_ast::ast::ReferenceExpr {
            access: plc_ast::ast::ReferenceAccess::Index(_),
            base: Some(base),
        }) => indexed_variable_name(base),
        _ => node.get_flat_reference_name().unwrap_or_default(),
    }
}

/// Returns the number of index accesses in a reference such as `arr[1].values[2]`.
fn index_depth(node: &AstNode) -> usize {
    match node.get_stmt() {
        AstStatement::ReferenceExpr(plc_ast::ast::ReferenceExpr { access, base: Some(base) }) => {
            let is_index = matches!(access, plc_ast::ast::ReferenceAccess::Index(_));
            usize::from(is_index) + index_depth(base)
        }
        _ => 0,
    }
}

/// Lowers a `MultipliedStatement(count, element)` segment.
/// Small counts → unrolled individual assignments.
/// Large counts on single-dim → a counted `WHILE TRUE` loop.
/// Large counts on multi-dim filling the whole array → nested counted `WHILE TRUE` loops.
/// Large counts on multi-dim (partial) → unrolled individual assignments.
fn lower_multiplied_segment(
    lhs: &AstNode,
    element: &AstNode,
    count: u32,
    flat_offset: i64,
    array_info: &ArrayInfo,
    id_provider: &mut IdProvider,
) -> LoweredResult {
    let use_generated_loop = count >= LOOP_THRESHOLD;

    if !use_generated_loop {
        // Small count: unroll to individual indexed assignments.
        return unroll_to_assignments(lhs, element, count, flat_offset, array_info, id_provider);
    }

    if array_info.is_single_dim() {
        // Single-dim, large: emit a counted `WHILE TRUE` loop.
        let start = array_info.dims[0].start + flat_offset;
        let end = start + i64::from(count) - 1;
        let counter_name = counter_name(lhs);
        let statements = make_counted_while_loop(lhs, element, &counter_name, start, end, id_provider);

        LoweredResult { statements, counter_names: BTreeSet::from([counter_name]) }
    } else if flat_offset == 0 && i64::from(count) == array_info.total_elements() {
        // Multi-dim, full fill: emit one counted `WHILE TRUE` loop per dimension.
        let statements = make_nested_while_loops(lhs, element, array_info, id_provider);
        let counter_names = array_info.nested_counter_names(&counter_name(lhs)).into_iter().collect();

        LoweredResult { statements, counter_names }
    } else {
        // Multi-dim, partial large: unroll with computed multi-dim indices.
        // This is rare but correct — each element gets its own assignment.
        unroll_to_assignments(lhs, element, count, flat_offset, array_info, id_provider)
    }
}

/// Unrolls a multiplied segment into individual indexed assignments.
fn unroll_to_assignments(
    lhs: &AstNode,
    element: &AstNode,
    count: u32,
    flat_offset: i64,
    array_info: &ArrayInfo,
    id_provider: &mut IdProvider,
) -> LoweredResult {
    let statements = (0..count)
        .map(|i| {
            let indexed_lhs =
                make_array_element_access(lhs, flat_offset + i64::from(i), array_info, id_provider);
            // One copy at the location of the element is enough for validation to check it once
            if i == 0 {
                make_element_assignment(indexed_lhs, element, id_provider)
            } else {
                AstFactory::create_assignment(indexed_lhs, element.clone(), id_provider.next_id())
            }
        })
        .collect();
    LoweredResult { statements, counter_names: BTreeSet::new() }
}

// ── AST construction helpers ────────────────────────────────────────────────

/// Creates `lhs := element` at the location of the element. The indexed target has no location of
/// its own, and validation checks an assignment only when it has one.
fn make_element_assignment(lhs: AstNode, element: &AstNode, id_provider: &mut IdProvider) -> AstNode {
    let mut assignment = AstFactory::create_assignment(lhs, element.clone(), id_provider.next_id());
    assignment.location = element.get_location();
    assignment
}

/// Creates the appropriate indexed access for a given flat offset.
/// For single-dim arrays: `lhs[start + flat_offset]`.
/// For multi-dim arrays: `lhs[i0, i1, ...]` with computed indices.
fn make_array_element_access(
    lhs: &AstNode,
    flat_offset: i64,
    array_info: &ArrayInfo,
    id_provider: &mut IdProvider,
) -> AstNode {
    if array_info.is_single_dim() {
        make_indexed_access(lhs, array_info.dims[0].start + flat_offset, id_provider)
    } else {
        let indices = array_info.flat_to_indices(flat_offset);
        make_multi_dim_indexed_access(lhs, &indices, id_provider)
    }
}

/// Creates `lhs[i0, i1, ...]` for multi-dimensional array access.
fn make_multi_dim_indexed_access(lhs: &AstNode, indices: &[i64], id_provider: &mut IdProvider) -> AstNode {
    let loc = SourceLocation::internal();
    let idx_nodes: Vec<AstNode> = indices.iter().map(|&i| make_int_literal(i, id_provider)).collect();
    let idx_expr = AstFactory::create_expression_list(idx_nodes, loc.clone(), id_provider.next_id());
    AstFactory::create_index_reference(idx_expr, Some(lhs.clone()), id_provider.next_id(), loc)
}

/// Creates `lhs[index_literal]` for single-dimension array access.
fn make_indexed_access(lhs: &AstNode, index: i64, id_provider: &mut IdProvider) -> AstNode {
    let idx_node = make_int_literal(index, id_provider);
    AstFactory::create_index_reference(
        idx_node,
        Some(lhs.clone()),
        id_provider.next_id(),
        SourceLocation::internal(),
    )
}

/// Creates:
/// ```text
/// __literal_idx := start;
/// WHILE TRUE DO
///     IF __literal_idx > end THEN
///         EXIT;
///     END_IF
///
///     lhs[__literal_idx] := element;
///     __literal_idx := __literal_idx + 1;
/// END_WHILE
/// ```
/// Used for single-dimension arrays.
fn make_counted_while_loop(
    lhs: &AstNode,
    element: &AstNode,
    counter_name: &str,
    start: i64,
    end: i64,
    id_provider: &mut IdProvider,
) -> Vec<AstNode> {
    let idx_ref = make_member_reference(counter_name, id_provider);
    let indexed_lhs = AstFactory::create_index_reference(
        idx_ref,
        Some(lhs.clone()),
        id_provider.next_id(),
        SourceLocation::internal(),
    );

    // Generate the element store inside the counted loop.
    let body_assignment = make_element_assignment(indexed_lhs, element, id_provider);

    make_canonical_counting_loop(counter_name, start, end, vec![body_assignment], id_provider)
}

/// Creates nested counted `WHILE TRUE` loops for multi-dimensional arrays:
/// ```text
/// __literal_idx_0 := dim0_start;
/// WHILE TRUE DO
///     IF __literal_idx_0 > dim0_end THEN EXIT; END_IF
///
///     __literal_idx_1 := dim1_start;
///     WHILE TRUE DO
///         IF __literal_idx_1 > dim1_end THEN EXIT; END_IF
///         ...
///             lhs[__literal_idx_0, __literal_idx_1, ...] := element;
///         ...
///         __literal_idx_1 := __literal_idx_1 + 1;
///     END_WHILE
///
///     __literal_idx_0 := __literal_idx_0 + 1;
/// END_WHILE
/// ```
fn make_nested_while_loops(
    lhs: &AstNode,
    element: &AstNode,
    array_info: &ArrayInfo,
    id_provider: &mut IdProvider,
) -> Vec<AstNode> {
    let loc = SourceLocation::internal();
    let counter_names = array_info.nested_counter_names(&counter_name(lhs));

    // Create the indexed access using one counter variable per dimension.
    let idx_refs: Vec<AstNode> =
        counter_names.iter().map(|name| make_member_reference(name, id_provider)).collect();
    let idx_expr = AstFactory::create_expression_list(idx_refs, loc.clone(), id_provider.next_id());
    let indexed_lhs =
        AstFactory::create_index_reference(idx_expr, Some(lhs.clone()), id_provider.next_id(), loc.clone());

    // Build the final element store, then wrap it in one counted loop per dimension.
    let assignment = make_element_assignment(indexed_lhs, element, id_provider);
    let mut statements = vec![assignment];

    for i in (0..array_info.dims.len()).rev() {
        let counter_name = &counter_names[i];
        let start = array_info.dims[i].start;
        let end = start + array_info.dims[i].size - 1;

        statements = make_canonical_counting_loop(counter_name, start, end, statements, id_provider);
    }

    statements
}

/// Wraps a body in the canonical counted-loop skeleton used after loop lowering.
fn make_canonical_counting_loop(
    counter_name: &str,
    start: i64,
    end: i64,
    body: Vec<AstNode>,
    id_provider: &mut IdProvider,
) -> Vec<AstNode> {
    // Materialize the loop bounds and the counter references they operate on.
    let start_value = make_int_literal(start, id_provider);
    let end_value = make_int_literal(end, id_provider);
    let one = make_int_literal(1, id_provider);

    let counter_init_target = make_member_reference(counter_name, id_provider);
    let counter_guard_value = make_member_reference(counter_name, id_provider);
    let counter_increment_target = make_member_reference(counter_name, id_provider);
    let counter_increment_value = make_member_reference(counter_name, id_provider);

    // Initialize the counter before entering the canonical `WHILE TRUE` loop.
    let counter_init = helper::create_internal_assignment(counter_init_target, start_value, id_provider);

    // Exit once the loop has advanced past the inclusive upper bound.
    let exit_condition = helper::create_internal_binary_expression(
        counter_guard_value,
        Operator::Greater,
        end_value,
        id_provider,
    );
    let exit_guard = helper::create_if_then_exit(exit_condition, id_provider);

    // Advance the counter after the lowered loop body.
    let increment_value =
        helper::create_internal_binary_expression(counter_increment_value, Operator::Plus, one, id_provider);
    let counter_increment =
        helper::create_internal_assignment(counter_increment_target, increment_value, id_provider);

    // Wrap the guard, body, and increment in the infinite-loop skeleton that codegen expects.
    let mut loop_body = Vec::with_capacity(body.len() + 2);
    loop_body.push(exit_guard);
    loop_body.extend(body);
    loop_body.push(counter_increment);

    let while_loop = helper::create_while_true_loop(id_provider, loop_body);

    vec![counter_init, while_loop]
}

mod helper {
    use plc_ast::{
        ast::{AstFactory, AstNode, Operator},
        control_statements::{ConditionalBlock, IfStatement, LoopStatement},
        literals::AstLiteral,
        provider::IdProvider,
    };
    use plc_source::source_location::SourceLocation;

    pub fn create_internal_literal_true(ids: &mut IdProvider) -> AstNode {
        AstFactory::create_literal(AstLiteral::Bool(true), SourceLocation::internal(), ids.next_id())
    }

    pub fn create_if_then_exit(condition: AstNode, ids: &mut IdProvider) -> AstNode {
        let location = SourceLocation::internal();

        AstFactory::create_if_statement(
            IfStatement {
                blocks: vec![ConditionalBlock {
                    condition: Box::new(condition),
                    body: vec![AstFactory::create_exit_statement(SourceLocation::internal(), ids.next_id())],
                }],
                else_block: Vec::new(),
                end_location: location.clone(),
            },
            location,
            ids.next_id(),
        )
    }

    pub fn create_while_true_loop(ids: &mut IdProvider, body: Vec<AstNode>) -> AstNode {
        let statement = LoopStatement {
            condition: Box::new(create_internal_literal_true(ids)),
            body,
            end_location: SourceLocation::internal(),
        };

        AstFactory::create_while_statement(statement, SourceLocation::internal(), ids.next_id())
    }

    pub fn create_internal_binary_expression(
        left: AstNode,
        operator: Operator,
        right: AstNode,
        ids: &mut IdProvider,
    ) -> AstNode {
        let mut expr = AstFactory::create_binary_expression(left, operator, right, ids.next_id());
        expr.location = SourceLocation::internal();
        expr
    }

    pub fn create_internal_assignment(left: AstNode, right: AstNode, ids: &mut IdProvider) -> AstNode {
        let mut assignment = AstFactory::create_assignment(left, right, ids.next_id());
        assignment.location = SourceLocation::internal();
        assignment
    }
}

// ── Primitive helpers ───────────────────────────────────────────────────────

fn make_int_literal(value: i64, id_provider: &mut IdProvider) -> AstNode {
    AstFactory::create_literal(
        AstLiteral::Integer(value as i128),
        SourceLocation::internal(),
        id_provider.next_id(),
    )
}

fn make_member_reference(name: &str, id_provider: &mut IdProvider) -> AstNode {
    AstFactory::create_member_reference(
        AstFactory::create_identifier(name, SourceLocation::internal(), id_provider.next_id()),
        None,
        id_provider.next_id(),
    )
}
