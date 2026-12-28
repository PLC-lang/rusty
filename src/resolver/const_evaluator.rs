use std::collections::VecDeque;

use plc_ast::{
    ast::{
        AstFactory, AstId, AstNode, AstStatement, BinaryExpression, DirectAccess, DirectAccessType,
        MultipliedStatement, Operator, ReferenceAccess, ReferenceExpr, UnaryExpression,
    },
    literals::{Array, AstLiteral, StringValue},
};
use plc_source::source_location::SourceLocation;
use serde::{Deserialize, Serialize};

use crate::{
    index::{
        const_expressions::{ConstExpression, ConstId, InitData, UnresolvableKind},
        Index, PouIndexEntry, VariableIndexEntry,
    },
    resolver::{
        get_binary_operation_type, get_direct_access_type, get_int_type_name_for, get_literal_operand_type,
        AnnotationMap,
    },
    typesystem::{
        get_negated_type, integer_bits_hold, temporal_value_from_nanos, DataType, DataTypeInformation,
        StringEncoding, BOOL_TYPE, CHAR_TYPE, VOID_TYPE, WCHAR_TYPE,
    },
};

/// a wrapper for an unresolvable const-expression with the reason
/// why it could not be resolved
#[derive(PartialEq, Debug, Serialize, Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct UnresolvableConstant {
    pub id: ConstId,
    pub kind: Option<UnresolvableKind>,
    //location
    //source-file
}

impl UnresolvableConstant {
    pub fn new(id: ConstId, reason: &str) -> Self {
        UnresolvableConstant { id, kind: Some(UnresolvableKind::Misc(reason.into())) }
    }

    pub fn with_kind(self, kind: UnresolvableKind) -> Self {
        UnresolvableConstant { id: self.id, kind: Some(kind) }
    }

    pub fn incomplete_initialzation(id: &ConstId) -> Self {
        UnresolvableConstant::new(*id, "Incomplete initialization - cannot evaluate const expressions")
    }

    pub fn no_initial_value(id: &ConstId) -> Self {
        UnresolvableConstant::new(*id, "No initial value")
    }

    pub fn get_reason(&self) -> Option<&str> {
        self.kind.as_ref().map(|it| it.get_reason())
    }
}

/// The types of an arithmetic or bitwise operation on two integers
struct IntegerOperation<'i> {
    operation_type: &'i DataTypeInformation,
    has_unsigned_operands: bool,
    has_signed_operand: bool,
}

impl IntegerOperation<'_> {
    /// Two unsigned operands have no negative result, the generated code computes such a value in the type of the
    /// operation
    fn cuts(&self, value: i128) -> bool {
        self.has_unsigned_operands && value < 0
    }

    /// Returns why `value` is no constant value of this operation, or `None` for a constant value
    fn find_reason_against(&self, value: i128) -> Option<&'static str> {
        let is_signed = self.operation_type.is_signed_int() && self.has_signed_operand;
        let maximum = if is_signed { i64::MAX as i128 } else { u64::MAX as i128 };
        if self.cuts(value) {
            Some("A negative result of unsigned operands is no constant value")
        } else if !(i64::MIN as i128..=maximum).contains(&value) {
            Some("A result out of the 64-bit range of its type is no constant value")
        } else {
            None
        }
    }
}

/// Evaluates the explicit default initializer declared for an array type used by an implicit
/// `DefaultValue` constant.
///
/// The return value follows the normal const-evaluation contract:
/// - `Ok(Some(_))` means the type default resolved successfully,
/// - `Ok(None)` means the type default still depends on unresolved constants and should be retried,
/// - `Err(_)` means no explicit type default exists or that default is invalid.
fn evaluate_explicit_array_default(
    index: &Index,
    target_type: &str,
) -> Result<Option<AstNode>, UnresolvableKind> {
    let Some(initializer) = index.get_initial_value_for_type(target_type) else {
        return Err(UnresolvableKind::Misc(
            "no explicit initializer and no default value could be resolved".to_string(),
        ));
    };

    evaluate_with_target_hint(initializer, None, index, Some(target_type), None)
}

/// Returns the resolved constants index and a Vec of qualified names of constants that could not be resolved.
/// After constants have been evaluated, enum defaults are finalized.
/// TODO: revisit enum-defaults-fixup as part of `evaluate_constants` after @ghaith's changes to the initializer/constructor handling.
pub fn evaluate_constants(mut index: Index) -> (Index, Vec<UnresolvableConstant>) {
    let mut unresolvable: Vec<UnresolvableConstant> = Vec::new();
    let constants = index.get_const_expressions();

    //todo should these be references?
    let mut remaining_constants: VecDeque<ConstId> = constants.into_iter().map(|(id, _)| id).collect();

    //count how many consecutive resolve-attempts failed
    let mut failed_tries = 0;
    //if we need more tries than entries we cannot solve the issue
    //TODO is can be more efficient
    // - we can know when retries are smart
    // - with recursion, we can remove all of a recursion ring
    while failed_tries < remaining_constants.len() {
        if let Some(candidate) = remaining_constants.pop_front() {
            if let (Some(const_expr), target_type) = (
                index.get_const_expressions().find_const_expression(&candidate),
                index.get_const_expressions().find_expression_target_type(&candidate),
            ) {
                let candidates_type = target_type
                    .and_then(|type_name| index.find_effective_type_by_name(type_name))
                    .map(DataType::get_type_information);

                if candidates_type.map(|it| it.is_struct() && const_expr.is_default()).unwrap_or(false) {
                    // We skip structs with default-initializers since they cannot be used inside
                    // expressions of other consts. We leave generating the default value to later
                    // stages and resolve it so we don't get a validation problem.
                    let expr_clone = const_expr.get_statement().clone();
                    do_resolve_candidate(&mut index, candidate, expr_clone);
                    continue;
                }

                if candidates_type.map(|it| it.is_array() && const_expr.is_default()).unwrap_or(false) {
                    // Arrays without explicit initializer are only valid as constants when their
                    // declared type has an explicit default that can itself be evaluated.
                    let initial_value_literal = target_type
                        .map(|ty| evaluate_explicit_array_default(&index, ty))
                        .unwrap_or_else(|| {
                            Err(UnresolvableKind::Misc(
                                "no explicit initializer and no default value could be resolved".to_string(),
                            ))
                        });

                    match initial_value_literal {
                        Ok(Some(_)) => {
                            let expr_clone = const_expr.get_statement().clone();
                            do_resolve_candidate(&mut index, candidate, expr_clone);
                            failed_tries = 0;
                        }
                        Ok(None) => {
                            failed_tries += 1;
                            remaining_constants.push_back(candidate);
                        }
                        Err(kind) => {
                            unresolvable.push(
                                UnresolvableConstant::new(candidate, kind.get_reason())
                                    .with_kind(kind.clone()),
                            );
                            index
                                .get_mut_const_expressions()
                                .mark_unresolvable(&candidate, kind)
                                .expect("unknown id for const-expression");
                        }
                    }
                    continue;
                }

                let initial_value_literal = evaluate_with_target_hint(
                    const_expr.get_statement(),
                    const_expr.get_qualifier(),
                    &index,
                    target_type,
                    const_expr.get_lhs(),
                );

                // a value outside the range of its type is evaluated again without the type, it is cut below
                let (initial_value_literal, overflow) = match initial_value_literal {
                    Err(UnresolvableKind::Overflow(reason, location)) => {
                        let value = evaluate_with_target_hint(
                            const_expr.get_statement(),
                            const_expr.get_qualifier(),
                            &index,
                            None,
                            const_expr.get_lhs(),
                        );
                        match value {
                            Ok(value) => (Ok(value), Some((reason, location))),
                            Err(kind) => (Err(kind), None),
                        }
                    }
                    result => (result, None),
                };

                match initial_value_literal {
                    // we were able to evaluate a valid statement
                    Ok(Some(literal)) => {
                        let overflow = overflow
                            .or_else(|| find_cut(&literal, const_expr.get_statement(), target_type, &index));
                        let literal = convert_to_type(literal, target_type, &index);
                        do_resolve_candidate(&mut index, candidate, literal);
                        if let Some((reason, location)) = overflow {
                            index.get_mut_const_expressions().add_overflow(candidate, reason, location);
                        }
                        failed_tries = 0;
                    }

                    // we could not evaluate a valid statement - maybe later?
                    Ok(None) => {
                        failed_tries += 1;
                        remaining_constants.push_back(candidate) //try again later
                    }

                    // there was an error during evaluation
                    Err(kind) => {
                        unresolvable.push(
                            UnresolvableConstant::new(candidate, kind.get_reason()).with_kind(kind.clone()),
                        );
                        index
                            .get_mut_const_expressions()
                            .mark_unresolvable(&candidate, kind)
                            .expect("unknown id for const-expression"); //panic if we dont know the id
                    }
                }
            } else {
                //no initial value in a const ... well
                unresolvable.push(UnresolvableConstant::no_initial_value(&candidate));
            }
        }
    }

    // Fix up enum defaults after constants are resolved
    index.finalize_enum_defaults();

    //import all constants that were note resolved in the loop above
    unresolvable.extend(remaining_constants.iter().map(UnresolvableConstant::incomplete_initialzation));

    (index, unresolvable)
}

