//! The annotation of calls to builtin functions.

use plc_ast::{
    ast::{flatten_expression_list, AstFactory, AstNode, AstStatement, Operator, TypeNature},
    literals::AstLiteral,
};

use plc_index::{
    builtins::{
        extract_actual_parameter, order_arguments, order_call_arguments, Builtin, ARITHMETIC_NATURES,
        BITWISE_NATURES, MODULO_NATURES,
    },
    typesystem::{self, get_bigger_type},
};

use super::{
    add_pointer_type,
    generics::{generic_name_resolver, no_generic_name_resolver, GenericNameResolver},
    get_literal_operand_type, AnnotationMap, StatementAnnotation, TypeAnnotator, VisitorContext,
};

/// A call to a builtin function that has arguments.
struct BuiltinCall<'a> {
    statement: &'a AstNode,
    operator: &'a AstNode,
    parameters: &'a AstNode,
    ctx: VisitorContext<'a>,
}

/// Annotates a call to the given builtin. Returns false if the builtin has no annotation of its own, its
/// arguments are then annotated like those of any other call.
pub(super) fn annotate_builtin_call(
    builtin: Builtin,
    annotator: &mut TypeAnnotator,
    statement: &AstNode,
    operator: &AstNode,
    parameters: Option<&AstNode>,
    ctx: VisitorContext,
) -> bool {
    // a missing argument list is reported during validation
    let Some(parameters) = parameters else { return true };
    let call = BuiltinCall { statement, operator, parameters, ctx };

    match builtin {
        // Functions without their own annotation
        Builtin::Adr
        | Builtin::IsValidRef
        | Builtin::Mux
        | Builtin::Sel
        | Builtin::Move
        | Builtin::SizeOf
        | Builtin::Abs
        | Builtin::Shl
        | Builtin::Shr => return false,

        // Functions on references and variable length arrays
        Builtin::Ref => annotate_ref(annotator, call),
        Builtin::LowerBound | Builtin::UpperBound => annotate_variable_length_array_bound(annotator, call),

        // Arithmetic and bitwise functions
        Builtin::Add => annotate_arithmetic(annotator, call, Operator::Plus, None, ARITHMETIC_NATURES),
        Builtin::Mul => {
            annotate_arithmetic(annotator, call, Operator::Multiplication, None, ARITHMETIC_NATURES)
        }
        Builtin::Sub => {
            annotate_arithmetic(annotator, call, Operator::Minus, Some(&["IN1", "IN2"]), ARITHMETIC_NATURES)
        }
        Builtin::Div => annotate_arithmetic(
            annotator,
            call,
            Operator::Division,
            Some(&["IN1", "IN2"]),
            ARITHMETIC_NATURES,
        ),
        Builtin::Mod => {
            annotate_arithmetic(annotator, call, Operator::Modulo, Some(&["IN1", "IN2"]), MODULO_NATURES)
        }
        Builtin::And => annotate_arithmetic(annotator, call, Operator::And, None, BITWISE_NATURES),
        Builtin::Or => annotate_arithmetic(annotator, call, Operator::Or, None, BITWISE_NATURES),
        Builtin::Xor => annotate_arithmetic(annotator, call, Operator::Xor, None, BITWISE_NATURES),
        Builtin::Not => annotate_not(annotator, call),

        // Comparison functions
        Builtin::Greater => annotate_comparison(annotator, call, Operator::Greater, None),
        Builtin::GreaterOrEqual => annotate_comparison(annotator, call, Operator::GreaterOrEqual, None),
        Builtin::Equal => annotate_comparison(annotator, call, Operator::Equal, None),
        Builtin::LessOrEqual => annotate_comparison(annotator, call, Operator::LessOrEqual, None),
        Builtin::Less => annotate_comparison(annotator, call, Operator::Less, None),
        Builtin::NotEqual => annotate_comparison(annotator, call, Operator::NotEqual, Some(&["IN1", "IN2"])),
    }
    true
}

/// Returns the function that derives the name of a concrete instance of the given builtin.
pub(super) fn get_generic_name_resolver(builtin: Builtin) -> GenericNameResolver {
    match builtin {
        Builtin::Add
        | Builtin::Mul
        | Builtin::Sub
        | Builtin::Div
        | Builtin::Mod
        | Builtin::And
        | Builtin::Or
        | Builtin::Xor => generic_name_resolver,
        Builtin::Adr
        | Builtin::IsValidRef
        | Builtin::Ref
        | Builtin::Mux
        | Builtin::Sel
        | Builtin::Move
        | Builtin::SizeOf
        | Builtin::LowerBound
        | Builtin::UpperBound
        | Builtin::Abs
        | Builtin::Not
        | Builtin::Greater
        | Builtin::GreaterOrEqual
        | Builtin::Equal
        | Builtin::LessOrEqual
        | Builtin::Less
        | Builtin::NotEqual
        | Builtin::Shl
        | Builtin::Shr => no_generic_name_resolver,
    }
}

