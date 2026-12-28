//! The code of calls to builtin functions.

use inkwell::{
    basic_block::BasicBlock,
    types::BasicType,
    values::{BasicValue, IntValue, ValueKind},
};
use plc_ast::{
    ast::{AstNode, AstStatement},
    literals::AstLiteral,
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_source::source_location::SourceLocation;

use crate::CodegenError;
use plc_index::{
    builtins::{extract_actual_parameter, order_arguments, Builtin},
    typesystem::{get_literal_actual_signed_type_name, DataTypeInformationProvider},
};
use plc_resolver::{AnnotationMap, StatementAnnotation};

use super::expression_generator::{self, ExpressionCodeGenerator, ExpressionValue};

/// Generates the code of a call to the given builtin.
pub fn generate_builtin_call<'ink>(
    builtin: Builtin,
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    match builtin {
        Builtin::Adr => generate_adr(generator, params, location),
        Builtin::Ref => generate_ref(generator, params, location),
        Builtin::IsValidRef => generate_is_valid_ref(generator, params, location),
        Builtin::Mux => generate_mux(generator, params, location),
        Builtin::Sel => generate_sel(generator, params),
        Builtin::Move => generate_move(generator, params, location),
        Builtin::SizeOf => generate_sizeof(generator, params, location),
        Builtin::LowerBound => {
            generate_variable_length_array_bound_function(generator, params, true, location)
        }
        Builtin::UpperBound => {
            generate_variable_length_array_bound_function(generator, params, false, location)
        }
        Builtin::Abs => generate_abs(generator, params, location),
        Builtin::Shl => generate_shl(generator, params),
        Builtin::Shr => generate_shr(generator, params),
        Builtin::Add
        | Builtin::Mul
        | Builtin::Sub
        | Builtin::Div
        | Builtin::Mod
        | Builtin::And
        | Builtin::Or
        | Builtin::Xor
        | Builtin::Not
        | Builtin::Greater
        | Builtin::GreaterOrEqual
        | Builtin::Equal
        | Builtin::LessOrEqual
        | Builtin::Less
        | Builtin::NotEqual => {
            unreachable!("{} is not generated as a function call", builtin.name())
        }
    }
}

fn generate_adr<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    if let [reference] = params {
        let reference = extract_actual_parameter(reference);
        // Return the pointer value of a function when dealing with them, e.g. `ADR(MyFb.myMethod)`
        match generator.annotations.get(reference) {
            Some(StatementAnnotation::Function { qualified_name, .. }) => {
                if let Some(fn_value) = generator.llvm_index.find_associated_implementation(qualified_name) {
                    return Ok(ExpressionValue::RValue(
                        fn_value.as_global_value().as_pointer_value().as_basic_value_enum(),
                    ));
                }
            }

            Some(StatementAnnotation::Type { type_name })
                if generator
                    .index
                    .find_type(type_name)
                    .is_some_and(|opt| opt.information.is_function_block()) =>
            {
                if let Some(fn_value) = generator.llvm_index.find_associated_implementation(type_name) {
                    return Ok(ExpressionValue::RValue(
                        fn_value.as_global_value().as_pointer_value().as_basic_value_enum(),
                    ));
                }
            }

            _ => (),
        };

        generator.generate_lvalue(reference).map(|it| ExpressionValue::RValue(it.as_basic_value_enum()))
    } else {
        Err(Diagnostic::codegen_error("Expected exactly one parameter for REF", location).into())
    }
}

fn generate_ref<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    if let [reference] = params {
        let reference = extract_actual_parameter(reference);
        // Return the pointer value of a function when dealing with them, e.g. `ADR(MyFb.myMethod)`
        if let Some(StatementAnnotation::Function { qualified_name, .. }) =
            generator.annotations.get(reference)
        {
            if let Some(fn_value) = generator.llvm_index.find_associated_implementation(qualified_name) {
                return Ok(ExpressionValue::RValue(
                    fn_value.as_global_value().as_pointer_value().as_basic_value_enum(),
                ));
            }
        }

        generator.generate_lvalue(reference).map(|it| ExpressionValue::RValue(it.as_basic_value_enum()))
    } else {
        Err(Diagnostic::codegen_error("Expected exactly one parameter for REF", location).into())
    }
}