fn do_resolve_candidate(index: &mut Index, candidate: ConstId, new_statement: AstNode) {
    index
        .get_mut_const_expressions()
        .mark_resolved(&candidate, new_statement)
        .expect("unknown id for const-expression");
}

/// returns true, if the given expression needs to be evaluated.
/// literals must not be further evaluated and can be known at
/// compile time
fn needs_evaluation(expr: &AstNode) -> bool {
    match expr.get_stmt() {
        AstStatement::Literal(kind) => match &kind {
            &AstLiteral::Array(Array { elements: Some(elements), .. }) => match &elements.get_stmt() {
                AstStatement::ExpressionList(expressions) => expressions.iter().any(needs_evaluation),
                _ => needs_evaluation(elements.as_ref()),
            },

            // We want to check if literals will overflow, hence they'll need to be evaluated
            AstLiteral::Integer(_) | AstLiteral::Real(_) => true,

            _ => false,
        },
        AstStatement::Assignment(data) => needs_evaluation(data.right.as_ref()),
        AstStatement::ExpressionList(expressions) => expressions.iter().any(needs_evaluation),
        AstStatement::RangeStatement(data) => needs_evaluation(&data.start) || needs_evaluation(&data.end),
        _ => true,
    }
}

/// generates an ast-statement that initializes the given type with the registered default values
fn get_default_initializer(
    id: AstId,
    target_type: &str,
    index: &Index,
    location: &SourceLocation,
) -> Result<Option<AstNode>, UnresolvableKind> {
    if let Some(init) = index.get_initial_value_for_type(target_type) {
        evaluate(init, None, index, None) //TODO do we ave a scope here?
    } else {
        let dt = index.get_type_information_or_void(target_type);
        let init = match dt {
            DataTypeInformation::Pointer { .. } => {
                Some(AstFactory::create_literal(AstLiteral::Null, location.clone(), id))
            }
            DataTypeInformation::Integer { .. } => {
                Some(AstFactory::create_literal(AstLiteral::new_integer(0), location.clone(), id))
            }
            DataTypeInformation::Enum { name, variants, .. } => variants
                .first()
                .and_then(|default_enum| index.find_enum_variant(name, default_enum.get_name()))
                .and_then(|enum_element| enum_element.initial_value)
                .and_then(|initial_val| {
                    index.get_const_expressions().get_resolved_constant_statement(&initial_val)
                })
                .cloned(),
            DataTypeInformation::Float { .. } => Some(AstFactory::create_literal(
                AstLiteral::new_real("0.0".to_string()),
                location.clone(),
                id,
            )),
            DataTypeInformation::String { encoding, .. } => Some(AstFactory::create_literal(
                AstLiteral::new_string("".to_string(), encoding == &StringEncoding::Utf16),
                location.clone(),
                id,
            )),
            DataTypeInformation::SubRange { .. } if index.is_recursive_subrange(dt) => None,
            DataTypeInformation::SubRange { referenced_type, .. }
            | DataTypeInformation::Alias { referenced_type, .. } => {
                return get_default_initializer(id, referenced_type, index, location)
            }
            _ => None,
        };
        Ok(init)
    }
}

/// Returns the type that stores the values of the given type: the base type of a subrange or of an enum
fn find_value_type<'i>(type_name: &str, index: &'i Index) -> Option<&'i DataTypeInformation> {
    let effective_type = index.find_effective_type_info(type_name)?;
    Some(index.get_intrinsic_type_by_name(effective_type.get_name()).get_type_information())
}

/// Converts the given literal to a value of the type that it is assigned to: an integer is cut to the size of an
/// integer type and becomes a real for a float type, a string takes the encoding of a string type
fn convert_to_type(statement: AstNode, target_type_name: Option<&str>, index: &Index) -> AstNode {
    let Some(dti) = target_type_name.and_then(|it| find_value_type(it, index)) else {
        return statement;
    };

    if let AstStatement::Literal(literal) = statement.get_stmt() {
        let (id, location) = (statement.get_id(), statement.get_location());
        match literal {
            AstLiteral::Integer(value) if dti.is_float() => {
                return AstNode::new_real(value.to_string(), id, location)
            }

            AstLiteral::Integer(value) if dti.is_int() => {
                return AstNode::new_literal(
                    AstLiteral::new_integer(dti.kept_integer_value(*value)),
                    id,
                    location,
                )
            }

            AstLiteral::String(StringValue { value, is_wide: true }) if dti.is_string_utf8() => {
                return AstNode::new_string(value, false, id, location)
            }

            AstLiteral::String(StringValue { value, is_wide: false }) if dti.is_string_utf16() => {
                return AstNode::new_string(value, true, id, location)
            }

            _ => (),
        }
    };

    statement
}

/// Returns the reason if the type `target_type_name` does not hold the value of the given literal
fn find_overflow(literal: &AstNode, target_type_name: Option<&str>, index: &Index) -> Option<String> {
    let dti = target_type_name.and_then(|it| find_value_type(it, index))?;
    does_overflow(literal, Some(dti)).then(|| format!("This will overflow for type {}", dti.get_name()))
}

