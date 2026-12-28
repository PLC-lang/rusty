//! Lowering of interface method calls and assignments into fat-pointer based dispatch
//!
//! This module transforms interface-typed variables and method calls into a fat-pointer representation that
//! enables dynamic dispatch at runtime. While the sibling module [`super::pou`] handles dispatch through
//! virtual tables (vtables) for inheritance hierarchies, this module handles the distinct case of *interface
//! dispatch* using interface tables (itables, see [`crate::lowering::polymorphism::table::interface`]).
//!
//! # Fat pointers
//!
//! An interface-typed variable cannot hold a concrete instance directly, because different implementors may
//! have different sizes and layouts. Instead, each interface variable is replaced with a `__FATPOINTER`
//! struct containing two void pointers. For example, assuming an interface `IA`:
//!
//! ```text
//! // Before:
//! VAR
//!     reference : IA;
//! END_VAR
//!
//! // After:
//! VAR
//!     reference : __FATPOINTER;
//! END_VAR
//! ```
//!
//! Where `__FATPOINTER` is defined as:
//!
//! ```text
//! TYPE __FATPOINTER:
//!     STRUCT
//!         data:  POINTER TO __VOID;  // address of the concrete instance
//!         table: POINTER TO __VOID;  // address of the itable for this (interface, POU) pair
//!     END_STRUCT
//! END_TYPE
//! ```
//!
//! # Assignments
//!
//! When a concrete POU instance is assigned to an interface variable, the assignment is expanded into two
//! field assignments that populate the fat pointer. For example, given an `instance` of type `FbA` which
//! implements `IA`:
//!
//! ```text
//! // Before:
//! reference := instance;
//!
//! // After:
//! reference.data  := ADR(instance);
//! reference.table := ADR(__itable_IA_FbA_instance);
//! ```
//!
//! # Interface method calls
//!
//! Calling a method through an interface variable is transformed into an indirect call through the itable.
//! The transformation has four steps:
//!
//! ```text
//! // Before:
//! reference.foo(args)
//!
//! // After:
//! // Step 1: prepend the data pointer as implicit first argument:
//! reference.foo(reference.data^, args)
//!
//! // Step 2: replace the base with a dereferenced table access:
//! reference.table^.foo(reference.data^, args)
//!
//! // Step 3: cast to the concrete itable type:
//! __itable_IA#(reference.table^).foo(reference.data^, args)
//!
//! // Step 4 (final): dereference the function pointer:
//! __itable_IA#(reference.table^).foo^(reference.data^, args)
//! ```
//!
//! # Comparisons with zero
//!
//! Comparing an interface variable with `0` checks whether an instance is assigned, so the comparison
//! uses the data pointer, on either side of `=` or `<>`:
//!
//! ```text
//! // Before:
//! reference <> 0
//!
//! // After:
//! reference.data <> 0
//! ```
//!
//! # Call arguments
//!
//! When a concrete POU instance is passed as an argument where an interface type is expected, a temporary fat
//! pointer is allocated and populated before the call. The alloca is necessary because the callee expects a
//! `__FATPOINTER` value, but the caller only has the concrete instance; there is no pre-existing fat pointer
//! to pass.
//!
//! ```text
//! // Before:
//! consumer(instance);
//!
//! // After:
//! alloca __fatpointer_0 : __FATPOINTER;
//! __fatpointer_0.data  := ADR(instance);
//! __fatpointer_0.table := ADR(__itable_IA_FbA_instance);
//! consumer(__fatpointer_0);
//! ```
//!
//! # Interface upcasting
//!
//! When assigning a child interface to a parent interface variable (e.g. `refIA := refIB` where `IB EXTENDS
//! IA`), the `.data` pointer can be copied directly but the `.table` pointer must change — it points to an
//! `__itable_IB_*` but needs to point to the corresponding `__itable_IA_*` for the same POU. Since the
//! concrete POU is only known at runtime, each itable struct embeds `__upcast_<ancestor>` pointer fields
//! (one per ancestor interface, see [`crate::lowering::polymorphism::table::interface`]) that point directly
//! to the correct ancestor itable instance. This gives O(1) upcast resolution via a single field read:
//!
//! ```text
//! // Before:
//! refIA := refIB;
//!
//! // After:
//! refIA.data  := refIB.data;
//! refIA.table := __itable_IB#(refIB.table^).__upcast_IA;
//! ```
//!
//! The same transformation applies when passing a child interface as a call argument where a parent interface
//! is expected — a temporary fat pointer is allocated with the upcasted table.
//!
// TODO: Consider switching from `log` to the `tracing` crate for structured, span-based logging. This would
// give us automatic indentation and hierarchical span nesting, making the visitor call flow much easier to
// follow.

