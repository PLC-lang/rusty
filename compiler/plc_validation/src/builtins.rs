//! The validation of calls to builtin functions.

use plc_ast::{
    ast::{flatten_expression_list, AstNode, AstStatement, Operator, TypeNature},
    literals::AstLiteral,
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::source_location::SourceLocation;

use plc_index::{
    builtins::{
        extract_actual_parameter, order_arguments, order_call_arguments, Builtin, ARITHMETIC_NATURES,
        BITWISE_NATURES, MODULO_NATURES,
    },
    index::Index,
    typesystem::{self, get_bigger_type, DataType},
};
use plc_resolver::{AnnotationMap, AutoDerefType, StatementAnnotation};

use super::{
    statement::{
        validate_date_time_arithmetic, validate_type_compatibility,
        validate_type_compatibility_with_data_types, validate_zero_diviser,
    },
    Validator, Validators,
};

/// Validates the arguments of a call to the given builtin.
pub(super) fn validate_builtin_call(
    builtin: Builtin,
    validator: &mut Validator,
    operator: &AstNode,
    parameters: Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
) {
    match builtin {
        Builtin::Mux | Builtin::Move | Builtin::SizeOf => {}
        Builtin::Adr | Builtin::Ref => {
            validate_argument_count(validator, operator, &parameters, 1);
            validate_constant_parameters(validator, &parameters, annotations);
        }
        Builtin::IsValidRef => {
            validate_argument_count(validator, operator, &parameters, 1);
            validate_reference_parameter(validator, &parameters, annotations);
        }
        Builtin::Sel => validate_argument_count(validator, operator, &parameters, 3),
        Builtin::LowerBound | Builtin::UpperBound => {
            validate_variable_length_array_bound_function(validator, operator, parameters, annotations, index)
        }
        Builtin::Add => {
            validate_arithmetic_arguments(validator, &parameters, annotations, index, Operator::Plus, None);
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Plus);
        }
        Builtin::Mul => {
            validate_arithmetic_arguments(
                validator,
                &parameters,
                annotations,
                index,
                Operator::Multiplication,
                None,
            );
            validate_builtin_symbol_parameter_count(
                validator,
                operator,
                parameters,
                Operator::Multiplication,
            );
        }
        Builtin::Sub => {
            validate_arithmetic_arguments(
                validator,
                &parameters,
                annotations,
                index,
                Operator::Minus,
                Some(&["IN1", "IN2"]),
            );
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Minus);
        }
        Builtin::Div => {
            validate_arithmetic_arguments(
                validator,
                &parameters,
                annotations,
                index,
                Operator::Division,
                Some(&["IN1", "IN2"]),
            );
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Division);
            validate_divisor(validator, parameters, annotations, index, Some(&["IN1", "IN2"]));
        }
        Builtin::Abs => validate_abs(validator, operator, parameters, annotations, index),
        Builtin::Mod => {
            validate_argument_natures(validator, &parameters, annotations, index, MODULO_NATURES);
            validate_duration_modulo(validator, parameters, annotations, index);
            validate_types(validator, &parameters, annotations, index);
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Modulo);
            validate_divisor(validator, parameters, annotations, index, Some(&["IN1", "IN2"]));
        }
        Builtin::And => {
            validate_argument_natures(validator, &parameters, annotations, index, BITWISE_NATURES);
            validate_types(validator, &parameters, annotations, index);
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::And);
        }
        Builtin::Or => {
            validate_argument_natures(validator, &parameters, annotations, index, BITWISE_NATURES);
            validate_types(validator, &parameters, annotations, index);
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Or);
        }
        Builtin::Xor => {
            validate_argument_natures(validator, &parameters, annotations, index, BITWISE_NATURES);
            validate_types(validator, &parameters, annotations, index);
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Xor);
        }
        Builtin::Not => {
            validate_argument_count(validator, operator, &parameters, 1);
            validate_argument_natures(validator, &parameters, annotations, index, BITWISE_NATURES);
        }
        Builtin::Greater => {
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Greater)
        }
        Builtin::GreaterOrEqual => {
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::GreaterOrEqual)
        }
        Builtin::Equal => {
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Equal)
        }
        Builtin::LessOrEqual => {
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::LessOrEqual)
        }
        Builtin::Less => {
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::Less)
        }
        Builtin::NotEqual => {
            validate_builtin_symbol_parameter_count(validator, operator, parameters, Operator::NotEqual)
        }
        Builtin::Shl | Builtin::Shr => {
            validate_argument_count(validator, operator, &parameters, 2);
            validate_types_are_compatible_with_int(validator, &parameters, annotations, index);
        }
    }
}