/// Returns the note for the resolved value `literal` of `initializer` if the cut to the type `target_type_name`
/// changes it. A complement is a pattern of bits and no such value, and a number for a `BOOL` has its own check
/// in the validation.
fn find_cut(
    literal: &AstNode,
    initializer: &AstNode,
    target_type_name: Option<&str>,
    index: &Index,
) -> Option<(String, SourceLocation)> {
    let is_bool =
        target_type_name.and_then(|it| find_value_type(it, index)).is_some_and(DataTypeInformation::is_bool);
    if is_bool || is_complement(initializer) {
        return None;
    }

    let reason = find_overflow(literal, target_type_name, index)?;
    Some((reason, initializer.get_location()))
}

fn is_complement(statement: &AstNode) -> bool {
    match statement.get_stmt() {
        AstStatement::ParenExpression(inner) => is_complement(inner),
        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Not, .. }) => true,
        _ => false,
    }
}

/// Checks if a literal integer or float overflows based on its value, and if so returns true.
fn does_overflow(literal: &AstNode, dti: Option<&DataTypeInformation>) -> bool {
    let Some(dti) = dti else { return false };
    let AstStatement::Literal(kind) = literal.get_stmt() else { return false };

    match (&dti, kind) {
        (DataTypeInformation::Integer { signed, size, semantic_size, .. }, AstLiteral::Integer(value)) => {
            !integer_bits_hold(*signed, semantic_size.unwrap_or(*size), *value)
        }

        // Only interested in integers. Floats can be infinite or nan which is _technically_ not
        // an overflow.
        _ => false,
    }
}

/// The value of a binary integer operator, or `None` when it is no such operator, when the value is out of the
/// 128 bits of the evaluator, or for a division by zero
pub(crate) fn integer_operation(operator: &Operator, left: i128, right: i128) -> Option<i128> {
    match operator {
        Operator::Plus => left.checked_add(right),
        Operator::Minus => left.checked_sub(right),
        Operator::Multiplication => left.checked_mul(right),
        Operator::Division => left.checked_div(right),
        Operator::Modulo => left.checked_rem(right),
        Operator::And => Some(left & right),
        Operator::Or => Some(left | right),
        Operator::Xor => Some(left ^ right),
        _ => None,
    }
}

/// Returns the reason and the location if the outermost operation of the initializer `expression` has no constant
/// value: a negative result of two unsigned operands, or a result out of the 64-bit range of the type of the
/// operation. The negation of a signed operand is such an operation too.
pub fn find_operation_without_constant_value(
    expression: &AstNode,
    scope: Option<&str>,
    index: &Index,
) -> Option<(&'static str, SourceLocation)> {
    let mut operation = expression;
    while let AstStatement::ParenExpression(inner) = operation.get_stmt() {
        operation = inner;
    }

    let value_of = |operand: &AstNode| {
        let literal = evaluate_operand(operand, scope, index, None).ok().flatten()?;
        literal.get_literal_integer_value()
    };
    let reason = match operation.get_stmt() {
        AstStatement::BinaryExpression(BinaryExpression { left, right, operator }) => {
            let value = integer_operation(operator, value_of(left)?, value_of(right)?)?;
            find_integer_operation(operation, scope, index)?.find_reason_against(value)?
        }
        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Minus, value: operand })
            if is_signed_operand(operand, scope, index) =>
        {
            let value = unary_integer_operation(&Operator::Minus, value_of(operand)?)?;
            find_integer_negation(operation, scope, index)?.find_reason_against(value)?
        }
        _ => return None,
    };

    Some((reason, operation.get_location()))
}

/// Returns the types of `operation` if it is an arithmetic or bitwise operation on two integers
fn find_integer_operation<'i>(
    operation: &AstNode,
    scope: Option<&str>,
    index: &'i Index,
) -> Option<IntegerOperation<'i>> {
    let AstStatement::BinaryExpression(BinaryExpression { left, right, operator }) = operation.get_stmt()
    else {
        return None;
    };
    let has_integer_result = matches!(
        operator,
        Operator::Plus
            | Operator::Minus
            | Operator::Multiplication
            | Operator::Division
            | Operator::Modulo
            | Operator::And
            | Operator::Or
            | Operator::Xor
    );
    if !has_integer_result {
        return None;
    }

    // the operands, an untyped literal can take the type of the other operand
    let left_type = find_integer_type(left, scope, index)?;
    let right_type = find_integer_type(right, scope, index)?;
    let information_of =
        |data_type: &DataType| index.get_intrinsic_type_by_name(data_type.get_name()).get_type_information();
    let left_operand = information_of(get_literal_operand_type(index, left, left_type, right_type));
    let right_operand = information_of(get_literal_operand_type(index, right, right_type, left_type));
    if !(is_plain_integer(left_operand) && is_plain_integer(right_operand)) {
        return None;
    }

    Some(IntegerOperation {
        operation_type: information_of(get_binary_operation_type(
            index,
            (left, left_type),
            (right, right_type),
        )),
        has_unsigned_operands: left_operand.is_unsigned_int() && right_operand.is_unsigned_int(),
        has_signed_operand: is_signed_operand(left, scope, index) || is_signed_operand(right, scope, index),
    })
}

/// Returns the types of `negation`, the negation of a signed integer
fn find_integer_negation<'i>(
    negation: &AstNode,
    scope: Option<&str>,
    index: &'i Index,
) -> Option<IntegerOperation<'i>> {
    let negation_type = find_integer_type(negation, scope, index)?;
    let operation_type = index.get_intrinsic_type_by_name(negation_type.get_name()).get_type_information();

    is_plain_integer(operation_type).then_some(IntegerOperation {
        operation_type,
        has_unsigned_operands: false,
        has_signed_operand: true,
    })
}

/// An integer literal without a type is a value of a signed or of an unsigned type, so it is no signed operand,
/// and neither is an operation on such literals. The negation of a typed operand has a signed type, also for an
/// unsigned operand.
fn is_signed_operand(operand: &AstNode, scope: Option<&str>, index: &Index) -> bool {
    match operand.get_stmt() {
        AstStatement::Literal(AstLiteral::Integer(_)) => false,
        AstStatement::ParenExpression(inner) => is_signed_operand(inner, scope, index),
        AstStatement::UnaryExpression(UnaryExpression { operator, value: inner })
            if *operator != Operator::Minus || is_untyped_literal(inner) =>
        {
            is_signed_operand(inner, scope, index)
        }
        AstStatement::BinaryExpression(BinaryExpression { left, right, .. }) => {
            is_signed_operand(left, scope, index) || is_signed_operand(right, scope, index)
        }
        _ => find_integer_type(operand, scope, index).is_some_and(|it| {
            index.get_intrinsic_type_by_name(it.get_name()).get_type_information().is_signed_int()
        }),
    }
}

/// An integer literal without a type, or an operation on such literals
fn is_untyped_literal(operand: &AstNode) -> bool {
    match operand.get_stmt() {
        AstStatement::Literal(AstLiteral::Integer(_)) => true,
        AstStatement::ParenExpression(inner)
        | AstStatement::UnaryExpression(UnaryExpression { value: inner, .. }) => is_untyped_literal(inner),
        AstStatement::BinaryExpression(BinaryExpression { left, right, .. }) => {
            is_untyped_literal(left) && is_untyped_literal(right)
        }
        _ => false,
    }
}