fn annotate_ref(annotator: &mut TypeAnnotator, call: BuiltinCall) {
    // Get the input and annotate it with a pointer type
    let input = flatten_expression_list(call.parameters);
    let actual_input = extract_actual_parameter(input.first().expect("must exist; covered by validation"));
    let input_type = annotator
        .annotation_map
        .get_type_or_void(actual_input, annotator.index)
        .get_type_information()
        .get_name()
        .to_owned();

    let ptr_type = add_pointer_type(&mut annotator.annotation_map.new_index, input_type.clone(), true);

    annotator.annotation_map.annotate_type_hint(actual_input, StatementAnnotation::value(input_type));
    annotator.annotate(
        call.operator,
        StatementAnnotation::Function {
            return_type: ptr_type,
            qualified_name: "REF".to_string(),
            generic_name: None,
            call_name: None,
        },
    );
}

/// Returns the name of the biggest type among the given argument values. This is the type the generic
/// parameter of the builtin resolves to, and the type the operands of its replacement expression share. An
/// untyped integer literal takes the type of the other arguments, as it does next to the other operand of an
/// operator, so `DIV(IN1 := udint_value, IN2 := 2)` is a `UDINT`.
fn find_biggest_type_name(annotator: &TypeAnnotator, arguments: &[&AstNode]) -> String {
    let index = annotator.index;
    let type_of = |argument: &&AstNode| annotator.annotation_map.get_type_or_void(argument, index);
    let is_untyped_literal =
        |argument: &&&AstNode| matches!(argument.get_stmt(), AstStatement::Literal(AstLiteral::Integer(_)));

    // the arguments without a type of their own decide nothing, unless all of them are literals
    let typed = arguments.iter().filter(|it| !is_untyped_literal(it)).map(type_of);
    let Some(others) = typed.reduce(|bigger, it| get_bigger_type(bigger, it, index)) else {
        let literals = arguments.iter().map(type_of);
        let biggest = literals.reduce(|bigger, it| get_bigger_type(bigger, it, index));
        return biggest.expect("must have this parameter").get_name().to_owned();
    };

    let biggest = arguments
        .iter()
        .map(|argument| get_literal_operand_type(index, argument, type_of(argument), others))
        .reduce(|bigger, it| get_bigger_type(bigger, it, index));
    biggest.expect("must have this parameter").get_name().to_owned()
}

/// Hints the value of every named argument with the type the generic parameter of the builtin resolves to.
///
/// The resolver hints the value of a named argument with the declared parameter type, which for a builtin
/// is its unresolved generic `T`. A regular generic call replaces that hint with the derived type once its
/// candidates are known (see `TypeAnnotator::update_generic_function_parameters`); the builtins annotated
/// here bypass that step, thus do the same before the replacement expression is visited, which reads the
/// hints of its operands. A positional argument carries no hint at this point and is left alone.
fn hint_named_arguments(annotator: &mut TypeAnnotator, arguments: &[&AstNode], type_name: &str) {
    for argument in arguments.iter().filter(|it| matches!(it.get_stmt(), AstStatement::Assignment(_))) {
        hint_argument_value(annotator, extract_actual_parameter(argument), type_name);
    }
}

/// Hints an argument value and every expression nested in its parentheses. A parenthesis inherits the hint
/// of the expression it wraps, thus hinting only the outermost node would leave the inherited hint stale.
fn hint_argument_value(annotator: &mut TypeAnnotator, value: &AstNode, type_name: &str) {
    annotator.annotation_map.annotate_type_hint(value, StatementAnnotation::value(type_name));

    if let AstStatement::ParenExpression(inner) = value.get_stmt() {
        hint_argument_value(annotator, inner, type_name);
    }
}