use plc_ast::{
    ast::{
        flatten_expression_list, resolve_argument_slots, steal_expression_list, Allocation, Assignment,
        AstFactory, AstNode, AstStatement, BinaryExpression, CallStatement, CompilationUnit,
        DataType as AstDataType, DataTypeDeclaration, LinkageType, Operator, UserTypeDeclaration, Variable,
    },
    mut_visitor::{clone_with_new_ids, AstVisitorMut, WalkerMut},
    provider::IdProvider,
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::source_location::SourceLocation;

use crate::{
    index::{Index, VariableIndexEntry},
    resolver::{AnnotationMap, AnnotationMapImpl, StatementAnnotation},
    typesystem::{DataType, VOID_INTERNAL_NAME},
};

use super::validation::{self, Binding};

pub const FATPOINTER_TYPE_NAME: &str = "__FATPOINTER";
const FATPOINTER_DATA_FIELD_NAME: &str = "data";
const FATPOINTER_TABLE_FIELD_NAME: &str = "table";

pub struct InterfaceDispatchLowerer<'a> {
    ids: IdProvider,
    index: &'a Index,
    annotations: &'a AnnotationMapImpl,

    /// Set to `true` when any interface-typed variable is encountered. Triggers injection of
    /// the `__FATPOINTER` struct definition into the first compilation unit.
    needs_fatpointer: bool,

    /// Tracks call-argument nesting depth, if any.
    in_call_args: usize,

    /// Diagnostics collected during traversal. Validation checks that must run during lowering
    /// (before interface types are rewritten) push errors here instead of into the normal
    /// validation pipeline.
    diagnostics: Vec<Diagnostic>,

    /// Statements to insert *before* the current statement in the drain loop. Cleared at the
    /// start of each iteration. Used when a call argument needs wrapping: the temporary fat
    /// pointer must be allocated and populated before the call itself:
    ///
    /// ```text
    /// // Source:
    /// consumer(instance);
    ///
    /// // Preamble (3 nodes):
    /// alloca __fatpointer_0 : __FATPOINTER;
    /// __fatpointer_0.data  := ADR(instance);
    /// __fatpointer_0.table := ADR(__itable_IA_FbA_instance);
    ///
    /// // Original statement (argument replaced in-place):
    /// consumer(__fatpointer_0);
    /// ```
    preamble: Vec<AstNode>,

    /// When set, the original statement is dropped and these nodes are emitted instead.
    /// Used for assignment expansion where one statement becomes two:
    ///
    /// ```text
    /// // Source (1 statement):
    /// reference := instance;
    ///
    /// // Replacement (2 statements):
    /// reference.data  := ADR(instance);
    /// reference.table := ADR(__itable_IA_FbA_instance);
    /// ```
    replacement: Option<Vec<AstNode>>,

    /// Monotonic counter for generating unique fat-pointer temporary names
    /// (`__fatpointer_0`, `__fatpointer_1`, ...). Never reset; each call-argument wrap site
    /// gets a distinct alloca across the entire compilation unit.
    fp_counter: usize,
}

impl<'a> InterfaceDispatchLowerer<'a> {
    pub fn new(ids: IdProvider, index: &'a Index, annotations: &'a AnnotationMapImpl) -> Self {
        InterfaceDispatchLowerer {
            ids,
            index,
            annotations,
            needs_fatpointer: false,
            in_call_args: 0,
            diagnostics: Vec::new(),
            preamble: Vec::new(),
            replacement: None,
            fp_counter: 0,
        }
    }

    /// Entry point into the interface dispatch lowering pass.
    /// Returns any diagnostics produced by interface validation checks.
    pub fn lower(&mut self, units: &mut [CompilationUnit]) -> Vec<Diagnostic> {
        for unit in units.iter_mut() {
            self.visit_compilation_unit(unit);
        }

        // If any interface-typed variable was encountered, inject the __FATPOINTER struct
        // into the first compilation unit so it is available for later pipeline stages.
        if self.needs_fatpointer {
            if let Some(unit) = units.first_mut() {
                unit.user_types.push(helper::create_fat_pointer_struct());
            }
        }

        std::mem::take(&mut self.diagnostics)
    }
}

impl<'a> AstVisitorMut for InterfaceDispatchLowerer<'a> {
    fn visit_data_type_declaration(&mut self, data_type_declaration: &mut DataTypeDeclaration) {
        if let DataTypeDeclaration::Reference { referenced_type, .. } = data_type_declaration {
            if self.index.find_effective_type_by_name(referenced_type).is_some_and(DataType::is_interface) {
                *referenced_type = FATPOINTER_TYPE_NAME.to_string();
                self.needs_fatpointer = true;
            }
        }

        data_type_declaration.walk(self);
    }

    fn visit_implementation(&mut self, implementation: &mut plc_ast::ast::Implementation) {
        if implementation.location.is_internal() {
            return;
        }

        implementation.walk(self);
    }

    fn visit_statement_list(&mut self, stmts: &mut Vec<AstNode>) {
        // Save any preamble accumulated by the parent context (e.g. from a control flow
        // condition walk). Without this, the drain loop below would clear it on its first
        // iteration, losing preamble generated outside this statement list.
        let saved_preamble = std::mem::take(&mut self.preamble);

        let original = std::mem::take(stmts);
        let mut output = Vec::with_capacity(original.len());

        for mut stmt in original {
            self.preamble.clear();
            self.replacement = None;

            stmt.walk(self);

            // Flush any accumulated preamble before the statement (e.g. fat-pointer allocas).
            output.append(&mut self.preamble);

            // Either emit the replacement statements or the (potentially mutated) original.
            match self.replacement.take() {
                Some(expansion) => output.extend(expansion),
                None => output.push(stmt),
            }
        }

        *stmts = output;

        // Restore the parent's preamble so it gets flushed at the correct level.
        self.preamble = saved_preamble;
    }