fn validate_abs(
    validator: &mut Validator,
    operator: &AstNode,
    parameters: Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
) {
    validate_argument_count(validator, operator, &parameters, 1);

    // ABS of an unsigned value returns the value unchanged, such a call is
    // almost always a mistake (e.g. an argument expression that underflowed)
    let Some(param) = parameters.map(flatten_expression_list).and_then(|it| it.first().copied()) else {
        return;
    };
    let param = extract_actual_parameter(param);

    // arguments whose actual type does not satisfy ANY_NUM already report E062,
    // stay silent for those
    if !annotations.get_type(param, index).is_some_and(|it| it.has_nature(TypeNature::Num, index)) {
        return;
    }

    // the argument's type hint carries the concrete type derived for T
    let Some(data_type) =
        annotations.get_type_hint(param, index).or_else(|| annotations.get_type(param, index))
    else {
        return;
    };

    if index.get_intrinsic_type(data_type).get_type_information().is_unsigned_int() {
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "ABS on a value of unsigned type '{}' has no effect",
                data_type.get_name()
            ))
            .with_error_code("E150")
            .with_location(operator),
        );
    }
}

fn validate_types(
    validator: &mut Validator,
    parameters: &Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
) {
    let Some(params) = parameters else { return };

    let types: Vec<_> =
        flatten_expression_list(params).into_iter().map(|it| extract_actual_parameter(it).clone()).collect();
    let mut types = types.iter().peekable();

    while let Some(left) = types.next() {
        if let Some(right) = types.peek() {
            validate_type_compatibility(validator, annotations, index, left, right);
        }
    }
}

/// Reports every argument of MOD, AND, OR, XOR, or NOT whose type has none of the natures the operator accepts
fn validate_argument_natures(
    validator: &mut Validator,
    parameters: &Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
    natures: &[TypeNature],
) {
    let Some(params) = parameters else { return };

    for argument in flatten_expression_list(params).into_iter().map(extract_actual_parameter) {
        let data_type = annotations.get_type_or_void(argument, index);
        let is_accepted = !data_type.is_void() && natures.iter().any(|it| data_type.has_nature(*it, index));
        // an unresolved reference is reported on its own, an empty or output argument is not
        let is_unresolved = data_type.is_void()
            && annotations.get(argument).is_none()
            && !argument.is_empty_statement()
            && !argument.is_output_assignment();
        if is_accepted || is_unresolved {
            continue;
        }

        let natures = natures.iter().map(ToString::to_string).collect::<Vec<_>>().join(" or ");
        validator.push_diagnostic(
            Diagnostic::new(format!(
                "Invalid type nature for generic argument. {} is no {natures}",
                data_type.get_name()
            ))
            .with_error_code("E062")
            .with_location(argument),
        );
    }
}

/// Reports a MOD call that combines a duration with a value of another type, such as `TIME` with `DINT`
/// or with `LTIME`. MOD is defined on two `TIME` or two `LTIME` values only.
fn validate_duration_modulo(
    validator: &mut Validator,
    parameters: Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
) {
    let Some(params) = parameters else { return };
    let arguments = arithmetic_arguments(params, Some(&["IN1", "IN2"]));
    let [left, right] = arguments.as_slice() else { return };

    let intrinsic_type = |argument: &AstNode| {
        index.get_intrinsic_type_by_name(annotations.get_type_or_void(argument, index).get_name())
    };
    let (left_type, right_type) = (intrinsic_type(left), intrinsic_type(right));
    let is_duration = |data_type: &DataType| data_type.has_nature(TypeNature::Duration, index);
    let is_accepted =
        |data_type: &DataType| is_duration(data_type) || data_type.has_nature(TypeNature::Num, index);

    // an argument of another nature is reported on its own, a pair of numbers or equal durations is defined
    if left_type.is_void()
        || right_type.is_void()
        || !is_accepted(left_type)
        || !is_accepted(right_type)
        || !(is_duration(left_type) || is_duration(right_type))
        || left_type.get_name() == right_type.get_name()
    {
        return;
    }

    validator.push_diagnostic(
        Diagnostic::new(format!(
            "Operator `MOD` is not defined for `{}` and `{}`",
            left_type.get_name(),
            right_type.get_name()
        ))
        .with_error_code("E156")
        .with_location(span_in_source_order(&arguments)),
    );
}