/// integers without BOOL, the time and date types and the characters
fn is_plain_integer(information: &DataTypeInformation) -> bool {
    information.is_int()
        && !information.is_bool()
        && !information.is_date_or_time_type()
        && !information.is_character()
}

/// The value of `NOT value` for an operand of the given type. An unsigned type inverts its own bits only, so the
/// result is a value of that type: 255 for `NOT BYTE#0`. A signed or unknown type inverts all bits: -1 for `NOT 0`.
fn integer_complement(value: i128, operand_type: Option<&DataTypeInformation>) -> i128 {
    match operand_type {
        Some(DataTypeInformation::Integer { signed: false, size, semantic_size, .. }) => {
            let bits = semantic_size.unwrap_or(*size);
            !value & ((1_i128 << bits) - 1)
        }
        _ => !value,
    }
}

/// Returns the type in which the generated code computes the integer `expression`, by the rules of the
/// annotator, which runs after the evaluation. An expression that is not made of integer literals, constants,
/// direct accesses and their operators gives `None`.
fn find_integer_type<'i>(
    expression: &AstNode,
    scope: Option<&str>,
    index: &'i Index,
) -> Option<&'i DataType> {
    match expression.get_stmt() {
        // operands
        AstStatement::Literal(AstLiteral::Integer(value)) => {
            index.find_effective_type_by_name(get_int_type_name_for(*value))
        }
        AstStatement::Literal(AstLiteral::Bool(_)) => index.find_effective_type_by_name(BOOL_TYPE),
        AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Cast(_),
            base: Some(type_name),
        }) => index.find_effective_type_by_name(type_name.get_flat_reference_name()?),
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Member(reference), base }) => {
            let type_name = match reference.get_stmt() {
                AstStatement::DirectAccess(DirectAccess { access, .. }) => get_direct_access_type(access),
                _ => {
                    let name = reference.get_flat_reference_name()?;
                    find_member_variable(base.as_deref(), name, scope, index)?.get_type_name()
                }
            };
            index.find_effective_type_by_name(type_name)
        }
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Global(reference), .. }) => {
            let variable = index.find_global_variable(reference.get_flat_reference_name()?)?;
            index.find_effective_type_by_name(variable.get_type_name())
        }

        // operators
        AstStatement::ParenExpression(inner) => find_integer_type(inner, scope, index),
        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Minus, value }) => {
            find_integer_type(value, scope, index).map(|operand| get_negated_type(operand, index))
        }
        AstStatement::UnaryExpression(UnaryExpression {
            operator: Operator::Not | Operator::Plus,
            value,
        }) => find_integer_type(value, scope, index),
        AstStatement::BinaryExpression(BinaryExpression { operator, .. })
            if operator.is_comparison_operator() =>
        {
            index.find_effective_type_by_name(BOOL_TYPE)
        }
        AstStatement::BinaryExpression(BinaryExpression { left, right, .. }) => {
            let left_type = find_integer_type(left, scope, index)?;
            let right_type = find_integer_type(right, scope, index)?;
            Some(get_binary_operation_type(index, (left, left_type), (right, right_type)))
        }

        _ => None,
    }
}

/// The value of a unary integer operator, or `None` when it is no such operator or when the value is out of the
/// 128 bits of the evaluator
pub(crate) fn unary_integer_operation(operator: &Operator, value: i128) -> Option<i128> {
    match operator {
        Operator::Minus => value.checked_neg(),
        Operator::Not => Some(!value),
        Operator::Plus => Some(value),
        _ => None,
    }
}

pub fn evaluate(
    initial: &AstNode,
    scope: Option<&str>,
    index: &Index,
    lhs: Option<&str>,
) -> Result<Option<AstNode>, UnresolvableKind> {
    evaluate_with_target_hint(initial, scope, index, None, lhs)
}

