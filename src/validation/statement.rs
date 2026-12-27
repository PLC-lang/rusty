use rustc_hash::FxHashMap;
use std::fmt::{self, Display, Formatter};
use std::mem::discriminant;
use std::ops::RangeInclusive;

use plc_ast::ast::Assignment;
use plc_ast::control_statements::ForLoopStatement;
use plc_ast::{
    ast::{
        flatten_expression_list, resolve_argument_slots, AstNode, AstStatement, BinaryExpression,
        CallStatement, DirectAccess, DirectAccessType, JumpStatement, Operator, ReferenceAccess,
        ReferenceExpr, TypeNature, UnaryExpression,
    },
    control_statements::{AstControlStatement, ConditionalBlock},
    literals::{Array, AstLiteral, StringValue},
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::source_location::SourceLocation;

use super::{
    array::validate_array_assignment,
    conversion::{
        operation_of, skips_argument_conversions, untyped_integer_literal, validate_assignment_conversions,
        validate_operand_conversions, validate_operator_call_conversions,
    },
    ValidationContext, Validator, Validators,
};
use crate::index::ImplementationType;
use crate::typesystem::VOID_TYPE;
use crate::validation::statement::helper::{
    get_literal_int_or_const_expr_value, is_literal_or_const_expr_value_zero,
};
use crate::{
    builtins,
    codegen::generators::expression_generator::get_implicit_call_parameter,
    index::{ArgumentType, Index, PouIndexEntry, VariableIndexEntry, VariableType},
    resolver::{const_evaluator, AnnotationMap, AutoDerefType, StatementAnnotation},
    typesystem::{
        self, get_date_time_arithmetic, get_equals_function_name_for, get_literal_actual_signed_type_name,
        DataType, DataTypeInformation, DateTimeArithmetic, Dimension, StructSource, BOOL_TYPE,
        LONG_TIME_TYPE, POINTER_SIZE,
    },
};

macro_rules! visit_all_statements {
    ($validator:expr, $context:expr, $last:expr ) => {
        visit_statement($validator, $last, $context);
    };

    ($validator:expr, $context:expr, $head:expr, $($tail:expr), +) => {
      visit_statement($validator, $head, $context);
      visit_all_statements!($validator, $context, $($tail),+)
    };
}

pub fn visit_statement<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    context: &ValidationContext<T>,
) {
    match statement.get_stmt() {
        // AstStatement::EmptyStatement { location, id } => (),
        // AstStatement::DefaultValue { location, id } => (),
        // AstStatement::LiteralInteger { value, location, id } => (),
        // AstStatement::LiteralDate { year, month, day, location, id } => (),
        // AstStatement::LiteralDateAndTime { year, month, day, hour, min, sec, nano, location, id } => (),
        // AstStatement::LiteralTimeOfDay { hour, min, sec, nano, location, id } => (),
        // AstStatement::LiteralTime { day, hour, min, sec, milli, micro, nano, negative, location, id } => (),
        // AstStatement::LiteralReal { value, location, id } => (),
        // AstStatement::LiteralBool { value, location, id } => (),
        // AstStatement::LiteralString { value, is_wide, location, id } => (),
        AstStatement::Literal(AstLiteral::Date(date)) => {
            validate_temporal_literal_bounds(
                validator,
                date.value().map_err(|_| BoundError::OutOfRange),
                date.is_long(),
                if date.is_long() { "LDATE" } else { "DATE" },
                1_000_000_000,
                &statement.location,
            );
        }
        AstStatement::Literal(AstLiteral::DateAndTime(date_time)) => {
            validate_temporal_literal_bounds(
                validator,
                date_time.value().map_err(|_| BoundError::OutOfRange),
                date_time.is_long(),
                if date_time.is_long() { "LDATE_AND_TIME" } else { "DATE_AND_TIME" },
                1_000_000_000,
                &statement.location,
            );
        }
        AstStatement::Literal(AstLiteral::TimeOfDay(time_of_day)) => {
            validate_temporal_literal_bounds(
                validator,
                time_of_day.value().map_err(|_| BoundError::OutOfRange),
                time_of_day.is_long(),
                if time_of_day.is_long() { "LTIME_OF_DAY" } else { "TIME_OF_DAY" },
                1_000_000,
                &statement.location,
            );
        }
        AstStatement::Literal(AstLiteral::Time(time)) => {
            let lit_value = time.value().map_err(|_| {
                if time.is_negative() {
                    BoundError::Underflow
                } else {
                    BoundError::Overflow
                }
            });
            validate_temporal_literal_bounds(
                validator,
                lit_value,
                time.is_long(),
                if time.is_long() { "LTIME" } else { "TIME" },
                1_000_000,
                &statement.location,
            );
        }
        AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => {
            visit_statement(validator, elements.as_ref(), context);
        }
        AstStatement::MultipliedStatement(data) => {
            visit_statement(validator, &data.element, context);
        }
        AstStatement::ReferenceExpr(data) => {
            if let Some(base) = &data.base {
                visit_statement(validator, base, context);
            }

            validate_reference_expression(&data.access, validator, context, statement, &data.base);
            validate_in_out_variable_access(validator, statement, data.base.as_deref(), context);
        }
        AstStatement::BinaryExpression(data) => {
            visit_all_statements!(validator, context, &data.left, &data.right);
            visit_binary_expression(validator, statement, &data.operator, &data.left, &data.right, context);
            if !statement.location.is_internal() {
                validate_operand_conversions(validator, &data.operator, &data.left, &data.right, context);
            }
        }
        AstStatement::UnaryExpression(data) => {
            visit_statement(validator, &data.value, context);
            validate_unary_expression(validator, statement, &data.operator, &data.value, context);
        }
        AstStatement::ExpressionList(expressions) => {
            expressions.iter().for_each(|element| visit_statement(validator, element, context))
        }
        AstStatement::RangeStatement(data) => {
            visit_all_statements!(validator, context, &data.start, &data.end);
        }
        AstStatement::Assignment(data) => {
            visit_statement(validator, &data.left, context);
            visit_statement(validator, &data.right, context);

            // lowered copies of variable initializers are validated at their declaration
            if !statement.location.is_internal() {
                validate_assignment(validator, &data.right, Some(&data.left), &statement.location, context);
            }
            validate_array_assignment(validator, context, statement);
        }
        AstStatement::OutputAssignment(data) => {
            visit_statement(validator, &data.left, context);
            visit_statement(validator, &data.right, context);

            validate_assignment(validator, &data.right, Some(&data.left), &statement.location, context);
        }
        AstStatement::RefAssignment(data) => {
            visit_statement(validator, &data.left, context);
            visit_statement(validator, &data.right, context);

            validate_ref_assignment(context, validator, data, &statement.location);
            validate_alias_assignment(validator, context, statement);
            validate_array_assignment(validator, context, statement);
        }
        AstStatement::CallStatement(data) => {
            let call_context = context
                .set_is_call()
                .set_skips_argument_conversions(skips_argument_conversions(statement, context));
            validate_call(validator, &data.operator, data.parameters.as_deref(), &call_context);
            validate_operator_call_conversions(validator, statement, context);
        }
        AstStatement::ControlStatement(kind) => {
            let original = statement.metadata.as_ref().map(|it| it.get_inner());
            validate_control_statement(validator, kind, original, context)
        }
        AstStatement::CaseCondition(condition) => {
            // if we get here, then a `CaseCondition` is used outside a `CaseStatement`
            // `CaseCondition` are used as a marker for `CaseStatements` and are not passed as such to the `CaseStatement.case_blocks`
            // see `control_parser` `parse_case_statement()`
            validator.push_diagnostic(
                Diagnostic::new("Case condition used outside of case statement! Did you mean to use ';'?")
                    .with_error_code("E079")
                    .with_location(condition.as_ref()),
            );
            visit_statement(validator, condition, context);
        }
        AstStatement::JumpStatement(JumpStatement { condition, target }) => {
            visit_statement(validator, condition, context);
            if context.annotations.get(statement).is_none() {
                validator.push_diagnostic(Diagnostic::unresolved_reference(
                    target.get_flat_reference_name().unwrap_or_default(),
                    statement,
                ))
            }
        }
        // AstStatement::ExitStatement { location, id } => (),
        // AstStatement::ContinueStatement { location, id } => (),
        // AstStatement::ReturnStatement { location, id } => (),
        // AstStatement::LiteralNull { location, id } => (),
        AstStatement::ParenExpression(expr) => visit_statement(validator, expr, context),
        AstStatement::Super(_) => {
            if context.is_cast {
                validator.push_diagnostic(
                    Diagnostic::new("The `<type>#` operator cannot be used with `SUPER`")
                        .with_location(statement.get_location())
                        .with_error_code("E119"),
                );
            }

            // do I have a parent_class? if not, this is invalid
            if context
                .qualifier
                .and_then(|it| context.index.find_pou(it).and_then(|it| it.get_super_class()))
                .is_none()
            {
                validator.push_diagnostic(Diagnostic::new("Invalid use of `SUPER`. Usage is only allowed within a POU that directly extends another POU.")
                        .with_location(statement.get_location()).with_error_code("E119"));
            }
        }
        AstStatement::This
            if !context.qualifier.is_some_and(|it| {
                context
                    .index
                    .find_pou(it)
                    .and_then(|it| match it {
                        PouIndexEntry::FunctionBlock { .. } => Some(it),
                        PouIndexEntry::Method { parent_name, .. }
                        | PouIndexEntry::Action { parent_name, .. } => context.index.find_pou(parent_name),
                        _ => None,
                    })
                    .is_some_and(|it| it.is_function_block())
            }) =>
        {
            validator.push_diagnostic(
                    Diagnostic::new(
                        "Invalid use of `THIS`. Usage is only allowed within `FUNCTION_BLOCK` and its `METHOD`s and `ACTION`s.",
                    )
                    .with_error_code("E120")
                    .with_location(statement),
                );
        }
        _ => {}
    }
    validate_type_nature(validator, statement, context);
}

enum BoundError {
    Overflow,
    Underflow,
    OutOfRange,
}

fn validate_temporal_literal_bounds(
    validator: &mut Validator,
    literal_value: Result<i64, BoundError>,
    is_long: bool,
    literal_name: &str,
    short_unit_divisor: i64,
    location: &SourceLocation,
) {
    fn emit_warning(
        validator: &mut Validator,
        literal_name: &str,
        kind: BoundError,
        location: &SourceLocation,
    ) {
        let msg = match kind {
            BoundError::Overflow => "overflow detected",
            BoundError::Underflow => "underflow detected",
            BoundError::OutOfRange => "out-of-range detected",
        };
        validator.push_diagnostic(
            Diagnostic::new(format!("{literal_name} literal {msg}"))
                .with_error_code("E148")
                .with_location(location),
        );
    }

    let value = match literal_value {
        Ok(value) => value,
        Err(kind) => {
            emit_warning(validator, literal_name, kind, location);
            return;
        }
    };

    if is_long {
        return;
    }

    let short_units = value / short_unit_divisor;
    if short_units < 0 {
        emit_warning(validator, literal_name, BoundError::Underflow, location);
    } else if short_units > u32::MAX as i64 {
        emit_warning(validator, literal_name, BoundError::Overflow, location);
    }
}

fn validate_reference_expression<T: AnnotationMap>(
    access: &ReferenceAccess,
    validator: &mut Validator,
    context: &ValidationContext<T>,
    statement: &AstNode,
    base: &Option<Box<AstNode>>,
) {
    match access {
        ReferenceAccess::Global(m) => {
            if m.get_initial_base().or(Some(m)).is_some_and(|it| it.is_super() || it.has_super_metadata()) {
                // super cannot be accessed as a global
                validator.push_diagnostic(
                    Diagnostic::new("`SUPER` is not allowed in global-access position.")
                        .with_location(m.get_location())
                        .with_error_code("E119"),
                );
            };

            validate_member_access(validator, context, statement, m, base);
        }
        ReferenceAccess::Member(m) => {
            if let Some(base) = base {
                if m.is_this() {
                    // this cannot be accessed as a member
                    validator.push_diagnostic(
                        Diagnostic::new("`THIS` is not allowed in member-access position.")
                            .with_location(m.get_location())
                            .with_error_code("E120"),
                    );
                    return;
                }
                if m.is_super() || m.has_super_metadata() {
                    // super cannot be accessed as a member
                    validator.push_diagnostic(
                        Diagnostic::new("`SUPER` is not allowed in member-access position.")
                            .with_location(m.get_location())
                            .with_error_code("E119"),
                    );
                    // Only suppress follow-on cascades when the enclosing POU
                    // actually extends something. Otherwise let
                    // `validate_member_access` recurse so the SUPER-leaf
                    // check still emits "Invalid use of `SUPER`. Usage is
                    // only allowed within a POU that directly extends
                    // another POU" -- that's orthogonal signal worth
                    // keeping.
                    let qualifier_extends = context
                        .qualifier
                        .and_then(|q| context.index.find_pou(q))
                        .and_then(|pou| match pou {
                            PouIndexEntry::Method { parent_name, .. }
                            | PouIndexEntry::Action { parent_name, .. } => {
                                context.index.find_pou(parent_name)
                            }
                            other => Some(other),
                        })
                        .and_then(|pou| pou.get_super_class())
                        .is_some();
                    if qualifier_extends {
                        return;
                    }
                } else if let Some(base_type) = context.annotations.get_type(base, context.index) {
                    // Member access through a non-auto-deref pointer needs an
                    // explicit `^`. This subsumes THIS, SUPER, and
                    // user-declared `POINTER TO ...` bases, which all share
                    // the same underlying shape (the value of the base is a
                    // pointer, not the pointee).
                    let info = base_type.get_type_information();
                    if info.is_pointer() && !info.is_auto_deref() {
                        let inner = info.get_inner_name();
                        // Use the source slice for the member name so the
                        // diagnostic shows what the user wrote (e.g. `prop`)
                        // rather than any synthetic name introduced by an
                        // earlier lowering pass (e.g. `__get_prop`).
                        let m_name = validator.context.slice(&m.get_location());
                        validator.push_diagnostic(
                            Diagnostic::new(format!(
                                "Cannot access `{m_name}` on `POINTER TO {inner}`; dereference with `^` first"
                            ))
                            .with_location(m.get_location())
                            .with_error_code("E141"),
                        );
                        return;
                    }
                }
            }

            validate_member_access(validator, context, statement, m, base);
        }
        ReferenceAccess::Index(i) => {
            if let Some(base) = base {
                visit_array_access(validator, base, i, context)
            } else {
                validator.push_diagnostic(
                    Diagnostic::new("Index-Access requires an array-value.")
                        .with_error_code("E069")
                        .with_location(statement),
                );
            }
        }
        ReferenceAccess::Cast(c) => {
            visit_statement(validator, c.as_ref(), &context.set_cast());

            // see if we try to cast a literal
            if let (AstStatement::Literal(literal), Some(StatementAnnotation::Type { type_name })) =
                (c.get_stmt(), base.as_ref().and_then(|it| context.annotations.get(it)))
            {
                validate_cast_literal(
                    validator,
                    literal,
                    c.as_ref(),
                    type_name.as_str(),
                    &statement.get_location(),
                    context,
                );
            }
        }
        ReferenceAccess::Deref => {
            if base.is_none()
                || base.as_ref().is_some_and(|it| {
                    context
                        .annotations
                        .get_type(it.as_ref(), context.index)
                        .is_some_and(|it| !it.is_pointer())
                })
            {
                validator.diagnostics.push(
                    Diagnostic::new("Dereferencing requires a pointer-value.")
                        .with_error_code("E068")
                        .with_location(statement),
                );
            }
        }
        ReferenceAccess::Address => {
            if let Some(base) = base {
                validate_address_of_expression(
                    validator,
                    base.get_node_peeled(),
                    statement.get_location(),
                    context,
                );
            } else {
                validator.diagnostics.push(
                    Diagnostic::new("Address-of requires a value.")
                        .with_error_code("E070")
                        .with_location(statement),
                );
            }
        }
    }
}