    fn visit_assignment(&mut self, node: &mut AstNode) {
        let AstStatement::Assignment(Assignment { left, right }) = &mut node.stmt else {
            return;
        };

        // Walk children first so nested calls/expressions are processed before we inspect types.
        left.walk(self);
        right.walk(self);

        // Named call arguments like `in1 := instance` are Assignment nodes too, but
        // `visit_call_statement` is responsible for those.
        if self.in_call_args > 0 {
            return;
        }

        let lhs_type = self.annotations.get_type_or_void(left, self.index);
        let rhs_type = self.annotations.get_type_or_void(right, self.index);
        let rhs_type_hint = self.annotations.get_hint_or_void(right, self.index);

        // Interface-to-interface assignment (e.g. `refIA := refIB` where IB extends IA)
        if lhs_type.is_interface() && rhs_type.is_interface() {
            if lhs_type == rhs_type {
                // Simple memcpy, codegen does this for us; the itable layout is identical,
                // only the data field points to potentially different instances.
                return;
            }

            let rhs_interface_name = rhs_type.get_name();
            let lhs_interface_name = lhs_type.get_name();

            if let Some(diagnostic) = validation::validate_interface_assignment(
                self.index,
                rhs_interface_name,
                lhs_interface_name,
                &node.location,
            ) {
                self.diagnostics.push(diagnostic);

                // Drop the invalid statement so downstream validation doesn't see a
                // confusing `__FATPOINTER` type mismatch after interface types are rewritten.
                self.replacement = Some(vec![]);
                return;
            }

            // Upcasting: RHS is a child interface, LHS is an ancestor interface.
            // Expand into: lhs.data := rhs.data; lhs.table := __itable_<rhs>#(rhs.table^).__upcast_<lhs>
            let data_assign = helper::create_data_copy(&mut self.ids, left, right);
            let table_assign = helper::create_upcast_table_assignment(
                &mut self.ids,
                left,
                right,
                rhs_interface_name,
                lhs_interface_name,
            );
            self.replacement = Some(vec![data_assign, table_assign]);
            return;
        }

        // Check if this is an interface assignment: LHS is interface-typed, RHS is a concrete
        // POU that will be treated as the lhs-interface type (type-hint).
        if !(lhs_type.is_interface() && rhs_type_hint.is_interface()) {
            // Not a valid polymorphic assignment
            return;
        }

        let interface_name = lhs_type.get_name();
        let pou_name = rhs_type.get_name();

        if let Some(diagnostic) = validation::validate_pou_implements_interface(
            self.index,
            pou_name,
            interface_name,
            &node.location,
        ) {
            self.diagnostics.push(diagnostic);

            // Drop the invalid statement so downstream validation doesn't see a
            // confusing `__FATPOINTER` type mismatch after interface types are rewritten.
            self.replacement = Some(vec![]);
            return;
        }

        // Replace the original assignment with the two fat-pointer field assignments.
        let data_assign = helper::create_data_assignment(&mut self.ids, left, right);
        let table_assign = helper::create_table_assignment(&mut self.ids, left, interface_name, pou_name);
        self.replacement = Some(vec![data_assign, table_assign]);
    }

    fn visit_ref_assignment(&mut self, node: &mut AstNode) {
        let AstStatement::RefAssignment(Assignment { left, right }) = &mut node.stmt else {
            return;
        };

        left.walk(self);
        right.walk(self);

        if self.in_call_args > 0 {
            return;
        }

        // A zero literal is a null binding
        if right.is_zero() {
            return;
        }

        // A right side that stays a non-reference (a literal, an expression, a call returning an
        // elementary value or a pointer) and an `AT` alias on the left are reported by the validator,
        // with a more precise message than a type mismatch. A call returning an aggregate or an
        // interface, including a property read, becomes a reference to a temporary later, so it is
        // checked here
        if !helper::is_bindable_reference(self.index, self.annotations, right)
            || self.annotations.get(left).is_some_and(|it| it.is_alias())
        {
            return;
        }

        // A reference to an interface binds the target's fat pointer, so the types must match
        let expected = helper::get_ref_assignment_target(self.index, self.annotations, left);
        let received =
            helper::get_target_type(self.index, self.annotations.get_type_or_void(right, self.index));
        if received.is_void() || !(expected.is_interface() || received.is_interface()) {
            return;
        }

        let declaration = match self.annotations.get(left) {
            Some(StatementAnnotation::Variable { qualified_name, .. }) => {
                self.index.find_fully_qualified_variable(qualified_name)
            }
            _ => None,
        };
        let binding = Binding::RefAssignment { name: validation::get_reference_text(left), declaration };

        if let Some(diagnostic) = validation::validate_bound_interface_argument(
            self.index,
            expected,
            received,
            &binding,
            right,
            &node.location,
        ) {
            self.diagnostics.push(diagnostic);

            // Drop the invalid statement, as for invalid assignments.
            self.replacement = Some(vec![]);
        }
    }

