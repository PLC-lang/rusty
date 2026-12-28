use plc_ast::ast::{AstFactory, AstNode, AstStatement};
use plc_ast::literals::{Array, AstLiteral};
use plc_ast::provider::IdProvider;
use plc_source::source_location::SourceLocation;
use plc_util::filtered_assert_snapshot;

use crate::index::const_expressions::{ConstExpression, UnresolvableKind};
use crate::index::Index;

use crate::resolver::const_evaluator::{evaluate_constants, UnresolvableConstant};
use crate::resolver::AnnotationMap;
use crate::test_utils::tests::{annotate_with_ids, codegen, index, index_with_ids};
use crate::typesystem::DataTypeInformation;

const EMPTY: Vec<UnresolvableConstant> = vec![];

///locally overwerite assert_eq to assert the Debug-Equality
macro_rules! debug_assert_eq {
    ($left:expr, $right:expr) => {
        assert_eq!(format!("{:#?}", $left), format!("{:#?}", $right))
    };
}

macro_rules! global {
    ($index:expr, $name:expr) => {
        $index.find_global_variable($name).unwrap().initial_value.unwrap()
    };
}

fn find_member_value<'a>(index: &'a Index, pou: &str, reference: &str) -> Option<&'a AstNode> {
    index
        .find_member(pou, reference)
        .and_then(|it| index.get_const_expressions().maybe_get_constant_statement(&it.initial_value))
}

fn find_constant_value<'a>(index: &'a Index, reference: &str) -> Option<&'a AstNode> {
    index
        .find_global_variable(reference)
        .and_then(|it| index.get_const_expressions().maybe_get_constant_statement(&it.initial_value))
}

fn create_int_literal(v: i128) -> AstNode {
    AstFactory::create_literal(AstLiteral::new_integer(v), SourceLocation::internal(), 0)
}

fn create_string_literal(v: &str, wide: bool) -> AstNode {
    AstFactory::create_literal(AstLiteral::new_string(v.to_string(), wide), SourceLocation::internal(), 0)
}

fn create_real_literal(v: f64) -> AstNode {
    AstFactory::create_literal(AstLiteral::new_real(format!("{v:}")), SourceLocation::internal(), 0)
}

fn create_bool_literal(v: bool) -> AstNode {
    AstFactory::create_literal(AstLiteral::new_bool(v), SourceLocation::internal(), 0)
}

#[test]
fn const_references_to_int_compile_time_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 4;
            rX : LREAL := 4.2;
            iY : INT := iX;
            rY : LREAL := iX;
            iZ : INT := iY;
            rZ : LREAL := rY;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := iX;
            b : INT := iY;
            c : INT := iZ;
            d : LREAL := rX;
            e : LREAL := rY;
            f : LREAL := rZ;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a to f got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_real_literal(4.2), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_real_literal(4.0), find_constant_value(&index, "e").unwrap());
    debug_assert_eq!(&create_real_literal(4.0), find_constant_value(&index, "f").unwrap());
}

#[test]
fn const_variables_default_value_compile_time_evaluation() {
    // GIVEN some Iconstants index used as initializers
    let ir = codegen(
        "
        TYPE myEnum : (a,b,c); END_TYPE
        VAR_GLOBAL CONSTANT
            false_bool      : BOOL;
            zero_int        : INT;
            zero_real       : LREAL;
            empty_string    : STRING;
            null_ptr        : POINTER TO INT;
            zero_enum       : myEnum;
        END_VAR
        ",
    );
    filtered_assert_snapshot!(ir);
}

#[test]
fn const_enum_variable_default_value_compile_time_evaluation() {
    // GIVEN an enum with its first value using a const-initializer
    let ir = codegen(
        "

        VAR_GLOBAL CONSTANT
            me          : MyEnum;
            THREE       : INT := 3;
        END_VAR

        TYPE MyEnum       :       (a := THREE, b, c); END_TYPE
        ",
    );

    // me should be three
    filtered_assert_snapshot!(ir);
}

#[test]
fn local_const_references_to_int_compile_time_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "
        PROGRAM prg
            VAR CONSTANT
                iX : INT := 4;
                rX : LREAL := 4.2;
           END_VAR
        END_PROGRAM

        VAR_GLOBAL CONSTANT
            a : INT := prg.iX;
            b : LREAL := prg.rX;
       END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a to f got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_real_literal(4.2), find_constant_value(&index, "b").unwrap());
}

#[test]
fn local_const_references_to_int_compile_time_evaluation_uses_correct_scopes() {
    // GIVEN some global and local constants
    let (_, index) = index(
        "
        VAR_GLOBAL CONSTANT
            a : INT := 5;
        END_VAR

        VAR_GLOBAL
            g : INT := a; //should be 5
            h : INT := prg.a; // should be 4
        END_VAR

        PROGRAM prg
            VAR CONSTANT
                a : INT := 4;
            END_VAR

            VAR_INPUT
                v : INT := a; //should be 4
            END_VAR
        END_PROGRAM
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);
    debug_assert_eq!(EMPTY, unresolvable);

    // THEN g should resolve its inital value to global 'a'
    debug_assert_eq!(&create_int_literal(5), find_constant_value(&index, "g").unwrap());
    // THEN h should resolve its inital value to 'prg.a'
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "h").unwrap());
    // AND prg.v should resolve its initial value to 'prg.a'
    debug_assert_eq!(&create_int_literal(4), find_member_value(&index, "prg", "v").unwrap());
}

#[test]
fn non_const_references_to_int_compile_time_evaluation() {
    // GIVEN some global consts
    // AND some NON-constants
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 2;
        END_VAR

        VAR_GLOBAL
            a : INT := 3;
            b : INT := 4;
        END_VAR

        VAR_GLOBAL CONSTANT
            ok      : INT := iX;
            nok_a   : INT := iX + a;
            nok_b   : INT := iX + b;

            temp        : INT := a;
            incomplete  : INT := temp;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a to f got their correct initial-literals
    debug_assert_eq!(&create_int_literal(2), find_constant_value(&index, "ok").unwrap());

    debug_assert_eq!(
        vec![
            UnresolvableConstant::new(global!(index, "nok_a"), "`a` is no const reference"),
            UnresolvableConstant::new(global!(index, "nok_b"), "`b` is no const reference"),
            UnresolvableConstant::new(global!(index, "temp"), "`a` is no const reference"),
            UnresolvableConstant::incomplete_initialzation(&global!(index, "incomplete")), //this one is fine, but one depency cannot be resolved
        ],
        unresolvable
    );
}

#[test]
fn prg_members_initials_compile_time_evaluation() {
    // GIVEN some member variables with const initializers
    let (_, index) = index(
        "
        VAR_GLOBAL CONSTANT
            TWO : INT := 2;
            FIVE : INT := TWO * 2 + 1;
            C_STR : STRING := 'hello world';
        END_VAR

        PROGRAM plc_prg
            VAR_INPUT
                a : INT := TWO;
                b : INT := TWO + 4;
                c : INT := FIVE;
                str : STRING := C_STR;
            END_VAR
        END_PROGRAM
       END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN everything got resolved
    debug_assert_eq!(EMPTY, unresolvable);
    // AND the program-members got their correct initial-literals
    debug_assert_eq!(&create_int_literal(2), find_member_value(&index, "plc_prg", "a").unwrap());
    debug_assert_eq!(&create_int_literal(6), find_member_value(&index, "plc_prg", "b").unwrap());
    debug_assert_eq!(&create_int_literal(5), find_member_value(&index, "plc_prg", "c").unwrap());
    debug_assert_eq!(
        &create_string_literal("hello world", false),
        find_member_value(&index, "plc_prg", "str").unwrap()
    );
}

#[test]
fn const_references_to_negative_reference() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 4;
            rX : LREAL := 4.2;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := -iX;
            b : LREAL := -rX;
            c : INT := -5;
       END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,and c got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(-4), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_real_literal(-4.2), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(-5), find_constant_value(&index, "c").unwrap());
}