// creates nested BinaryExpressions for each parameter, such that
// GT(a, b, c, d) ends up as (a > b) & (b > c) & (c > d)
fn annotate_comparison(
    annotator: &mut TypeAnnotator,
    call: BuiltinCall,
    operation: Operator,
    option_named_parameters: Option<&[&str]>,
) {
    let BuiltinCall { statement, operator, parameters, ctx } = call;
    let mut ctx = ctx;
    let params = order_call_arguments(parameters, option_named_parameters);
    let params_flattened: Vec<&AstNode> = params.iter().map(|it| extract_actual_parameter(it)).collect();

    if params_flattened.iter().any(|it| {
        !annotator
            .annotation_map
            .get_type_or_void(it, annotator.index)
            .has_nature(TypeNature::Elementary, annotator.index)
    }) {
        // we are trying to call this function with a non-elementary type, so we redirect back to the resolver
        annotator.annotate_arguments(operator, parameters, &ctx);
        return;
    }

    let bigger_type = find_biggest_type_name(annotator, &params_flattened);
    hint_named_arguments(annotator, &params, &bigger_type);

    let comparisons = params_flattened
        .windows(2)
        .map(|window| {
            AstFactory::create_binary_expression(
                window[0].clone(),
                operation,
                window[1].clone(),
                ctx.id_provider.next_id(),
            )
        })
        .collect::<Vec<_>>();
    let Some(new_statement) = comparisons.first() else {
        // no windows => less than 2 parameters, caught during validation
        return;
    };
    let mut new_statement = new_statement.clone();
    comparisons.into_iter().skip(1).for_each(|right| {
        new_statement = AstFactory::create_binary_expression(
            new_statement.clone(),
            Operator::And,
            right,
            ctx.id_provider.next_id(),
        )
    });

    annotator.visit_statement(&ctx, &new_statement);
    annotator.update_expected_types(annotator.index.get_type_or_panic(typesystem::BOOL_TYPE), &new_statement);
    annotator.annotate(statement, StatementAnnotation::ReplacementAst { statement: new_statement });
    annotator.update_expected_types(annotator.index.get_type_or_panic(typesystem::BOOL_TYPE), statement);
}

/// Returns true if the argument value has one of the given natures. An argument without a type, such as
/// an unresolved reference, has none.
fn has_any_nature(annotator: &TypeAnnotator, argument: &AstNode, natures: &[TypeNature]) -> bool {
    let data_type = annotator.annotation_map.get_type_or_void(argument, annotator.index);
    !data_type.is_void() && natures.iter().any(|nature| data_type.has_nature(*nature, annotator.index))
}

fn annotate_arithmetic(
    annotator: &mut TypeAnnotator,
    call: BuiltinCall,
    operation: Operator,
    option_named_parameters: Option<&[&str]>,
    natures: &[TypeNature],
) {
    let BuiltinCall { statement, operator, parameters, ctx } = call;
    let params = order_call_arguments(parameters, option_named_parameters);
    let params_extracted: Vec<&AstNode> = params.iter().map(|it| extract_actual_parameter(it)).collect();

    let accepts_date_or_time =
        matches!(operation, Operator::Plus | Operator::Minus | Operator::Multiplication | Operator::Division);
    let is_date_or_time = |annotator: &TypeAnnotator, param: &AstNode| {
        let data_type = annotator.annotation_map.get_type_or_void(param, annotator.index);
        annotator
            .index
            .get_intrinsic_type_by_name(data_type.get_name())
            .get_type_information()
            .is_date_or_time_type()
    };
    let is_accepted = |annotator: &TypeAnnotator, param: &AstNode| {
        has_any_nature(annotator, param, natures)
            || (accepts_date_or_time && is_date_or_time(annotator, param))
    };
    // a call without arguments, e.g. `ADD(0(1))`, is reported during validation
    if params_extracted.is_empty() || params_extracted.iter().any(|param| !is_accepted(annotator, param)) {
        annotate_unaccepted_arguments(annotator, operator, &params_extracted);
        return;
    }
    let involves_date_or_time = params_extracted.iter().any(|param| is_date_or_time(annotator, param));

    let mut ctx = ctx;
    let bigger_type = (!involves_date_or_time).then(|| find_biggest_type_name(annotator, &params_extracted));
    if let Some(bigger_type) = &bigger_type {
        hint_named_arguments(annotator, &params, bigger_type);
    } else {
        // a named argument keeps its own type, the rows of the chain decide the result
        for argument in params.iter().filter(|it| matches!(it.get_stmt(), AstStatement::Assignment(_))) {
            let value = extract_actual_parameter(argument);
            let own_type =
                annotator.annotation_map.get_type_or_void(value, annotator.index).get_name().to_owned();
            hint_argument_value(annotator, value, &own_type);
        }
    }

    // create nested AstStatement::BinaryExpression for each parameter, such that
    // ADD(a, b, c, d) ends up as (((a + b) + c) + d)
    let left = (**params_extracted.first().expect("Must exist")).clone();
    let new_statement = params_extracted.into_iter().skip(1).fold(left, |left, right| {
        AstFactory::create_binary_expression(left, operation, right.clone(), ctx.id_provider.next_id())
    });

    annotator.visit_statement(&ctx, &new_statement);
    // a date or time chain is typed by its root, e.g. `SUB(d1, d2)` is a TIME; numbers keep the biggest argument type
    let result_type = bigger_type.unwrap_or_else(|| {
        annotator.annotation_map.get_type_or_void(&new_statement, annotator.index).get_name().to_owned()
    });
    annotator.update_expected_types(annotator.index.get_type_or_panic(&result_type), &new_statement);
    annotator.annotate(statement, StatementAnnotation::ReplacementAst { statement: new_statement });
    annotator.update_expected_types(annotator.index.get_type_or_panic(&result_type), statement);
}