    fn visit_binary_expression(&mut self, node: &mut AstNode) {
        let AstStatement::BinaryExpression(BinaryExpression { operator, left, right }) = &mut node.stmt
        else {
            unreachable!();
        };

        left.walk(self);
        right.walk(self);

        // `itf = 0` and `itf <> 0` compare the instance address: `itf.data = 0`
        if !matches!(operator, Operator::Equal | Operator::NotEqual) {
            return;
        }

        let is_interface =
            |node: &AstNode| self.annotations.get_type_or_void(node, self.index).is_interface();
        if is_interface(left) && right.is_zero() {
            **left = helper::create_member_access(&mut self.ids, left, FATPOINTER_DATA_FIELD_NAME);
        } else if left.is_zero() && is_interface(right) {
            **right = helper::create_member_access(&mut self.ids, right, FATPOINTER_DATA_FIELD_NAME);
        }
    }

    fn visit_call_statement(&mut self, node: &mut AstNode) {
        let AstStatement::CallStatement(CallStatement { operator, parameters }) = &mut node.stmt else {
            unreachable!();
        };

        // Walk the operator first (processes nested interface method calls depth-first).
        operator.walk(self);

        // Walk parameters with the `in_call_args` guard active. This prevents `visit_assignment`
        // from expanding named arguments like `in1 := instance` into fat-pointer field assignments.
        // The counter nests correctly for cases like `foo(in1 := bar(in2 := instance))`.
        if let Some(ref mut params) = parameters {
            self.in_call_args += 1;
            params.walk(self);
            self.in_call_args -= 1;
        }

        // --- Call argument wrapping ---
        // Inspect each argument: if a concrete POU is passed where an interface is expected,
        // allocate a temporary fat pointer in the preamble and replace the argument in-place.
        // Arguments bound to the caller's storage (by-reference parameters and outputs) are
        // validated instead, never wrapped.
        if let Some(ref mut params) = parameters {
            let call_parameters = helper::find_call_parameters(self.index, self.annotations, operator);
            let callee = validation::get_reference_text(operator)
                .or_else(|| self.annotations.get_call_name(operator).map(str::to_string))
                .unwrap_or_default();

            // Bind the flattened arguments, as the resolver does: a multiplied `2(d)` fills two slots
            let mut slots = resolve_argument_slots(
                &flatten_expression_list(params),
                call_parameters.iter().map(|it| it.get_name()),
            )
            .into_iter();
            let mut args = steal_expression_list(params);

            for arg in args.iter_mut() {
                // An argument that fills several slots is one node shared by all of them, so it is
                // neither wrapped nor validated per slot
                let width = flatten_expression_list(arg).len();
                let &[slot] = slots.by_ref().take(width).collect::<Vec<_>>().as_slice() else {
                    continue;
                };
                let parameter = slot.and_then(|slot| call_parameters.get(slot).copied());

                match &mut arg.stmt {
                    // Named argument (input, output, or in-out). Inspect and potentially replace the RHS.
                    AstStatement::Assignment(Assignment { right, .. })
                    | AstStatement::OutputAssignment(Assignment { right, .. })
                    | AstStatement::RefAssignment(Assignment { right, .. }) => {
                        self.lower_argument(helper::get_single_argument_mut(right), parameter, &callee);
                    }

                    // Positional argument. Inspect and potentially replace the whole node, or the
                    // node inside parentheses or a multiplier of 1.
                    _ => {
                        self.lower_argument(helper::get_single_argument_mut(arg), parameter, &callee);
                    }
                }
            }

            // Rebuild the parameter list from the (potentially mutated) arguments.
            let location = params.get_location();
            **params = AstFactory::create_expression_list(args, location, self.ids.next_id());
        }

        // --- Direct interface reference calls ---
        // `refIA()` is invalid. Validate it here before codegen would later stumble over the
        // still-unlowered interface-typed operator.
        if let Some(diagnostic) =
            validation::validate_direct_interface_call(self.annotations, self.index, operator)
        {
            self.diagnostics.push(diagnostic);

            // Drop the enclosing statement so downstream codegen does not trip over the still-invalid
            // direct interface call after we already emitted the user-facing diagnostic.
            self.replacement = Some(vec![]);
            return;
        }

        // --- Interface method call rewriting ---
        // Check if the call operator's base is an interface-typed variable. If so, rewrite the
        // call into an indirect dispatch through the itable.
        let Some(base) = operator.get_base_ref_expr() else {
            return;
        };

        let Some(base_type) = self.annotations.get_type(base, self.index) else {
            return;
        };

        if !base_type.is_interface() {
            return;
        }

        let interface_name = base_type.get_name().to_string();
        helper::rewrite_interface_method_call(&mut self.ids, operator, parameters, &interface_name);
    }
}