#[test]
fn const_references_to_int_additions_compile_time_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 4;
            rX : LREAL := 4.2;
            iY : INT := iX;
            rY : LREAL := iX;
            iZ : INT := iY + 7;
            rZ : LREAL := rY + 7.7;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := iX;
            b : INT := iY;
            c : INT := iZ;
            d : LREAL := rX;
            e : LREAL := rY;
            f : LREAL := rZ;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,and c got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(11), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_real_literal(4.2), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_real_literal(4.0), find_constant_value(&index, "e").unwrap());
    debug_assert_eq!(&create_real_literal(11.7), find_constant_value(&index, "f").unwrap());
}

#[test]
fn const_references_to_int_subtractions_compile_time_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 4;
            rX : LREAL := 4.2;
            iY : INT := iX;
            rY : LREAL := iX;
            iZ : INT := iY - 7;
            rZ : LREAL := rY - 7.7;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := iX;
            b : INT := iY;
            c : INT := iZ;
            d : LREAL := rX;
            e : LREAL := rY;
            f : LREAL := rZ;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,and c got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(-3), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_real_literal(4.2), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_real_literal(4.0), find_constant_value(&index, "e").unwrap());
    debug_assert_eq!(&create_real_literal(-3.7), find_constant_value(&index, "f").unwrap());
}

#[test]
fn const_references_to_int_multiplications_compile_time_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 4;
            rX : LREAL := 4.2;
            iY : INT := iX;
            rY : LREAL := iX;
            iZ : INT := iY * 7;
            rZ : LREAL := rY * 7.7;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := iX;
            b : INT := iY;
            c : INT := iZ;
            d : LREAL := rX;
            e : LREAL := rY;
            f : LREAL := rZ;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,and c got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(28), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_real_literal(4.2), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_real_literal(4.0), find_constant_value(&index, "e").unwrap());
    debug_assert_eq!(&create_real_literal(30.8), find_constant_value(&index, "f").unwrap());
}

#[test]
fn const_references_to_int_division_compile_time_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            iX : INT := 40;
            rX : LREAL := 40.2;
            iY : INT := iX;
            rY : LREAL := iX;
            iZ : INT := iY / 7;
            rZ : LREAL := rY / 7.7;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := iX;
            b : INT := iY;
            c : INT := iZ;
            d : LREAL := rX;
            e : LREAL := rY;
            f : LREAL := rZ;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,and c got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(40), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(40), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(5), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_real_literal(40.2), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_real_literal(40.0), find_constant_value(&index, "e").unwrap());
    debug_assert_eq!(&create_real_literal(40_f64 / 7.7), find_constant_value(&index, "f").unwrap());
}

#[test]
fn const_references_int_float_type_behavior_evaluation() {
    // GIVEN some INT index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            // INT - INT
            int_plus_int : INT := 3 + 1;
            int_minus_int : INT := 3 - 1;
            int_mul_int : INT := 3 * 2;
            int_div_int : INT := 5 / 2;
            int_mod_int : INT := 5 MOD 2;
            int_eq_int : INT := 5 = 5;
            int_neq_int : INT := 5 <> 5;
            int_g_int : INT := 5 > 5;
            int_ge_int : INT := 5 >= 5;
            int_l_int : INT := 5 < 5;
            int_le_int : INT := 5 <= 5;

            // INT - REAL
            int_plus_real : REAL := 3 + 1.1;
            int_minus_real : REAL := 3 - 1.1;
            int_mul_real : REAL := 3 * 1.1;
            int_div_real : REAL := 5 / 2.1;
            int_mod_real : REAL := 5 MOD 2.1;
            int_eq_real : BOOL := 5 = 2.1;
            int_neq_real : BOOL := 5 <> 2.1;
            int_g_real : BOOL := 5 > 5.0;
            int_ge_real : BOOL := 5 >= 5.0;
            int_l_real : BOOL := 5 < 5.0;
            int_le_real : BOOL := 5 <= 5.0;

            // REAL - INT
            real_plus_int : REAL := 3.3 + 1;
            real_minus_int : REAL := 3.3 - 1;
            real_mul_int : REAL := 3.3 * 2;
            real_div_int : REAL := 5.2 / 2;
            real_mod_int : REAL := 5.2 MOD 2;
            real_eq_int : BOOL := 5.2 = 2;
            real_neq_int : BOOL := 5.2 <> 2;
            real_g_int : BOOL := 5.0 > 5;
            real_ge_int : BOOL := 5.0 >= 5;
            real_l_int : BOOL := 5.0 < 5;
            real_le_int : BOOL := 5.0 <= 5;

            // REAL - REAL
            real_plus_real : REAL := 3.3 + 1.1;
            real_minus_real : REAL := 3.3 - 1.1;
            real_mul_real : REAL := 3.3 * 1.1;
            real_div_real : REAL := 5.3 / 2.1;
            real_mod_real : REAL := 5.3 MOD 2.1;
            real_eq_real : REAL := 5.3 = 2.1;
            real_neq_real : REAL := 5.3 <> 2.1;
            real_g_real : BOOL := 5.0 > 5.0;
            real_ge_real : BOOL := 5.0 >= 5.0;
            real_l_real : BOOL := 5.0 < 5.0;
            real_le_real : BOOL := 5.0 <= 5.0;

            //BOOL - BOOL
            _true_ : BOOL := TRUE;
            _false_ : BOOL := FALSE;
            bool_and_bool : BOOL := _true_ AND _true_;
            bool_or_bool : BOOL := _true_ OR _false_;
            bool_xor_bool : BOOL := _true_ XOR _true_;
            not_bool : BOOL := NOT _true_;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, _) = evaluate_constants(index);

    // THEN some type mixed comparisons could not be resolved (note that real == real or real <> real also dont work)
    let mut expected = vec![
        "real_eq_real",
        "real_neq_real",
        "int_eq_real",
        "int_neq_real",
        "real_eq_int",
        "real_neq_int",
        "int_g_real",
        "int_ge_real",
        "int_l_real",
        "int_le_real",
        "real_g_int",
        "real_ge_int",
        "real_l_int",
        "real_le_int",
        "real_g_real",
        "real_ge_real",
        "real_l_real",
        "real_le_real",
    ];
    expected.sort_unstable();

    let mut unresolvable: Vec<&str> = index
        .get_globals()
        .values()
        .filter(|it| {
            let const_expr =
                index.get_const_expressions().find_const_expression(it.initial_value.as_ref().unwrap());
            matches!(const_expr, Some(ConstExpression::Unresolvable { .. }))
        })
        .map(|it| it.get_qualified_name())
        .collect();
    unresolvable.sort_unstable();
    debug_assert_eq!(expected, unresolvable);

    //
    // INT - INT
    debug_assert_eq!(&create_int_literal(4), find_constant_value(&index, "int_plus_int").unwrap());
    debug_assert_eq!(&create_int_literal(2), find_constant_value(&index, "int_minus_int").unwrap());
    debug_assert_eq!(&create_int_literal(6), find_constant_value(&index, "int_mul_int").unwrap());
    debug_assert_eq!(&create_int_literal(2), find_constant_value(&index, "int_div_int").unwrap());
    debug_assert_eq!(&create_int_literal(5 % 2), find_constant_value(&index, "int_mod_int").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "int_eq_int").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "int_neq_int").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "int_g_int").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "int_ge_int").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "int_l_int").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "int_le_int").unwrap());
    // INT - REAL
    debug_assert_eq!(&create_real_literal(4.1), find_constant_value(&index, "int_plus_real").unwrap());
    debug_assert_eq!(&create_real_literal(3.0 - 1.1), find_constant_value(&index, "int_minus_real").unwrap());
    debug_assert_eq!(&create_real_literal(3.0 * 1.1), find_constant_value(&index, "int_mul_real").unwrap());
    debug_assert_eq!(&create_real_literal(5.0 / 2.1), find_constant_value(&index, "int_div_real").unwrap());
    debug_assert_eq!(&create_real_literal(5.0 % 2.1), find_constant_value(&index, "int_mod_real").unwrap());
    // REAL - INT
    debug_assert_eq!(&create_real_literal(4.3), find_constant_value(&index, "real_plus_int").unwrap());
    debug_assert_eq!(&create_real_literal(2.3), find_constant_value(&index, "real_minus_int").unwrap());
    debug_assert_eq!(&create_real_literal(6.6), find_constant_value(&index, "real_mul_int").unwrap());
    debug_assert_eq!(&create_real_literal(5.2 / 2.0), find_constant_value(&index, "real_div_int").unwrap());
    debug_assert_eq!(&create_real_literal(5.2 % 2.0), find_constant_value(&index, "real_mod_int").unwrap());
    // REAL - REAL
    debug_assert_eq!(&create_real_literal(4.4), find_constant_value(&index, "real_plus_real").unwrap());
    debug_assert_eq!(
        &create_real_literal(3.3 - 1.1),
        find_constant_value(&index, "real_minus_real").unwrap()
    );
    debug_assert_eq!(&create_real_literal(3.3 * 1.1), find_constant_value(&index, "real_mul_real").unwrap());
    debug_assert_eq!(&create_real_literal(5.3 / 2.1), find_constant_value(&index, "real_div_real").unwrap());
    debug_assert_eq!(&create_real_literal(5.3 % 2.1), find_constant_value(&index, "real_mod_real").unwrap());
    // BOOL - BOOL
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "bool_and_bool").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "bool_or_bool").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "bool_xor_bool").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "not_bool").unwrap());
}