/// Validates the arguments of ADD, SUB, MUL, and DIV. Numbers and bit strings other than `BOOL` must be
/// compatible with each other, as for the operators; once an argument is neither, the arguments fold from
/// the left and every step must be a combination the standard defines.
fn validate_arithmetic_arguments(
    validator: &mut Validator,
    parameters: &Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
    operator: Operator,
    named_parameters: Option<&[&str]>,
) {
    let Some(params) = parameters else { return };
    let arguments = arithmetic_arguments(params, named_parameters);
    // codegen has no arithmetic on `BOOL`, it stays rejected
    let is_arithmetic = |data_type: &DataType| {
        ARITHMETIC_NATURES.iter().any(|nature| data_type.has_nature(*nature, index))
            && !index.get_intrinsic_type_information(data_type.get_type_information()).is_bool()
    };
    if arguments.iter().all(|argument| is_arithmetic(annotations.get_type_or_void(argument, index))) {
        validate_types(validator, parameters, annotations, index);
        return;
    }

    let Some(first) = arguments.first() else { return };
    let mut left_type = annotations.get_type_or_void(first, index);
    for (position, right) in arguments.iter().enumerate().skip(1) {
        let right_type = annotations.get_type_or_void(right, index);
        let location = span_in_source_order(&arguments[..=position]);
        if left_type.is_void() || right_type.is_void() {
            return;
        }
        let result_type = if is_arithmetic(left_type) && is_arithmetic(right_type) {
            validate_type_compatibility_with_data_types(validator, left_type, right_type, &location);
            Some(get_bigger_type(left_type, right_type, index))
        } else {
            validate_date_time_arithmetic(validator, index, left_type, &operator, right_type, &location)
        };
        let Some(result_type) = result_type else { return };
        left_type = result_type;
    }
}

/// The location from the first to the last of the given arguments as they are written in the source,
/// which differs from their parameter order for reordered named arguments such as `SUB(IN2 := b, IN1 := a)`
fn span_in_source_order(arguments: &[&AstNode]) -> SourceLocation {
    let first = arguments.iter().min_by_key(|it| it.get_location().to_range().map(|range| range.start));
    let last = arguments.iter().max_by_key(|it| it.get_location().to_range().map(|range| range.end));
    let (Some(first), Some(last)) = (first, last) else {
        return SourceLocation::undefined();
    };
    first.get_location().span(&last.get_location())
}

/// The arguments of ADD, SUB, MUL, or DIV in parameter order, a named argument resolved to its value
fn arithmetic_arguments<'a>(parameters: &'a AstNode, named_parameters: Option<&[&str]>) -> Vec<&'a AstNode> {
    order_call_arguments(parameters, named_parameters).into_iter().map(extract_actual_parameter).collect()
}

/// Reports a literal or constant zero passed as the divisor of DIV or MOD, its second argument in
/// parameter order, as the `/` operator does
fn validate_divisor(
    validator: &mut Validator,
    parameters: Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
    named_parameters: Option<&[&str]>,
) {
    let Some(params) = parameters else { return };
    if let [_, divisor] = arithmetic_arguments(params, named_parameters).as_slice() {
        validate_zero_diviser(validator, annotations, index, divisor, &params.get_location());
    }
}

fn validate_types_are_compatible_with_int(
    validator: &mut Validator,
    parameters: &Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
) {
    let Some(params) = parameters else { return };

    let builtin_int = index.get_type(typesystem::INT_TYPE).unwrap();
    for left in flatten_expression_list(params).iter().map(|it| extract_actual_parameter(it)) {
        let ty_left = annotations.get_type_or_void(left, index);
        validate_type_compatibility_with_data_types(validator, ty_left, builtin_int, &left.location);
    }
}