fn generate_is_valid_ref<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    if let [reference] = params {
        let reference = extract_actual_parameter(reference);
        let address = generator.generate_lvalue(reference)?;
        let is_valid = generator.llvm.builder.build_is_not_null(address, "is_valid_ref")?;
        Ok(ExpressionValue::RValue(is_valid.as_basic_value_enum()))
    } else {
        Err(Diagnostic::codegen_error("Expected exactly one parameter for __ISVALIDREF", location).into())
    }
}

fn generate_mux<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    let llvm = generator.llvm;
    let context = llvm.context;
    let builder = &llvm.builder;

    let function_context = generator.get_function_context(params.first().expect("Param 0 exists"))?;
    let insert_block = builder.get_insert_block().expect("Builder should have a block at this point");

    //Generate an access from the first param
    if let (&[k], params) = params.split_at(1) {
        let type_hint = params
            .first()
            .ok_or_else(|| Diagnostic::codegen_error("Invalid signature for MUX", location).into())
            .and_then(|it| generator.get_type_hint_info_for(it))?;
        //Create a temp var
        let result_type = generator.llvm_index.get_associated_type(type_hint.get_name())?;
        let result_var = generator.llvm.create_local_variable("", &result_type)?;
        let k = generator.generate_expression(extract_actual_parameter(k))?;

        let mut blocks = vec![];
        for it in params.iter() {
            let block = context.append_basic_block(function_context.function, "");
            blocks.push((*it, block))
        }

        let continue_block = context.append_basic_block(function_context.function, "continue_block");
        let cases = blocks
            .into_iter()
            .enumerate()
            .map::<Result<(IntValue, BasicBlock), CodegenError>, _>(|(index, (it, block))| {
                let value = context.i32_type().const_int(index as u64, false);
                builder.position_at_end(block);
                generator.generate_store(result_var, type_hint.get_type_information(), it)?;
                builder.build_unconditional_branch(continue_block)?;
                Ok((value, block))
            })
            .collect::<Result<Vec<_>, _>>()?;

        builder.position_at_end(insert_block);
        builder.build_switch(k.into_int_value(), continue_block, &cases)?;
        builder.position_at_end(continue_block);
        let pointee = result_type;
        Ok(ExpressionValue::LValue(result_var, pointee))
    } else {
        Err(Diagnostic::codegen_error("Invalid signature for MUX", location).into())
    }
}

fn generate_sel<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
) -> Result<ExpressionValue<'ink>, CodegenError> {
    // Handle named arguments by extracting actual parameters
    let ordered = order_arguments(params, &["G", "IN0", "IN1"]);
    let [actual_g, actual_in0, actual_in1] = [0, 1, 2].map(|slot| extract_actual_parameter(ordered[slot]));

    // evaluate the parameters
    let cond = expression_generator::to_i1(
        generator.generate_expression(actual_g)?.into_int_value(),
        &generator.llvm.builder,
    )?;
    // for aggregate types we need a ptr to perform memcpy
    // use generate_expression_value(), this will return a gep
    // generate_expression() would load the ptr
    let in0 = if generator
        .annotations
        .get_type(actual_in0, generator.index)
        .map(|it| it.get_type_information().is_aggregate())
        .unwrap_or_default()
    {
        generator.generate_expression_value(actual_in0)?.get_basic_value_enum()
    } else {
        generator.generate_expression(actual_in0)?
    };
    let in1 = if generator
        .annotations
        .get_type(actual_in1, generator.index)
        .map(|it| it.get_type_information().is_aggregate())
        .unwrap_or_default()
    {
        generator.generate_expression_value(actual_in1)?.get_basic_value_enum()
    } else {
        generator.generate_expression(actual_in1)?
    };
    // generate an llvm select instruction
    let sel = generator.llvm.builder.build_select(cond, in1, in0, "")?;

    if sel.is_pointer_value() {
        // The `select` instruction requires the to be selected values to be of the same
        // type, hence for the pointee we can choose either one
        let pointee = {
            let datatype = generator.annotations.get_type(actual_in0, generator.index).unwrap();
            generator.llvm_index.get_associated_type(datatype.get_name()).unwrap()
        };

        Ok(ExpressionValue::LValue(sel.into_pointer_value(), pointee))
    } else {
        Ok(ExpressionValue::RValue(sel))
    }
}