#[test]
fn const_references_bool_bit_functions_behavior_evaluation() {
    // GIVEN some bit-functions used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            _true : BOOL := TRUE;
            _false : BOOL := FALSE;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : WORD := _true;
            b : WORD := a AND _false;
            c : WORD := a OR _false;
            d : WORD := a XOR _true;
            e : WORD := NOT a;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN everything got resolved
    debug_assert_eq!(EMPTY, unresolvable);
    // AND the index should have literal values
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "e").unwrap());
}

#[test]
fn const_references_int_bit_functions_behavior_evaluation() {
    // GIVEN some bit-functions used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            _0x00ff : WORD := 16#00FF;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : WORD := 16#FFAB;
            b : WORD := a AND _0x00ff;
            c : WORD := a OR _0x00ff;
            d : WORD := a XOR _0x00ff;
            e : WORD := NOT a;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN everything got resolved
    debug_assert_eq!(EMPTY, unresolvable);
    // AND the index should have literal values
    debug_assert_eq!(&create_int_literal(0xFFAB), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(0x00AB), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(0xFFFF), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_int_literal(0xFF54), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_int_literal(0x0054), find_constant_value(&index, "e").unwrap());
}

#[test]
fn this_reads_the_constant_of_the_function_block_in_a_method() {
    // GIVEN a method with a constant that has the name of a constant of its function block
    let (_, index) = index(
        "FUNCTION_BLOCK fb
        VAR CONSTANT
            flags : DWORD := 16#0101;
        END_VAR
            METHOD work
            VAR CONSTANT
                flags : DWORD := 16#0202;
                of_this : DWORD := THIS^.flags;
                of_this_access : BYTE := THIS^.flags.%B1;
                of_method : DWORD := flags;
            END_VAR
            END_METHOD
        END_FUNCTION_BLOCK
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN `THIS^` reads the constant of the function block, a plain name reads the constant of the method
    debug_assert_eq!(EMPTY, unresolvable);
    let value =
        |name| find_member_value(&index, "fb.work", name).and_then(AstNode::get_literal_integer_value);
    assert_eq!(Some(0x0101), value("of_this"));
    assert_eq!(Some(0x01), value("of_this_access"));
    assert_eq!(Some(0x0202), value("of_method"));
}

#[test]
fn member_of_a_variable_is_not_read_from_a_global_of_the_same_name() {
    // GIVEN a variable with the name of a type, and a global constant with the name of its member
    let (_, index) = index(
        "TYPE Rec : STRUCT flags : DWORD := 16#AA; END_STRUCT END_TYPE
        TYPE Sample : STRUCT other : DINT; END_STRUCT END_TYPE

        VAR_GLOBAL
            sample : Rec;
        END_VAR

        VAR_GLOBAL CONSTANT
            flags : DWORD := 1;
            of_variable : DWORD := sample.flags;
            of_variable_access : BYTE := sample.flags.%B0;
            of_type : DWORD := Sample.flags;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the member of the variable and the missing member of the type have no value
    let ids = ["of_variable", "of_variable_access", "of_type"].map(|name| global!(index, name));
    assert_eq!(ids.to_vec(), unresolvable.iter().map(|it| it.id).collect::<Vec<_>>());
}

#[test]
fn constant_of_an_instance_is_read_through_a_global_reference_an_index_and_a_pointer() {
    // GIVEN a function block with a constant, and an enum with the name of an instance and a variant with the
    // name of that constant
    let (_, index) = index(
        "TYPE Instance : (LIMIT := 9); END_TYPE

        FUNCTION_BLOCK fb
        VAR CONSTANT
            LIMIT : DINT := 1;
        END_VAR
        END_FUNCTION_BLOCK

        VAR_GLOBAL
            instance : fb;
            instances : ARRAY[0..1] OF fb;
            fb_pointer : REF_TO fb;
        END_VAR

        VAR_GLOBAL CONSTANT
            of_global : DINT := .instance.LIMIT;
            of_element : DINT := instances[0].LIMIT;
            of_pointer : DINT := fb_pointer^.LIMIT;
            of_pointer_element : DINT := fb_pointer[0].LIMIT;
        END_VAR

        FUNCTION user : DINT
        VAR_IN_OUT
            in_out : fb;
        END_VAR
        VAR CONSTANT
            of_in_out : DINT := in_out.LIMIT;
        END_VAR
        END_FUNCTION
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN each instance gives the constant of the function block
    debug_assert_eq!(EMPTY, unresolvable);
    let value = |name| find_constant_value(&index, name).and_then(AstNode::get_literal_integer_value);
    assert_eq!(Some(1), value("of_global"));
    assert_eq!(Some(1), value("of_element"));
    assert_eq!(Some(1), value("of_pointer"));
    assert_eq!(Some(1), value("of_pointer_element"));
    let of_in_out = find_member_value(&index, "user", "of_in_out");
    assert_eq!(Some(1), of_in_out.and_then(AstNode::get_literal_integer_value));
}

#[test]
fn enum_type_qualifies_its_variant_when_another_enum_has_a_variant_with_the_name_of_the_type() {
    // GIVEN an enum type `Error`, and an enum that is declared first with a variant `Error`
    let (_, index) = index(
        "TYPE Status : (Ok := 0, Error := 1); END_TYPE
        TYPE Error : (Timeout := 5, Error := 7); END_TYPE

        VAR_GLOBAL CONSTANT
            same_name : Error := Error.Error;
            other_name : Error := Error.Timeout;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN `Error` is the type and not the variant of `Status`
    debug_assert_eq!(EMPTY, unresolvable);
    let value = |name| find_constant_value(&index, name).and_then(AstNode::get_literal_integer_value);
    assert_eq!(Some(7), value("same_name"));
    assert_eq!(Some(5), value("other_name"));
}

#[test]
fn direct_access_on_constants_is_evaluated() {
    // GIVEN direct accesses on constants used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            dw : DWORD := 16#DEADBEEF;
            lw : LWORD := 16#0123456789ABCDEF;
            negative : DINT := -2;
            position : DINT := 1;
        END_VAR

        VAR_GLOBAL CONSTANT
            bit_set : BOOL := dw.%X0;
            bit_clear : BOOL := dw.4;
            byte_1 : BYTE := dw.%B1;
            word_1 : WORD := dw.%W1;
            dword_1 : DWORD := lw.%D1;
            chained : BYTE := dw.%W1.%B1;
            of_signed : BYTE := negative.%B3;
            by_constant : WORD := dw.%Wposition;
            of_typed_literal : BYTE := DWORD#16#1234FF.%B1;
            of_global_reference : WORD := .dw.%W1;
            of_expression : WORD := (dw OR dw).%Wposition;
            of_signed_expression : BYTE := (negative + negative).%B1;
            declared_later : WORD := late.%W0;
            late : DWORD := 16#0000CAFE;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN everything got resolved
    debug_assert_eq!(EMPTY, unresolvable);
    // AND a bit is a BOOL, every other access holds the accessed bits
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "bit_set").unwrap());
    debug_assert_eq!(&create_bool_literal(false), find_constant_value(&index, "bit_clear").unwrap());
    debug_assert_eq!(&create_int_literal(0xBE), find_constant_value(&index, "byte_1").unwrap());
    debug_assert_eq!(&create_int_literal(0xDEAD), find_constant_value(&index, "word_1").unwrap());
    debug_assert_eq!(&create_int_literal(0x0123_4567), find_constant_value(&index, "dword_1").unwrap());
    debug_assert_eq!(&create_int_literal(0xDE), find_constant_value(&index, "chained").unwrap());
    debug_assert_eq!(&create_int_literal(0xFF), find_constant_value(&index, "of_signed").unwrap());
    debug_assert_eq!(&create_int_literal(0xDEAD), find_constant_value(&index, "by_constant").unwrap());
    debug_assert_eq!(&create_int_literal(0x34), find_constant_value(&index, "of_typed_literal").unwrap());
    debug_assert_eq!(
        &create_int_literal(0xDEAD),
        find_constant_value(&index, "of_global_reference").unwrap()
    );
    debug_assert_eq!(&create_int_literal(0xDEAD), find_constant_value(&index, "of_expression").unwrap());
    debug_assert_eq!(&create_int_literal(0xFF), find_constant_value(&index, "of_signed_expression").unwrap());
    debug_assert_eq!(&create_int_literal(0xCAFE), find_constant_value(&index, "declared_later").unwrap());
}

#[test]
fn direct_access_on_non_constants_is_not_evaluated() {
    // GIVEN direct accesses that need a variable as base or as position
    let (_, index) = index(
        "VAR_GLOBAL
            variable : DWORD := 16#DEADBEEF;
            position : DINT := 1;
        END_VAR

        VAR_GLOBAL CONSTANT
            dw : DWORD := 16#DEADBEEF;
            variable_base : WORD := variable.%W1;
            variable_position : WORD := dw.%Wposition;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN both are unresolvable
    debug_assert_eq!(
        vec![
            UnresolvableConstant::new(global!(index, "variable_base"), "`variable` is no const reference"),
            UnresolvableConstant::new(
                global!(index, "variable_position"),
                "`position` is no const reference"
            ),
        ],
        unresolvable
    );
}

#[test]
fn invalid_direct_access_on_constants_is_not_evaluated() {
    // GIVEN direct accesses that do not fit their base, and one on an address
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            dw : DWORD := 16#DEADBEEF;
            small : BYTE := 16#12;
            position : DINT := 5;
            negative : DINT := -1;
            address : POINTER TO BYTE := 0;
        END_VAR

        VAR_GLOBAL
            variable : DINT;
        END_VAR

        VAR_GLOBAL CONSTANT
            beyond_base : WORD := dw.%Wposition;
            beyond_chained_base : BYTE := dw.%W1.%B2;
            beyond_typed_literal : BYTE := WORD#16#FFFF.%B2;
            negative_position : WORD := dw.%Wnegative;
            base_too_small : BYTE := small.%B0;
            expression_too_small : WORD := (small OR small).%W1;
            of_pointer : BYTE := address.%B0;
            of_address : BYTE := (ADR(variable)).%B0;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN every access is unresolvable with its reason
    let reasons = unresolvable.iter().map(|it| (it.id, it.get_reason().unwrap())).collect::<Vec<_>>();
    assert_eq!(
        vec![
            (global!(index, "beyond_base"), "Word-Wise access 5 must be in range 0..1"),
            (global!(index, "beyond_chained_base"), "Byte-Wise access 2 must be in range 0..1"),
            (global!(index, "beyond_typed_literal"), "Byte-Wise access 2 must be in range 0..1"),
            (global!(index, "negative_position"), "Word-Wise access -1 must be in range 0..1"),
            (
                global!(index, "base_too_small"),
                "Byte-Wise access requires a Numerical type larger than 8 bits"
            ),
            (
                global!(index, "expression_too_small"),
                "Word-Wise access requires a Numerical type larger than 16 bits"
            ),
            (global!(index, "of_pointer"), "Byte-Wise access requires an integer as base"),
            (global!(index, "of_address"), "Cannot evaluate Byte-Wise access on an address"),
        ],
        reasons
    );
}

#[test]
fn member_of_an_instance_is_not_resolved_as_a_global_constant() {
    // GIVEN a global constant with the name of a member of a variable
    let (_, index) = index(
        "TYPE Rec : STRUCT
            flags : DWORD := 16#AABBCCDD;
        END_STRUCT END_TYPE

        VAR_GLOBAL CONSTANT
            flags : DWORD := 1;
        END_VAR

        VAR_GLOBAL
            instance : Rec;
        END_VAR

        VAR_GLOBAL CONSTANT
            member : DWORD := instance.flags;
            member_part : BYTE := instance.flags.%B0;
            global : DWORD := .flags;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the member of the variable is not resolved, only the global reference has the value of the constant
    debug_assert_eq!(
        vec![
            UnresolvableConstant::incomplete_initialzation(&global!(index, "member")),
            UnresolvableConstant::incomplete_initialzation(&global!(index, "member_part")),
        ],
        unresolvable
    );
    debug_assert_eq!(&create_int_literal(1), find_constant_value(&index, "global").unwrap());
}

#[test]
fn direct_access_is_an_operand_of_the_accessed_type() {
    // GIVEN direct accesses on a constant as operands of NOT and as the value of a signed constant
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            dw : DWORD := 16#DEADBE00;
            not_byte : LINT := NOT dw.%B0;
            not_word : LINT := NOT dw.%W1;
            not_bit : BOOL := NOT dw.%X0;
            not_global : LINT := NOT .dw.%B0;
            all_bits : BOOL := (NOT dw.%B0) = BYTE#255;
            signed_byte : SINT := dw.%B1;
            is_negative : BOOL := signed_byte < 0;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN NOT inverts the accessed bits only
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(&create_int_literal(0xFF), find_constant_value(&index, "not_byte").unwrap());
    debug_assert_eq!(&create_int_literal(0x2152), find_constant_value(&index, "not_word").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "not_bit").unwrap());
    debug_assert_eq!(&create_int_literal(0xFF), find_constant_value(&index, "not_global").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "all_bits").unwrap());
    // AND the signed constant keeps the accessed bits as a value of its own type
    debug_assert_eq!(&create_int_literal(-66), find_constant_value(&index, "signed_byte").unwrap());
    debug_assert_eq!(&create_bool_literal(true), find_constant_value(&index, "is_negative").unwrap());
}

#[test]
fn illegal_cast_should_not_be_resolved() {
    // GIVEN some bit-functions used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            a : INT := BOOL#16#00FF;
        END_VAR
       ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a could not be resolved, because the literal is invalid
    let expected = UnresolvableConstant::new(global!(index, "a"), "").with_kind(UnresolvableKind::Overflow(
        "This will overflow for type BOOL".into(),
        SourceLocation::undefined(),
    ));
    debug_assert_eq!(expected.id, unresolvable[0].id);
    debug_assert_eq!(expected.get_reason(), unresolvable[0].get_reason());
}

#[test]
fn overflow_in_an_array_literal_keeps_the_error_of_another_element() {
    // GIVEN an array literal with an element that overflows and an element that is no constant
    let (_, index) = index(
        "VAR_GLOBAL
            variable : SINT := 5;
        END_VAR

        VAR_GLOBAL CONSTANT
            elements : ARRAY[0..1] OF SINT := [300, variable];
        END_VAR
       ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the reason is the element that is no constant, not the overflow
    let reasons = unresolvable.iter().map(|it| (it.id, it.get_reason().unwrap())).collect::<Vec<_>>();
    assert_eq!(vec![(global!(index, "elements"), "`variable` is no const reference")], reasons);
}

#[test]
fn integer_operation_beyond_the_evaluator_range_is_an_overflow() {
    // GIVEN an integer expression whose intermediate value exceeds the 128 bits of the evaluator
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            a : LINT := 9223372036854775807 * 9223372036854775807 * 4;
            b : LINT := -(5) * 2;
        END_VAR
       ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a is an overflow, and b keeps its value
    assert_eq!(1, unresolvable.len());
    assert_eq!(global!(index, "a"), unresolvable[0].id);
    assert!(unresolvable[0].kind.as_ref().is_some_and(UnresolvableKind::is_overflow));
    assert_eq!(Some(-10), find_constant_value(&index, "b").and_then(AstNode::get_literal_integer_value));
}

#[test]
fn division_by_0_should_fail() {
    // GIVEN some bit-functions used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            zero_int : INT := 0;
            zero_real : REAL := 0.0;

            a : REAL := 5 / zero_int; //invalid (div by 0)
            b : REAL := 5 / zero_real; //valid (inf)
            c : REAL := 5.0 / zero_int; //valid (inf)
            d : REAL := 5.0 / zero_real; //valid (inf)

            aa : REAL := 5 MOD zero_int;
            bb : REAL := 5 MOD zero_real;
            cc : REAL := 5.0 MOD zero_int;
            dd : REAL := 5.0 MOD zero_real;
        END_VAR
       ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);
    // THEN division by 0 are reported - note that division by 0.0 results in infinitya
    debug_assert_eq!(
        vec![
            UnresolvableConstant::new(global!(&index, "a"), "Attempt to divide by zero"),
            UnresolvableConstant::new(
                global!(&index, "aa"),
                "Attempt to calculate the remainder with a divisor of zero"
            ),
            UnresolvableConstant::new(
                global!(&index, "bb"),
                "Attempt to calculate the remainder with a divisor of zero"
            ),
            UnresolvableConstant::new(
                global!(&index, "cc"),
                "Attempt to calculate the remainder with a divisor of zero"
            ),
            UnresolvableConstant::new(
                global!(&index, "dd"),
                "Attempt to calculate the remainder with a divisor of zero"
            ),
        ],
        unresolvable
    );

    // AND the invalid real divisions are unresolved (= Binary Expressions)
    assert!(find_constant_value(&index, "a").unwrap().is_binary_expression());

    assert!(find_constant_value(&index, "aa").unwrap().is_binary_expression());
    assert!(find_constant_value(&index, "bb").unwrap().is_binary_expression());
    assert!(find_constant_value(&index, "cc").unwrap().is_binary_expression());
    assert!(find_constant_value(&index, "dd").unwrap().is_binary_expression());
}

#[test]
fn const_references_not_function_with_signed_ints() {
    // GIVEN some bit-functions used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            _0x00ff : INT := 16#00FF;   // 255
        END_VAR

        VAR_GLOBAL CONSTANT
            a : INT := INT#16#55;       // 85;
            aa : INT := WORD#16#FFAB;   // -85, the value that an INT keeps of 65451
            b : INT := a AND _0x00ff;   // 85
            c : INT := a OR _0x00ff;    // 255
            d : INT := a XOR _0x00ff;   // 170
            e : INT := NOT a;           // -86
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN everything got resolved
    debug_assert_eq!(EMPTY, unresolvable);
    // AND the index should have literal values
    debug_assert_eq!(&create_int_literal(85), find_constant_value(&index, "a").unwrap());
    debug_assert_eq!(&create_int_literal(-85), find_constant_value(&index, "aa").unwrap());
    debug_assert_eq!(&create_int_literal(85), find_constant_value(&index, "b").unwrap());
    debug_assert_eq!(&create_int_literal(255), find_constant_value(&index, "c").unwrap());
    debug_assert_eq!(&create_int_literal(170), find_constant_value(&index, "d").unwrap());
    debug_assert_eq!(&create_int_literal(-86), find_constant_value(&index, "e").unwrap());
}

#[test]
fn not_of_an_unsigned_operand_is_a_value_of_the_type_of_the_operand() {
    // GIVEN NOT on operands of unsigned types, of signed types and on untyped literals
    let (_, index) = index(
        "TYPE MyByte : BYTE; END_TYPE
        VAR_GLOBAL CONSTANT
            cu : USINT := 200;
            typed_literal : LINT := NOT BYTE#0;
            constant : LINT := NOT cu;
            expression : LINT := NOT (WORD#1 + BYTE#2);
            operand : LINT := (NOT BYTE#0) + 1;
            twice : LINT := NOT NOT BYTE#1;
            untyped_literal : LINT := NOT 0;
            signed_literal : LINT := NOT INT#0;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the unsigned operands invert the bits of their type only, the other operands invert all bits
    debug_assert_eq!(EMPTY, unresolvable);
    let value = |name| find_constant_value(&index, name).and_then(AstNode::get_literal_integer_value);
    assert_eq!(Some(255), value("typed_literal"));
    assert_eq!(Some(55), value("constant"));
    assert_eq!(Some(65532), value("expression"));
    assert_eq!(Some(256), value("operand"));
    assert_eq!(Some(1), value("twice"));
    assert_eq!(Some(-1), value("untyped_literal"));
    assert_eq!(Some(-1), value("signed_literal"));
}

#[test]
fn only_the_last_operation_cuts_a_negative_result_of_unsigned_operands() {
    // GIVEN variables with negative results of unsigned operands, as the last operation and as an operand of
    // another operation
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            five : UDINT := 5;
            ten : UDINT := 10;
        END_VAR

        VAR_GLOBAL
            last : LINT := five - ten;
            parenthesized : LINT := (five - ten);
            operand : LINT := five - ten + 20;
            parenthesized_operand : LINT := (five - ten + ten) / 5;
            negated : LINT := -(five - ten);
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the last operation has the value of its type, an operand keeps its mathematical value
    debug_assert_eq!(EMPTY, unresolvable);
    let value = |name| find_constant_value(&index, name).and_then(AstNode::get_literal_integer_value);
    assert_eq!(Some(4294967291), value("last"));
    assert_eq!(Some(4294967291), value("parenthesized"));
    assert_eq!(Some(15), value("operand"));
    assert_eq!(Some(1), value("parenthesized_operand"));
    assert_eq!(Some(5), value("negated"));
}

#[test]
fn constant_of_a_subrange_type_is_cut_to_the_base_type() {
    // GIVEN constants of subrange types with values that the base type does not hold
    let (_, index) = index(
        "TYPE Percent : SINT(-100..100); END_TYPE
        VAR_GLOBAL CONSTANT
            named : Percent := 300;
            anonymous : USINT(0..200) := 16#1FF;
            reads_named : DINT := named;
            reads_anonymous : DINT := anonymous;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the constants and their readers have the value that the base type keeps
    debug_assert_eq!(EMPTY, unresolvable);
    let value = |name| find_constant_value(&index, name).and_then(AstNode::get_literal_integer_value);
    assert_eq!(Some(44), value("named"));
    assert_eq!(Some(255), value("anonymous"));
    assert_eq!(Some(44), value("reads_named"));
    assert_eq!(Some(255), value("reads_anonymous"));
}

#[test]
fn bound_of_a_subrange_has_the_value_of_the_base_type() {
    // GIVEN a subrange with bounds that are constants with values that a DINT does not hold
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            lowest : LINT := -4294967296;
            highest : LINT := 4294967296;
        END_VAR
        TYPE Wide : LINT(lowest..highest + 1); END_TYPE
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN the bounds have the values of the constants
    debug_assert_eq!(EMPTY, unresolvable);
    let DataTypeInformation::SubRange { sub_range, .. } = index.get_type_information_or_void("Wide") else {
        panic!("expected a subrange");
    };
    assert_eq!(Ok(-4294967296), sub_range.start.as_int_value(&index));
    assert_eq!(Ok(4294967297), sub_range.end.as_int_value(&index));
}

#[test]
fn const_references_to_bool_compile_time_evaluation() {
    // GIVEN some BOOL index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            x : BOOL := TRUE;
            y : BOOL := FALSE;
            z : BOOL := y;
        END_VAR

        VAR_GLOBAL CONSTANT
            a : BOOL := x;
            b : BOOL := y OR NOT y;
            c : BOOL := z AND NOT z;
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,and c got their correct initial-literals
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(find_constant_value(&index, "a"), Some(&create_bool_literal(true)));
    debug_assert_eq!(find_constant_value(&index, "b"), Some(&create_bool_literal(true)));
    debug_assert_eq!(find_constant_value(&index, "c"), Some(&create_bool_literal(false)));
}

#[test]
fn boolean_short_circuit_avoids_unreachable_rhs_evaluation() {
    // GIVEN const initializers whose RHS would crash const-eval (div-by-zero)
    // but whose LHS already determines the result for boolean AND/OR/AND_THEN/OR_ELSE.
    // Before the short-circuit fast path was introduced, `(1 / 0) = 0` on the RHS
    // would surface as "Attempt to divide by zero" even though the operand is unreachable.
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            zero : INT := 0;
            t : BOOL := TRUE;
            f : BOOL := FALSE;
        END_VAR

        VAR_GLOBAL CONSTANT
            and_short    : BOOL := f AND ((1 / zero) = 0);
            or_short     : BOOL := t OR  ((1 / zero) = 0);
            and_then_short : BOOL := f AND_THEN ((1 / zero) = 0);
            or_else_short  : BOOL := t OR_ELSE  ((1 / zero) = 0);
        END_VAR
        ",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN none of the four globals trip the div-by-zero on the unreachable side
    debug_assert_eq!(EMPTY, unresolvable);
    debug_assert_eq!(find_constant_value(&index, "and_short"), Some(&create_bool_literal(false)));
    debug_assert_eq!(find_constant_value(&index, "or_short"), Some(&create_bool_literal(true)));
    debug_assert_eq!(find_constant_value(&index, "and_then_short"), Some(&create_bool_literal(false)));
    debug_assert_eq!(find_constant_value(&index, "or_else_short"), Some(&create_bool_literal(true)));
}

#[test]
fn not_evaluatable_consts_are_reported() {
    // GIVEN some BOOL index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            a : INT := 1;
            b : INT := a;
            c : INT;
            d : INT := c;
        END_VAR",
    );

    // WHEN compile-time evaluation is applied
    let (_, unresolvable) = evaluate_constants(index);

    // THEN d can still be evaluated, c = 0
    debug_assert_eq!(unresolvable, vec![] as Vec<UnresolvableConstant>);
}

#[test]
fn evaluating_constants_can_handle_recursion() {
    // GIVEN some BOOL index used as initializers
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            a : INT := d;
            b : INT := a;
            c : INT := b;
            d : INT := a;

            aa : INT := 4;
            bb : INT := aa;
        END_VAR",
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN a,b,c,d could not be resolved (ciruclar dependency)
    debug_assert_eq!(
        vec![
            UnresolvableConstant::incomplete_initialzation(&global!(index, "a")),
            UnresolvableConstant::incomplete_initialzation(&global!(index, "b")),
            UnresolvableConstant::incomplete_initialzation(&global!(index, "c")),
            UnresolvableConstant::incomplete_initialzation(&global!(index, "d")),
        ],
        unresolvable
    );
    // AND aa and bb where resolved correctly
    debug_assert_eq!(find_constant_value(&index, "aa"), Some(&create_int_literal(4)));
    debug_assert_eq!(find_constant_value(&index, "bb"), Some(&create_int_literal(4)));
}

#[test]
fn const_string_initializers_should_be_converted() {
    // GIVEN some STRING constants used as initializers
    let (_, index) = index(
        r#"VAR_GLOBAL CONSTANT
            a : STRING := 'Hello';
            b : WSTRING := "World";
        END_VAR

        VAR_GLOBAL CONSTANT
            aa : STRING := b;
            bb : WSTRING := a;
        END_VAR
        "#,
    );

    // WHEN compile-time evaluation is applied
    let (index, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);

    // AND the globals should have gotten their values

    debug_assert_eq!(find_constant_value(&index, "aa"), Some(create_string_literal("World", false)));
    debug_assert_eq!(find_constant_value(&index, "bb"), Some(create_string_literal("Hello", true)));
}

#[test]
fn const_lreal_initializers_should_be_resolved_correctly() {
    // GIVEN some STRING constants used as initializers
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        r#"
        VAR_GLOBAL CONSTANT
            clreal : LREAL := 3.1415;
        END_VAR

        VAR_GLOBAL CONSTANT
            tau : LREAL := 2 * clreal;
        END_VAR
        "#,
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    let annotations = annotate_with_ids(&parse_result, &mut index, id_provider);
    let (index, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);

    // AND the globals should have gotten their values
    debug_assert_eq!(find_constant_value(&index, "tau"), Some(create_real_literal("6.283".parse().unwrap())));

    //AND the type is correctly associated
    let i = index.find_global_variable("tau").unwrap().initial_value.unwrap();
    assert_eq!(index.get_const_expressions().find_expression_target_type(&i).unwrap(), "LREAL");

    assert_eq!(
        annotations.get_type(index.get_const_expressions().get_constant_statement(&i).unwrap(), &index),
        index.find_effective_type_by_name("LREAL")
    );
}

#[test]
fn array_size_from_constant() {
    // GIVEN some an array with const-expr -dimensions
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        r#"
        PROGRAM aaa
            VAR CONSTANT
                a : INT := 3;
                b : INT := 7;
            END_VAR

            VAR
                arr : ARRAY[a..b] OF BYTE;
            END_VAR
        END_PROGRAM
       "#,
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    annotate_with_ids(&parse_result, &mut index, id_provider);
    let (_, unresolvable) = evaluate_constants(index);

    debug_assert_eq!(EMPTY, unresolvable);
}

#[test]
fn array_literals_type_resolving() {
    // GIVEN some STRING constants used as initializers
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        r#"
        VAR_GLOBAL CONSTANT
            a : ARRAY[0..5] OF BYTE := [1,2,3,4];
        END_VAR
       "#,
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    let annotations = annotate_with_ids(&parse_result, &mut index, id_provider);
    let (index, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);

    let a = index.find_global_variable("a").unwrap();
    let i = a.initial_value.unwrap();
    assert_eq!(
        index.get_const_expressions().find_expression_target_type(&i),
        Some(index.find_global_variable("a").unwrap().get_type_name())
    );

    // AND the array-literals types are associated correctly
    if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) =
        parse_result.global_vars[0].variables[0].initializer.as_ref().unwrap().get_stmt()
    {
        if let AstStatement::ExpressionList(expressions) = elements.as_ref().get_stmt() {
            for ele in expressions.iter() {
                assert_eq!(annotations.get_type_hint(ele, &index), index.find_effective_type_by_name("BYTE"));
            }
        } else {
            unreachable!();
        }
    } else {
        unreachable!();
    }

    assert_eq!(
        annotations.get_type_hint(index.get_const_expressions().get_constant_statement(&i).unwrap(), &index),
        index.find_effective_type_by_name(a.get_type_name())
    );
}

#[test]
fn nested_array_literals_type_resolving() {
    // GIVEN a multi-nested Array Type with an initializer
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        r#"
        VAR_GLOBAL CONSTANT
            a : ARRAY[0..1] OF ARRAY[0..1] OF BYTE  := [[1,2],[3,4]];
        END_VAR
       "#,
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    let annotations = annotate_with_ids(&parse_result, &mut index, id_provider);
    let (index, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);

    //AND the type is correctly associated
    let a = index.find_global_variable("a").unwrap();
    let i = a.initial_value.unwrap();
    assert_eq!(
        index.get_const_expressions().find_expression_target_type(&i),
        Some(index.find_global_variable("a").unwrap().get_type_name())
    );
    //check the initializer's type
    let initializer = index.get_const_expressions().get_constant_statement(&i).unwrap();
    assert_eq!(
        annotations.get_type_hint(initializer, &index),
        index.find_effective_type_by_name(a.get_type_name())
    );

    //check the initializer's array-element's types
    if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(e) })) = initializer.get_stmt() {
        if let Some(DataTypeInformation::Array { inner_type_name, .. }) =
            index.find_effective_type_by_name(a.get_type_name()).map(|t| t.get_type_information())
        {
            //check the type of the expression-list has the same type as the variable itself
            /*assert_eq!(
                annotations.get_type_hint(e, &index),
                index.find_type(a.get_type_name())
            );*/

            // check if the array's elements have the array's inner type
            for ele in AstNode::get_as_list(e) {
                let element_hint = annotations.get_type_hint(ele, &index).unwrap();
                assert_eq!(Some(element_hint), index.find_effective_type_by_name(inner_type_name))
            }
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }
}

#[test]
fn nested_array_literals_multiplied_statement_type_resolving() {
    // GIVEN a multi-nested Array Type with an initializer
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        r#"
        VAR_GLOBAL CONSTANT
            a : ARRAY[0..1] OF ARRAY[0..1] OF BYTE  := [[2(2)],[2(3)]];
        END_VAR
       "#,
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    let annotations = annotate_with_ids(&parse_result, &mut index, id_provider);
    let (index, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);

    //AND the type is correctly associated
    let a = index.find_global_variable("a").unwrap();
    let i = a.initial_value.unwrap();
    assert_eq!(
        index.get_const_expressions().find_expression_target_type(&i),
        Some(index.find_global_variable("a").unwrap().get_type_name())
    );
    //check the initializer's type
    let initializer = index.get_const_expressions().get_constant_statement(&i).unwrap();

    assert_eq!(
        annotations.get_type_hint(initializer, &index),
        index.find_effective_type_by_name(a.get_type_name())
    );

    //check the initializer's array-element's types
    // [[2(2)],[2(3)]]
    if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(outer_expression_list) })) =
        initializer.get_stmt()
    {
        // outer_expression_list = [2(2)],[2(3)]
        if let Some(DataTypeInformation::Array { inner_type_name: array_of_byte, .. }) =
            index.find_effective_type_by_name(a.get_type_name()).map(|t| t.get_type_information())
        {
            //check the type of the expression-list has the same type as the variable itself
            assert_eq!(
                annotations.get_type_hint(outer_expression_list, &index),
                index.find_effective_type_by_name(a.get_type_name())
            );

            // check if the array's elements have the array's inner type
            for inner_array in AstNode::get_as_list(outer_expression_list) {
                // [2(2)]
                let element_hint = annotations.get_type_hint(inner_array, &index).unwrap();
                assert_eq!(Some(element_hint), index.find_effective_type_by_name(array_of_byte));

                //check if the inner array statement's also got the type-annotations

                if let AstStatement::Literal(AstLiteral::Array(Array {
                    elements: Some(inner_multiplied_stmt),
                })) = inner_array.get_stmt()
                {
                    // inner_multiplied_stmt = 2(2)
                    for inner_multiplied_stmt in AstNode::get_as_list(inner_multiplied_stmt) {
                        if let AstStatement::MultipliedStatement(data) = inner_multiplied_stmt.get_stmt() {
                            //check if the inner thing really got the BYTE hint
                            // multiplied-element = 2
                            assert_eq!(
                                annotations.get_type_hint(data.element.as_ref(), &index),
                                index.find_effective_type_by_name("BYTE")
                            );
                        } else {
                            unreachable!()
                        }
                    }
                } else {
                    unreachable!()
                }
            }
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }
}