fn validate_member_access<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    statement: &AstNode,
    member: &AstNode,
    base: &Option<Box<AstNode>>,
) {
    visit_statement(validator, member, context);

    if let Some(reference_name) = statement.get_flat_reference_name() {
        validate_reference(
            validator,
            statement,
            base.as_deref(),
            reference_name,
            &member.get_location(),
            context,
        );
    }
    validate_direct_access(member, base.as_deref(), context, validator);
}

fn validate_address_of_expression<T: AnnotationMap>(
    validator: &mut Validator,
    target: &AstNode,
    location: SourceLocation,
    context: &ValidationContext<T>,
) {
    let a = context.annotations.get(target);

    if !matches!(a, Some(StatementAnnotation::Variable { .. })) && !target.is_array_access() {
        validator.push_diagnostic(
            Diagnostic::new("Invalid address-of operation").with_error_code("E066").with_location(location),
        );
    }
}

fn validate_direct_access<T: AnnotationMap>(
    m: &AstNode,
    base: Option<&AstNode>,
    context: &ValidationContext<T>,
    validator: &mut Validator,
) {
    if let (AstStatement::DirectAccess(DirectAccess { access, index }), Some(base_annotation)) = (
        m.get_stmt(),
        // FIXME: should we consider the hint if one is available?
        base.and_then(|base| context.annotations.get(base)),
    ) {
        let base_type = context
            .annotations
            .get_type_for_annotation(context.index, base_annotation)
            .unwrap_or(context.index.get_void_type())
            .get_type_information();
        if base_type.is_int() && helper::is_compatible(access, base_type, context.index) {
            validate_access_index(validator, context, index, access, base_type, &m.get_location());
        } else {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "{access:?}-Wise access requires a Numerical type larger than {} bits",
                    access.get_bit_width()
                ))
                .with_error_code("E055")
                .with_location(m),
            )
        }
    }
}

fn validate_condition<T>(validator: &mut Validator, context: &ValidationContext<T>, condition: &AstNode)
where
    T: AnnotationMap,
{
    // A constant 0 or 1 is accepted as a boolean, but its references are still validated below
    let is_zero_or_one = matches!(get_literal_int_or_const_expr_value(condition, context), Some(0 | 1));
    let kind = context.annotations.get_type_or_void(condition, context.index);

    if !is_zero_or_one && !kind.get_type_information().is_bool() {
        let slice = validator.get_type_name_or_slice(kind);
        let message = format!("Expected a boolean, got `{slice}`");
        let location = condition.get_location();

        let diagnostic = if kind.get_type_information().is_int() {
            // We're a bit more lenient with integers, generating a warning instead of an error
            let message = format!("{message}, consider adding an `=` or `<>` operator for better clarity");
            Diagnostic::new(message).with_location(location).with_error_code("E096")
        } else {
            // ...anything else is a hard error
            Diagnostic::new(message).with_location(location).with_error_code("E094")
        };

        validator.push_diagnostic(diagnostic)
    }

    // We should walk the condition like it is any other statement to validate references and so on
    visit_statement(validator, condition, context);
}

/// Validates a control statement. `original` is the source construct that the loop desugarer kept as
/// metadata: the condition of a `WHILE` on its generated guard, the header of a `FOR` on its generated
/// `WHILE TRUE` loop. The metadata nodes keep the ids of the nodes in the tree, so only their annotations
/// are read; later lowerers rewrite the tree nodes but not these copies.
fn validate_control_statement<T: AnnotationMap>(
    validator: &mut Validator,
    control_statement: &AstControlStatement,
    original: Option<&AstNode>,
    context: &ValidationContext<T>,
) {
    match control_statement {
        AstControlStatement::If(stmt) => {
            for block in &stmt.blocks {
                // The guard of a desugared `WHILE` checks the user condition, not its generated negation.
                // The live operand is used, because later lowerers rewrite it but not the metadata copy.
                let condition = match (original, block.condition.get_stmt()) {
                    (
                        Some(_),
                        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Not, value }),
                    ) => value.as_ref(),
                    _ => &block.condition,
                };
                validate_condition(validator, context, condition);
                block.body.iter().for_each(|s| visit_statement(validator, s, context));
            }

            stmt.else_block.iter().for_each(|e| visit_statement(validator, e, context));
        }
        AstControlStatement::ForLoop(stmt) => {
            validate_for_loop(validator, context, stmt);
            visit_all_statements!(validator, context, &stmt.counter, &stmt.start, &stmt.end);
            if let Some(by_step) = &stmt.by_step {
                visit_statement(validator, by_step, context);
            }
            stmt.body.iter().for_each(|s| visit_statement(validator, s, context));
        }
        AstControlStatement::WhileLoop(stmt) | AstControlStatement::RepeatLoop(stmt) => {
            if let Some(AstStatement::ControlStatement(AstControlStatement::ForLoop(header))) =
                original.map(|it| it.get_stmt())
            {
                validate_for_loop(validator, context, header);
            }
            validate_condition(validator, context, &stmt.condition);
            stmt.body.iter().for_each(|s| visit_statement(validator, s, context));
        }
        AstControlStatement::Case(stmt) => {
            validate_case_statement(validator, &stmt.selector, &stmt.case_blocks, &stmt.else_block, context);
        }
    }
}

/// validates a literal statement with a dedicated type-prefix (e.g. INT#3)
/// checks whether the type-prefix is valid and if the target is a literal
fn validate_cast_literal<T: AnnotationMap>(
    // TODO: i feel like literal is misleading here. can be a reference aswell (INT#x)
    validator: &mut Validator,
    literal: &AstLiteral,
    statement: &AstNode,
    type_name: &str,
    location: &SourceLocation,
    context: &ValidationContext<T>,
) {
    fn incompatible_literal_cast(
        cast_type: &str,
        literal_type: &str,
        location: SourceLocation,
    ) -> Diagnostic {
        Diagnostic::new(format!("Literal {literal_type} is not compatible to {cast_type}"))
            .with_error_code("E054")
            .with_location(location)
    }

    fn literal_out_of_range(literal: &str, range_hint: &str, location: SourceLocation) -> Diagnostic {
        Diagnostic::new(format!("Literal {literal} out of range ({range_hint})"))
            .with_error_code("E053")
            .with_location(location)
    }

    let cast_type = context.index.get_effective_type_or_void_by_name(type_name).get_type_information();
    let literal_type = context.index.get_type_information_or_void(
        get_literal_actual_signed_type_name(literal, !cast_type.is_unsigned_int())
            .or_else(|| context.annotations.get_type_hint(statement, context.index).map(DataType::get_name))
            .unwrap_or_else(|| context.annotations.get_type_or_void(statement, context.index).get_name()),
    );

    if !literal.is_cast_prefix_eligible() {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "Cannot cast into {}, only elementary types are allowed",
                validator.context.slice(&statement.get_location())
            ))
            .with_error_code("E061")
            .with_location(location),
        )
    } else if matches!(literal, AstLiteral::Bool(_)) && !cast_type.is_bool() {
        // a BOOL literal is no numeric value, e.g. DINT#TRUE
        validator.push_diagnostic(incompatible_literal_cast(
            cast_type.get_name(),
            literal.get_literal_value().as_str(),
            location.clone(),
        ));
    } else if cast_type.is_date_or_time_type() || literal_type.is_date_or_time_type() {
        validator.push_diagnostic(incompatible_literal_cast(
            cast_type.get_name(),
            literal_type.get_name(),
            location.clone(),
        ));
        // see if target and cast_type are compatible
    } else if cast_type.is_int() && literal_type.is_int() {
        // INTs with INTs
        if cast_type.get_semantic_size(context.index) < literal_type.get_semantic_size(context.index) {
            validator.push_diagnostic(literal_out_of_range(
                literal.get_literal_value().as_str(),
                cast_type.get_name(),
                location.clone(),
            ));
        }
    } else if cast_type.is_character() && literal_type.is_string() {
        let value = literal.get_literal_value();
        // value contains "" / ''
        if value.len() > 3 {
            validator.push_diagnostic(literal_out_of_range(
                value.as_str(),
                cast_type.get_name(),
                location.clone(),
            ));
        }
    } else if discriminant(cast_type) != discriminant(literal_type) {
        // different types
        // REAL#100 is fine, other differences are not
        if !(cast_type.is_float() && literal_type.is_int()) {
            validator.push_diagnostic(incompatible_literal_cast(
                cast_type.get_name(),
                literal.get_literal_value().as_str(),
                location.clone(),
            ));
        }
    }
}

fn validate_access_index<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    access_index: &AstNode,
    access_type: &DirectAccessType,
    target_type: &DataTypeInformation,
    location: &SourceLocation,
) {
    match *access_index.get_stmt() {
        AstStatement::Literal(AstLiteral::Integer(value)) => {
            if !helper::is_in_range(
                access_type,
                value.try_into().unwrap_or_default(),
                target_type,
                context.index,
            ) {
                let range = helper::get_range(access_type, target_type, context.index);
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "{access_type:?}-Wise access for type {} must be in range {}..{}",
                        target_type.get_name(),
                        range.start,
                        range.end
                    ))
                    .with_error_code("E057")
                    .with_location(location),
                )
            }
        }
        AstStatement::ReferenceExpr(_) => {
            let Some(ref_type) = context.annotations.get_type(access_index, context.index) else { return };
            if !ref_type.get_type_information().is_int() {
                validator.push_diagnostic(
                    Diagnostic::new(format!("Invalid type {} for direct variable access. Only variables of Integer types are allowed", ref_type.get_name()))
                    .with_error_code("E056")
                    .with_location(location)
                )
            }
        }
        _ => unreachable!(),
    }
}

fn validate_reference<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    base: Option<&AstNode>,
    ref_name: &str,
    location: &SourceLocation,
    context: &ValidationContext<T>,
) {
    if location.is_internal() {
        return;
    }

    // unresolved reference
    if !context.annotations.has_type_annotation(statement) {
        if base.is_some_and(|it| it.has_super_metadata() || it.is_super()) {
            // We don't want to show unresolved reference/bitaccess diagnostics for invalid super accesses without deref
            return;
        }
        // XXX: Temporary solution, is there a better way? Technically we could introduce a diagnostic when
        //      lowering the references to calls, then checking with the index if the defined POU exists but
        //      then we'd get two similar error, one describing what the exact issue is (i.e. no get/set) and
        //      the other describing that it cant find a reference to "__{get,set}_<property name>"
        match ref_name {
            _ if ref_name.starts_with("__set_") => {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "PROPERTY_SET for property `{}` is not defined",
                        ref_name.strip_prefix("__set_").unwrap_or(ref_name)
                    ))
                    .with_error_code("E048")
                    .with_location(location),
                );
                return;
            }

            _ if ref_name.starts_with("__get_") => {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "PROPERTY_GET for property `{}` is not defined",
                        ref_name.strip_prefix("__get_").unwrap_or(ref_name)
                    ))
                    .with_error_code("E048")
                    .with_location(location),
                );
                return;
            }

            _ => (),
        };

        if let Some(diagnostic) = fb_temp_referenced_from_method(context, ref_name, location) {
            validator.push_diagnostic(diagnostic);
            return;
        }

        validator.push_diagnostic(Diagnostic::unresolved_reference(ref_name, location));

        // was this meant as a direct access?
        // TODO: find a way to solve this without re-resolving this name
        if let Some(alternative_target_type) =
            context.index.find_variable(context.qualifier, &[ref_name]).and_then(|alternative_target| {
                context.index.find_effective_type_by_name(alternative_target.get_type_name())
            })
        {
            if alternative_target_type.is_numerical() || alternative_target_type.is_enum() {
                // we accessed a member that does not exist, but we could find a global/local variable that fits
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "If you meant to directly access a bit/byte/word/..., use %X/%B/%W{ref_name} instead."
                    ))
                    .with_error_code("E060")
                    .with_location(location),
                );
            }
        }

        return;
    }

    match context.annotations.get(statement) {
        Some(StatementAnnotation::Variable { qualified_name, argument_type, .. })
            // check if we're accessing a private variable AND the variable's qualifier is not the
            // POU we're accessing it from.
            if argument_type.is_private()
                && context
                    .qualifier
                    .and_then(|qualifier| context.index.find_pou(qualifier))
                    .map(|pou| (pou.get_name(), pou.get_container()))
                    .is_some_and(|(pou, container)| {
                        !variable_is_in_pou_or_container(pou, container, context, qualified_name, location)
                    })
            => {
                validator.push_diagnostic(
                    Diagnostic::new(format!("Illegal access to private member {qualified_name}"))
                        .with_error_code("E049")
                        .with_location(location),
                );
            }
        Some(StatementAnnotation::Program { qualified_name })
            if !context.is_call()
                && context
                    .index
                    .find_implementation_by_name(qualified_name)
                    .is_some_and(|it| matches!(it.get_implementation_type(), ImplementationType::Action))
            => {
                // we parsed a reference expression to an action but we are not in a call-context: likely an action call without parentheses
                validator.push_diagnostic(
                    Diagnostic::new(format!("A reference to {qualified_name} exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `{qualified_name}()`"))
                        .with_error_code("E095")
                        .with_location(location)
                );
            }
        _ => (),
    }
}