impl InterfaceDispatchLowerer<'_> {
    /// Validates `arg` if it binds to the caller's storage, otherwise wraps it if needed.
    fn lower_argument(&mut self, arg: &mut AstNode, parameter: Option<&VariableIndexEntry>, callee: &str) {
        let bound = parameter
            .and_then(|it| helper::get_storage_binding(self.index, it, callee).map(|binding| (it, binding)));
        match bound {
            Some((parameter, binding)) => self.validate_bound_argument(arg, parameter, &binding),
            None => self.maybe_wrap_argument(arg),
        }
    }

    /// Validates an argument that the callee reads and writes in place (a by-reference parameter
    /// or an output). A fat pointer for one interface cannot stand in for another type, so if
    /// either side is an interface, both types must be the same.
    fn validate_bound_argument(
        &mut self,
        arg: &mut AstNode,
        parameter: &VariableIndexEntry,
        binding: &Binding,
    ) {
        // An unbound output (`out =>`) has nothing to check
        if matches!(arg.stmt, AstStatement::EmptyStatement(_)) {
            return;
        }

        let expected = helper::get_target_type(
            self.index,
            self.index.get_effective_type_or_void_by_name(parameter.get_type_name()),
        );
        let received =
            helper::get_target_type(self.index, self.annotations.get_type_or_void(arg, self.index));
        // Only interface targets are checked here. A variable-length array parameter cannot take
        // a temporary in its place, and a pointer target (`REFERENCE TO IA`) is compared with
        // its dereferenced argument; the validator handles both
        if received.is_void()
            || expected.is_vla()
            || expected.get_type_information().is_pointer()
            || expected.get_type_information().is_generic(self.index)
            || !(expected.is_interface() || received.is_interface())
        {
            return;
        }

        let Some(diagnostic) = validation::validate_bound_interface_argument(
            self.index,
            expected,
            received,
            binding,
            arg,
            &arg.location,
        ) else {
            return;
        };
        self.diagnostics.push(diagnostic);

        // Replace the argument with a temporary of the parameter's type, so the validator does
        // not report it again with the rewritten `__FATPOINTER` type.
        let (name, type_name) = if expected.is_interface() {
            (format!("__fatpointer_{}", self.fp_counter), FATPOINTER_TYPE_NAME)
        } else {
            (format!("__argument_{}", self.fp_counter), expected.get_name())
        };
        self.fp_counter += 1;
        self.preamble.push(helper::create_alloca(&mut self.ids, &name, type_name));
        *arg = helper::create_identifier_ref(&mut self.ids, &name);
    }

    /// Checks whether `arg` is a concrete POU being passed where an interface is expected.
    /// If so, generates a temporary fat pointer (alloca + field assignments) in `self.preamble`
    /// and replaces `arg` in-place with a reference to the temporary.
    fn maybe_wrap_argument(&mut self, arg: &mut AstNode) {
        let actual_type = self.annotations.get_type_or_void(arg, self.index);
        let expected_type = self.annotations.get_hint_or_void(arg, self.index);

        // Not an interface parameter, nothing to do.
        if !expected_type.is_interface() {
            return;
        }

        // Argument is already interface-typed — validate compatibility before upcasting.
        if actual_type.is_interface() {
            let source_iface = actual_type.get_name();
            let target_iface = expected_type.get_name();

            if let Some(diagnostic) = validation::validate_interface_assignment(
                self.index,
                source_iface,
                target_iface,
                &arg.location,
            ) {
                self.diagnostics.push(diagnostic);
                return;
            }
        }

        // Already the right interface type (or same concrete type), no wrapping needed.
        if actual_type == expected_type {
            return;
        }

        let pou_name = actual_type.get_name();
        let interface_name = expected_type.get_name();

        if let Some(diagnostic) =
            validation::validate_pou_implements_interface(self.index, pou_name, interface_name, &arg.location)
        {
            self.diagnostics.push(diagnostic);

            // Replace the argument with a dummy fat pointer so the call remains structurally
            // valid and doesn't trigger confusing `__FATPOINTER` type errors downstream.
            let fp_name = format!("__fatpointer_{}", self.fp_counter);
            self.fp_counter += 1;
            self.preamble.push(helper::create_alloca(&mut self.ids, &fp_name, FATPOINTER_TYPE_NAME));
            *arg = helper::create_identifier_ref(&mut self.ids, &fp_name);

            return;
        }

        // Generate a unique name for the temporary fat pointer.
        let fp_name = format!("__fatpointer_{}", self.fp_counter);
        self.fp_counter += 1;

        // Build the reference node that will replace the original argument.
        let fp_ref = helper::create_identifier_ref(&mut self.ids, &fp_name);
        let alloca = helper::create_alloca(&mut self.ids, &fp_name, FATPOINTER_TYPE_NAME);
        self.preamble.push(alloca);

        if actual_type.is_interface() {
            // Upcast: actual is a different (child) interface, copy .data and read __upcast_* for .table.
            let rhs_interface_name = actual_type.get_name();
            let lhs_interface_name = expected_type.get_name();
            let data_copy = helper::create_data_copy(&mut self.ids, &fp_ref, arg);
            let table_assign = helper::create_upcast_table_assignment(
                &mut self.ids,
                &fp_ref,
                arg,
                rhs_interface_name,
                lhs_interface_name,
            );

            self.preamble.push(data_copy);
            self.preamble.push(table_assign);
        } else {
            // POU-to-interface: wrap concrete instance in a fat pointer with ADR() + itable instance.
            let interface_name = expected_type.get_name();
            let pou_name = actual_type.get_name();
            let data_assign = helper::create_data_assignment(&mut self.ids, &fp_ref, arg);
            let table_assign =
                helper::create_table_assignment(&mut self.ids, &fp_ref, interface_name, pou_name);

            self.preamble.push(data_assign);
            self.preamble.push(table_assign);
        }

        // Replace the argument in-place with the fat pointer reference.
        *arg = fp_ref;
    }
}

/// Helper functions for AST construction and type checking.
mod helper {
    use super::*;
    use crate::{
        builtins, lowering::polymorphism::table::interface::helper as itable_helper,
        typesystem::DataTypeInformation,
    };
    use plc_ast::ast::MultipliedStatement;