#[test]
fn function_block_initializers_constant_resolved_in_assignment() {
    // GIVEN a multi-nested Array Type with an initializer
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        "FUNCTION_BLOCK TON
            VAR_OUTPUT
                a : INT;
                b : INT;
            END_VAR
            END_FUNCTION_BLOCK

        PROGRAM main

        VAR CONSTANT
            TEN : INT := 10;
        END_VAR
        VAR
            struct1 : TON := (a := 10, b := TEN + 7);
            struct2 : TON := (b := 10, a := TEN + 7);
        END_VAR
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    annotate_with_ids(&parse_result, &mut index, id_provider);
    let (_, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);
}

#[test]
fn contants_in_case_statements_resolved() {
    let id_provider = IdProvider::default();
    let (parse_result, mut index) = index_with_ids(
        "
        PROGRAM main
            VAR
                DAYS_IN_MONTH : DINT;
            END_VAR
            VAR CONSTANT
                SIXTY : DINT := 60;
            END_VAR
            CASE DAYS_IN_MONTH OF
              32..SIXTY :   DAYS_IN_MONTH := 29;
              (SIXTY    + 2)..70 :  DAYS_IN_MONTH := 30;
            ELSE
              DAYS_IN_MONTH := 31;
            END_CASE;
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    // WHEN compile-time evaluation is applied
    // AND types are resolved
    annotate_with_ids(&parse_result, &mut index, id_provider);
    let (_, unresolvable) = evaluate_constants(index);

    // THEN all should be resolved
    debug_assert_eq!(EMPTY, unresolvable);

    // DONE in Codegen tests:
    // AND the first case should be 32..60
    // AND the second case should be 62..70
}

#[test]
fn default_values_are_transitive_for_range_types() {
    // GIVEN a range type that inherits the default value from its referenced type
    let src = codegen(
        "
        TYPE MyINT : INT := 7; END_TYPE

        TYPE MyRange : MyINT(1..10); END_TYPE

        VAR_GLOBAL
            a : MyINT;
            b : MyRange;
        END_VAR

        VAR_GLOBAL CONSTANT
            aa : MyINT;
            bb : MyRange;
            cc : INT := bb + aa;
        END_VAR
        ",
    );

    // THEN we expect the default value to be considered transitively
    // a & b should be 7, cc should be 14
    filtered_assert_snapshot!(src);
}

#[test]
fn uninitialized_array_constants_with_pending_type_default_stay_unresolved() {
    let (_, index) = index(
        "
        TYPE arr_t : ARRAY[1..2] OF INT := [b, 2]; END_TYPE

        VAR_GLOBAL CONSTANT
            a : arr_t;
            b : INT := c;
            c : INT := b;
        END_VAR
        ",
    );

    let (index, unresolvable) = evaluate_constants(index);

    let a = index.get_const_expressions().find_const_expression(&global!(index, "a"));
    let unique_reasons =
        unresolvable.iter().map(UnresolvableConstant::get_reason).collect::<std::collections::BTreeSet<_>>();

    insta::assert_snapshot!(format!("a = {a:#?}\nunique_reasons = {unique_reasons:#?}"), @r#"
    a = Some(
        Unresolved {
            statement: DefaultValue,
            scope: None,
            lhs: Some(
                "a",
            ),
        },
    )
    unique_reasons = {
        Some(
            "Incomplete initialization - cannot evaluate const expressions",
        ),
    }
    "#);
}

#[test]
fn floating_point_type_casting_of_valid_types_is_resolvable() {
    let (_, index) = index(
        "VAR_GLOBAL CONSTANT
            a : REAL  :=       7 / 2;
            b : REAL  :=  REAL#7 / 2;
            c : REAL  := LREAL#7 / 2;

            d : LREAL :=       7 / 2;
            e : LREAL :=  REAL#7 / 2;
            f : LREAL := LREAL#7 / 2;

            g : LREAL := LREAL#7.0 / 2.0;
            h : LREAL := LREAL#7.0 / 2.0;
        END_VAR
       ",
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 0);
}

#[test]
fn floating_point_type_casting_of_invalid_types_is_unresolvable() {
    let (_, index) = index(
        r#"
        VAR_GLOBAL CONSTANT
            a : STRING := REAL#'abc';
            b : STRING := REAL#"abc";
        END_VAR
       "#,
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 2);
    assert_eq!(
        unresolvable[0].get_reason(),
        Some(r#"Expected floating point type, got: Some(LiteralString { value: "abc", is_wide: false })"#)
    );
    assert_eq!(
        unresolvable[1].get_reason(),
        Some(r#"Expected floating point type, got: Some(LiteralString { value: "abc", is_wide: true })"#)
    );
}

#[test]
fn ref_initializer_is_marked_as_resolve_later() {
    let (_, index) = index(
        r#"
        FUNCTION_BLOCK foo
        VAR
            s : STRING;
            ps: REF_TO STRING := REF(s);
        END_VAR
        END_FUNCTION_BLOCK
       "#,
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 1);
    assert_eq!(unresolvable[0].get_reason(), Some(r#"Try to re-resolve during codegen"#));

    let Some(UnresolvableKind::Address(ref init)) = unresolvable[0].kind else { panic!() };

    assert_eq!(init.scope, Some("foo".into()));
    assert_eq!(init.lhs, Some("ps".into()));
    assert_eq!(init.target_type_name, Some("__foo_ps".to_string()));
}

#[test]
fn adr_initializer_is_marked_as_resolve_later() {
    let (_, index) = index(
        r#"
        VAR_GLOBAL
            s : STRING;
        END_VAR

        PROGRAM foo
        VAR
            ps: REF_TO STRING := ADR(s);
        END_VAR
        END_PROGRAM
       "#,
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 1);
    assert_eq!(unresolvable[0].get_reason(), Some(r#"Try to re-resolve during codegen"#));

    let Some(UnresolvableKind::Address(ref init)) = unresolvable[0].kind else { panic!() };

    assert_eq!(init.scope, Some("foo".into()));
    assert_eq!(init.lhs, Some("ps".into()));
    assert_eq!(init.target_type_name, Some("__foo_ps".to_string()));
}

#[test]
fn alias_initializer_is_marked_as_resolve_later() {
    let (_, index) = index(
        r#"
        VAR_GLOBAL
            gs : STRING;
        END_VAR

        PROGRAM foo
        VAR
            s : STRING;
            ps1 AT s : STRING;
            ps2 AT gs : STRING;
        END_VAR
        END_PROGRAM
       "#,
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 2);
    assert_eq!(unresolvable[0].get_reason(), Some(r#"Try to re-resolve during codegen"#));
    assert_eq!(unresolvable[1].get_reason(), Some(r#"Try to re-resolve during codegen"#));

    let Some(UnresolvableKind::Address(ref init)) = unresolvable[0].kind else { panic!() };

    assert_eq!(init.scope, Some("foo".into()));
    assert_eq!(init.lhs, Some("ps1".into()));
    assert_eq!(init.target_type_name, Some("__foo_ps1".to_string()));

    let Some(UnresolvableKind::Address(ref init)) = unresolvable[1].kind else { panic!() };

    assert_eq!(init.scope, Some("foo".into()));
    assert_eq!(init.lhs, Some("ps2".into()));
    assert_eq!(init.target_type_name, Some("__foo_ps2".to_string()));
}

#[test]
fn reference_to_initializer_is_marked_as_resolve_later() {
    let (_, index) = index(
        r#"
        VAR_GLOBAL
            s : STRING;
        END_VAR

        PROGRAM foo
        VAR
            ps : REFERENCE TO STRING := REF(s);
        END_VAR
        END_PROGRAM
       "#,
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 1);
    assert_eq!(unresolvable[0].get_reason(), Some(r#"Try to re-resolve during codegen"#));

    let Some(UnresolvableKind::Address(ref init)) = unresolvable[0].kind else { panic!() };

    assert_eq!(init.scope, Some("foo".into()));
    assert_eq!(init.lhs, Some("ps".into()));
    assert_eq!(init.target_type_name, Some("__foo_ps".to_string()));
}

#[test]
fn leading_unary_plus_in_global_const_reference_is_resolvable() {
    let (_, index) = index(
        r#"
        VAR_GLOBAL CONSTANT g1 : INT ; END_VAR

        PROGRAM exp
        VAR
            x : INT := +g1;
        END_VAR
       "#,
    );

    let (_, unresolvable) = evaluate_constants(index);
    assert_eq!(unresolvable.len(), 0);
}