fn validate_builtin_symbol_parameter_count(
    validator: &mut Validator,
    operator: &AstNode,
    parameters: Option<&AstNode>,
    operation: Operator,
) {
    let Some(params) = parameters else {
        validator.push_diagnostic(Diagnostic::invalid_argument_count(2, 0, operator));
        return;
    };

    let count = flatten_expression_list(params).len();
    match operation {
        // non-extensible operators
        Operator::Minus | Operator::Division | Operator::Modulo | Operator::NotEqual => {
            if count != 2 {
                validator.push_diagnostic(Diagnostic::invalid_argument_count(2, count, operator));
            }
        }
        _ => {
            if count < 2 {
                validator.push_diagnostic(Diagnostic::invalid_argument_count(2, count, operator));
            }
        }
    }
}

fn validate_variable_length_array_bound_function(
    validator: &mut Validator,
    operator: &AstNode,
    parameters: Option<&AstNode>,
    annotations: &dyn AnnotationMap,
    index: &Index,
) {
    let Some(parameters) = parameters else {
        validator.push_diagnostic(Diagnostic::invalid_argument_count(2, 0, operator));

        // no params, nothing to validate
        return;
    };

    let params = order_arguments(&flatten_expression_list(parameters), &["ARR", "DIM"]);

    if let [vla, dim] = params.as_slice() {
        let [actual_vla, actual_idx] = [*vla, *dim].map(extract_actual_parameter);

        let idx_type = annotations.get_type_or_void(actual_idx, index);

        if !idx_type.has_nature(TypeNature::Int, index) {
            validator.push_diagnostic(
                Diagnostic::new(format!(
                    "Invalid type nature for generic argument. {} is no {}",
                    idx_type.get_name(),
                    TypeNature::Int
                ))
                .with_error_code("E062")
                .with_location(actual_idx),
            )
        }

        // TODO: consider adding validation for consts and enums once https://github.com/PLC-lang/rusty/issues/847 has been implemented
        if let AstStatement::Literal(AstLiteral::Integer(dimension_idx)) = actual_idx.get_stmt() {
            let dimension_idx = *dimension_idx as usize;

            let Some(n_dimensions) =
                annotations.get_type_or_void(actual_vla, index).get_type_information().get_dimension_count()
            else {
                // not a vla, validated via type nature
                return;
            };

            if dimension_idx < 1 || dimension_idx > n_dimensions {
                validator.push_diagnostic(
                    Diagnostic::new("Index out of bound").with_error_code("E046").with_location(operator),
                )
            }
        };
    } else {
        validator.push_diagnostic(Diagnostic::invalid_argument_count(2, params.len(), operator));
    }
}

fn validate_argument_count(
    validator: &mut Validator,
    operator: &AstNode,
    parameters: &Option<&AstNode>,
    expected: usize,
) {
    let Some(params) = parameters else {
        validator.push_diagnostic(Diagnostic::invalid_argument_count(expected, 0, operator));
        return;
    };

    let params = flatten_expression_list(params);

    if params.len() != expected {
        validator.push_diagnostic(Diagnostic::invalid_argument_count(expected, params.len(), operator));
    }
}

fn validate_reference_parameter(
    validator: &mut Validator,
    parameters: &Option<&AstNode>,
    annotations: &dyn AnnotationMap,
) {
    let Some(params) = parameters else {
        return;
    };

    let [param] = flatten_expression_list(params)[..] else {
        return;
    };

    let param = extract_actual_parameter(param);
    let is_reference = matches!(
        annotations.get(param),
        Some(StatementAnnotation::Variable { auto_deref: Some(AutoDerefType::Reference(_)), .. })
    );

    if !is_reference {
        validator.push_diagnostic(
            Diagnostic::new("__ISVALIDREF expects a variable declared as REFERENCE TO")
                .with_location(param.location.clone())
                .with_error_code("E167"),
        );
    }
}

fn validate_constant_parameters(
    validator: &mut Validator,
    parameters: &Option<&AstNode>,
    annotations: &dyn AnnotationMap,
) {
    let Some(params) = parameters else {
        // If there are no parameters, then there is nothing to evaluate
        return;
    };

    let params = flatten_expression_list(params);

    for param in params {
        if let Some(StatementAnnotation::Variable { constant: true, .. }) = annotations.get(param) {
            validator.push_diagnostic(
                Diagnostic::new("Invalid assignment, cannot ensure constant is used as read-only")
                    .with_location(param.location.clone())
                    .with_error_code("E098"),
            );
        }
    }
}