/// evaluates the given Syntax-Tree `initial` to a `LiteralValue` if possible
/// ## Arguments
/// - `initial` the constant expression to resolve
/// - `scope` an optional qualifier to be used when resolving references
/// - `index` the global symbol-table
/// ## Returns
/// - returns an Err if resolving caused an internal error (e.g. number parsing)
/// - returns None if the initializer cannot be resolved  (e.g. missing value)
fn evaluate_with_target_hint(
    initial: &AstNode,
    scope: Option<&str>,
    index: &Index,
    target_type: Option<&str>,
    lhs: Option<&str>,
) -> Result<Option<AstNode>, UnresolvableKind> {
    if !needs_evaluation(initial) {
        return Ok(Some(initial.clone())); // TODO hmm ...
    }
    let (id, location) = (initial.get_id(), initial.get_location());
    let literal = match initial.get_stmt() {
        AstStatement::Literal(kind) => match kind {
            AstLiteral::Array(Array { elements: Some(elements) }) => {
                let tt = target_type
                    .and_then(|it| index.find_effective_type_info(it))
                    .and_then(|it| it.get_inner_array_type_name())
                    .or(target_type);

                let inner_elements = AstNode::get_as_list(elements)
                    .iter()
                    .map(|e| {
                        evaluate_with_target_hint(e, scope, index, tt, lhs)
                            .map(|folded| folded.map(|it| restore_element_parens(e, it)))
                    })
                    .collect::<Result<Vec<Option<AstNode>>, UnresolvableKind>>()?
                    .into_iter()
                    .collect::<Option<Vec<AstNode>>>();

                inner_elements.map(|ie| {
                    AstFactory::create_literal(
                        AstLiteral::new_array(Some(Box::new(AstFactory::create_expression_list(
                            ie,
                            location.clone(),
                            id,
                        )))),
                        location.clone(),
                        id,
                    )
                })
            }

            AstLiteral::Integer(_) | AstLiteral::Real(_) => {
                if let Some(reason) = find_overflow(initial, target_type, index) {
                    return Err(UnresolvableKind::Overflow(reason, initial.get_location()));
                }

                return Ok(Some(initial.clone()));
            }

            _ => return Ok(Some(initial.clone())),
        },

        AstStatement::DefaultValue(_) => {
            return get_default_initializer(
                initial.get_id(),
                target_type.unwrap_or(VOID_TYPE),
                index,
                &location,
            )
        }
        AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Cast(target),
            base: Some(type_name),
        }) => {
            let dti = type_name
                .get_flat_reference_name()
                .and_then(|type_name| index.find_effective_type_info(type_name));
            match dti {
                Some(DataTypeInformation::Enum { name: enum_name, .. }) => {
                    if let AstStatement::Identifier(ref_name) = target.get_stmt() {
                        return index
                            .find_enum_variant(enum_name, ref_name)
                            .ok_or_else(|| {
                                UnresolvableKind::Misc(format!(
                                    "Cannot resolve constant enum {enum_name}#{ref_name}."
                                ))
                            })
                            .and_then(|v| {
                                resolve_const_reference(v, ref_name, index, target_type, scope, lhs)
                            });
                    } else {
                        return Err(UnresolvableKind::Misc("Cannot resolve unknown constant.".to_string()));
                    }
                }
                Some(dti) => {
                    evaluate_with_target_hint(target, scope, index, Some(dti.get_name()), lhs)?;
                    Some(get_cast_statement_literal(target, dti.get_name(), scope, index, lhs)?)
                }
                None => return Err(UnresolvableKind::Misc("Cannot resolve unknown Type-Cast.".to_string())),
            }
        }
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Member(reference), base }) => {
            if let (AstStatement::DirectAccess(direct_access), Some(base)) = (reference.get_stmt(), base) {
                evaluate_direct_access(direct_access, base, scope, index, lhs)?
                    .map(|literal| AstNode::new_literal(literal, id, location))
            } else if let Some(name) = reference.get_flat_reference_name() {
                find_member_variable(base.as_deref(), name, scope, index)
                    .map(|variable| resolve_const_reference(variable, name, index, target_type, scope, lhs))
                    .transpose()?
                    .flatten()
            } else {
                None
            }
        }
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Global(reference), .. }) => {
            if let Some(name) = reference.get_flat_reference_name() {
                index
                    .find_global_variable(name)
                    .map(|variable| resolve_const_reference(variable, name, index, target_type, None, lhs))
                    .transpose()?
                    .flatten()
            } else {
                None
            }
        }
        AstStatement::BinaryExpression(operation) => {
            match evaluate_binary_expression(initial, operation, scope, index, lhs)? {
                Some(result) => {
                    let result = cut_negative_unsigned_result(initial, result, scope, index);
                    // We have to re-evaluate to detect overflows
                    evaluate_with_target_hint(&result, scope, index, target_type, lhs)?
                }
                None => None, //not all operators can be resolved
            }
        }

        // NOT x
        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Not, value }) => {
            let eval = evaluate_operand(value, scope, index, lhs)?;

            match eval.as_ref() {
                Some(AstNode { stmt: AstStatement::Literal(AstLiteral::Bool(v)), id, location, .. }) => {
                    Some(AstFactory::create_literal(AstLiteral::Bool(!v), location.clone(), *id))
                }
                Some(AstNode {
                    stmt: AstStatement::Literal(AstLiteral::Integer(v)), id, location, ..
                }) => {
                    evaluate_with_target_hint(eval.as_ref().unwrap(), scope, index, target_type, lhs)?;
                    let operand_type = find_integer_type(value, scope, index)
                        .map(|it| index.get_intrinsic_type_by_name(it.get_name()).get_type_information());
                    let value = integer_complement(*v, operand_type);
                    Some(AstFactory::create_literal(AstLiteral::Integer(value), location.clone(), *id))
                }
                None => {
                    None //not yet resolvable
                }
                _ => return Err(UnresolvableKind::Misc(format!("Cannot resolve constant Not {value:?}"))),
            }
        }
        // - x
        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Minus, value }) => {
            match evaluate_operand(value, scope, index, lhs)? {
                Some(AstNode {
                    stmt: AstStatement::Literal(AstLiteral::Integer(v)), id, location, ..
                }) => {
                    let value = unary_integer_operation(&Operator::Minus, v).ok_or_else(|| {
                        UnresolvableKind::Overflow(
                            "This will overflow in a constant expression".into(),
                            location.clone(),
                        )
                    })?;
                    Some(AstNode::new(AstStatement::Literal(AstLiteral::Integer(value)), id, location))
                }
                Some(AstNode { stmt: AstStatement::Literal(AstLiteral::Real(v)), id, location, .. }) => {
                    let lit = AstNode::new(
                        AstStatement::Literal(AstLiteral::new_real(format!(
                            "{:}",
                            -(v.parse::<f64>())
                                .map_err(|err| UnresolvableKind::Misc(format!("{err:}: {v:}")))?
                        ))),
                        id,
                        location,
                    );
                    evaluate_with_target_hint(&lit, scope, index, target_type, lhs)?
                }
                None => {
                    None //not yet resolvable
                }
                _ => return Err(UnresolvableKind::Misc(format!("Cannot resolve constant Minus {value:?}"))),
            }
        }
        AstStatement::UnaryExpression(UnaryExpression { operator: Operator::Plus, value }) => {
            evaluate_operand(value, scope, index, lhs)?
        }
        AstStatement::ExpressionList(expressions) => {
            let inner_elements = expressions
                .iter()
                .map(|e| evaluate(e, scope, index, lhs))
                .collect::<Result<Vec<Option<AstNode>>, UnresolvableKind>>()?
                .into_iter()
                .collect::<Option<Vec<AstNode>>>();

            //return a new array, or return none if one was not resolvable
            inner_elements.map(|ie| AstNode::new(AstStatement::ExpressionList(ie), id, location))
        }
        AstStatement::MultipliedStatement(MultipliedStatement { element, multiplier }) => {
            let inner_elements = AstNode::get_as_list(element.as_ref())
                .iter()
                .map(|e| evaluate(e, scope, index, lhs))
                .collect::<Result<Vec<Option<AstNode>>, UnresolvableKind>>()?
                .into_iter()
                .collect::<Option<Vec<AstNode>>>();

            //return a new array, or return none if one was not resolvable
            inner_elements.map(|ie| {
                if let [ie] = ie.as_slice() {
                    AstFactory::create_multiplied_statement(*multiplier, ie.clone(), location.clone(), id)
                } else {
                    AstFactory::create_multiplied_statement(
                        *multiplier,
                        AstFactory::create_expression_list(ie, location.clone(), id),
                        location.clone(),
                        id,
                    )
                }
            })
        }
        AstStatement::Assignment(data) => {
            //Right needs evaluation
            match evaluate(&data.right, scope, index, lhs) {
                Ok(Some(value)) => Ok(Some(AstFactory::create_assignment(*data.left.clone(), value, id))),
                Ok(None) => Ok(Some(initial.clone())),
                Err(UnresolvableKind::Address(mut init)) => {
                    init.initializer.replace(initial.clone());
                    Err(UnresolvableKind::Address(init))
                }
                Err(why) => Err(why),
            }?
        }
        AstStatement::RangeStatement(data) => {
            let start = evaluate(&data.start, scope, index, lhs)?.unwrap_or_else(|| *data.start.to_owned());
            let end = evaluate(&data.end, scope, index, lhs)?.unwrap_or_else(|| *data.end.to_owned());

            Some(AstFactory::create_range_statement(start, end, id))
        }
        AstStatement::ParenExpression(expr) => {
            match evaluate_with_target_hint(expr, scope, index, target_type, lhs) {
                Ok(init) => Ok(init),
                Err(UnresolvableKind::Address(mut init)) => {
                    init.lhs = lhs.map(str::to_string);
                    init.initializer.replace(initial.clone());
                    Err(UnresolvableKind::Address(init))
                }
                Err(why) => Err(why),
            }?
        }
        AstStatement::CallStatement(plc_ast::ast::CallStatement { operator, .. }) => {
            if let Some(pou) = operator.as_ref().get_flat_reference_name().and_then(|it| index.find_pou(it)) {
                if !(pou.is_constant() && index.get_builtin_function(pou.get_name()).is_some()) {
                    return Err(UnresolvableKind::Misc(format!(
                        "Call-statement '{}' in initializer is not constant.",
                        pou.get_name()
                    )));
                }
            } else {
                // POU not found
                return Err(UnresolvableKind::Misc(format!("Cannot resolve constant: {:#?}", initial)));
            };

            return Err(UnresolvableKind::Address(InitData::new(Some(initial), target_type, scope, lhs)));
        }
        _ => return Err(UnresolvableKind::Misc(format!("Cannot resolve constant: {initial:#?}"))),
    };
    Ok(literal)
}