/// Produces a focused diagnostic when a METHOD references a `VAR_TEMP` declared on its
/// enclosing POU. Methods have their own stack frame, so the temp is not visible — the
/// resolver therefore leaves the reference unannotated. Returning a dedicated diagnostic
/// here yields a clearer message than the generic "unresolved reference".
fn fb_temp_referenced_from_method<T: AnnotationMap>(
    context: &ValidationContext<T>,
    ref_name: &str,
    location: &SourceLocation,
) -> Option<Diagnostic> {
    let pou = context.qualifier.and_then(|q| context.index.find_pou(q))?;
    if !pou.is_method() {
        return None;
    }
    let parent = pou.get_parent_pou_name()?;
    let temp = context
        .index
        .get_pou_members(parent)
        .iter()
        .find(|m| m.is_temp() && m.get_name().eq_ignore_ascii_case(ref_name))?;
    Some(
        Diagnostic::new(format!(
            "`{ref_name}` is a VAR_TEMP of `{parent}` and is not visible inside its METHODs"
        ))
        .with_error_code("E137")
        .with_location(location)
        .with_secondary_location(&temp.source_location),
    )
}

fn visit_array_access<T: AnnotationMap>(
    validator: &mut Validator,
    reference: &AstNode,
    access: &AstNode,
    context: &ValidationContext<T>,
) {
    let Some(target_type) =
        context.annotations.get_type(reference, context.index).map(|it| it.get_type_information())
    else {
        return;
    };

    match target_type {
        DataTypeInformation::Array { dimensions, .. } => match access.get_stmt() {
            AstStatement::ExpressionList(expressions) => {
                validate_array_access_dimensions(dimensions.len(), expressions.len(), validator, access);

                for (i, exp) in expressions.iter().enumerate() {
                    validate_array_access(validator, exp, dimensions, i, context);
                }
            }

            _ => {
                validate_array_access_dimensions(dimensions.len(), 1, validator, access);
                validate_array_access(validator, access, dimensions, 0, context)
            }
        },

        DataTypeInformation::Struct {
            source: StructSource::Internal(typesystem::InternalType::VariableLengthArray { ndims, .. }),
            ..
        } => {
            let dims = match access.get_stmt() {
                AstStatement::ExpressionList(expressions) => expressions.len(),
                _ => 1,
            };

            validate_array_access_dimensions(*ndims, dims, validator, access);
        }

        _ => validator.push_diagnostic(
            Diagnostic::new(format!(
                "Invalid type {} for array access. Only variables of Array types are allowed",
                target_type.get_name()
            ))
            .with_error_code("E059")
            .with_location(access),
        ),
    }
}

fn validate_array_access_dimensions(ndims: usize, dims: usize, validator: &mut Validator, access: &AstNode) {
    if ndims != dims {
        validator.push_diagnostic(
            Diagnostic::new(format!("Expected array access with {ndims} dimensions, found {dims}"))
                .with_error_code("E045")
                .with_location(access),
        )
    }
}

fn validate_array_access<T: AnnotationMap>(
    validator: &mut Validator,
    access: &AstNode,
    dimensions: &[Dimension],
    dimension_index: usize,
    context: &ValidationContext<T>,
) {
    visit_statement(validator, access, context);
    if let AstStatement::Literal(AstLiteral::Integer(value)) = access.get_stmt() {
        if let Some(dimension) = dimensions.get(dimension_index) {
            if let Ok(range) = dimension.get_range(context.index) {
                if !(range.start as i128 <= *value && range.end as i128 >= *value) {
                    validator.push_diagnostic(
                        Diagnostic::new(format!(
                            "Array access must be in the range {}..{}",
                            range.start, range.end
                        ))
                        .with_error_code("E058")
                        .with_location(access),
                    )
                }
            }
        }
    } else {
        let Some(type_info) =
            context.annotations.get_type(access, context.index).map(|it| it.get_type_information())
        else {
            return;
        };
        if !type_info.is_int() {
            validator.push_diagnostic(
                    Diagnostic::new(format!(
                            "Invalid type {} for array access. Only variables of Integer types are allowed to access an array",
                            type_info.get_name()
                    ))
                    .with_error_code("E059")
                    .with_location(access)
            )
        }
    }
}

pub fn validate_type_compatibility(
    validator: &mut Validator,
    annotations: &dyn AnnotationMap,
    index: &Index,
    left: &AstNode,
    right: &AstNode,
) {
    let ty_left = annotations.get_type_or_void(left, index);
    let ty_right = annotations.get_type_or_void(right, index);

    validate_type_compatibility_with_data_types(
        validator,
        ty_left,
        ty_right,
        &left.location.span(&right.location),
    );
}

pub fn validate_type_compatibility_with_data_types(
    validator: &mut Validator,
    ty_left: &DataType,
    ty_right: &DataType,
    location: &SourceLocation,
) {
    if !(ty_left.is_compatible_with_type(ty_right) && ty_right.is_compatible_with_type(ty_left)) {
        let ty_left_name = validator.get_type_name_or_slice(ty_left);
        let ty_right_name = validator.get_type_name_or_slice(ty_right);

        validator.push_diagnostic(
            Diagnostic::new(format!(
                "Invalid expression, types {ty_left_name} and {ty_right_name} are incompatible in the given context"
            ))
            .with_error_code("E031")
            .with_location(location),
        );
    }
}

fn visit_binary_expression<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    operator: &Operator,
    left: &AstNode,
    right: &AstNode,
    context: &ValidationContext<T>,
) {
    match operator {
        Operator::AndThen | Operator::OrElse => {
            let left_type = context.annotations.get_type_or_void(left, context.index).get_type_information();
            let right_type =
                context.annotations.get_type_or_void(right, context.index).get_type_information();

            if !left_type.is_bool() || !right_type.is_bool() {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "`{operator}` requires boolean operands, use `{}` for bitwise operations on non-boolean types",
                        if matches!(operator, Operator::AndThen) { "AND" } else { "OR" },
                    ))
                    .with_error_code("E133")
                    .with_location(statement),
                );
            }

            validate_binary_expression(validator, statement, operator, left, right, context)
        }
        Operator::Equal => {
            if !context.is_call() && context.annotations.get_type_hint(statement, context.index).is_none() {
                let lhs = validator.context.slice(&left.location);
                let rhs = validator.context.slice(&right.location);

                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "This equal statement has no effect, did you mean `{lhs} := {rhs}`?"
                    ))
                    .with_error_code("E023")
                    .with_location(statement),
                );
            }

            validate_binary_expression(validator, statement, operator, left, right, context)
        }
        Operator::NotEqual => {
            validate_binary_expression(validator, statement, &Operator::Equal, left, right, context)
        }
        Operator::GreaterOrEqual => {
            // check for the > operator
            validate_binary_expression(validator, statement, &Operator::Greater, left, right, context);
            // check for the = operator
            validate_binary_expression(validator, statement, &Operator::Equal, left, right, context);
        }
        Operator::LessOrEqual => {
            // check for the < operator
            validate_binary_expression(validator, statement, &Operator::Less, left, right, context);
            // check for the = operator
            validate_binary_expression(validator, statement, &Operator::Equal, left, right, context);
        }
        Operator::Division | Operator::Modulo => {
            validate_binary_expression(validator, statement, operator, left, right, context);
            validate_zero_diviser(validator, context.annotations, context.index, right, &statement.location);
        }
        _ => validate_binary_expression(validator, statement, operator, left, right, context),
    }

    validate_type_compatibility(validator, context.annotations, context.index, left, right);
}

fn validate_binary_expression<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    operator: &Operator,
    left: &AstNode,
    right: &AstNode,
    context: &ValidationContext<T>,
) {
    let left_data_type = context.annotations.get_type_or_void(left, context.index);
    let right_data_type = context.annotations.get_type_or_void(right, context.index);
    let left_type = left_data_type.get_type_information();
    let right_type = right_data_type.get_type_information();

    // arithmetic with a date or time operand follows its own table
    let involves_date_or_time =
        context.index.get_intrinsic_type_information(left_type).is_date_or_time_type()
            || context.index.get_intrinsic_type_information(right_type).is_date_or_time_type();
    if operator.is_arithmetic_operator()
        && involves_date_or_time
        && !left_type.is_void()
        && !right_type.is_void()
    {
        validate_date_time_arithmetic(
            validator,
            context.index,
            left_data_type,
            operator,
            right_data_type,
            &statement.get_location(),
        );
        return;
    }

    // if the type is a subrange, check if the intrinsic type is numerical
    let is_numerical = context.index.get_intrinsic_type_information(left_type).is_numerical();

    if discriminant(left_type) == discriminant(right_type) && !(is_numerical || left_type.is_pointer()) {
        // see if we have the right compare-function (non-numbers are compared using user-defined callback-functions)
        if operator.is_comparison_operator()
            && !compare_function_exists(left_type.get_name(), operator, context)
        {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Missing compare function 'FUNCTION {} : BOOL VAR_INPUT a,b : {}; END_VAR ...'.",
                    get_equals_function_name_for(left_type.get_name(), operator).unwrap_or_default().as_str(),
                    left_type.get_name(),
                ))
                .with_error_code("E073")
                .with_location(statement),
            );
        }
    }
}

/// Validates `left <operator> right` for a date or time operand and returns the type of the
/// result. A combination the standard does not define is E156, a defined one needs its standard
/// library function (E073), and a duration combined with a bare integer is accepted with E157.
pub fn validate_date_time_arithmetic<'i>(
    validator: &mut Validator,
    index: &'i Index,
    left: &DataType,
    operator: &Operator,
    right: &DataType,
    location: &SourceLocation,
) -> Option<&'i DataType> {
    let left_name = validator.get_type_name_or_slice(left);
    let right_name = validator.get_type_name_or_slice(right);
    let Some(arithmetic) = get_date_time_arithmetic(index, left, operator, right) else {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "Operator `{operator}` is not defined for `{left_name}` and `{right_name}`"
            ))
            .with_error_code("E156")
            .with_location(location),
        );
        return None;
    };

    match &arithmetic {
        DateTimeArithmetic::Call { function, .. } if index.find_pou_implementation(function).is_none() => {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Missing function `{function}` for `{left_name} {operator} {right_name}`"
                ))
                .with_error_code("E073")
                .with_location(location),
            );
        }
        DateTimeArithmetic::Plain { result_type, bare_number: true } => {
            let unit = if *result_type == LONG_TIME_TYPE { "nanoseconds" } else { "milliseconds" };
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "The integer operand of `{operator}` has no unit and is read as {unit} of `{result_type}`"
                ))
                .with_error_code("E157")
                .with_location(location),
            );
        }
        _ => {}
    }

    index.find_effective_type_by_name(arithmetic.result_type())
}

fn validate_unary_expression<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    operator: &Operator,
    value: &AstNode,
    context: &ValidationContext<T>,
) {
    if !matches!(operator, Operator::Not) {
        return;
    }

    let kind = context.annotations.get_type_or_void(value, context.index);
    let kind_info = kind.get_type_information();
    if kind.is_bit() || kind_info.is_int() {
        return;
    }

    let slice = validator.get_type_name_or_slice(kind);
    validator.push_diagnostic(
        Diagnostic::new(format!("Unary `NOT` requires a bit or integer operand, got `{slice}`"))
            .with_error_code("E151")
            .with_location(statement),
    );
}

fn compare_function_exists<T: AnnotationMap>(
    type_name: &str,
    operator: &Operator,
    context: &ValidationContext<T>,
) -> bool {
    let implementation = get_equals_function_name_for(type_name, operator)
        .as_ref()
        .and_then(|function_name| context.index.find_pou_implementation(function_name));

    if let Some(implementation) = implementation {
        let members = context.index.get_pou_members(implementation.get_type_name());

        // we expect two input parameters and a return-parameter
        if let [VariableIndexEntry {
            data_type_name: type_name_1,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            ..
        }, VariableIndexEntry {
            data_type_name: type_name_2,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            ..
        }, VariableIndexEntry {
            data_type_name: return_type,
            argument_type: ArgumentType::ByVal(VariableType::Return),
            ..
        }] = members
        {
            let type_name_1 = context
                .index
                .get_effective_type_or_void_by_name(type_name_1)
                .get_type_information()
                .get_name();
            let type_name_2 = context
                .index
                .get_effective_type_or_void_by_name(type_name_2)
                .get_type_information()
                .get_name();

            // both parameters must have the same type and the return type must be BOOL
            if type_name_1 == type_name && type_name_2 == type_name && return_type == BOOL_TYPE {
                return true;
            }
        }
    }

    false
}

/// Validates if an argument can be passed to a function with [`VariableType::Output`] and
/// [`VariableType::InOut`] and `REFERENCE TO` parameter types by checking if the argument is a
/// reference (e.g. `foo(x)`) or an assignment (e.g. `foo(x := y)`, `foo(x => y)`). If neither is
/// the case a diagnostic is generated.
fn validate_call_by_ref<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    param: &VariableIndexEntry,
    arg: &AstNode,
) {
    let ty = param.argument_type.get_inner();
    let param_is_reference_to =
        context.index.find_effective_type_info(param.get_type_name()).is_some_and(|it| it.is_reference_to());
    if !(matches!(ty, VariableType::Output | VariableType::InOut) || param_is_reference_to) {
        return;
    }

    match (arg.can_be_assigned_to(), arg.get_stmt()) {
        // By-ref parameters need write access to their argument
        (true, _) => {
            if let Some(StatementAnnotation::Variable { constant: true, qualified_name, .. }) =
                context.annotations.get(arg)
            {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "Parameter {} is passed by reference and needs a variable with write access, but '{qualified_name}' is constant",
                        param.get_name()
                    ))
                    .with_error_code("E031")
                    .with_location(arg),
                );
            }
        }

        // Output assignments are optional, e.g. `foo(bar => )` is considered valid
        (false, AstStatement::EmptyStatement(_)) if matches!(ty, VariableType::Output) => (),

        (false, AstStatement::Assignment(data) | AstStatement::OutputAssignment(data)) => {
            validate_call_by_ref(validator, context, param, &data.right);
        }

        _ => validator.push_diagnostic(
            Diagnostic::new(format!(
                "Expected a reference for parameter {} because their type is {}",
                param.get_name(),
                if param_is_reference_to {
                    "REFERENCE TO".to_string()
                } else {
                    param.get_variable_type().to_string()
                }
            ))
            .with_error_code("E031")
            .with_location(arg),
        ),
    }
}