    /// Rewrites an interface method call into an indirect dispatch through the itable.
    /// Applies four in-place transformations to the operator and parameters:
    ///
    /// ```text
    /// reference.foo(args)
    ///   → __itable_IA#(reference.table^).foo^(reference.data^, args)
    /// ```
    pub fn rewrite_interface_method_call(
        ids: &mut IdProvider,
        operator: &mut AstNode,
        parameters: &mut Option<Box<AstNode>>,
        interface_name: &str,
    ) {
        // Clone the base with fresh IDs before any mutation. We need the original for building
        // `.data^` (step 1) while step 2 will consume the in-tree base for `.table^`.
        // The caller (`visit_call_statement`) already verified that operator has a base ref expression.
        let base = clone_with_new_ids(operator.get_base_ref_expr().unwrap(), ids);

        // Step 1: Prepend the data pointer as the implicit first argument.
        // reference.foo(args) → reference.foo(reference.data^, args)
        let data_deref = AstFactory::create_deref_reference(
            AstFactory::create_member_reference(
                AstFactory::create_identifier(
                    FATPOINTER_DATA_FIELD_NAME,
                    SourceLocation::internal(),
                    ids.next_id(),
                ),
                Some(base),
                ids.next_id(),
            ),
            ids.next_id(),
            SourceLocation::internal(),
        );

        match parameters {
            None => {
                *parameters = Some(Box::new(data_deref));
            }
            Some(ref mut params) => match &mut params.stmt {
                AstStatement::ExpressionList(expressions) => {
                    expressions.insert(0, data_deref);
                }
                _ => {
                    let mut new_params = Box::new(AstFactory::create_expression_list(
                        vec![data_deref, std::mem::take(params)],
                        SourceLocation::internal(),
                        ids.next_id(),
                    ));
                    std::mem::swap(params, &mut new_params);
                }
            },
        }

        // Step 2: Replace the base with a dereferenced table access.
        // reference.foo(...) → reference.table^.foo(...)
        let old_base = operator.get_base_ref_expr_mut().unwrap();
        let mut new_base = AstFactory::create_deref_reference(
            AstFactory::create_member_reference(
                AstFactory::create_identifier(
                    FATPOINTER_TABLE_FIELD_NAME,
                    SourceLocation::internal(),
                    ids.next_id(),
                ),
                Some(std::mem::take(old_base)),
                ids.next_id(),
            ),
            ids.next_id(),
            SourceLocation::internal(),
        );
        std::mem::swap(old_base, &mut new_base);

        // Step 3: Cast the table access to the concrete itable type.
        // reference.table^.foo(...) → __itable_IA#(reference.table^).foo(...)
        let cast_base = operator.get_base_ref_expr_mut().unwrap();
        let itable_name = itable_helper::get_itable_name(interface_name);
        let cast_target = AstFactory::create_member_reference(
            AstFactory::create_identifier(itable_name, SourceLocation::internal(), ids.next_id()),
            None,
            ids.next_id(),
        );
        let mut casted = AstFactory::create_cast_statement(
            cast_target,
            AstFactory::create_paren_expression(
                std::mem::take(cast_base),
                SourceLocation::internal(),
                ids.next_id(),
            ),
            &SourceLocation::internal(),
            ids.next_id(),
        );
        std::mem::swap(cast_base, &mut casted);

        // Step 4: Dereference the function pointer (the method entry in the itable).
        // __itable_IA#(reference.table^).foo(...) → __itable_IA#(reference.table^).foo^(...)
        let mut derefed = AstFactory::create_deref_reference(
            std::mem::take(operator),
            ids.next_id(),
            SourceLocation::internal(),
        );
        std::mem::swap(operator, &mut derefed);
    }

    /// Builds `lhs.data := ADR(rhs)`.
    ///
    /// Clones both sides with fresh IDs: the left-hand side gets a `.data` member access
    /// appended, and the right-hand side is wrapped in an `ADR()` call.
    pub fn create_data_assignment(ids: &mut IdProvider, lhs: &AstNode, rhs: &AstNode) -> AstNode {
        let lhs_data = create_member_access(ids, lhs, FATPOINTER_DATA_FIELD_NAME);
        let rhs_clone = clone_with_new_ids(rhs, ids);
        let adr_rhs = create_adr_call(ids, rhs_clone);
        AstFactory::create_assignment(lhs_data, adr_rhs, ids.next_id())
    }

    /// Builds `lhs.table := ADR(__itable_<interface>_<pou>_instance)`.
    ///
    /// Clones the left-hand side, appends a `.table` member access, creates a reference to the
    /// itable global instance, wraps it in `ADR()`, and returns the assignment node.
    pub fn create_table_assignment(
        ids: &mut IdProvider,
        lhs: &AstNode,
        interface_name: &str,
        pou_name: &str,
    ) -> AstNode {
        let lhs_table = create_member_access(ids, lhs, FATPOINTER_TABLE_FIELD_NAME);

        // Build reference to __itable_<interface>_<pou>_instance
        let instance_name = itable_helper::get_itable_instance_name(interface_name, pou_name);
        let itable_ref = AstFactory::create_member_reference(
            AstFactory::create_identifier(instance_name, SourceLocation::internal(), ids.next_id()),
            None,
            ids.next_id(),
        );
        let adr_itable = create_adr_call(ids, itable_ref);
        AstFactory::create_assignment(lhs_table, adr_itable, ids.next_id())
    }