/// Evaluates a bit access on a constant integer, e.g. `%W1` on `16#DEADBEEF` to `16#DEAD`. A single bit
/// evaluates to a `BOOL`. Returns `Ok(None)` while the base or the access index is not resolved yet.
fn evaluate_direct_access(
    direct_access: &DirectAccess,
    base: &AstNode,
    scope: Option<&str>,
    index: &Index,
    lhs: Option<&str>,
) -> Result<Option<AstLiteral>, UnresolvableKind> {
    let DirectAccess { access, index: access_index } = direct_access;
    if matches!(access, DirectAccessType::Template) {
        return Err(UnresolvableKind::Misc(format!("Cannot resolve constant: {direct_access:?}")));
    }

    // Both operands must be known integers, an address is only known at runtime
    let evaluate_integer = |operand: &AstNode| match evaluate(operand, scope, index, lhs) {
        Err(UnresolvableKind::Address(_)) => {
            Err(UnresolvableKind::Misc(format!("Cannot evaluate {access:?}-Wise access on an address")))
        }
        result => result,
    };
    let Some((value, position)) = evaluate_integer(base)?.zip(evaluate_integer(access_index)?) else {
        return Ok(None);
    };
    let Some(value) = value.get_literal_integer_value() else {
        return Err(UnresolvableKind::Misc(format!("Cannot evaluate {access:?}-Wise access on {value:?}")));
    };
    let Some(position) = position.get_literal_integer_value() else {
        return Err(UnresolvableKind::Misc(format!(
            "Cannot evaluate {access:?}-Wise access at {position:?}"
        )));
    };

    // The access must be smaller than its base and lie inside it
    let base_type = find_integer_type(base, scope, index).map(DataType::get_type_information);
    let Some(base_type) = base_type.filter(|it| it.is_int()) else {
        return Err(UnresolvableKind::Misc(format!("{access:?}-Wise access requires an integer as base")));
    };
    let width = access.get_bit_width() as u32;
    if base_type.get_semantic_size(index) <= width {
        return Err(UnresolvableKind::Misc(format!(
            "{access:?}-Wise access requires a Numerical type larger than {width} bits"
        )));
    }
    let size = base_type.get_size_in_bits(index).unwrap_or_default();
    let shift = u32::try_from(position)
        .ok()
        .and_then(|position| position.checked_mul(width))
        .filter(|shift| *shift < size)
        .ok_or_else(|| {
            let last = (size / width).saturating_sub(1);
            UnresolvableKind::Misc(format!("{access:?}-Wise access {position} must be in range 0..{last}"))
        })?;

    // Move the accessed bits to the lowest position and drop all bits above them
    let accessed = (value >> shift) & ((1_i128 << width) - 1);
    let literal = match access {
        DirectAccessType::Bit => AstLiteral::new_bool(accessed != 0),
        _ => AstLiteral::new_integer(accessed),
    };
    Ok(Some(literal))
}

/// Returns the value that a `CASE` selector of the type `selector_type` is compared with for `literal`, the
/// constant value of a label or of a bound of a range: the part of the value that the type of the selector holds.
/// A date or time literal counts in the unit of its type, a character literal as its code for a `CHAR` or `WCHAR`
/// selector. Returns `None` if the literal is no such value.
pub fn get_case_label_value<T: AnnotationMap>(
    literal: &AstNode,
    selector_type: Option<&DataTypeInformation>,
    annotations: &T,
    index: &Index,
) -> Option<i128> {
    let in_selector_type = |value: i128| selector_type.map_or(value, |it| it.kept_integer_value(value));

    let AstStatement::Literal(literal_value) = literal.get_stmt() else { return None };
    let nanos = match literal_value {
        AstLiteral::Integer(value) => return Some(in_selector_type(*value)),
        AstLiteral::Bool(value) => return Some(i128::from(*value)),
        // a character counts as the generated code stores it
        AstLiteral::String(StringValue { value, .. }) => {
            return match selector_type?.get_name() {
                CHAR_TYPE => value.bytes().next().map(i128::from),
                WCHAR_TYPE => value.encode_utf16().next().map(i128::from),
                _ => None,
            }
        }
        AstLiteral::Date(date) => date.value(),
        AstLiteral::DateAndTime(date_time) => date_time.value(),
        AstLiteral::TimeOfDay(time_of_day) => time_of_day.value(),
        AstLiteral::Time(time) => time.value(),
        _ => return None,
    };

    // a date or time literal counts in the unit of its type
    let literal_type =
        annotations.get_type_hint(literal, index).or_else(|| annotations.get_type(literal, index))?;
    let value = temporal_value_from_nanos(literal_type.get_name(), nanos.ok()?);

    Some(in_selector_type(value.into()))
}

/// Evaluates an operand of an operation. An operand keeps its mathematical value, only the last operation of an
/// expression is cut.
fn evaluate_operand(
    operand: &AstNode,
    scope: Option<&str>,
    index: &Index,
    lhs: Option<&str>,
) -> Result<Option<AstNode>, UnresolvableKind> {
    match operand.get_stmt() {
        AstStatement::ParenExpression(inner) => evaluate_operand(inner, scope, index, lhs),
        AstStatement::BinaryExpression(operation) => {
            evaluate_binary_expression(operand, operation, scope, index, lhs)
        }
        _ => evaluate(operand, scope, index, lhs),
    }
}

/// Evaluates an operation to its mathematical value
fn evaluate_binary_expression(
    initial: &AstNode,
    BinaryExpression { left, right, operator }: &BinaryExpression,
    scope: Option<&str>,
    index: &Index,
    lhs: Option<&str>,
) -> Result<Option<AstNode>, UnresolvableKind> {
    let eval_left = evaluate_operand(left, scope, index, lhs)?;

    // Short-circuit on a known boolean LHS, this applies equally to AND/AND_THEN
    // and OR/OR_ELSE. Side-stepping the RHS in const-eval prevents spurious
    // errors like a div-by-zero on the unreachable side of `FALSE AND_THEN ...`.
    if let Some(left_node) = eval_left.as_ref() {
        if let AstStatement::Literal(AstLiteral::Bool(b)) = left_node.get_stmt() {
            match (operator, *b) {
                (Operator::And | Operator::AndThen, false) | (Operator::Or | Operator::OrElse, true) => {
                    return Ok(Some(left_node.clone()));
                }
                _ => {}
            }
        }
    }

    let eval_right = evaluate_operand(right, scope, index, lhs)?;

    if let Some((left, right)) = eval_left.zip(eval_right).as_ref() {
        let evaluated = match operator {
            Operator::Plus => arithmetic_expression!(operator, left, +, right, "+", initial)?,
            Operator::Minus => arithmetic_expression!(operator, left, -, right, "-", initial)?,
            Operator::Multiplication => arithmetic_expression!(operator, left, *, right, "*", initial)?,
            Operator::Division if !(right.is_real() || left.is_real()) && right.is_zero() => {
                return Err(UnresolvableKind::Misc("Attempt to divide by zero".to_string()))
            }
            Operator::Division => arithmetic_expression!(operator, left, /, right, "/", initial)?,
            Operator::Modulo if right.is_zero() => {
                return Err(UnresolvableKind::Misc(
                    "Attempt to calculate the remainder with a divisor of zero".to_string(),
                ))
            }
            Operator::Modulo => arithmetic_expression!(operator, left, %, right, "MOD", initial)?,
            Operator::Equal => compare_expression!(left, ==, right, "=")?,
            Operator::NotEqual => compare_expression!(left, !=, right, "<>")?,
            Operator::Greater => compare_expression!(left, >, right, ">")?,
            Operator::GreaterOrEqual => compare_expression!(left, >=, right, ">=")?,
            Operator::Less => compare_expression!(left, <, right, "<")?,
            Operator::LessOrEqual => compare_expression!(left, <=, right, "<=")?,
            Operator::And => bitwise_expression!(left, &, right, "AND")?,
            Operator::AndThen => bitwise_expression!(left, &, right, "AND_THEN")?,
            Operator::Or => bitwise_expression!(left, |, right, "OR")?,
            Operator::OrElse => bitwise_expression!(left, |, right, "OR_ELSE")?,
            Operator::Xor => bitwise_expression!(left, ^, right, "XOR")?,
            _ => {
                return Err(UnresolvableKind::Misc(format!(
                    "Cannot resolve operator {operator:?} in constant evaluation"
                )))
            }
        };

        Ok(Some(AstNode::new(evaluated, initial.get_id(), initial.get_location())))
    } else {
        Ok(None) //not all operators can be resolved
    }
}