fn generate_move<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    if params.len() == 1 {
        let actual_param = extract_actual_parameter(params[0]);
        generator.generate_expression(actual_param).map(ExpressionValue::RValue)
    } else {
        Err(Diagnostic::codegen_error("MOVE expects exactly one parameter", location).into())
    }
}

fn generate_sizeof<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    if let [reference] = params {
        let actual_param = extract_actual_parameter(reference);
        // get name of datatype behind reference
        let type_name = generator
            .annotations
            .get_type(actual_param, generator.index)
            .map(|it| generator.index.get_effective_type_or_void_by_name(it.get_name()))
            .unwrap()
            .get_name();

        // return size of llvm type
        let size = generator
            .llvm_index
            .get_associated_type(type_name)?
            .size_of()
            .ok_or_else(|| Diagnostic::codegen_error("Parameter type is not sized.", location))?
            .as_basic_value_enum();
        Ok(ExpressionValue::RValue(size))
    } else {
        Err(Diagnostic::codegen_error("Expected exactly one parameter for SIZEOF", location).into())
    }
}

fn generate_abs<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    let [param] = params else {
        return Err(Diagnostic::codegen_error("Expected exactly one parameter for ABS", location).into());
    };
    let param = extract_actual_parameter(param);

    // the argument's type hint carries the concrete type derived for T
    let type_info = generator.index.get_intrinsic_type_information(generator.get_type_hint_info_for(param)?);
    let value = generator.generate_expression(param)?;

    // |x| = x for unsigned values
    if type_info.is_unsigned_int() {
        return Ok(ExpressionValue::RValue(value));
    }

    // pick the intrinsic by type; is_int_min_poison = false, so ABS(INT_MIN) wraps to INT_MIN
    let is_int_min_poison = generator.llvm.context.bool_type().const_zero();
    let (intrinsic, arguments) = if type_info.is_signed_int() {
        ("llvm.abs", vec![value.into(), is_int_min_poison.into()])
    } else if type_info.is_float() {
        ("llvm.fabs", vec![value.into()])
    } else {
        return Err(Diagnostic::codegen_error(
            format!("Cannot generate ABS for type {}", type_info.get_name()),
            location,
        )
        .into());
    };

    let declaration = generator.llvm.get_intrinsic_declaration(intrinsic, &[value.get_type()])?;
    match generator.llvm.builder.build_call(declaration, &arguments, "")?.try_as_basic_value() {
        ValueKind::Basic(value) => Ok(ExpressionValue::RValue(value)),
        ValueKind::Instruction(_) => {
            Err(Diagnostic::codegen_error(format!("Invalid result for intrinsic {intrinsic}"), location)
                .into())
        }
    }
}

fn generate_shl<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
) -> Result<ExpressionValue<'ink>, CodegenError> {
    // Handle named arguments by extracting actual parameters
    let ordered = order_arguments(params, &["IN", "N"]);
    let [actual_in, actual_n] = [0, 1].map(|slot| extract_actual_parameter(ordered[slot]));

    let left = generator.generate_expression(actual_in)?.into_int_value();
    let right = generator
        .generate_expression_with_cast_to_type_of_secondary_expression(actual_n, actual_in)?
        .into_int_value();

    let shl = generator.llvm.builder.build_left_shift(left, right, "")?;

    Ok(ExpressionValue::RValue(shl.as_basic_value_enum()))
}