/// A parameter that is passed by reference (`VAR_IN_OUT`, a function `VAR_OUTPUT`,
/// `VAR_INPUT {ref}` or a `REFERENCE TO` type) binds the address of its argument, so implicit
/// conversions are not possible: the argument must have exactly the parameter's type.
fn validate_by_ref_argument_type<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    param: &VariableIndexEntry,
    arg: &AstNode,
) {
    let Some(param_type_info) = context.index.find_effective_type_info(param.get_type_name()) else {
        return;
    };
    if !(param.get_declaration_type().is_by_ref() || param_type_info.is_reference_to()) {
        return;
    }

    // Non-references (literals, expressions) are passed through a temporary or already flagged
    // by `validate_call_by_ref`.
    if !arg.can_be_assigned_to() {
        return;
    }

    // By-ref parameter types may be wrapped in an auto-deref pointer: compare the target type.
    let param_type =
        if let DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } = param_type_info {
            context.index.get_effective_type_or_void_by_name(inner_type_name)
        } else {
            context.index.get_effective_type_or_void_by_name(param.get_type_name())
        };

    // Reference arguments are transparent: compare their target type. An auto-deref variable is
    // annotated with the raw name of its target type, so resolve aliases as for any other variable.
    let arg_type = context.annotations.get_type_or_void(arg, context.index);
    let arg_type = if let DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } =
        arg_type.get_type_information()
    {
        context.index.get_effective_type_or_void_by_name(inner_type_name)
    } else {
        context.index.find_effective_type(arg_type).unwrap_or(arg_type)
    };

    if arg_type.get_type_information().is_pointer() {
        return;
    }

    // Only concrete elementary types are compared: structurally equal aggregates carry
    // distinct type names and their compatibility is covered by the general assignment
    // validation, as are aggregate arguments to elementary parameters. Pointer targets are
    // covered by the pointer assignment validation, generic targets are only concrete after
    // instantiation.
    if arg_type.is_aggregate_type()
        || param_type.is_aggregate_type()
        || param_type.get_type_information().is_pointer()
        || param_type.get_type_information().is_generic(context.index)
    {
        return;
    }

    // The callee accesses the argument's storage with the parameter's type: a smaller argument
    // is read or written beyond its bounds, a larger or equal-sized one is reinterpreted with
    // byte-order dependent results. Require a representation match: subranges share their
    // intrinsic type's representation and bind in both directions.
    fn representation<'idx>(index: &'idx Index, ty: &'idx DataType) -> &'idx DataType {
        match ty.get_type_information() {
            DataTypeInformation::SubRange { referenced_type, .. } => {
                index.get_effective_type_or_void_by_name(referenced_type)
            }
            _ => ty,
        }
    }

    if representation(context.index, arg_type).get_name()
        != representation(context.index, param_type).get_name()
    {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "Parameter {} is passed by reference, it requires an argument of type {} but got {}",
                param.get_name(),
                validator.get_type_name_or_slice(param_type),
                validator.get_type_name_or_slice(arg_type)
            ))
            .with_error_code("E037")
            .with_location(arg),
        );
    }
}

pub fn validate_assignment_mismatch<T>(
    context: &ValidationContext<T>,
    validator: &mut Validator,
    type_lhs: &DataType,
    type_rhs: &DataType,
    assignment_location: &SourceLocation,
) where
    T: AnnotationMap,
{
    let type_info_lhs = context.index.get_intrinsic_type_information(
        context.index.find_elementary_pointer_type(type_lhs.get_type_information()),
    );
    let type_info_rhs = context.index.get_intrinsic_type_information(
        context.index.find_elementary_pointer_type(type_rhs.get_type_information()),
    );

    // We might be dealing with an `ADR` or `REF` call on a `POINTER TO` variable
    if (type_lhs.is_pointer() && !type_lhs.is_type_safe_pointer())
        && (type_rhs.is_pointer() || type_info_rhs.is_ptr_sized_int())
    {
        return;
    }

    if type_info_lhs.is_array() && type_info_rhs.is_array() {
        let len_lhs = type_info_lhs.get_array_length(context.index).unwrap_or_default();
        let len_rhs = type_info_rhs.get_array_length(context.index).unwrap_or_default();

        let inner_ty_name_lhs = type_info_lhs.get_inner_array_type_name().unwrap_or(VOID_TYPE);
        let inner_ty_name_rhs = type_info_rhs.get_inner_array_type_name().unwrap_or(VOID_TYPE);
        let inner_ty_lhs = context.index.find_effective_type_by_name(inner_ty_name_lhs);
        let inner_ty_rhs = context.index.find_effective_type_by_name(inner_ty_name_rhs);

        let inner_types_match = match (inner_ty_lhs, inner_ty_rhs) {
            (Some(lhs), Some(rhs)) if lhs == rhs => true,
            (Some(lhs), Some(rhs))
                if lhs.get_type_information().is_pointer() && rhs.get_type_information().is_pointer() =>
            {
                context.index.find_elementary_pointer_type(lhs.get_type_information())
                    == context.index.find_elementary_pointer_type(rhs.get_type_information())
            }
            _ => false,
        };

        if len_lhs != len_rhs || !inner_types_match {
            validator.push_diagnostic(Diagnostic::invalid_assignment(
                &validator.get_type_name_or_slice(type_rhs),
                &validator.get_type_name_or_slice(type_lhs),
                assignment_location,
            ));
        }
    } else if type_info_lhs != type_info_rhs {
        if is_related_to(context, type_info_lhs.get_name(), type_info_rhs.get_name()) {
            return;
        }

        let type_name_lhs = validator.get_type_name_or_slice(type_lhs);
        let type_name_rhs = validator.get_type_name_or_slice(type_rhs);

        validator.push_diagnostic(Diagnostic::invalid_assignment(
            &type_name_rhs,
            &type_name_lhs,
            assignment_location,
        ));
    }
}

/// Returns true if the right POU is a direct or indirect child of the left POU
fn is_related_to<T>(context: &ValidationContext<T>, pou_name_lhs: &str, pou_name_rhs: &str) -> bool
where
    T: AnnotationMap,
{
    let Some(pou_lhs) = context.index.find_pou(pou_name_lhs) else {
        return false;
    };

    let Some(pou_rhs) = context.index.find_pou(pou_name_rhs) else {
        return false;
    };

    match pou_rhs.get_super_class() {
        Some(parent) => {
            if pou_lhs.get_name() == parent {
                true
            } else {
                is_related_to(context, pou_name_lhs, parent)
            }
        }

        None => false,
    }
}

/// For `POINTER TO` assignments involving classes/function blocks, validates that
/// the pointee types are in a valid inheritance relationship (child→parent only).
/// Returns `true` if this was a POU pointer case (handled), `false` otherwise
/// (meaning the caller should fall through to existing validation).
/// For `POINTER TO` assignments involving classes/function blocks, validates that
/// the pointee types are in a valid inheritance relationship (child→parent only).
/// Returns `true` if this was a POU pointer case (handled), `false` otherwise
/// (meaning the caller should fall through to existing validation).
fn validate_pou_pointer_assignment<T: AnnotationMap>(
    context: &ValidationContext<T>,
    validator: &mut Validator,
    left_type: &DataType,
    right_type: &DataType,
    right: &AstNode,
    location: &SourceLocation,
) -> bool {
    // Only applies to non-type-safe POINTER TO on the LHS; type-safe pointers have their own rules and should
    // be unaffected by this validation
    if !left_type.is_pointer() || left_type.is_type_safe_pointer() {
        return false;
    }

    let Some(lhs_inner) = left_type.get_type_information().get_inner_pointer_type_name() else {
        return false;
    };

    let is_class_or_fb = |name: &str| {
        context.index.find_pou(name).is_some_and(|opt| opt.is_function_block() || opt.is_class())
    };

    if !is_class_or_fb(lhs_inner) {
        return false;
    }

    let Some(rhs_inner) = get_pointee_type_name(context, right_type, right) else {
        return false;
    };

    if !is_class_or_fb(rhs_inner) {
        return false;
    }

    // Same type or valid upcast (child→parent) — no error
    if is_related_to(context, lhs_inner, rhs_inner) || lhs_inner.eq_ignore_ascii_case(rhs_inner) {
        return true;
    }

    validator.push_diagnostic(Diagnostic::invalid_polymorphic_assignment(rhs_inner, lhs_inner, location));
    true
}

/// Returns the pointee type name for the right-hand side of a pointer assignment.
/// For pointer types (`POINTER TO X`), returns the inner type name directly.
/// For `ADR(instance)` / `REF(instance)` calls, extracts the argument's type name.
fn get_pointee_type_name<'a, T: AnnotationMap>(
    context: &'a ValidationContext<'a, T>,
    right_type: &'a DataType,
    right: &AstNode,
) -> Option<&'a str> {
    if let DataTypeInformation::Pointer { inner_type_name, .. } = right_type.get_type_information() {
        return Some(inner_type_name.as_str());
    }

    // ADR/REF returns LWORD, so the pointer's inner type is lost — recover it from the call argument
    if !is_ref_or_adr_call(right, context) {
        return None;
    }

    let AstStatement::CallStatement(CallStatement { parameters, .. }) = right.get_stmt_peeled() else {
        return None;
    };

    let arg = flatten_expression_list(parameters.as_ref()?).first().copied()?;
    Some(context.annotations.get_type_or_void(arg, context.index).get_type_information().get_name())
}

/// Checks if `REF=` assignments are correct, specifically if the left-hand side is a reference declared
/// as `REFERENCE TO` and the right hand side is a lvalue of the same type that is being referenced.
fn validate_ref_assignment<T: AnnotationMap>(
    context: &ValidationContext<T>,
    validator: &mut Validator,
    assignment: &Assignment,
    assignment_location: &SourceLocation,
) {
    let annotation_lhs = context.annotations.get(&assignment.left);
    let rhs_is_constant = matches!(
        context.annotations.get(&assignment.right),
        Some(StatementAnnotation::Variable { constant: true, .. })
    );
    let type_lhs = context.annotations.get_type_or_void(&assignment.left, context.index);
    let type_rhs = context.annotations.get_type_or_void(&assignment.right, context.index);

    // Assert that the right-hand side is not a constant
    if rhs_is_constant {
        validator.push_diagnostic(
            Diagnostic::new("Invalid assignment, cannot ensure constant is used as read-only")
                .with_location(&assignment.right.location)
                .with_error_code("E098"),
        );
    }

    // Assert that the right-hand side is a reference
    if !(assignment.right.get_node_peeled().is_reference()
        || assignment_location.is_builtin_internal()
        || assignment.right.is_zero())
    {
        validator.push_diagnostic(
            Diagnostic::new("Invalid assignment, expected a reference")
                .with_location(&assignment.right.location)
                .with_error_code("E098"),
        );
    }

    // Assert that the left-hand side is a valid pointer-reference
    if !type_lhs.is_pointer() && !annotation_lhs.is_some_and(|opt| opt.is_auto_deref()) {
        validator.push_diagnostic(
            Diagnostic::new("Invalid assignment, expected a pointer reference")
                .with_location(&assignment.left.location)
                .with_error_code("E098"),
        )
    }

    // If the right side is a reference, validate type mismatches
    // For REF= semantics: `px REF= x` means "assign the address of x to px"
    // So if LHS is a pointer type, we need to compare the inner type with the RHS type
    if assignment.right.is_reference() {
        let effective_lhs = context.index.find_effective_type(type_lhs).unwrap_or(type_lhs);
        let inner_type_lhs = if let DataTypeInformation::Pointer { inner_type_name, .. } =
            effective_lhs.get_type_information()
        {
            context.index.get_effective_type_or_void_by_name(inner_type_name)
        } else if let Some(StatementAnnotation::Variable {
            auto_deref: Some(AutoDerefType::Reference(pointer_type) | AutoDerefType::Alias(pointer_type)),
            ..
        }) = annotation_lhs
        {
            context
                .index
                .find_effective_type_by_name(pointer_type)
                .and_then(|ty| ty.get_type_information().get_inner_pointer_type_name())
                .map(|inner| context.index.get_effective_type_or_void_by_name(inner))
                .unwrap_or(type_lhs)
        } else {
            type_lhs
        };
        validate_assignment_mismatch(context, validator, inner_type_lhs, type_rhs, assignment_location);
    }
}

/// Returns a diagnostic if an alias declared variables address is re-assigned in the POU body.
fn validate_alias_assignment<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    ref_assignment: &AstNode,
) {
    if let AstStatement::RefAssignment(Assignment { left, .. }) = ref_assignment.get_stmt() {
        if context
            .annotations
            .get(left)
            .is_some_and(|opt| opt.is_alias() && !ref_assignment.location.is_builtin_internal())
        {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "{} is an immutable alias variable, can not change the address",
                    validator.context.slice(&left.location)
                ))
                .with_location(&ref_assignment.location)
                .with_error_code("E100"),
            )
        }
    }
}