/// The generated code computes a negative result of two unsigned operands in the type of the operation, so such
/// a result is cut to that type
fn cut_negative_unsigned_result(
    operation: &AstNode,
    result: AstNode,
    scope: Option<&str>,
    index: &Index,
) -> AstNode {
    let cut_value = result.get_literal_integer_value().filter(|value| *value < 0).and_then(|value| {
        let types = find_integer_operation(operation, scope, index).filter(|it| it.cuts(value))?;
        Some(types.operation_type.kept_integer_value(value))
    });

    match cut_value {
        Some(value) => {
            AstNode::new_literal(AstLiteral::new_integer(value), result.get_id(), result.get_location())
        }
        None => result,
    }
}

/// Folding drops parentheses, but inside an array literal they mark an element as a struct
/// initializer, e.g. `[(a := 1, b := 2)]` against `[a, b]`. Restores the wrapper on every
/// element that was declared with one.
fn restore_element_parens(raw: &AstNode, folded: AstNode) -> AstNode {
    if raw.is_paren() && !folded.is_paren() {
        return AstFactory::create_paren_expression(folded, raw.get_location(), raw.get_id());
    }

    folded
}

/// Finds the variable `name`, accessed through the optional `base`. The base is `THIS^`, an instance (`instance.x`,
/// or `__parent.x`, which is how `SUPER^.x` is lowered) or a POU or type name (`fb.x`). An instance hides a POU or
/// type of the same name. Only constants are resolved through an instance.
fn find_member_variable<'idx>(
    base: Option<&AstNode>,
    name: &str,
    scope: Option<&str>,
    index: &'idx Index,
) -> Option<&'idx VariableIndexEntry> {
    // Without a base, the scope holds the variable
    let Some(base) = base else {
        return index.find_variable(scope, &[name]);
    };

    // `THIS^` is the instance of the POU that owns the scope, also in a method or an action
    if base.is_this_deref() {
        let owner = index.find_pou(scope?).map_or(scope?, PouIndexEntry::get_container);
        return index.find_member(owner, name);
    }

    // An instance
    if let Some(instance_type) = find_instance_type(base, scope, index) {
        return index.find_member(instance_type.get_name(), name).filter(|it| it.is_constant());
    }

    // A POU or type name qualifies the variable
    let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Member(qualifier), base: None }) =
        base.get_stmt()
    else {
        return None;
    };
    let qualifier = qualifier
        .get_flat_reference_name()
        .filter(|it| index.find_pou(it).is_some() || index.find_type(it).is_some())?;
    index.find_member(qualifier, name)
}

/// Returns the type of the instance that `expression` names: a variable (`x`, or `.x` for a global variable), a
/// member, an element of an array or the target of a pointer (`x^` or `x[i]`). An enum variant is no instance: `Error.Timeout`
/// names the type `Error`, also when another enum has a variant `Error`.
fn find_instance_type<'idx>(
    expression: &AstNode,
    scope: Option<&str>,
    index: &'idx Index,
) -> Option<&'idx DataTypeInformation> {
    let AstStatement::ReferenceExpr(ReferenceExpr { access, base }) = expression.get_stmt() else {
        return None;
    };
    let is_enum_variant = |variable: &VariableIndexEntry| {
        let container = variable.get_qualified_name().rsplit_once('.').map(|(container, _)| container);
        container.and_then(|it| index.find_type(it)).is_some_and(DataType::is_enum)
    };

    let type_name = match (access, base.as_deref()) {
        (ReferenceAccess::Global(name), _) => {
            let variable = index.find_global_variable(name.get_flat_reference_name()?)?;
            (!is_enum_variant(variable)).then_some(variable.get_type_name())?
        }
        (ReferenceAccess::Member(name), None) => {
            let variable = index.find_variable(scope, &[name.get_flat_reference_name()?])?;
            (!is_enum_variant(variable)).then_some(variable.get_type_name())?
        }
        (ReferenceAccess::Member(name), Some(base)) => {
            let container = find_instance_type(base, scope, index)?;
            index.find_member(container.get_name(), name.get_flat_reference_name()?)?.get_type_name()
        }
        (ReferenceAccess::Index(_), Some(base)) => {
            find_instance_type(base, scope, index)?.get_indexed_type_name()?
        }
        (ReferenceAccess::Deref, Some(base)) => {
            find_instance_type(base, scope, index)?.get_inner_pointer_type_name()?
        }
        _ => return None,
    };

    // a variable that is dereferenced automatically, such as a `VAR_IN_OUT`, is the instance that it points to
    match index.find_effective_type_info(type_name)? {
        DataTypeInformation::Pointer { inner_type_name, auto_deref: Some(_), .. } => {
            index.find_effective_type_info(inner_type_name)
        }
        information => Some(information),
    }
}

/// attempts to resolve the inital value of this reference's target
/// may return Ok(None) if the variable's initial value can not be
/// resolved yet
fn resolve_const_reference(
    variable: &VariableIndexEntry,
    name: &str,
    index: &Index,
    target_type: Option<&str>,
    scope: Option<&str>,
    lhs: Option<&str>,
) -> Result<Option<AstNode>, UnresolvableKind> {
    if !variable.is_constant() {
        if !target_type
            .is_some_and(|it| index.find_effective_type_by_name(it).is_some_and(|it| it.is_pointer()))
        {
            return Err(UnresolvableKind::Misc(format!("`{name}` is no const reference")));
        } else {
            return Err(UnresolvableKind::Address(InitData::new(None, target_type, scope, lhs)));
        }
    }

    if let Some(ConstExpression::Resolved(statement)) =
        variable.initial_value.as_ref().and_then(|it| index.get_const_expressions().find_const_expression(it))
    {
        Ok(Some(statement.clone()))
    } else {
        Ok(None) //not resolved yet
    }
}