fn generate_shr<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
) -> Result<ExpressionValue<'ink>, CodegenError> {
    // Handle named arguments by extracting actual parameters
    let ordered = order_arguments(params, &["IN", "N"]);
    let [actual_in, actual_n] = [0, 1].map(|slot| extract_actual_parameter(ordered[slot]));

    let left = generator.generate_expression(actual_in)?.into_int_value();
    let right = generator
        .generate_expression_with_cast_to_type_of_secondary_expression(actual_n, actual_in)?
        .into_int_value();

    let is_signed = generator
        .annotations
        .get_type(actual_in, generator.index)
        .map(|it| it.get_type_information().is_signed_int())
        .unwrap_or(false);
    let shr = generator.llvm.builder.build_right_shift(left, right, is_signed, "")?;

    Ok(ExpressionValue::RValue(shr.as_basic_value_enum()))
}

/// Generates the code for the LOWER- AND UPPER_BOUND built-in functions, returning an error if the function
/// arguments are incorrect.
fn generate_variable_length_array_bound_function<'ink>(
    generator: &ExpressionCodeGenerator<'ink, '_>,
    params: &[&AstNode],
    is_lower: bool,
    location: SourceLocation,
) -> Result<ExpressionValue<'ink>, CodegenError> {
    let llvm = generator.llvm;
    let builder = &generator.llvm.builder;

    if let [vla, dim] = order_arguments(params, &["ARR", "DIM"]).as_slice() {
        let [actual_vla, actual_dim] = [*vla, *dim].map(extract_actual_parameter);

        let data_type_information =
            generator.annotations.get_type_or_void(actual_vla, generator.index).get_type_information();

        // TODO: most of the codegen errors should already be caught during validation.
        // once we abort codegen on critical errors, revisit and change to unreachable where possible
        if !data_type_information.is_vla() {
            return Err(CodegenError::GenericError(
                format!("Expected VLA type, received {}", data_type_information.get_name()),
                location,
            ));
        };

        let pointee = generator.llvm_index.get_associated_type(data_type_information.get_name())?;
        let vla = generator.generate_lvalue(actual_vla).unwrap();
        let dim = builder.build_struct_gep(pointee, vla, 1, "dim").unwrap();

        let accessor = match actual_dim.get_stmt() {
            // e.g. LOWER_BOUND(arr, 1)
            AstStatement::Literal(kind) => {
                let AstLiteral::Integer(value) = kind else {
                    let Some(type_name) = get_literal_actual_signed_type_name(kind, false) else {
                        unreachable!("type cannot be VOID")
                    };
                    return Err(CodegenError::GenericError(
                        format!("Invalid literal type. Expected INT type, received {type_name} type"),
                        location,
                    ));
                };
                // array offset start- and end-values are adjacent values in a flattened array -> 2 values per dimension, so in order
                // to read the correct values, the given index needs to be doubled. Additionally, the value is adjusted for 0-indexing.
                let offset = if is_lower { (value - 1) as u64 * 2 } else { (value - 1) as u64 * 2 + 1 };
                llvm.i32_type().const_int(offset, false)
            }
            // e.g. LOWER_BOUND(arr, idx + 3)
            _ => {
                let expression_value = generator.generate_expression(actual_dim)?;
                if !expression_value.is_int_value() {
                    todo!()
                };
                // this operation mirrors the offset calculation of literal ints, but at runtime
                let offset = builder.build_int_mul(
                    llvm.i32_type().const_int(2, false),
                    builder.build_int_sub(
                        expression_value.into_int_value(),
                        llvm.i32_type().const_int(1, false),
                        "",
                    )?,
                    "",
                )?;
                if !is_lower {
                    builder.build_int_add(offset, llvm.i32_type().const_int(1, false), "")?
                } else {
                    offset
                }
            }
        };
        let pointee = pointee.into_struct_type().get_field_type_at_index(1).unwrap();
        let gep_bound = unsafe {
            llvm.builder.build_in_bounds_gep(pointee, dim, &[llvm.i32_type().const_zero(), accessor], "")
        }?;
        let bound = llvm.builder.build_load(llvm.i32_type(), gep_bound, "")?;

        Ok(ExpressionValue::RValue(bound))
    } else {
        Err(CodegenError::GenericError("Invalid signature for LOWER_BOUND/UPPER_BOUND".to_string(), location))
    }
}