pub(super) fn validate_assignment<T: AnnotationMap>(
    validator: &mut Validator,
    right: &AstNode,
    left: Option<&AstNode>,
    location: &SourceLocation,
    context: &ValidationContext<T>,
) {
    let mut is_output_assignment = false;

    if let Some(left) = left {
        // Check if we are assigning to a...
        if let Some(StatementAnnotation::Variable {
            constant,
            qualified_name,
            argument_type,
            auto_deref,
            resulting_type,
        }) = context.annotations.get(left)
        {
            // ...constant variable
            if *constant {
                validator.push_diagnostic(
                    Diagnostic::new(format!("Cannot assign to CONSTANT '{qualified_name}'"))
                        .with_error_code("E036")
                        .with_location(left),
                );
            } else {
                // ...enum variable where the RHS does not match its variants
                validate_enum_variant_assignment(
                    context,
                    validator,
                    qualified_name,
                    context.annotations.get_type_or_void(left, context.index),
                    right,
                );
            }

            is_output_assignment = matches!(argument_type, ArgumentType::ByRef(VariableType::Output))
                || matches!(argument_type, ArgumentType::ByVal(VariableType::Output));

            if is_output_assignment
                && !variable_is_in_inherited_or_self_scope(
                    context.qualifier.and_then(|qualifier| context.index.find_pou(qualifier)),
                    context,
                    qualified_name,
                    location,
                )
                && !context.is_call()
            {
                validator.push_diagnostic(
                    Diagnostic::new("VAR_OUTPUT variables cannot be assigned outside of their scope.")
                        .with_error_code("E037")
                        .with_location(location),
                );
            }

            // Auto deref in assignment on the left implies that this variable was specified as "REFERENCE TO"
            // If the right side of the assignment is using the builtin "ADR" we should return an invalid assignment error
            if auto_deref.is_some() && node_is_builtin_adr(right, context) {
                validator.push_diagnostic(
                    Diagnostic::new(
                        "ADR call cannot be assigned to variable declared as 'REFERENCE TO'. Did you mean to use 'REF='?")
                        .with_error_code("E037")
                        .with_location(location),
                );
            }

            if call_returns_void(context, right) {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "Invalid assignment: cannot assign 'VOID' to '{resulting_type}'"
                    ))
                    .with_error_code("E037")
                    .with_location(location),
                );
            }
        }

        // ...or if whatever we got is not assignable, output an error
        if !left.can_be_assigned_to() {
            let expression = validator.context.slice(&left.get_location());
            validator.push_diagnostic(
                // TODO: would be nice to have a more specific error message. For instance `THIS`
                // might not assignable because its use is only allowed in FBs and their methods.
                // Same goes for `SUPER`.
                Diagnostic::new(format!("Expression {expression} is not assignable."))
                    .with_error_code("E050")
                    .with_location(left),
            );
        }

        if has_return_assignment_in_void_function(context, left) {
            validator.push_diagnostic(
                Diagnostic::new("Function declared as VOID, but trying to assign a return value")
                    .with_location(location)
                    .with_error_code("E093"),
            )
        }
    }

    let right_type = context.annotations.get_type(right, context.index);
    let left_type = context.annotations.get_type_hint(right, context.index);

    if let (Some(right_type), Some(left_type)) = (right_type, left_type) {
        // an argument passed by reference is not converted
        let is_by_ref_argument = context.is_call()
            && (matches!(
                context.index.find_effective_type(left_type).unwrap_or(left_type).get_type_information(),
                DataTypeInformation::Pointer { auto_deref: Some(_), .. }
            ) || left.is_some_and(|left| {
                matches!(
                    context.annotations.get(left),
                    Some(StatementAnnotation::Variable {
                        argument_type: ArgumentType::ByRef(VariableType::InOut),
                        ..
                    })
                )
            }));

        // implicit call parameter assignments are annotated to auto_deref pointers for ´ByRef` parameters
        // we need the inner type unless the RHS is a reference (e.g. REF(...) or ADR(...))
        let left_type = normalized_left_type_for_assignment(context, left_type, right);
        let right_type = normalized_right_type_for_assignment(context, right_type, right);

        // VLA <- ARRAY assignments are valid when the array is passed to a function expecting a VLA, but
        // are no longer allowed inside a POU body
        if left_type.is_vla() && right_type.is_array() && context.is_call() {
            validate_variable_length_array_assignment(validator, context, location, left_type, right_type);
            return;
        }

        // Validate POU pointer assignments (POINTER TO class/FB) for inheritance compatibility
        if validate_pou_pointer_assignment(context, validator, left_type, right_type, right, location) {
            // Handled — either a valid upcast or an error was already emitted
        } else if let Some(value) = invalid_bool_constant_value(context, left_type, right)
            .filter(|_| !(is_output_assignment && context.is_call()))
        {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Invalid assignment: cannot assign the value {value} to '{}'",
                    validator.get_type_name_or_slice(left_type)
                ))
                .with_error_code("E037")
                .with_location(location),
            );
        } else if !(left_type.is_compatible_with_type(right_type)
            && is_valid_assignment(left_type, right_type, right, context.index, location, validator))
        {
            // TODO: #THIS && !left_type.is_this()
            if left_type.is_type_safe_pointer() && right_type.is_pointer() {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "Pointers {} and {} have different types",
                        validator.get_type_name_or_slice(left_type),
                        validator.get_type_name_or_slice(right_type)
                    ))
                    .with_error_code("E090")
                    .with_location(location),
                );
            } else {
                validate_assignment_mismatch(context, validator, left_type, right_type, location);
            }
        } else if is_output_assignment && context.is_call() {
            // If this is an output assignment (and the context is a call), then we need to swap the types for type size validation
            // output => value_to_assign_to --> should be evaluated as value_to_assign_to := output
            validate_assignment_type_sizes(validator, right_type, left.unwrap(), context);
            validate_assignment_conversions(validator, right_type, left.unwrap(), context);
        } else if !context.skips_argument_conversions() {
            validate_assignment_type_sizes(validator, left_type, right, context);
            if !is_by_ref_argument {
                validate_assignment_conversions(validator, left_type, right, context);
            }
        }
    }
}

fn node_is_builtin_adr<T: AnnotationMap>(node: &AstNode, context: &ValidationContext<T>) -> bool {
    let AstStatement::CallStatement(CallStatement { operator, .. }) = node.get_stmt_peeled() else {
        return false;
    };

    let Some(call_name) = context.annotations.get_call_name(operator.as_ref()) else {
        return false;
    };

    let Some(adr_builtin) = builtins::get_builtin("ADR") else {
        return false;
    };

    context.index.get_builtin_function(call_name).is_some_and(|builtin| std::ptr::eq(builtin, adr_builtin))
}

fn normalized_left_type_for_assignment<'a, T: AnnotationMap>(
    context: &'a ValidationContext<'a, T>,
    left_type: &'a typesystem::DataType,
    right: &'a AstNode,
) -> &'a typesystem::DataType {
    if is_ref_or_adr_call(right, context) {
        return left_type;
    }

    let effective_left_type = context.index.find_effective_type(left_type).unwrap_or(left_type);
    if let DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } =
        effective_left_type.get_type_information()
    {
        return context.index.get_effective_type_or_void_by_name(inner_type_name);
    }

    left_type
}

fn normalized_right_type_for_assignment<'a, T: AnnotationMap>(
    context: &'a ValidationContext<'a, T>,
    right_type: &'a typesystem::DataType,
    right: &'a AstNode,
) -> &'a typesystem::DataType {
    if is_ref_or_adr_call(right, context) {
        return right_type;
    }

    let effective_right_type = context.index.find_effective_type(right_type).unwrap_or(right_type);
    if let DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } =
        effective_right_type.get_type_information()
    {
        return context.index.get_effective_type_or_void_by_name(inner_type_name);
    }

    right_type
}

fn is_ref_or_adr_call<T: AnnotationMap>(node: &AstNode, context: &ValidationContext<T>) -> bool {
    let AstStatement::CallStatement(CallStatement { operator, .. }) = node.get_stmt_peeled() else {
        return false;
    };

    let Some(call_name) = context.annotations.get_call_name(operator.as_ref()) else {
        return false;
    };

    let Some(adr_builtin) = builtins::get_builtin("ADR") else {
        return false;
    };

    let Some(ref_builtin) = builtins::get_builtin("REF") else {
        return false;
    };

    context.index.get_builtin_function(call_name).is_some_and(|builtin| std::ptr::eq(builtin, adr_builtin))
        || context
            .index
            .get_builtin_function(call_name)
            .is_some_and(|builtin| std::ptr::eq(builtin, ref_builtin))
}

/// Validates that a `VAR_IN_OUT` variable is not read or written outside of the POU it is
/// declared in (e.g. `fbInstance.inOutVariable := 1;`). In the instance an in-out variable is a
/// pointer that is only bound to a target for the duration of a call, so any outside access
/// dereferences an unbound pointer.
fn validate_in_out_variable_access<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    base: Option<&AstNode>,
    context: &ValidationContext<T>,
) {
    let location = statement.get_location();
    if location.is_internal() {
        return;
    }

    // a named argument in a call (`fbInstance(inOutVariable := x)`) is how the variable gets
    // bound in the first place
    if context.is_call() && base.is_none() {
        return;
    }

    let Some(StatementAnnotation::Variable { qualified_name, argument_type, .. }) =
        context.annotations.get(statement)
    else {
        return;
    };

    if !matches!(argument_type.get_inner(), VariableType::InOut) {
        return;
    }

    if !variable_is_in_inherited_or_self_scope(
        context.qualifier.and_then(|qualifier| context.index.find_pou(qualifier)),
        context,
        qualified_name,
        &location,
    ) {
        validator.push_diagnostic(
            Diagnostic::new("VAR_IN_OUT variables cannot be accessed outside of their scope.")
                .with_error_code("E037")
                .with_location(&location),
        );
    }
}

fn variable_is_in_inherited_or_self_scope<T: AnnotationMap>(
    option_pou: Option<&PouIndexEntry>,
    context: &ValidationContext<T>,
    qualified_name: &str,
    location: &SourceLocation,
) -> bool {
    if let Some(pou) = option_pou {
        let mut found = false;

        if let Some(super_class) = pou.get_super_class() {
            if let Some(super_pou) = context.index.find_pou(super_class) {
                found = variable_is_in_pou_or_container(
                    super_pou.get_name(),
                    super_pou.get_container(),
                    context,
                    qualified_name,
                    location,
                );

                if !found {
                    found = variable_is_in_inherited_or_self_scope(
                        Some(super_pou),
                        context,
                        qualified_name,
                        location,
                    );
                }
            }
        }

        if found {
            return true;
        }

        if let Some(parent) = pou.get_parent_pou_name() {
            if let Some(parent_pou) = context.index.find_pou(parent) {
                found = variable_is_in_pou_or_container(
                    parent_pou.get_name(),
                    parent_pou.get_container(),
                    context,
                    qualified_name,
                    location,
                );

                if !found {
                    found = variable_is_in_inherited_or_self_scope(
                        Some(parent_pou),
                        context,
                        qualified_name,
                        location,
                    );
                }
            }
        }

        if found {
            return true;
        }

        return variable_is_in_pou_or_container(
            pou.get_name(),
            pou.get_container(),
            context,
            qualified_name,
            location,
        );
    }

    true
}

fn variable_is_in_pou_or_container<T: AnnotationMap>(
    pou: &str,
    container: &str,
    context: &ValidationContext<T>,
    qualified_name: &str,
    location: &SourceLocation,
) -> bool {
    qualified_name.starts_with(pou)
        || qualified_name.starts_with(container)
        || context.index.is_generated_function(pou)
        //Hack: Avoid internal check here because of the super call
        || location.is_internal()
}

/// Returns true if an assignment statement exists such that a return value is assigned to a void
/// function. For example the following will return true
/// ```iecst
/// FUNCTION foo
/// foo := 1; // Doesn't make sense, foo is of type VOID
/// END_FUNCTION
/// ```
fn has_return_assignment_in_void_function<T>(context: &ValidationContext<T>, left: &AstNode) -> bool
where
    T: AnnotationMap,
{
    if let Some((var_name, qualifier)) = left.get_flat_reference_name().zip(context.qualifier) {
        let variable = context.index.find_variable(context.qualifier, &[var_name]);
        let pou = context.index.find_pou(qualifier);

        if variable.is_none() && pou.is_some_and(|fun| fun.is_void_function()) {
            return var_name == qualifier;
        }
    }

    false
}

fn call_returns_void<T>(context: &ValidationContext<T>, right: &AstNode) -> bool
where
    T: AnnotationMap,
{
    let AstStatement::CallStatement(CallStatement { operator, .. }) = right.get_stmt_peeled() else {
        return false;
    };

    let Some(call_name) = context.annotations.get_call_name(operator.as_ref()) else {
        return false;
    };

    let Some(pou) = context.index.find_pou(call_name) else {
        return false;
    };

    pou.get_return_type().is_none()
}

pub(crate) fn validate_enum_variant_assignment<T: AnnotationMap>(
    context: &ValidationContext<T>,
    validator: &mut Validator,
    qualified_name: &str,
    left_dt: &DataType,
    right: &AstNode,
) {
    if !left_dt.is_enum() {
        return;
    }

    let right_dt = context.annotations.get_type_or_void(right, context.index);

    // For it to be a valid enum assignment, the right-hand side must yield a const-expr value
    // (i.e. literal integer or some enum variant) and the left-hand side (which is an enum) must have that
    // const-expr value as a variant (e.g. the const-expr must be 1 or 2 for `Status : (idle := 1, running := 2)`)
    let Some(value_rhs) = get_literal_int_or_const_expr_value(right, context) else {
        // ...however function calls for example are no const-expr hence only report if datatypes also differ
        if left_dt.get_name() != right_dt.get_name() {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Value evaluated at run-time, use an enum variant from `{}`",
                    validator.get_type_name_or_slice(left_dt)
                ))
                .with_location(right)
                .with_secondary_location(&left_dt.location)
                .with_error_code("E091"),
            );
        }

        return;
    };

    let Some(variable) = context.index.find_fully_qualified_variable(qualified_name) else { return };
    let variants = helper::get_enum_variant_values(context.index, variable);

    match variants.iter().find(|(_, value_lhs)| *value_lhs == value_rhs) {
        Some((variant, _)) => {
            if left_dt.get_name() != right_dt.get_name() {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "Replace `{}` with `{}`",
                        validator.context.slice(&right.location),
                        variant.get_name()
                    ))
                    .with_error_code("E092")
                    .with_location(right)
                    .with_secondary_location(&left_dt.location),
                );
            }
        }
        None => {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Non-standard enum value `{}` for `{}`",
                    validator.context.slice(&right.location),
                    validator.get_type_name_or_slice(left_dt)
                ))
                .with_location(right)
                .with_secondary_location(&left_dt.location)
                .with_error_code("E040"),
            );
        }
    };
}

fn validate_variable_length_array_assignment<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    location: &SourceLocation,
    left_type: &DataType,
    right_type: &DataType,
) {
    let left_inner_type = left_type.get_type_information().get_vla_referenced_type().unwrap();
    let right_inner_type = right_type.get_type_information().get_inner_array_type_name().unwrap();

    let left_dt = context.index.get_effective_type_or_void_by_name(left_inner_type);
    let right_dt = context.index.get_effective_type_or_void_by_name(right_inner_type);

    let left_dims = left_type.get_type_information().get_dimension_count().unwrap();
    let right_dims = right_type.get_type_information().get_dimension_count().unwrap();

    if left_dt != right_dt || left_dims != right_dims {
        validator.push_diagnostic(Diagnostic::invalid_assignment(
            &validator.get_type_name_or_slice(right_type),
            &validator.get_type_name_or_slice(left_type),
            location,
        ));
    }
}