/// Transforms the given `cast_statement` into a literal. For example `WORD#FFFF` will be a
/// [`AstLiteral::Integer`] with value `65_535` whereas `INT#FFFF` will not evaluate because it overflows
/// (see also [`does_overflow`] and [`evaluate_with_target_hint`]).
fn get_cast_statement_literal(
    cast_statement: &AstNode,
    type_name: &str,
    scope: Option<&str>,
    index: &Index,
    lhs: Option<&str>,
) -> Result<AstNode, UnresolvableKind> {
    let dti = index.find_effective_type_info(type_name);
    match dti {
        Some(dti @ &DataTypeInformation::Integer { .. }) => {
            let evaluated = evaluate_with_target_hint(cast_statement, scope, index, Some(type_name), lhs)?;
            // BOOL#TRUE stays a BOOL literal
            if let (true, Some(AstStatement::Literal(AstLiteral::Bool(value)))) =
                (dti.is_bool(), evaluated.as_ref().map(|it| it.get_stmt()))
            {
                return Ok(AstNode::new(
                    AstStatement::Literal(AstLiteral::Bool(*value)),
                    cast_statement.get_id(),
                    cast_statement.get_location(),
                ));
            }
            let evaluated_initial = evaluated
                .as_ref()
                .map(|v| {
                    if let AstStatement::Literal(AstLiteral::Integer(value)) = v.get_stmt() {
                        Ok(*value)
                    } else {
                        Err(UnresolvableKind::Misc(format!("Expected integer value, found {v:?}")))
                    }
                })
                .transpose()?;

            if let Some(value) = evaluated_initial {
                return Ok(AstNode::new(
                    AstStatement::Literal(AstLiteral::new_integer(value)),
                    cast_statement.get_id(),
                    cast_statement.get_location(),
                ));
            }

            Err(UnresolvableKind::Misc(format!("Cannot resolve constant: {type_name}#{cast_statement:?}")))
        }

        Some(DataTypeInformation::Float { .. }) => {
            let evaluated = evaluate(cast_statement, scope, index, lhs)?;
            let value = match evaluated.as_ref().map(|it| it.get_stmt()) {
                Some(AstStatement::Literal(AstLiteral::Integer(value))) => Some(*value as f64),
                Some(AstStatement::Literal(AstLiteral::Real(value))) => value.parse::<f64>().ok(),
                _ => {
                    return Err(UnresolvableKind::Misc(format!(
                        "Expected floating point type, got: {evaluated:?}"
                    )))
                }
            };

            let Some(value) = value else {
                return Err(UnresolvableKind::Misc(format!(
                    "cannot resolve constant: {type_name}#{cast_statement:?}"
                )));
            };

            Ok(AstNode::new(
                AstStatement::Literal(AstLiteral::new_real(value.to_string())),
                cast_statement.get_id(),
                cast_statement.get_location(),
            ))
        }

        _ => Err(UnresolvableKind::Misc(format!("Cannot resolve constant: {type_name}#{cast_statement:?}"))),
    }
}

macro_rules! cannot_eval_error {
    ($left:expr, $op_text:expr, $right:expr) => {
        Err(UnresolvableKind::Misc(format!("Cannot evaluate {:?} {:} {:?}", $left, $op_text, $right)))
    };
}
use cannot_eval_error;

macro_rules! arithmetic_expression {
    ($operator:expr, $left:expr, $op:tt, $right:expr, $op_text:expr, $operation:expr) => {
        match ($left.get_stmt(), $right.get_stmt()) {
            (   AstStatement::Literal(AstLiteral::Integer(lvalue)),
                AstStatement::Literal(AstLiteral::Integer(rvalue))) => {
                    integer_operation($operator, *lvalue, *rvalue)
                        .map(|value| AstStatement::Literal(AstLiteral::new_integer(value)))
                        .ok_or_else(|| UnresolvableKind::Overflow(
                            "This will overflow in a constant expression".into(),
                            $operation.get_location(),
                        ))
            },

            (   AstStatement::Literal(AstLiteral::Integer(lvalue)),
                AstStatement::Literal(AstLiteral::Real(rvalue))) => {
                    let rvalue = rvalue.parse::<f64>()
                        .map_err(|err| UnresolvableKind::Misc(err.to_string()))?;
                    Ok(AstStatement::Literal(
                        AstLiteral::new_real((*lvalue as f64 $op rvalue).to_string())))
            },

            (   AstStatement::Literal(AstLiteral::Real(lvalue)),
                AstStatement::Literal(AstLiteral::Integer(rvalue))) => {
                    let lvalue = lvalue.parse::<f64>()
                        .map_err(|err| UnresolvableKind::Misc(err.to_string()))?;
                    Ok(AstStatement::Literal(AstLiteral::new_real((lvalue $op *rvalue as f64).to_string())))
            },

            (   AstStatement::Literal(AstLiteral::Real(lvalue)),
                AstStatement::Literal(AstLiteral::Real(rvalue))) => {
                    let lvalue = lvalue.parse::<f64>()
                        .map_err(|err| UnresolvableKind::Misc(err.to_string()))?;
                    let rvalue = rvalue.parse::<f64>()
                        .map_err(|err| UnresolvableKind::Misc(err.to_string()))?;
                    Ok(AstStatement::Literal(
                        AstLiteral::new_real((lvalue $op rvalue).to_string()),
                    ))
            },
            _ => cannot_eval_error!($left, $op_text, $right),
        }
    }
}
use arithmetic_expression;

macro_rules! bitwise_expression {
    ($left:expr, $op:tt, $right:expr, $op_text:expr) => {
        match ($left.get_stmt(), $right.get_stmt()) {
            (   AstStatement::Literal(AstLiteral::Integer(lvalue)),
                AstStatement::Literal(AstLiteral::Integer(rvalue))) => {
                Ok(AstStatement::Literal(AstLiteral::new_integer(lvalue $op rvalue)))
            },

            (   AstStatement::Literal(AstLiteral::Bool(lvalue)),
                AstStatement::Literal(AstLiteral::Bool(rvalue))) => {
                Ok(AstStatement::Literal(AstLiteral::new_bool(lvalue $op rvalue)))
            },
            _ => cannot_eval_error!($left, $op_text, $right),
        }
    }
}
use bitwise_expression;

macro_rules! compare_expression {
    ($left:expr, $op:tt, $right:expr, $op_text:expr) => {
        match ($left.get_stmt(), $right.get_stmt()) {
            (   AstStatement::Literal(AstLiteral::Integer(lvalue)),
                AstStatement::Literal(AstLiteral::Integer(rvalue))) => {
                Ok(AstStatement::Literal(
                    AstLiteral::new_bool(lvalue $op rvalue)))
            },
            (   AstStatement::Literal(AstLiteral::Real(..)),
                AstStatement::Literal(AstLiteral::Real(..))) => {
                    Err(UnresolvableKind::Misc("Cannot compare Reals without epsilon".into()))
            },
            (   AstStatement::Literal(AstLiteral::Bool(lvalue)),
                AstStatement::Literal(AstLiteral::Bool(rvalue))) => {
                    Ok(AstStatement::Literal(AstLiteral::new_bool(lvalue $op rvalue)))
            },
            _ => cannot_eval_error!($left, $op_text, $right),
        }
    }
}
use compare_expression;