/// Annotates a call with an argument the operator is not defined for: the validator reports the call,
/// every argument keeps its own type instead of the generic parameter's, and the call takes the first one
fn annotate_unaccepted_arguments(annotator: &mut TypeAnnotator, operator: &AstNode, arguments: &[&AstNode]) {
    for argument in arguments {
        let type_name =
            annotator.annotation_map.get_type_or_void(argument, annotator.index).get_name().to_owned();
        annotator.annotation_map.annotate_type_hint(argument, StatementAnnotation::value(type_name));
    }
    let function = annotator.annotation_map.get(operator).cloned();
    if let (
        Some(first),
        Some(StatementAnnotation::Function { qualified_name, generic_name, call_name, .. }),
    ) = (arguments.first(), function)
    {
        let return_type =
            annotator.annotation_map.get_type_or_void(first, annotator.index).get_name().to_owned();
        annotator.annotate(
            operator,
            StatementAnnotation::Function { qualified_name, return_type, generic_name, call_name },
        );
    }
}

// replaces `NOT(x)` with the unary expression `NOT x`
fn annotate_not(annotator: &mut TypeAnnotator, call: BuiltinCall) {
    let BuiltinCall { statement, operator, parameters, ctx } = call;
    let params = order_call_arguments(parameters, Some(&["IN"]));
    let params_extracted: Vec<&AstNode> = params.iter().map(|it| extract_actual_parameter(it)).collect();

    // a wrong argument count is reported during validation
    let [value] = params_extracted.as_slice() else {
        annotator.annotate_arguments(operator, parameters, &ctx);
        return;
    };

    if !has_any_nature(annotator, value, BITWISE_NATURES) {
        annotate_unaccepted_arguments(annotator, operator, &params_extracted);
        return;
    }

    let type_name = annotator.annotation_map.get_type_or_void(value, annotator.index).get_name().to_owned();
    hint_named_arguments(annotator, &params, &type_name);

    let mut ctx = ctx;
    let new_statement = AstFactory::create_not_expression(
        (*value).clone(),
        statement.get_location(),
        ctx.id_provider.next_id(),
    );

    annotator.visit_statement(&ctx, &new_statement);
    annotator.update_expected_types(annotator.index.get_type_or_panic(&type_name), &new_statement);
    annotator.annotate(statement, StatementAnnotation::ReplacementAst { statement: new_statement });
    annotator.update_expected_types(annotator.index.get_type_or_panic(&type_name), statement);
}

fn annotate_variable_length_array_bound(annotator: &mut TypeAnnotator, call: BuiltinCall) {
    let params = order_arguments(&flatten_expression_list(call.parameters), &["ARR", "DIM"]);
    let vla = params.first().expect("must exist; covered by validation");
    let vla_param = extract_actual_parameter(vla);
    // if the VLA parameter is a VLA struct, annotate it as such
    let vla_type = annotator.annotation_map.get_type_or_void(vla_param, annotator.index);
    let vla_type_name = if vla_type.get_nature() == TypeNature::__VLA {
        vla_type.get_name()
    } else {
        // otherwise annotate it with an internal, reserved VLA type
        typesystem::__VLA_TYPE
    };
    annotator.annotation_map.annotate_type_hint(vla_param, StatementAnnotation::value(vla_type_name));
    if let Some(dim) = params.get(1) {
        let dim_param = extract_actual_parameter(dim);
        let dim_type = annotator.annotation_map.get_type_or_void(dim_param, annotator.index);
        if !dim_type.is_void() {
            // Use the actual type of the dimension parameter
            annotator
                .annotation_map
                .annotate_type_hint(dim_param, StatementAnnotation::value(dim_type.get_name()));
        } else {
            // Fallback to a default integer type if no type is available
            annotator.annotation_map.annotate_type_hint(dim_param, StatementAnnotation::value("DINT"));
        }
    }
}