fn is_valid_assignment(
    left_type: &DataType,
    right_type: &DataType,
    right: &AstNode,
    index: &Index,
    location: &SourceLocation,
    validator: &mut Validator,
) -> bool {
    if right_type.is_void() {
        return false;
    }

    if is_valid_string_to_char_assignment(
        left_type.get_type_information(),
        right_type.get_type_information(),
        right,
        location,
        validator,
    ) {
        // in this case return true and skip any other validation
        // because those would fail
        return true;
    } else if is_invalid_char_assignment(left_type.get_type_information(), right_type.get_type_information())
        | is_invalid_bool_assignment(left_type.get_type_information(), right_type.get_type_information())
        | is_real_literal_to_bool_assignment(left_type.get_type_information(), right)
        | is_invalid_pointer_assignment(
            left_type.get_type_information(),
            right_type.get_type_information(),
            index,
            location,
            validator,
        )
        | is_aggregate_to_none_aggregate_assignment(left_type, right_type)
        | is_aggregate_type_missmatch(left_type, right_type, index)
    {
        return false;
    }
    true
}

/// strings with length 1 can be assigned to characters
fn is_valid_string_to_char_assignment(
    left_type: &DataTypeInformation,
    right_type: &DataTypeInformation,
    right: &AstNode,
    location: &SourceLocation,
    validator: &mut Validator,
) -> bool {
    // TODO: casted literals and reference
    if left_type.is_compatible_char_and_string(right_type) {
        if let AstStatement::Literal(AstLiteral::String(StringValue { value, .. })) = right.get_stmt() {
            if value.len() == 1 {
                return true;
            } else {
                validator.push_diagnostic(
                    Diagnostic::new(
                        format!("Value: '{value}' exceeds length for type: {}", left_type.get_name())
                            .as_str(),
                    )
                    .with_error_code("E065")
                    .with_location(location),
                );
                return false;
            }
        }
    }
    false
}

fn is_invalid_pointer_assignment(
    left_type: &DataTypeInformation,
    right_type: &DataTypeInformation,
    index: &Index,
    location: &SourceLocation,
    validator: &mut Validator,
) -> bool {
    // Skip validation for internal/builtin code (e.g., generated initializers)
    if location.is_builtin_internal() {
        return false;
    }

    if left_type.is_pointer() & right_type.is_pointer() {
        return !typesystem::is_same_type_class(left_type, right_type, index);
    }
    //check if Datatype can hold a Pointer (u64)
    else if (right_type.is_pointer() && !right_type.is_auto_deref())
        && !left_type.is_pointer()
        && left_type.get_size_in_bits(index).unwrap_or_default() < POINTER_SIZE
    {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "The type {} {} is too small to hold a Pointer",
                left_type.get_name(),
                left_type.get_size_in_bits(index).unwrap_or_default()
            ))
            .with_error_code("E065")
            .with_location(location),
        );
        return true;
    }
    //check if size allocated to Pointer is standart pointer size (u64)
    else if left_type.is_pointer()
        && !right_type.is_pointer()
        && right_type.get_size_in_bits(index).unwrap_or_default() < POINTER_SIZE
    {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "The type {} {} is too small to be stored in a Pointer",
                right_type.get_name(),
                right_type.get_size_in_bits(index).unwrap_or_default()
            ))
            .with_error_code("E065")
            .with_location(location),
        );
        return true;
    }
    false
}

/// check if we try to assign a CHAR to WCHAR or vice versa
fn is_invalid_char_assignment(left_type: &DataTypeInformation, right_type: &DataTypeInformation) -> bool {
    (left_type.is_character() & right_type.is_character()) && (left_type.get_name() != right_type.get_name())
}

/// a BOOL value is not implicitly converted to another numeric type
fn is_invalid_bool_assignment(left_type: &DataTypeInformation, right_type: &DataTypeInformation) -> bool {
    right_type.is_bool() && left_type.is_numerical() && !left_type.is_bool()
}

/// a real literal is no BOOL value
fn is_real_literal_to_bool_assignment(left_type: &DataTypeInformation, right: &AstNode) -> bool {
    left_type.is_bool() && matches!(right.get_stmt_peeled(), AstStatement::Literal(AstLiteral::Real(_)))
}

/// only the constant integer values 0 and 1 are BOOL values, returns any other value of `right`
fn invalid_bool_constant_value<T: AnnotationMap>(
    context: &ValidationContext<T>,
    left_type: &DataType,
    right: &AstNode,
) -> Option<i128> {
    if !left_type.get_type_information().is_bool() {
        return None;
    }

    folded_integer_value(right, context).filter(|value| *value != 0 && *value != 1)
}

/// The integer value of a constant: an expression of untyped integer literals such as `1 + 1` or `NOT 0`, or one
/// typed literal, enum value or integer constant as the resolver bound it. Arithmetic on typed or named operands,
/// a BOOL operand, a member access with a base and a call give `None`.
fn folded_integer_value<T: AnnotationMap>(node: &AstNode, context: &ValidationContext<T>) -> Option<i128> {
    match node.get_stmt() {
        AstStatement::ParenExpression(inner) => folded_integer_value(inner, context),

        // typed literals and enum values, e.g. `INT#5` or `Color#blue`
        AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Cast(target),
            base: Some(base),
        }) => {
            let type_name = base.get_flat_reference_name()?;
            match context.index.find_effective_type_info(type_name)? {
                DataTypeInformation::Enum { name, .. } => {
                    let variant = context.index.find_enum_variant(name, target.get_flat_reference_name()?)?;
                    constant_variable_value(variant, context)
                }
                info if is_foldable_integer(info) => {
                    untyped_integer_literal(target).filter(|value| info.holds_integer_value(*value))
                }
                _ => None,
            }
        }

        // constants without a base, as the resolver bound them
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Member(_), base: None }) => {
            let Some(StatementAnnotation::Variable {
                constant: true, qualified_name, resulting_type, ..
            }) = context.annotations.get(node)
            else {
                return None;
            };

            if !is_foldable_integer(
                context.index.get_effective_type_or_void_by_name(resulting_type).get_type_information(),
            ) {
                return None;
            }

            let is_bound =
                |it: &&VariableIndexEntry| it.get_qualified_name().eq_ignore_ascii_case(qualified_name);
            if let Some(variant) =
                context.index.find_enum_variant_by_qualified_name(qualified_name).filter(is_bound)
            {
                return constant_variable_value(variant, context);
            }

            let variable = context.index.find_fully_qualified_variable(qualified_name).filter(is_bound)?;
            constant_variable_value(variable, context)
        }

        _ => literal_arithmetic_value(node, context),
    }
}

/// The value of untyped integer literals combined with the integer operators. Each operation keeps its value
/// only when the signed type that the resolver gave it holds its operands and the value, so an overflow, an
/// operand that changes in the conversion to that type, a division by zero or an unsigned operation gives `None`.
fn literal_arithmetic_value<T: AnnotationMap>(
    node: &AstNode,
    context: &ValidationContext<T>,
) -> Option<i128> {
    match node.get_stmt() {
        AstStatement::Literal(AstLiteral::Integer(value)) => return Some(*value),
        AstStatement::ParenExpression(inner) => return literal_arithmetic_value(inner, context),
        _ => (),
    }

    // the operation computes in its signed type, after it converts the operands to that type
    let data_type = context.annotations.get_type(node, context.index)?;
    let information = match context.index.find_effective_type_info(data_type.get_name())? {
        information @ DataTypeInformation::Integer { signed: true, .. } if !information.is_bool() => {
            information
        }
        _ => return None,
    };
    let operand_value = |operand: &AstNode| {
        literal_arithmetic_value(operand, context).filter(|value| information.holds_integer_value(*value))
    };

    let value = match node.get_stmt() {
        AstStatement::UnaryExpression(UnaryExpression { operator, value }) => {
            const_evaluator::unary_integer_operation(operator, operand_value(value)?)
        }
        AstStatement::BinaryExpression(BinaryExpression { operator, left, right }) => {
            const_evaluator::integer_operation(operator, operand_value(left)?, operand_value(right)?)
        }
        _ => None,
    }?;

    information.holds_integer_value(value).then_some(value)
}

/// The integer value that the constant evaluator resolved for a constant variable or an enum value
fn constant_variable_value<T: AnnotationMap>(
    variable: &VariableIndexEntry,
    context: &ValidationContext<T>,
) -> Option<i128> {
    let initial_value = variable.initial_value.as_ref()?;
    let resolved = context.index.get_const_expressions().get_resolved_constant_statement(initial_value)?;
    resolved.get_literal_integer_value()
}

/// integers and enums; BOOL, time and date types and characters are no integer values
fn is_foldable_integer(information: &DataTypeInformation) -> bool {
    information.is_int()
        && !information.is_bool()
        && !information.is_date_or_time_type()
        && !information.is_character()
}

/// aggregate types can only be assigned to aggregate types
/// special case char := string_with_length_1, handled by `is_valid_string_to_char_assignment()`
fn is_aggregate_to_none_aggregate_assignment(left_type: &DataType, right_type: &DataType) -> bool {
    left_type.is_aggregate_type() ^ right_type.is_aggregate_type()
}

/// if we try to assign an aggregate type to another
/// check if we have the same type
fn is_aggregate_type_missmatch(left_type: &DataType, right_type: &DataType, index: &Index) -> bool {
    let lhs = left_type.get_type_information();
    let rhs = right_type.get_type_information();
    if !(left_type.is_aggregate_type() & right_type.is_aggregate_type()) {
        return false;
    }
    if lhs.is_array() {
        let inner_l = index.get_intrinsic_type_information(
            index.get_type_information_or_void(lhs.get_inner_array_type_name().unwrap_or(VOID_TYPE)),
        );
        let inner_r = index.get_intrinsic_type_information(
            index.get_type_information_or_void(rhs.get_inner_array_type_name().unwrap_or(VOID_TYPE)),
        );
        !(inner_l == inner_r && typesystem::is_same_type_class(lhs, rhs, index))
    } else {
        !typesystem::is_same_type_class(lhs, rhs, index)
    }
}

fn validate_call<T: AnnotationMap>(
    validator: &mut Validator,
    fn_ident: &AstNode,
    fn_args: Option<&AstNode>,
    context: &ValidationContext<T>,
) {
    visit_statement(validator, fn_ident, context);

    if let AstStatement::CallStatement(_) = fn_ident.get_stmt() {
        validator.push_diagnostic(
            Diagnostic::new("Properties cannot be called like functions. Remove `()`")
                .with_error_code("E007")
                .with_location(fn_ident),
        );
    }

    validate_builtin_call(validator, fn_ident, fn_args, context);
    validate_call_hides_member(validator, fn_ident, context);

    let Some(pou) = context.find_pou(fn_ident) else {
        // POU could not be found, we can still partially validate the passed parameters
        if let Some(s) = fn_args.as_ref() {
            visit_statement(validator, s, context);
        }
        return;
    };
    let arguments = fn_args.map(flatten_expression_list).unwrap_or_default();
    let parameters = context.index.get_available_parameters(pou.get_name());

    if builtins::get_builtin(pou.get_name()).is_none() {
        validate_argument_count(context, validator, pou, &arguments, &fn_ident.location);
    }

    let mut arguments_are_implicit = true;
    let mut variable_location_in_parent = vec![];

    // validate parameters; each argument is checked against the parameter it binds to, see
    // `resolve_argument_slots`
    let slots = resolve_argument_slots(&arguments, parameters.iter().map(|it| it.get_name()));
    for (i, (argument, slot)) in arguments.iter().zip(slots).enumerate() {
        match get_implicit_call_parameter(argument, slot) {
            Ok((slot, right, is_implicit)) => {
                if i == 0 {
                    arguments_are_implicit = is_implicit;
                }

                if let Some(left) = slot.and_then(|slot| parameters.get(slot)) {
                    validate_call_by_ref(validator, context, left, argument);
                    // Builtins declare their parameters with generic placeholder types and
                    // bring their own validation.
                    if builtins::get_builtin(pou.get_name()).is_none() {
                        validate_by_ref_argument_type(validator, context, left, right);
                    }
                    // 'parameter location in parent' and 'variable location in parent' are not the same (e.g VAR blocks are not counted as param).
                    // save actual location in parent for InOut validation
                    variable_location_in_parent.push(left.get_location_in_parent());

                    // Direction-keyed assignment check (`:=` vs `=>`) at named call args.
                    // Positional args are neither `is_assignment` nor `is_output_assignment`,
                    // so they fall through both arms cleanly.
                    if argument.is_assignment() && left.is_output() {
                        validator.push_diagnostic(
                            Diagnostic::new(format!(
                                "'{}' is an output parameter; use '=>' instead of ':='",
                                left.get_name()
                            ))
                            .with_error_code("E140")
                            .with_location(*argument),
                        );
                    } else if argument.is_output_assignment() && !left.is_output() {
                        let kind = if left.is_inout() { "in-out" } else { "input" };
                        validator.push_diagnostic(
                            Diagnostic::new(format!(
                                "'{}' is an {} parameter; use ':=' instead of '=>'",
                                left.get_name(),
                                kind
                            ))
                            .with_error_code("E135")
                            .with_location(*argument),
                        );
                    }
                }

                // explicit call parameter assignments will be handled by
                // `visit_statement()` via `Assignment` and `OutputAssignment`
                if is_implicit {
                    // the argument of the built-ins REF and ADR is not assigned to a parameter
                    let name = fn_ident.get_flat_reference_name().unwrap_or_default();
                    let is_builtin = builtins::get_builtin(pou.get_name()).is_some();
                    let takes_address = is_builtin && matches!(name, "REF" | "ADR");
                    if !takes_address {
                        validate_assignment(validator, right, None, &argument.get_location(), context);
                    }
                }

                // mixing implicit and explicit arguments is discouraged
                // always compare to the first argument
                if arguments_are_implicit != is_implicit {
                    validator.push_diagnostic(
                        Diagnostic::new("Mixing implicit and explicit call parameters")
                            .with_error_code("E132")
                            .with_location(*argument),
                    );
                }
            }

            Err(err) => {
                validator.push_diagnostic(
                    Diagnostic::new("Invalid call parameters")
                        .with_error_code("E089")
                        .with_location(*argument)
                        .with_sub_diagnostic(err.into()),
                );
                break;
            }
        }

        visit_statement(validator, argument, context);
    }

    // E131: flag positional args whose natural slot is also named by a LATER arg.
    //
    // Rule: a positional arg at call-index P collides if any named arg at call-index > P
    // targets the slot P would naturally fill (= the number of positional args before it).
    //
    // Why only "later" named args? Because names that appear *before* a positional are how
    // the caller reshuffles the default filling order — `myfunc(b := 20, 1, 3)` is a clear
    // use of mixing where positional `1` cleanly takes slot 0 and `3` takes slot 2. That is
    // not a collision; the user saw the name first and chose the positional below it.
    //
    // A name coming *after* the positional is different: the positional reads like it fills
    // slot N, but the resolver actually spills it past the named slot. E.g. `myfunc(1, a := 10)`
    // silently becomes `a := 10, b := 1`. Almost always a mistake — hence error, not warning.
    let mut positional_ordinal = 0usize;
    let positionals: Vec<(usize, usize)> = arguments
        .iter()
        .enumerate()
        .filter_map(|(call_idx, arg)| {
            if arg.is_assignment() || arg.is_output_assignment() {
                return None;
            }
            let entry = (call_idx, positional_ordinal);
            positional_ordinal += 1;
            Some(entry)
        })
        .collect();
    for (pos_call_idx, natural_slot) in positionals {
        // Overflow past declared params — already flagged by the arity check (E032).
        if natural_slot >= parameters.len() {
            continue;
        }
        let colliding_name =
            arguments.iter().enumerate().skip(pos_call_idx + 1).find_map(|(named_call_idx, named_arg)| {
                let name = named_arg.get_assignment_identifier()?;
                let named_slot = parameters.iter().position(|p| p.get_name().eq_ignore_ascii_case(name))?;
                (named_slot == natural_slot).then_some(named_call_idx)
            });
        if let Some(named_call_idx) = colliding_name {
            let param_name = parameters[natural_slot].get_name();
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Positional argument collides with later named argument `{param_name}`"
                ))
                .with_error_code("E131")
                .with_location(arguments[pos_call_idx])
                .with_secondary_location(arguments[named_call_idx]),
            );
        }
    }

    // for PROGRAM/FB we need special inout validation
    if pou.is_stateful() || pou.is_method() {
        // pou might actually be an action call: in that case,
        // we need to check if it is called within the context of the parent POU
        // (either the body of the parent or another associated action) => we don't need to validate the params
        if is_action_call_in_qualified_context(context, fn_ident) {
            return;
        }

        // VAR_IN_OUT arguments are always required. REFERENCE TO inputs of methods are bound
        // per call and therefore required as well; on stateful POUs their binding persists in
        // the instance, so they stay optional.
        let declared_in_out_params: Vec<&VariableIndexEntry> = parameters
            .into_iter()
            .filter(|param| {
                param.is_inout()
                    || (pou.is_method()
                        && context
                            .index
                            .find_effective_type_info(param.get_type_name())
                            .is_some_and(|it| it.is_reference_to()))
            })
            .collect();

        if !declared_in_out_params.is_empty() {
            // Check if all IN_OUT arguments were passed by cross-checking with the parameters
            declared_in_out_params.into_iter().for_each(|p| {
                if !variable_location_in_parent.contains(&p.get_location_in_parent()) {
                    validator.push_diagnostic(
                        Diagnostic::new(format!("Argument `{}` is missing", p.get_name()))
                            .with_error_code("E030")
                            .with_location(fn_ident),
                    );
                }
            });
        }
    }
}