    /// Builds `lhs.data := rhs.data` — a direct member-to-member copy used for interface upcasting
    /// where both sides are already fat pointers.
    pub fn create_data_copy(ids: &mut IdProvider, lhs: &AstNode, rhs: &AstNode) -> AstNode {
        let lhs_data = create_member_access(ids, lhs, FATPOINTER_DATA_FIELD_NAME);
        let rhs_data = create_member_access(ids, rhs, FATPOINTER_DATA_FIELD_NAME);

        AstFactory::create_assignment(lhs_data, rhs_data, ids.next_id())
    }

    /// Builds `lhs.table := __itable_<rhs_interface>#(rhs.table^).__upcast_<lhs_interface>`.
    ///
    /// Used for interface upcasting: reads the upcast pointer from the RHS itable to get the
    /// correct parent itable pointer for the LHS interface type.
    pub fn create_upcast_table_assignment(
        ids: &mut IdProvider,
        lhs: &AstNode,
        rhs: &AstNode,
        rhs_interface_name: &str,
        lhs_interface_name: &str,
    ) -> AstNode {
        let lhs_table = create_member_access(ids, lhs, FATPOINTER_TABLE_FIELD_NAME);

        // Build: rhs.table^
        let rhs_table_deref = AstFactory::create_deref_reference(
            create_member_access(ids, rhs, FATPOINTER_TABLE_FIELD_NAME),
            ids.next_id(),
            SourceLocation::internal(),
        );

        // Build: __itable_<rhs_interface>#(rhs.table^)
        let itable_name = itable_helper::get_itable_name(rhs_interface_name);
        let cast_target = AstFactory::create_member_reference(
            AstFactory::create_identifier(itable_name, SourceLocation::internal(), ids.next_id()),
            None,
            ids.next_id(),
        );
        let casted = AstFactory::create_cast_statement(
            cast_target,
            AstFactory::create_paren_expression(rhs_table_deref, SourceLocation::internal(), ids.next_id()),
            &SourceLocation::internal(),
            ids.next_id(),
        );

        // Build: __itable_<rhs_interface>#(rhs.table^).__upcast_<lhs_interface>
        let upcast_field_name = itable_helper::get_upcast_field_name(lhs_interface_name);
        let upcast_read = AstFactory::create_member_reference(
            AstFactory::create_identifier(upcast_field_name, SourceLocation::internal(), ids.next_id()),
            Some(casted),
            ids.next_id(),
        );

        AstFactory::create_assignment(lhs_table, upcast_read, ids.next_id())
    }

    /// Appends a member access to a base expression: `base.field_name`.
    /// Clones the base with fresh IDs to avoid duplicate AST node IDs in the tree.
    pub fn create_member_access(ids: &mut IdProvider, base: &AstNode, field_name: &str) -> AstNode {
        AstFactory::create_member_reference(
            AstFactory::create_identifier(field_name, SourceLocation::internal(), ids.next_id()),
            Some(clone_with_new_ids(base, ids)),
            ids.next_id(),
        )
    }

    /// Wraps an expression in an `ADR(expr)` call.
    fn create_adr_call(ids: &mut IdProvider, expr: AstNode) -> AstNode {
        let operator = AstFactory::create_member_reference(
            AstFactory::create_identifier("ADR", SourceLocation::internal(), ids.next_id()),
            None,
            ids.next_id(),
        );
        AstFactory::create_call_statement(operator, Some(expr), ids.next_id(), SourceLocation::internal())
    }