/// Runs the validation of the built-in function that the call resolves to, if it has one
fn validate_builtin_call<T: AnnotationMap>(
    validator: &mut Validator,
    fn_ident: &AstNode,
    fn_args: Option<&AstNode>,
    context: &ValidationContext<T>,
) {
    let Some(call_name) = context.annotations.get_call_name(fn_ident) else { return };
    let Some(builtin) = context.index.get_builtin_function(call_name) else { return };
    let Some(validation) = builtin.get_validation() else { return };

    validation(validator, fn_ident, fn_args, context.annotations, context.index);
}

/// Reports a call by a plain name that resolves to a global function or program, while the POU of
/// the call has a method, an action or a function block instance of that name
fn validate_call_hides_member<T: AnnotationMap>(
    validator: &mut Validator,
    fn_ident: &AstNode,
    context: &ValidationContext<T>,
) {
    let index = context.index;

    // a lowered call keeps the operator as written in its metadata
    let written = match fn_ident.get_metadata() {
        Some(metadata) => metadata.get_inner(),
        None => fn_ident,
    };

    // only a plain name in user code can also mean a member
    if written.get_base_ref_expr().is_some() || fn_ident.get_location().is_internal() {
        return;
    }
    let Some(name) = written.get_flat_reference_name() else { return };
    let Some(pou_name) = context.qualifier else { return };
    let Some(pou) = index.find_pou(pou_name) else { return };

    // the call resolves to a global function or program, and is not a recursive call
    let Some(global) = index.find_pou(name) else { return };
    let calls_global = matches!(
        context.annotations.get(fn_ident),
        Some(StatementAnnotation::Function { .. } | StatementAnnotation::Program { .. })
    );
    if !calls_global || !(global.is_function() || global.is_program()) || global == pou {
        return;
    }

    // the POU of the call has a method, an action or a function block instance of that name
    let (member, owner, location) = if let Some(method) = index.find_method(pou.get_container(), name) {
        (method.get_name(), method.get_container(), method.get_location())
    } else if let Some(instance) = find_function_block_instance(index, pou_name, name) {
        // a temporary is not a field of its POU, so it has no qualified name
        let owner = if instance.is_temp() { "" } else { instance.get_qualifier().unwrap_or_default() };
        (instance.get_qualified_name(), owner, &instance.source_location)
    } else {
        return;
    };

    let is_builtin = index.get_builtin_function(name).is_some();
    let kind = if is_builtin {
        "built-in function"
    } else if global.is_program() {
        "program"
    } else {
        "function"
    };

    // a member of a function block or of a program can be called by a qualified name
    let hint = match index.find_pou(owner) {
        Some(PouIndexEntry::FunctionBlock { .. }) => format!(". Use `THIS^.{name}` to call the member"),
        Some(PouIndexEntry::Program { .. }) => format!(". Use `{member}` to call the member"),
        _ => String::new(),
    };

    let message = format!(
        "`{name}` is ambiguous. It is defined as `{member}` and as the {kind} `{}`{hint}",
        global.get_name()
    );
    let mut diagnostic = Diagnostic::new(message)
        .with_error_code("E167")
        .with_location(fn_ident)
        .with_secondary_location(location);

    // a built-in function has no declaration to show
    if !is_builtin {
        diagnostic = diagnostic.with_secondary_location(global.get_location());
    }

    validator.push_diagnostic(diagnostic);
}

/// The variable `name` that the POU sees by a plain name, if it is an instance of a function block
fn find_function_block_instance<'idx>(
    index: &'idx Index,
    pou_name: &str,
    name: &str,
) -> Option<&'idx VariableIndexEntry> {
    let variable = index.find_member(pou_name, name)?;
    let mut data_type = index.find_effective_type_by_name(variable.get_type_name())?;

    // a variable that is passed by reference has an auto-dereferencing pointer as type
    if let DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } =
        data_type.get_type_information()
    {
        data_type = index.find_effective_type_by_name(inner_type_name)?;
    }

    let variable_type = index.find_pou(data_type.get_name())?;
    if variable_type.is_function_block() {
        Some(variable)
    } else {
        None
    }
}

fn is_action_call_in_qualified_context<T: AnnotationMap>(
    context: &ValidationContext<T>,
    operator: &AstNode,
) -> bool {
    let Some(implementation) = context
        .annotations
        .get_call_name(operator)
        .and_then(|it| context.index.find_implementation_by_name(it))
    else {
        return false;
    };

    if !(implementation.get_implementation_type() == &crate::index::ImplementationType::Action) {
        return false;
    };

    context.qualifier.is_some_and(|qualifier| {
        let pou = context.index.find_pou(qualifier);
        // we are in a qualified context for this action call, i.e. in the parent pou or another associated action
        // => dont validate params
        pou.is_some_and(|it| it.get_container() == implementation.get_type_name())
    })
}

/// The values of the selector that a case label matches
#[derive(PartialEq)]
struct CaseLabelValues(RangeInclusive<i128>);

impl CaseLabelValues {
    /// Returns the values that a label matches, as values of the type of the selector. `evaluated` is the constant
    /// value of the label. Returns `None` if the values are unknown.
    fn of<T: AnnotationMap>(
        evaluated: &AstNode,
        selector_type: Option<&DataTypeInformation>,
        context: &ValidationContext<T>,
    ) -> Option<Self> {
        let bound = |node: &AstNode| {
            const_evaluator::get_case_label_value(node, selector_type, context.annotations, context.index)
        };
        match evaluated.get_stmt() {
            AstStatement::RangeStatement(range) => Some(Self(bound(&range.start)?..=bound(&range.end)?)),
            _ => bound(evaluated).map(|value| Self(value..=value)),
        }
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.0.start() <= other.0.end() && other.0.start() <= self.0.end()
    }
}

impl Display for CaseLabelValues {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let (start, end) = (self.0.start(), self.0.end());
        if start == end {
            write!(f, "{start}")
        } else {
            write!(f, "{start}..{end}")
        }
    }
}

// selector, case_blocks, else_block
fn validate_case_statement<T: AnnotationMap>(
    validator: &mut Validator,
    selector: &AstNode,
    case_blocks: &[ConditionalBlock],
    else_block: &[AstNode],
    context: &ValidationContext<T>,
) {
    visit_statement(validator, selector, context);

    let selector_type = context
        .annotations
        .get_type(selector, context.index)
        .map(|it| context.index.get_intrinsic_type_information(it.get_type_information()));
    let mut earlier_labels = Vec::new();
    for block in case_blocks {
        for label in case_labels(&block.condition) {
            validate_case_label(validator, label, selector_type, &mut earlier_labels, context);
        }

        visit_statement(validator, &block.condition, context);
        block.body.iter().for_each(|s| visit_statement(validator, s, context));
    }

    else_block.iter().for_each(|s| visit_statement(validator, s, context));
}

/// Returns the labels of a case condition. A multiplied statement is one label, its element is not repeated.
fn case_labels(condition: &AstNode) -> Vec<&AstNode> {
    match condition.get_stmt() {
        AstStatement::ExpressionList(expressions) => expressions.iter().flat_map(case_labels).collect(),
        AstStatement::ParenExpression(expression) => case_labels(expression),
        _ => vec![condition],
    }
}

/// Checks that a case label is a constant value or range, that it matches a value, and that it shares no value
/// with one of the `earlier_labels`
fn validate_case_label<T: AnnotationMap>(
    validator: &mut Validator,
    label: &AstNode,
    selector_type: Option<&DataTypeInformation>,
    earlier_labels: &mut Vec<CaseLabelValues>,
    context: &ValidationContext<T>,
) {
    // a value or a range
    let is_value_or_range = !matches!(
        label.get_stmt(),
        AstStatement::Assignment(_) | AstStatement::CallStatement(_) | AstStatement::MultipliedStatement(_)
    );
    if !is_value_or_range {
        validator.push_diagnostic(
            Diagnostic::new("Invalid case condition").with_error_code("E079").with_location(label),
        );
    }

    // constant
    let evaluated = match const_evaluator::evaluate(label, context.qualifier, context.index, None) {
        Ok(evaluated) => evaluated,
        Err(err) => {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "{}. Non constant variables are not supported in case conditions",
                    err.get_reason()
                ))
                .with_error_code("E080")
                .with_location(label),
            );
            return;
        }
    };
    let Some(evaluated) = evaluated.filter(is_constant_case_label) else {
        if is_value_or_range {
            validator.push_diagnostic(
                Diagnostic::new("Case condition has no constant value")
                    .with_error_code("E080")
                    .with_location(label),
            );
        }
        return;
    };
    let Some(values) = CaseLabelValues::of(&evaluated, selector_type, context) else {
        return;
    };

    // matches a value
    if values.is_empty() {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "Case condition {values} matches no value, its start is greater than its end"
            ))
            .with_error_code("E080")
            .with_location(label),
        );
        return;
    }

    // shares no value with an earlier label
    if let Some(earlier) = earlier_labels.iter().find(|earlier| earlier.overlaps(&values)) {
        let message = if values == *earlier {
            format!("Case condition {values} occurs more than once")
        } else {
            format!("Case condition {values} overlaps with case condition {earlier}")
        };
        validator.push_diagnostic(Diagnostic::new(message).with_error_code("E078").with_location(label));
    }
    earlier_labels.push(values);
}

/// An evaluated label is constant if the evaluation left a literal, or a range of two literals
fn is_constant_case_label(evaluated: &AstNode) -> bool {
    match evaluated.get_stmt() {
        AstStatement::RangeStatement(range) => range.start.is_literal() && range.end.is_literal(),
        _ => evaluated.is_literal(),
    }
}

/// Checks that the counter, start, end and step of a `FOR` loop are integers that fit in a `LINT`, the
/// type in which the desugared loop computes its next counter value.
fn validate_for_loop<T: AnnotationMap>(
    validator: &mut Validator,
    context: &ValidationContext<T>,
    statement: &ForLoopStatement,
) {
    for node in statement.get_conditionals() {
        // A generic POU's body is not compiled; its concrete implementations (`foo__INT`) are checked as POUs
        let Some(kind) = for_loop_value_type(node, context)
            .filter(|it| !it.is_void() && !it.get_type_information().is_generic(context.index))
        else {
            continue;
        };

        if !fits_in_lint(kind, context.index) {
            let slice = validator.get_type_name_or_slice(kind);
            let message = format!("Expected an integer value that fits in a LINT, got `{slice}`");
            validator.push_diagnostic(Diagnostic::new(message).with_location(node).with_error_code("E094"));
        }
    }

    // TODO: Check if the body doesn't modify the conditional values
    //       NOTE: This requires some analysis feature which we currently lack.
    //       While it might be possible to check if the left-hand side of an assignment is a
    //       conditional value, we currently can not guarantee these values will not be mutated
    //       by a VAR_INPUT {ref} function call.
}

/// Returns the type of a `FOR` value. The property lowerer turns a property into the operator of a getter
/// call that keeps the node id, and the dispatch lowerer can turn that operator into a method-table entry,
/// a pointer to the getter. Either way the value has the getter's return type. Any other function or
/// function pointer is a value of its own type.
fn for_loop_value_type<'i, T: AnnotationMap>(
    node: &AstNode,
    context: &'i ValidationContext<T>,
) -> Option<&'i DataType> {
    let callee = match context.annotations.get(node)? {
        StatementAnnotation::Function { qualified_name, .. } => Some(qualified_name.as_str()),
        _ => match context.annotations.get_type(node, context.index)?.get_type_information() {
            DataTypeInformation::Pointer { is_function: true, inner_type_name, .. } => {
                Some(inner_type_name.as_str())
            }
            _ => None,
        },
    };
    let getter = callee.filter(|it| context.index.find_pou(it).is_some_and(PouIndexEntry::is_property));

    match getter {
        Some(getter) => context.index.find_return_type(getter),
        None => context.annotations.get_type(node, context.index),
    }
}