    /// Returns the declared parameters of the POU called by `operator`, in declaration order.
    /// Builtins and calls through function pointers have none.
    pub fn find_call_parameters<'idx>(
        index: &'idx Index,
        annotations: &AnnotationMapImpl,
        operator: &AstNode,
    ) -> Vec<&'idx VariableIndexEntry> {
        let Some(call_name) = annotations.get_call_name(operator) else {
            return vec![];
        };

        if builtins::get_builtin(call_name).is_some() {
            return vec![];
        }

        // An action call names the action, its parameters belong to the parent POU
        let pou_name = match index.find_pou(call_name) {
            Some(pou) if pou.is_action() => pou.get_parent_pou_name().unwrap_or(call_name),
            _ => call_name,
        };

        index.get_available_parameters(pou_name)
    }

    /// Returns the node that fills the slot of an argument filling exactly one slot, the node
    /// `flatten_expression_list` yields and the resolver annotates: `(a)` and `1(a)` yield `a`.
    pub fn get_single_argument_mut(node: &mut AstNode) -> &mut AstNode {
        let is_wrapper = match &node.stmt {
            AstStatement::ParenExpression(_) => true,
            AstStatement::MultipliedStatement(MultipliedStatement { multiplier, .. }) => *multiplier == 1,
            AstStatement::ExpressionList(expressions) => expressions.len() == 1,
            _ => false,
        };
        if !is_wrapper {
            return node;
        }

        match &mut node.stmt {
            AstStatement::ParenExpression(inner) => get_single_argument_mut(inner),
            AstStatement::MultipliedStatement(MultipliedStatement { element, .. }) => {
                get_single_argument_mut(element)
            }
            AstStatement::ExpressionList(expressions) => get_single_argument_mut(&mut expressions[0]),
            _ => unreachable!(),
        }
    }

    /// Describes how `callee` accesses the argument of `parameter` if it reads and writes the
    /// caller's storage, or returns `None` if the argument is copied in.
    pub fn get_storage_binding<'a>(
        index: &Index,
        parameter: &'a VariableIndexEntry,
        callee: &'a str,
    ) -> Option<Binding<'a>> {
        if parameter.is_output() {
            return Some(Binding::Output { parameter, callee });
        }

        let is_reference_to =
            index.find_effective_type_info(parameter.get_type_name()).is_some_and(|it| it.is_reference_to());

        (parameter.get_declaration_type().is_by_ref() || is_reference_to)
            .then_some(Binding::Reference { parameter, callee })
    }

    /// Returns whether `right REF=` binds a variable: a reference, `SUPER^`, or a call whose
    /// aggregate or interface result the aggregate lowering stores in a temporary.
    pub fn is_bindable_reference(index: &Index, annotations: &AnnotationMapImpl, right: &AstNode) -> bool {
        let right = right.get_node_peeled();
        if right.is_reference() || matches!(right.stmt, AstStatement::Super(..)) {
            return true;
        }

        let result_type = annotations.get_type_or_void(right, index);
        right.is_call() && (result_type.is_aggregate_type() || result_type.is_interface())
    }

    /// Returns the type whose address `left REF= ...` stores. A `REF_TO` or `POINTER TO` variable
    /// is annotated with the pointer type, whose pointee is the target. A `REFERENCE TO` variable
    /// and a by-reference parameter (also one of a pointer type) are annotated as auto-deref
    /// with their target type, which `REF=` rebinds.
    pub fn get_ref_assignment_target<'idx>(
        index: &'idx Index,
        annotations: &'idx AnnotationMapImpl,
        left: &AstNode,
    ) -> &'idx DataType {
        let left_type = annotations.get_type_or_void(left, index);
        let left_type = index.find_effective_type(left_type).unwrap_or(left_type);
        let is_reference = annotations.get(left).is_some_and(StatementAnnotation::is_auto_deref);

        match left_type.get_type_information() {
            DataTypeInformation::Pointer { inner_type_name, .. } if !is_reference => {
                index.get_effective_type_or_void_by_name(inner_type_name)
            }
            _ => get_target_type(index, left_type),
        }
    }

    /// Returns the type a by-reference parameter or argument refers to, with aliases resolved.
    pub fn get_target_type<'idx>(index: &'idx Index, data_type: &'idx DataType) -> &'idx DataType {
        match data_type.get_type_information() {
            DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } => {
                index.get_effective_type_or_void_by_name(inner_type_name)
            }
            _ => index.find_effective_type(data_type).unwrap_or(data_type),
        }
    }

    /// Creates an `AllocationStatement` for a temporary of the given type.
    pub fn create_alloca(ids: &mut IdProvider, name: &str, type_name: &str) -> AstNode {
        AstNode {
            stmt: AstStatement::AllocationStatement(Allocation {
                name: name.to_string(),
                reference_type: type_name.to_string(),
                // The temporary is consumed by the call of its own statement; for a fat
                // pointer, only the object it points at may need pinning.
                statement_scoped: true,
            }),
            id: ids.next_id(),
            location: SourceLocation::internal(),
            metadata: None,
        }
    }

    /// Creates a simple identifier reference node (e.g. `__fatpointer_0`).
    pub fn create_identifier_ref(ids: &mut IdProvider, name: &str) -> AstNode {
        AstFactory::create_member_reference(
            AstFactory::create_identifier(name, SourceLocation::internal(), ids.next_id()),
            None,
            ids.next_id(),
        )
    }

    /// Creates a variable of type `POINTER TO __VOID` with the given name.
    pub fn create_void_pointer_variable(name: &str, location: &SourceLocation) -> Variable {
        Variable {
            name: name.to_string(),
            data_type_declaration: DataTypeDeclaration::Definition {
                data_type: Box::new(AstDataType::PointerType {
                    name: None,
                    referenced_type: Box::new(DataTypeDeclaration::Reference {
                        referenced_type: VOID_INTERNAL_NAME.to_string(),
                        location: location.clone(),
                    }),
                    auto_deref: None,
                    type_safe: false,
                    is_function: false,
                }),
                location: location.clone(),
                scope: None,
            },
            initializer: None,
            address: None,
            location: location.clone(),
        }
    }

    /// Builds the `__FATPOINTER` struct type declaration used to represent interface references
    /// at runtime. The struct contains two `POINTER TO __VOID` fields: `data` (the concrete
    /// instance address) and `table` (the itable address). Every compilation that uses interfaces
    /// declares this type, so it is built-in: no object defines a constructor for it.
    pub fn create_fat_pointer_struct() -> UserTypeDeclaration {
        let location = SourceLocation::internal();
        UserTypeDeclaration {
            data_type: AstDataType::StructType {
                name: Some(FATPOINTER_TYPE_NAME.to_string()),
                variables: vec![
                    create_void_pointer_variable(FATPOINTER_DATA_FIELD_NAME, &location),
                    create_void_pointer_variable(FATPOINTER_TABLE_FIELD_NAME, &location),
                ],
            },
            initializer: None,
            location,
            scope: None,
            linkage: LinkageType::BuiltIn,
        }
    }
}