/// Returns whether every value of the type fits in a `LINT`: a signed or unsigned integer or a bit string of
/// up to 32 bits, or `LINT` itself, but not `BOOL`.
fn fits_in_lint(kind: &DataType, index: &Index) -> bool {
    let intrinsic = index.get_intrinsic_type_by_name(kind.get_name());
    let information = intrinsic.get_type_information();

    let is_integer = matches!(
        intrinsic.get_nature(),
        TypeNature::Int | TypeNature::Signed | TypeNature::Unsigned | TypeNature::Bit
    ) && !information.is_bool();
    let fits =
        matches!(information, DataTypeInformation::Integer { size, signed, .. } if *size <= 32 || *signed);

    is_integer && fits
}

/// Checks whether a generic call argument's `actual_type` satisfies the `generic_nature` it is
/// bound to, returning the `E062` diagnostic (anchored at `location`) when it does not.
///
/// Shared with the aggregate-return lowerer, which must run this check before it rewrites a generic
/// call to its concrete instantiation (which erases the generic nature this relies on).
pub(crate) fn evaluate_generic_nature_violation(
    actual_type: &DataType,
    type_hint: &DataType,
    generic_nature: TypeNature,
    index: &Index,
    location: &AstNode,
) -> Option<Diagnostic> {
    // An INT argument for a REAL generic is allowed, otherwise the nature must match.
    if actual_type.has_nature(generic_nature, index) || (type_hint.is_real() && actual_type.is_numerical()) {
        return None;
    }

    Some(
        Diagnostic::new(format!(
            "Invalid type nature for generic argument. {} is no {generic_nature}",
            actual_type.get_name(),
        ))
        .with_error_code("E062")
        .with_location(location),
    )
}

/// Validates that the assigned type and type hint are compatible with the nature for this
/// statement
fn validate_type_nature<T: AnnotationMap>(
    validator: &mut Validator,
    statement: &AstNode,
    context: &ValidationContext<T>,
) {
    if let Some(type_hint) = context
        .annotations
        .get_type_hint(statement, context.index)
        .or_else(|| context.annotations.get_type(statement, context.index))
    {
        if let DataTypeInformation::Generic { generic_symbol, nature, .. } = type_hint.get_type_information()
        {
            // we might be validating an identifier of a formal parameter assignment (FOO(x := 0))
            // This includes both Identifier and ReferenceExpr nodes for named arguments
            if let AstStatement::Identifier(_) | AstStatement::ReferenceExpr(_) = statement.get_stmt() {
                return;
            }
            validator.push_diagnostic(
                Diagnostic::new(format!("Could not resolve generic type {generic_symbol} with {nature}"))
                    .with_error_code("E064")
                    .with_location(statement),
            );
        } else if let Some((actual_type, generic_nature)) = context
            .annotations
            .get_type(statement, context.index)
            .zip(context.annotations.get_generic_nature(statement))
        {
            // check if type_hint and actual_type is compatible
            // should be handled by assignment validation
            if let Some(diagnostic) = evaluate_generic_nature_violation(
                actual_type,
                type_hint,
                *generic_nature,
                context.index,
                statement,
            ) {
                validator.push_diagnostic(diagnostic);
            }
        }
    }
}

fn validate_assignment_type_sizes<T: AnnotationMap>(
    validator: &mut Validator,
    left: &DataType,
    right: &AstNode,
    context: &ValidationContext<T>,
) {
    fn get_expression_types_and_locations<'b, T: AnnotationMap>(
        expression: &AstNode,
        context: &'b ValidationContext<T>,
        lhs_is_signed_int: bool,
        is_builtin_call: bool,
    ) -> FxHashMap<&'b DataType, Vec<SourceLocation>> {
        // arithmetic on date and time operands is carried out by a function, its result is the value
        let carried_out_by_function = |left: &AstNode, operator: &Operator, right: &AstNode| {
            let left_type = context.annotations.get_type_or_void(left, context.index);
            let right_type = context.annotations.get_type_or_void(right, context.index);
            operator.is_arithmetic_operator()
                && matches!(
                    get_date_time_arithmetic(context.index, left_type, operator, right_type),
                    Some(DateTimeArithmetic::Call { .. })
                )
        };

        let mut map: FxHashMap<&DataType, Vec<SourceLocation>> = FxHashMap::default();
        match expression.get_stmt_peeled() {
            AstStatement::BinaryExpression(BinaryExpression { operator, left, right, .. })
                if !operator.is_comparison_operator() && !carried_out_by_function(left, operator, right) =>
            {
                get_expression_types_and_locations(left, context, lhs_is_signed_int, false)
                    .into_iter()
                    .for_each(|(k, v)| map.entry(k).or_default().extend(v));
                // the RHS type in a MOD expression has no impact on the resulting value type
                if matches!(operator, Operator::Modulo) {
                    return map
                };
                get_expression_types_and_locations(right, context, lhs_is_signed_int, false)
                    .into_iter()
                    .for_each(|(k, v)| map.entry(k).or_default().extend(v));
            }
            AstStatement::UnaryExpression(UnaryExpression { operator, value })
                if !operator.is_comparison_operator() =>
            {
                get_expression_types_and_locations(value, context, lhs_is_signed_int, false)
                    .into_iter()
                    .for_each(|(k, v)| map.entry(k).or_default().extend(v));
            }
            // `get_literal_actual_signed_type_name` will always return `LREAL` for FP literals, so they will be handled by the fall-through case according to their annotated type
            AstStatement::Literal(lit) if !matches!(lit, &AstLiteral::Real(_)) => {
                if !lit.is_numerical() {
                    return map
                }
                if let Some(dt) = get_literal_actual_signed_type_name(lit, lhs_is_signed_int)
                    .map(|name| context.index.get_type(name).unwrap_or(context.index.get_void_type()))
                {
                    map.entry(dt).or_default().push(expression.get_location());
                }
            }
            // a builtin operator call, such as `ADD(a, b)`, is evaluated as its operation `a + b`
            AstStatement::CallStatement(_) if operation_of(expression, context).is_some() => {
                let operation = operation_of(expression, context).expect("checked by the guard");
                return get_expression_types_and_locations(operation, context, lhs_is_signed_int, false);
            }
            AstStatement::CallStatement(CallStatement { operator, parameters })
                // special handling for builtin selector functions MUX and SEL
                if matches!(operator.get_flat_reference_name().unwrap_or_default(), "MUX" | "SEL") =>
            {
                let Some(args) = parameters else {
                    return map
                };
                if let AstStatement::ExpressionList(list) = args.get_stmt_peeled() {
                    // skip the selector argument since it will never be assigned to the target type
                    list.iter().skip(1).flat_map(|arg| {
                        get_expression_types_and_locations(arg, context, lhs_is_signed_int, true)
                    })
                    .for_each(|(k, v)| map.entry(k).or_default().extend(v));
                };
            }
            _ => {
                if !(context.annotations.get_generic_nature(expression).is_none() || is_builtin_call) {
                    return map
                };
                if let Some(dt) = context.annotations.get_type(expression, context.index) {
                    map.entry(dt).or_default().push(expression.get_location());
                }
            }
        };
        map
    }

    let lhs = left.get_type_information();
    let Ok(lhs_size) = lhs.get_size(context.index) else {
        return;
    };
    let results_in_truncation = |rhs: &DataType| {
        let rhs = rhs.get_type_information();
        let Ok(rhs_size) = rhs.get_size(context.index) else {
            return false;
        };
        lhs_size < rhs_size
            || (lhs_size == rhs_size
                && ((lhs.is_signed_int() && rhs.is_unsigned_int()) || (lhs.is_int() && rhs.is_float())))
    };

    get_expression_types_and_locations(right, context, lhs.is_signed_int(), false)
        .into_iter()
        .filter(|(dt, _)| !dt.is_aggregate_type() && results_in_truncation(dt))
        .for_each(|(dt, location)| {
            location.into_iter().for_each(|loc| {
                validator.push_diagnostic(
                    Diagnostic::new(format!(
                        "Implicit downcast from '{}' to '{}'.",
                        validator.get_type_name_or_slice(dt),
                        validator.get_type_name_or_slice(left)
                    ))
                    .with_error_code("E067")
                    .with_location(loc),
                );
            })
        });
}

/// Validates if a POU call has the correct number of arguments. Specifically, for functions,
/// the argument count must be equal to the required count unless the interface is variadic,
/// in which case the argument count may be greater than or equal to the required count. For stateful
/// POUs, the argument count can be less than or equal to the required count since VAR_INPUT and
/// VAR_OUTPUT arguments are optional.
fn validate_argument_count<T: AnnotationMap>(
    context: &ValidationContext<T>,
    validator: &mut Validator,
    pou: &PouIndexEntry,
    arguments: &[&AstNode],
    operator_location: &SourceLocation,
) {
    let parameters = context.index.get_available_parameters(pou.get_name());
    let has_variadic_parameter = context.index.has_variadic_parameter(pou.get_name());

    let argument_count_is_incorrect = match pou {
        PouIndexEntry::Function { .. } => {
            // parameters with default values are optional, so the argument count can be less than
            // the parameter count. This only works if the parameters with default values are at the end.
            // Only input variables are optional (so only they should be treated as such)
            let optional_parameters = parameters
                .iter()
                .rev()
                .filter(|p| p.is_input())
                .take_while(|p| p.initial_value.is_some())
                .count();
            let min_required_parameters = parameters.len() - optional_parameters;
            arguments.len() < min_required_parameters
                || (!has_variadic_parameter && arguments.len() > parameters.len())
        }

        PouIndexEntry::Program { .. } | PouIndexEntry::FunctionBlock { .. } => {
            arguments.len() > parameters.len() && !has_variadic_parameter
        }

        _ => false,
    };

    if argument_count_is_incorrect {
        validator.push_diagnostic(Diagnostic::invalid_argument_count(
            parameters.len(),
            arguments.len(),
            operator_location,
        ));
    }
}

/// Validates an expression to ensure that the given literal or constant is not 0
pub fn validate_zero_diviser(
    validator: &mut Validator,
    annotations: &dyn AnnotationMap,
    index: &Index,
    statement: &AstNode,
    location: &SourceLocation,
) {
    if is_literal_or_const_expr_value_zero(statement, annotations, index) {
        validator.push_diagnostic(
            Diagnostic::new("Division by Zero").with_error_code("E123").with_location(location),
        );
    }
}

pub(crate) mod helper {
    use std::ops::Range;

    use plc_ast::ast::{AstNode, AstStatement, DirectAccessType};
    use plc_ast::literals::{AstLiteral, Time};

    use crate::index::VariableIndexEntry;
    use crate::resolver::{AnnotationMap, StatementAnnotation};
    use crate::validation::ValidationContext;
    use crate::{index::Index, typesystem::DataTypeInformation};

    /// Returns true if the current index is in the range for the given type
    pub fn is_in_range(
        access: &DirectAccessType,
        access_index: u64,
        data_type: &DataTypeInformation,
        index: &Index,
    ) -> bool {
        (access.get_bit_width() * access_index) < data_type.get_size_in_bits(index).unwrap_or_default() as u64
    }

    /// Returns the range from 0 for the given data type
    pub fn get_range(
        access: &DirectAccessType,
        data_type: &DataTypeInformation,
        index: &Index,
    ) -> Range<u64> {
        0..((data_type.get_size_in_bits(index).unwrap_or_default() as u64 / access.get_bit_width()) - 1)
    }

    /// Returns true if the direct access can be used for the given type
    pub fn is_compatible(access: &DirectAccessType, data_type: &DataTypeInformation, index: &Index) -> bool {
        data_type.get_semantic_size(index) as u64 > access.get_bit_width()
    }

    pub fn get_literal_int_or_const_expr_value<T>(
        right: &AstNode,
        context: &ValidationContext<T>,
    ) -> Option<i128>
    where
        T: AnnotationMap,
    {
        if let Some(value) = right.get_literal_integer_value() {
            return Some(value);
        }

        // Prefer the resolved constant, a bare name may also match a same-named enum variant. A
        // member of a constant struct is annotated constant, but its entry holds the field default.
        let resolved_constant = match context.annotations.get(right) {
            Some(StatementAnnotation::Variable { qualified_name, constant: true, .. }) => {
                context.index.find_fully_qualified_variable(qualified_name).filter(|it| it.is_constant())
            }
            _ => None,
        };
        let element = resolved_constant.or_else(|| {
            let path = right.get_flat_reference_name().unwrap_or_default();
            context.index.find_variable(context.qualifier, &[path])
        })?;

        context
            .index
            .get_const_expressions()
            .maybe_get_constant_statement(&element.initial_value)
            .and_then(AstNode::get_literal_integer_value)
    }

    pub fn get_enum_variant_values<'idx>(
        index: &'idx Index,
        variable: &VariableIndexEntry,
    ) -> Vec<(&'idx VariableIndexEntry, i128)> {
        let mut variant_const_values = Vec::new();
        for variant in index.get_enum_variants_by_variable(variable) {
            if let Some(ref const_id) = variant.initial_value {
                if let Ok(init) = index.get_const_expressions().get_constant_int_statement_value(const_id) {
                    variant_const_values.push((variant, init));
                }
            }
        }

        variant_const_values
    }

    pub fn is_literal_or_const_expr_value_zero(
        right: &AstNode,
        annotations: &dyn AnnotationMap,
        index: &Index,
    ) -> bool {
        let right = right.get_node_peeled();
        if is_zero_literal(right) {
            return true;
        }

        if let Some(statement_annotation) = annotations.get(right) {
            if let Some(path) = statement_annotation.qualified_name() {
                if let Some(element) = index.find_fully_qualified_variable(path) {
                    if statement_annotation.is_const() {
                        if let Some(constant_statement) =
                            index.get_const_expressions().maybe_get_constant_statement(&element.initial_value)
                        {
                            return is_zero_literal(constant_statement);
                        }
                    }
                }
            }
        }

        false
    }

    /// Returns true if the node is a number or a duration literal of value zero
    fn is_zero_literal(node: &AstNode) -> bool {
        node.is_zero()
            || matches!(node.get_stmt(), AstStatement::Literal(AstLiteral::Time(Time { nanos: 0, .. })))
    }
}
