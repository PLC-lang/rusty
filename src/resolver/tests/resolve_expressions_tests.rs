use core::panic;

use insta::{assert_debug_snapshot, assert_snapshot};
use plc_ast::{
    ast::{
        flatten_expression_list, Allocation, Assignment, AstNode, AstStatement, BinaryExpression,
        CallStatement, CompilationUnit, DataType, DirectAccess, MultipliedStatement, Pou, RangeStatement,
        ReferenceAccess, ReferenceExpr, UnaryExpression, UserTypeDeclaration,
    },
    control_statements::{AstControlStatement, CaseStatement, IfStatement},
    literals::{Array, AstLiteral},
    provider::IdProvider,
};
use plc_source::source_location::SourceLocation;
use pretty_assertions::assert_eq;

use crate::{
    index::{ArgumentType, Index, VariableType},
    resolver::{AnnotationMap, AnnotationMapImpl, StatementAnnotation, TypeAnnotator},
    test_utils::tests::{annotate_with_ids, index_with_ids},
    typesystem::{
        DataTypeInformation, Dimension, TypeSize, BOOL_TYPE, BYTE_TYPE, DINT_TYPE, DWORD_TYPE, INT_TYPE,
        LINT_TYPE, LREAL_TYPE, REAL_TYPE, SINT_TYPE, UDINT_TYPE, UINT_TYPE, USINT_TYPE, VOID_TYPE, WORD_TYPE,
    },
};

#[macro_export]
macro_rules! assert_type_and_hint {
    ($annotations:expr, $index:expr, $stmt:expr, $expected_type:expr, $expected_type_hint:expr) => {
        assert_eq!(
            (
                $crate::resolver::AnnotationMap::get_type($annotations, $stmt, $index),
                $crate::resolver::AnnotationMap::get_type_hint($annotations, $stmt, $index),
            ),
            ($index.get_type($expected_type).ok(), $expected_type_hint.and_then(|n| $index.get_type(n).ok()))
        );
    };
}
#[test]
fn binary_expressions_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            1 + 2;
            1 + 2000;
            2147483648 + 1;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["DINT", "DINT", "LINT"];

    let types: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(expected_types, types);
}

#[test]
fn cast_expressions_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a : SINT; END_VAR
            BYTE#7;
            INT#a;
            UINT#7;
            DWORD#7;
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    assert_type_and_hint!(&annotations, &index, &statements[0], BYTE_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[1], INT_TYPE, None);
    let AstNode {
        stmt: AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(target), .. }),
        ..
    } = &statements[1]
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, target.as_ref(), SINT_TYPE, None);

    assert_type_and_hint!(&annotations, &index, &statements[2], UINT_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[3], DWORD_TYPE, None);
}

#[test]
fn cast_expression_literals_get_casted_types() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            INT#16#FFFF;
            WORD#16#FFFF;
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    {
        assert_type_and_hint!(&annotations, &index, &statements[0], INT_TYPE, None);
        let AstNode {
            stmt: AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(target), .. }),
            ..
        } = &statements[0]
        else {
            unreachable!()
        };
        let t = target.as_ref();
        assert_eq!(
            format!("{:#?}", AstNode::new_integer(0xFFFF, 0, SourceLocation::internal())),
            format!("{t:#?}")
        );
        assert_type_and_hint!(&annotations, &index, target.as_ref(), INT_TYPE, None);
    }
    {
        assert_type_and_hint!(&annotations, &index, &statements[1], WORD_TYPE, None);
        let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(target), .. }) =
            &statements[1].get_stmt()
        else {
            unreachable!()
        };
        let t = target.as_ref();
        assert_eq!(
            format!("{:#?}", AstNode::new_integer(0xFFFF, 0, SourceLocation::internal())),
            format!("{t:#?}")
        );
        assert_type_and_hint!(&annotations, &index, target.as_ref(), WORD_TYPE, None);
    }
}

#[test]
fn cast_expressions_of_enum_with_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRs
            MyEnum#a;
            MyEnum#b;
        END_PROGRAM
        TYPE MyEnum : (a,b,c); END_TYPE
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    assert_type_and_hint!(&annotations, &index, &statements[0], "MyEnum", None);
    assert_type_and_hint!(&annotations, &index, &statements[1], "MyEnum", None);

    let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(access), .. }) =
        &statements[0].get_stmt()
    else {
        unreachable!()
    };
    assert_eq!(
        annotations.get(access),
        Some(&StatementAnnotation::Variable {
            resulting_type: "MyEnum".to_string(),
            qualified_name: "MyEnum.a".to_string(),
            constant: true,
            argument_type: ArgumentType::ByVal(VariableType::Global),
            auto_deref: None,
        })
    );

    let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(access), .. }) =
        &statements[1].get_stmt()
    else {
        unreachable!()
    };
    assert_eq!(
        annotations.get(access),
        Some(&StatementAnnotation::Variable {
            resulting_type: "MyEnum".to_string(),
            qualified_name: "MyEnum.b".to_string(),
            constant: true,
            argument_type: ArgumentType::ByVal(VariableType::Global),
            auto_deref: None,
        })
    );
}

#[test]
fn cast_base_resolves_to_enum_type_before_same_named_variant() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "TYPE Status : (Ok, Error); END_TYPE
        TYPE Error : (NoError, Timeout); END_TYPE
        PROGRAM PRs
            Error#Timeout;
        END_PROGRAM
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statement = &unit.implementations[0].statements[0];
    assert_type_and_hint!(&annotations, &index, statement, "Error", None);

    let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(access), base }) =
        statement.get_stmt()
    else {
        unreachable!()
    };
    assert_eq!(
        annotations.get(base.as_deref().unwrap()),
        Some(&StatementAnnotation::Type { type_name: "Error".to_string() })
    );
    assert_eq!(
        annotations.get(access),
        Some(&StatementAnnotation::Variable {
            resulting_type: "Error".to_string(),
            qualified_name: "Error.Timeout".to_string(),
            constant: true,
            argument_type: ArgumentType::ByVal(VariableType::Global),
            auto_deref: None,
        })
    );
}

#[test]
fn member_base_resolves_to_enum_type_before_same_named_variant() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "TYPE Status : (Ok, Error); END_TYPE
        TYPE Error : (NoError, Timeout); END_TYPE
        TYPE Rec : STRUCT Timeout : DINT; END_STRUCT END_TYPE
        PROGRAM PRs
            Error.Timeout;
        END_PROGRAM
        PROGRAM PRv
        VAR
            Error : Rec;
        END_VAR
            Error.Timeout;
        END_PROGRAM
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let resolve = |statement: &AstNode| {
        let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Member(member), base }) =
            statement.get_stmt()
        else {
            unreachable!()
        };
        (annotations.get(base.as_deref().unwrap()).cloned(), annotations.get_type(member, &index).cloned())
    };

    // The variant `Status.Error` does not hide the enum type `Error`
    let (base, member) = resolve(&unit.implementations[0].statements[0]);
    assert_eq!(base, Some(StatementAnnotation::Type { type_name: "Error".to_string() }));
    assert_eq!(member.map(|it| it.get_name().to_string()), Some("Error".to_string()));

    // A variable named `Error` still hides the enum type
    let (base, member) = resolve(&unit.implementations[1].statements[0]);
    assert!(
        matches!(base, Some(StatementAnnotation::Variable { qualified_name, .. }) if qualified_name == "PRv.Error")
    );
    assert_eq!(member.map(|it| it.get_name().to_string()), Some(DINT_TYPE.to_string()));
}

#[test]
fn cast_expressions_of_enum_with_direct_access_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRs
            MyEnum#a.1;
            MyEnum#a.%W1;
        END_PROGRAM
        TYPE MyEnum : (a,b,c); END_TYPE
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    assert_type_and_hint!(&annotations, &index, &statements[0], BOOL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[1], WORD_TYPE, None);
}

#[test]
fn direct_access_using_enum_values_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRs
            VAR
                x : INT;
            END_VAR

            x.%XBIT01;
            x.%XBIT02;
            x.BIT01;
            x.BIT02;
        END_PROGRAM
        TYPE MyEnum : (BIT01:=0,BIT02,BIT03); END_TYPE
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    assert_type_and_hint!(&annotations, &index, &statements[0], BOOL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[1], BOOL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[2], VOID_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[3], VOID_TYPE, None);
}

#[test]
fn binary_expressions_resolves_types_for_mixed_signed_ints() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a : INT; END_VAR
            a + UINT#7;
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    if let AstNode { stmt: AstStatement::BinaryExpression(BinaryExpression { left, right, .. }), .. } =
        &statements[0]
    {
        assert_type_and_hint!(&annotations, &index, left, INT_TYPE, Some(DINT_TYPE));
        assert_type_and_hint!(&annotations, &index, right, UINT_TYPE, Some(DINT_TYPE));
        assert_type_and_hint!(&annotations, &index, &statements[0], DINT_TYPE, None);
    } else {
        unreachable!()
    }
}

#[test]
#[ignore = "Types on builtin types are not correctly annotated"]
fn expt_binary_expression() {
    fn get_params(stmt: &AstNode) -> (&AstNode, &AstNode) {
        if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt {
            if let &[left, right] = flatten_expression_list(parameters.as_ref().as_ref().unwrap()).as_slice()
            {
                return (left, right);
            }
        }
        panic!("could not deconstruct call")
    }

    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM PRG
            VAR
                a,b : DINT;
                c,d : REAL;
                e,f : LREAL;
            END_VAR
            //DINTS
            a ** b; //DINT * DINT -> hint : DINT * DINT result DINT
            a ** d; //DINT * REAL -> hint : REAL * REAL result REAL
            a ** f; //DINT * LREAL -> hint : LREAL * LREAL result LREAL

            // REALS
            c ** b; //REAL * DINT -> hint : REAL * DINT result REAL
            c ** d; //REAL * REAL -> hint : REAL * REAL result REAL
            c ** f; //REAL * LREAL -> hint : LREAL * LREAL result LREAL

            // LREALS
            e ** b; //LREAL * DINT -> hint : REAL * DINT result REAL
            e ** d; //LREAL * REAL -> hint : LREAL * LREAL result LREAL
            e ** f; //LREAL * LREAL -> hint : LREAL * LREAL result LREAL
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    //DINT
    let (left, right) = get_params(&statements[0]);
    assert_type_and_hint!(&annotations, &index, left, DINT_TYPE, None);
    assert_type_and_hint!(&annotations, &index, right, DINT_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[0], DINT_TYPE, None);
    let (left, right) = get_params(&statements[1]);
    assert_type_and_hint!(&annotations, &index, left, DINT_TYPE, Some(REAL_TYPE));
    assert_type_and_hint!(&annotations, &index, right, REAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[1], REAL_TYPE, None);
    let (left, right) = get_params(&statements[2]);
    assert_type_and_hint!(&annotations, &index, left, DINT_TYPE, Some(LREAL_TYPE));
    assert_type_and_hint!(&annotations, &index, right, LREAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[2], LREAL_TYPE, None);

    //REAL
    let (left, right) = get_params(&statements[3]);
    assert_type_and_hint!(&annotations, &index, left, REAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, right, DINT_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[3], REAL_TYPE, None);
    let (left, right) = get_params(&statements[4]);
    assert_type_and_hint!(&annotations, &index, left, REAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, right, REAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[4], REAL_TYPE, None);
    let (left, right) = get_params(&statements[5]);
    assert_type_and_hint!(&annotations, &index, left, REAL_TYPE, Some(LREAL_TYPE));
    assert_type_and_hint!(&annotations, &index, right, LREAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[5], LREAL_TYPE, None);

    //LREAL
    let (left, right) = get_params(&statements[6]);
    assert_type_and_hint!(&annotations, &index, left, LREAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, right, DINT_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[6], LREAL_TYPE, None);
    let (left, right) = get_params(&statements[7]);
    assert_type_and_hint!(&annotations, &index, left, LREAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, right, REAL_TYPE, Some(LREAL_TYPE));
    assert_type_and_hint!(&annotations, &index, &statements[7], LREAL_TYPE, None);
    let (left, right) = get_params(&statements[8]);
    assert_type_and_hint!(&annotations, &index, left, LREAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, right, LREAL_TYPE, None);
    assert_type_and_hint!(&annotations, &index, &statements[8], LREAL_TYPE, None);
}

#[test]
fn binary_expressions_resolves_types_for_literals_directly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a : BYTE; END_VAR
            a := a + 7;
            a := 7;
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: addition, .. }), .. } = &statements[0]
    {
        // a + 7 --> DINT (BYTE hint)
        assert_type_and_hint!(&annotations, &index, addition, DINT_TYPE, Some(BYTE_TYPE));
        if let AstNode {
            stmt: AstStatement::BinaryExpression(BinaryExpression { left: a, right: seven, .. }),
            ..
        } = addition.as_ref()
        {
            // a --> BYTE (DINT hint)
            assert_type_and_hint!(&annotations, &index, a, BYTE_TYPE, Some(DINT_TYPE));
            // 7 --> DINT (no hint)
            assert_type_and_hint!(&annotations, &index, seven, DINT_TYPE, None);
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: seven, .. }), .. } = &statements[1] {
        assert_type_and_hint!(&annotations, &index, seven, DINT_TYPE, Some(BYTE_TYPE));
    } else {
        unreachable!()
    }
}

#[test]
fn addition_subtraction_expression_with_pointers_resolves_to_pointer_type() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a : REF_TO BYTE; b : BYTE; END_VAR
            a := REF(b) + 7;
            a := a + 7 + 1;
            a := 7 + REF(b);
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: addition, .. }), .. } = &statements[0]
    {
        assert_type_and_hint!(&annotations, &index, addition, "__POINTER_TO_BYTE", Some("__PRG_a"));
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: addition, .. }), .. } = &statements[1]
    {
        assert_type_and_hint!(&annotations, &index, addition, "__PRG_a", Some("__PRG_a"));
        if let AstNode { stmt: AstStatement::BinaryExpression(BinaryExpression { left, .. }), .. } =
            &**addition
        {
            assert_type_and_hint!(&annotations, &index, left, "__PRG_a", Some("__PRG_a"));
        }
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: addition, .. }), .. } = &statements[2]
    {
        assert_type_and_hint!(&annotations, &index, addition, "__POINTER_TO_BYTE", Some("__PRG_a"));
    }
}

#[test]
fn equality_with_pointers_is_bool() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a : REF_TO BYTE; b : BOOL; END_VAR
            b := a > 7;
            b := 0 = a;
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: addition, .. }), .. } = &statements[0]
    {
        assert_type_and_hint!(&annotations, &index, addition, BOOL_TYPE, Some(BOOL_TYPE));
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right: addition, .. }), .. } = &statements[1]
    {
        assert_type_and_hint!(&annotations, &index, addition, BOOL_TYPE, Some(BOOL_TYPE));
    }
}

#[test]
fn complex_expressions_resolves_types_for_literals_directly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR
                a : BYTE;
                b : SINT;
                c : INT;
            END_VAR
            a := ((b + USINT#7) - c);
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[0] {
        // ((b + USINT#7) - c)
        assert_type_and_hint!(&annotations, &index, right, DINT_TYPE, Some(BYTE_TYPE));

        let AstStatement::ParenExpression(right) = right.get_stmt() else { panic!() };
        if let AstNode {
            stmt: AstStatement::BinaryExpression(BinaryExpression { left, right: c, .. }), ..
        } = right.as_ref()
        {
            // c
            assert_type_and_hint!(&annotations, &index, c, INT_TYPE, Some(DINT_TYPE));
            // (b + USINT#7)
            assert_type_and_hint!(&annotations, &index, left, DINT_TYPE, Some(DINT_TYPE));

            let AstStatement::ParenExpression(left) = left.get_stmt() else { panic!() };
            if let AstNode {
                stmt: AstStatement::BinaryExpression(BinaryExpression { left: b, right: seven, .. }),
                ..
            } = left.as_ref()
            {
                //b
                assert_type_and_hint!(&annotations, &index, b, SINT_TYPE, Some(DINT_TYPE));
                // USINT#7
                assert_type_and_hint!(&annotations, &index, seven, USINT_TYPE, Some(DINT_TYPE));
            } else {
                unreachable!()
            }
        } else {
            unreachable!()
        }
        // 7 --> DINT (BYTE hint)
    } else {
        unreachable!()
    }
}

#[test]
fn parenthesized_expressions() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
              (1 + 2);
             ((1 + 2));
            (((1 + 2)));
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    fn peel_once(node: &AstNode) -> &AstNode {
        let AstStatement::ParenExpression(expr) = &node.stmt else { panic!("Expected ParenExpr") };
        expr.as_ref()
    }

    // (1 + 2)
    let statement = &unit.implementations[0].statements[0];
    assert!(statement.is_paren());
    assert_eq!("DINT", annotations.get_type_or_void(statement, &index).get_name());

    // ((1 + 2))
    let mut statement = &unit.implementations[0].statements[1];
    assert!(statement.is_paren());
    assert_eq!("DINT", annotations.get_type_or_void(statement, &index).get_name());
    statement = peel_once(statement);
    assert!(statement.is_paren());
    assert_eq!("DINT", annotations.get_type_or_void(statement, &index).get_name());

    // (((1 + 2)))
    let mut statement = &unit.implementations[0].statements[2];
    assert!(statement.is_paren());
    assert_eq!("DINT", annotations.get_type_or_void(statement, &index).get_name());
    statement = peel_once(statement);
    assert!(statement.is_paren());
    assert_eq!("DINT", annotations.get_type_or_void(statement, &index).get_name());
    statement = peel_once(statement);
    assert!(statement.is_paren());
    assert_eq!("DINT", annotations.get_type_or_void(statement, &index).get_name());
}

#[test]
fn parenthesized_expression_assignment() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM main
            VAR
                one : DINT;
                two : SINT;
            END_VAR

            one := (1 + 2); // ParenExpr should have a type (DINT) and a hint (DINT)
            two := (3 + 4); // ParenExpr should have a type (DINT) and a hint (SINT)
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    let one = &unit.implementations[0].statements[0];
    let AstStatement::Assignment(Assignment { right, .. }) = &one.stmt else { panic!() };
    assert!(&right.is_paren());
    assert_eq!(annotations.get_type(right, &index).unwrap().name, "DINT");
    assert_eq!(annotations.get_type_hint(right, &index).unwrap().name, "DINT");

    let two = &unit.implementations[0].statements[1];
    let AstStatement::Assignment(Assignment { right, .. }) = &two.stmt else { panic!() };
    assert!(&right.is_paren());
    assert_eq!(annotations.get_type(right, &index).unwrap().name, "DINT");
    assert_eq!(annotations.get_type_hint(right, &index).unwrap().name, "SINT");
}

#[test]
fn binary_expression_with_parenthesized_different_types() {
    // Regression test: Multiplying REAL by parenthesized INT expression should work
    // The parenthesized (b - c) expression should get proper type promotion to REAL
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM main
            VAR
                a : REAL;
                b : INT;
                c : INT;
                result : REAL;
            END_VAR

            result := (a) * (b - c);
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    // The assignment should resolve correctly
    let stmt = &unit.implementations[0].statements[0];
    let AstStatement::Assignment(Assignment { right, .. }) = &stmt.stmt else { panic!() };

    // The outer binary expression (a) * (b - c) should be REAL
    assert_eq!(annotations.get_type_or_void(right, &index).get_name(), "REAL");

    // Extract the binary expression
    let AstStatement::BinaryExpression(BinaryExpression { left, right: rhs, .. }) = right.get_stmt() else {
        panic!()
    };

    // left = (a), should be REAL
    assert!(left.is_paren());
    assert_eq!(annotations.get_type_or_void(left, &index).get_name(), "REAL");

    // right = (b - c), should have type DINT (result of INT - INT) but hint REAL for promotion
    assert!(rhs.is_paren());
    let rhs_type = annotations.get_type_or_void(rhs, &index);
    // The inner expression b - c is DINT, but it should be promotable to REAL
    assert!(rhs_type.get_name() == "DINT" || rhs_type.get_name() == "REAL");

    // Check that the right-hand side (b - c) has a type hint for promotion to REAL
    let rhs_hint = annotations.get_type_hint(rhs, &index);
    assert!(rhs_hint.is_some(), "Parenthesized expression (b - c) should have a type hint for promotion");
    assert_eq!(
        rhs_hint.unwrap().get_name(),
        "REAL",
        "Type hint should be REAL for promotion in REAL * (INT - INT)"
    );
}

#[test]
fn unary_expressions_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            NOT TRUE;
            -(2+3);
            -0.2;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["BOOL", "DINT", "REAL"];

    let types: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(expected_types, types);
}

#[test]
fn binary_expressions_resolves_types_with_floats() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            1 + 2.2;
            1.1 + 2000;
            2000.0 + 1.0;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = ["REAL", "REAL", "REAL"];
    for (i, s) in statements.iter().enumerate() {
        assert_eq!(expected_types[i], annotations.get_type_or_void(s, &index).get_name(), "{:#?}", s);
    }
}

#[test]
fn binary_expressions_resolves_types_with_float_comparisons() {
    //GIVEN some comparison expressions with floats
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a, b : REAL END_VAR
                a < b;
                a = b;
                a >= b;
        END_PROGRAM",
        id_provider.clone(),
    );

    //WHEN I annotate the code
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    //I want the expressions to be of type BOOL, the left and right of type REAL
    for s in statements.iter() {
        assert_type_and_hint!(&annotations, &index, s, BOOL_TYPE, None);

        if let AstNode {
            stmt: AstStatement::BinaryExpression(BinaryExpression { left, right, .. }), ..
        } = s
        {
            assert_type_and_hint!(&annotations, &index, left, REAL_TYPE, None);
            assert_type_and_hint!(&annotations, &index, right, REAL_TYPE, None);
        } else {
            unreachable!()
        }
    }
}

#[test]
fn binary_expressions_resolves_types_of_literals_with_float_comparisons() {
    //GIVEN some comparison expressions with floats
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
            VAR a : REAL END_VAR
                a < 1;
        END_PROGRAM",
        id_provider.clone(),
    );

    //WHEN I annotate the code
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    //I want the '1' to be treated as a real right away (no casting involved)
    for s in statements.iter() {
        assert_type_and_hint!(&annotations, &index, s, BOOL_TYPE, None);

        if let AstNode {
            stmt: AstStatement::BinaryExpression(BinaryExpression { left, right, .. }), ..
        } = s
        {
            assert_type_and_hint!(&annotations, &index, left, REAL_TYPE, None);
            assert_type_and_hint!(&annotations, &index, right, REAL_TYPE, None);
        } else {
            unreachable!()
        }
    }
}

#[test]
fn local_variables_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            VAR
                b : BYTE;
                w : WORD;
                dw : DWORD;
                lw : LWORD;
                si : SINT;
                usi : USINT;
                i : INT;
                ui : UINT;
                di : DINT;
                udi : UDINT;
                li : LINT;
                uli : ULINT;
            END_VAR

            b;
            w;
            dw;
            lw;
            si;
            usi;
            i;
            ui;
            di;
            udi;
            li;
            uli;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec![
        "BYTE", "WORD", "DWORD", "LWORD", "SINT", "USINT", "INT", "UINT", "DINT", "UDINT", "LINT", "ULINT",
    ];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn global_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        VAR_GLOBAL
            b : BYTE;
            w : WORD;
            dw : DWORD;
            lw : LWORD;
            si : SINT;
            usi : USINT;
            i : INT;
            ui : UINT;
            di : DINT;
            udi : UDINT;
            li : LINT;
            uli : ULINT;
        END_VAR

        PROGRAM PRG
            b;
            w;
            dw;
            lw;
            si;
            usi;
            i;
            ui;
            di;
            udi;
            li;
            uli;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec![
        "BYTE", "WORD", "DWORD", "LWORD", "SINT", "USINT", "INT", "UINT", "DINT", "UDINT", "LINT", "ULINT",
    ];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn global_initializers_resolves_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        VAR_GLOBAL
            b : BYTE := 0;
            w : WORD := 0;
            dw : DWORD := 0;
            lw : LWORD := 0;
            si : SINT := 0;
            usi : USINT := 0;
            i : INT := 0;
            ui : UINT := 0;
            di : DINT := 0;
            udi : UDINT := 0;
            li : LINT := 0;
            uli : ULINT := 0;
        END_VAR
        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements: Vec<&AstNode> =
        unit.global_vars[0].variables.iter().map(|it| it.initializer.as_ref().unwrap()).collect();

    let expected_types =
        vec!["DINT", "DINT", "DINT", "DINT", "DINT", "DINT", "DINT", "DINT", "DINT", "DINT", "DINT", "DINT"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn resolve_binary_expressions() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        VAR_GLOBAL
            b : BYTE;
            w : WORD;
            dw : DWORD;
            lw : LWORD;
            si : SINT;
            usi : USINT;
            i : INT;
            ui : UINT;
            di : DINT;
            udi : UDINT;
            li : LINT;
            uli : ULINT;
        END_VAR

        PROGRAM PRG
            b + b;
            b + w;
            b + dw;
            b + lw;
            b + si;
            b + usi;
            b + i;
            b + ui;
            b + di;
            b + udi;
            b + li;
            b + uli;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    // We expect promoted unsigned types to hold sign information
    let expected_types = vec![
        "BYTE", "WORD", "DWORD", "LWORD", "DINT", "UDINT", "DINT", "UDINT", "DINT", "UDINT", "LINT", "ULINT",
    ];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn unary_minus_types_by_operand_kind() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "TYPE SRU64 : ULINT(0..10); END_TYPE
        TYPE EU64 : ULINT (EA := 10, EB := 11); END_TYPE
        TYPE SRD : DINT(-10..10); END_TYPE
        PROGRAM PRG
        VAR
            a : USINT;
            b : BYTE;
            d : DINT;
            u : UDINT;
            dw : DWORD;
            ul : ULINT;
            r : REAL;
            t : TIME;
            dt : DATE;
            c : CHAR;
            bo : BOOL;
            su : SRU64;
            eu : EU64;
            sd : SRD;
        END_VAR
            -a;
            -b;
            -d;
            -u;
            -dw;
            -ul;
            -r;
            -t;
            -dt;
            -c;
            -bo;
            -su;
            -eu;
            -sd;
        END_PROGRAM",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    // (operand type, result type, operand hint): an integer is negated in a signed type that holds the
    // negation, a subrange or an enum like its base type; other types keep their type
    let expected = [
        ("USINT", DINT_TYPE, Some(DINT_TYPE)),
        ("BYTE", DINT_TYPE, Some(DINT_TYPE)),
        ("DINT", DINT_TYPE, None),
        ("UDINT", LINT_TYPE, Some(LINT_TYPE)),
        ("DWORD", LINT_TYPE, Some(LINT_TYPE)),
        ("ULINT", LINT_TYPE, Some(LINT_TYPE)),
        ("REAL", REAL_TYPE, None),
        ("TIME", "TIME", None),
        ("DATE", "DATE", None),
        ("CHAR", "CHAR", None),
        ("BOOL", BOOL_TYPE, None),
        ("SRU64", LINT_TYPE, Some(LINT_TYPE)),
        ("EU64", LINT_TYPE, Some(LINT_TYPE)),
        ("SRD", "SRD", None),
    ];
    for (statement, (operand_type, result_type, operand_hint)) in statements.iter().zip(expected) {
        let AstStatement::UnaryExpression(UnaryExpression { value, .. }) = statement.get_stmt() else {
            panic!("expected a unary expression, got {statement:?}");
        };
        assert_type_and_hint!(&annotations, &index, statement, result_type, None::<&str>);
        assert_type_and_hint!(&annotations, &index, value.as_ref(), operand_type, operand_hint);
    }
}

#[test]
fn untyped_integer_literal_takes_the_type_of_a_wide_operand() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        VAR_GLOBAL
            usi : USINT;
            udi : UDINT;
            uli : ULINT;
            dw : DWORD;
        END_VAR

        PROGRAM PRG
            udi / 2;
            2 / udi;
            uli MOD 3000000000;
            dw / 16#10;
            udi / -2;
            udi / 5000000000;
            udi + 16#FFFFFFFF;
            dw + 3000000000;
            udi + 5000000000000000000000;
            usi / 2;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types =
        vec!["UDINT", "UDINT", "ULINT", "DWORD", "DINT", "ULINT", "ULINT", "LWORD", "LINT", "DINT"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn necessary_promotions_should_be_type_hinted() {
    // GIVEN  BYTE + DINT, BYTE < DINT
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        VAR_GLOBAL
            b : BYTE;
            di : DINT;
       END_VAR

        PROGRAM PRG
            b + di;
            b < di;
        END_PROGRAM",
        id_provider.clone(),
    );

    //WHEN it gets annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    // THEN we want a hint to promote b to DINT, BYTE + DINT should be treated as DINT
    if let AstNode { stmt: AstStatement::BinaryExpression(BinaryExpression { left, .. }), .. } =
        &statements[0]
    {
        assert_eq!(annotations.get_type(&statements[0], &index), index.find_effective_type_by_name("DINT"));
        assert_eq!(
            (annotations.get_type(left.as_ref(), &index), annotations.get_type_hint(left.as_ref(), &index)),
            (index.find_effective_type_by_name("BYTE"), index.find_effective_type_by_name("DINT"))
        );
    } else {
        unreachable!();
    }

    // THEN we want a hint to promote b to DINT, BYTE < DINT should be treated as BOOL
    if let AstNode { stmt: AstStatement::BinaryExpression(BinaryExpression { left, .. }), .. } =
        &statements[1]
    {
        assert_eq!(annotations.get_type(&statements[1], &index), index.find_effective_type_by_name("BOOL"));
        assert_eq!(
            (annotations.get_type(left.as_ref(), &index), annotations.get_type_hint(left.as_ref(), &index)),
            (index.find_effective_type_by_name("BYTE"), index.find_effective_type_by_name("DINT"))
        );
    } else {
        unreachable!();
    }
}

#[test]
fn necessary_promotions_between_real_and_literal_should_be_type_hinted() {
    // GIVEN  REAL > DINT
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        VAR_GLOBAL
            f : REAL;
       END_VAR

        PROGRAM PRG
            f > 0;
        END_PROGRAM",
        id_provider.clone(),
    );

    //WHEN it gets annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;

    // THEN we want '0' to be treated as a REAL right away, the result of f > 0 should be type bool
    if let AstNode { stmt: AstStatement::BinaryExpression(BinaryExpression { right, .. }), .. } =
        &statements[0]
    {
        assert_eq!(annotations.get_type(&statements[0], &index), index.find_effective_type_by_name("BOOL"));

        assert_type_and_hint!(&annotations, &index, &statements[0], BOOL_TYPE, None);
        assert_type_and_hint!(&annotations, &index, right.as_ref(), REAL_TYPE, None);
    } else {
        unreachable!();
    }
}

#[test]
fn complex_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            VAR
                b : BYTE;
                w : WORD;
                dw : DWORD;
                lw : LWORD;
                si : SINT;
                usi : USINT;
                i : INT;
                ui : UINT;
                di : DINT;
                udi : UDINT;
                li : LINT;
                uli : ULINT;
                r : REAL;
            END_VAR

            b + w * di + li;
            b + w + di;
            b + w * di + r;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["LINT", "DINT", "REAL"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn pointer_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            VAR
                i : REF_TO INT;
                y : REF_TO MyInt;
                a : MyIntRef;
                b : MyAliasRef;
            END_VAR

            i;
            i^;

            y;
            y^;

            a;
            a^;

            b;
            b^;
        END_PROGRAM

        TYPE MyInt: INT := 7; END_TYPE
        TYPE MyIntRef: REF_TO INT; END_TYPE
        TYPE MyAliasRef: REF_TO MyInt; END_TYPE

        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["__PRG_i", "INT", "__PRG_y", "INT", "MyIntRef", "INT", "MyAliasRef", "INT"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn array_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "PROGRAM PRG
            VAR
                i : ARRAY[0..10] OF INT;
                y : ARRAY[0..10] OF MyInt;
                a : MyIntArray;
                b : MyAliasArray;
                z : ARRAY[0..10] OF ARRAY[0..5] OF BYTE;
            END_VAR

            i;
            i[2];

            y;
            y[2];

            a;
            a[2];

            b;
            b[2];

            z;
            z[2];
        END_PROGRAM

        TYPE MyInt: INT := 7; END_TYPE
        TYPE MyIntArray: ARRAY[0..10] OF INT := 7; END_TYPE
        TYPE MyAliasArray: ARRAY[0..10] OF MyInt := 7; END_TYPE

        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec![
        "__PRG_i",
        "INT",
        "__PRG_y",
        "INT",
        "MyIntArray",
        "INT",
        "MyAliasArray",
        "INT",
        "__PRG_z",
        "__PRG_z_",
    ];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn qualified_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
         PROGRAM Other
            VAR_INPUT
                b : BYTE;
                w : WORD;
                dw : DWORD;
                lw : LWORD;
            END_VAR
        END_PROGRAM

        PROGRAM PRG
            Other.b;
            Other.w;
            Other.dw;
            Other.lw;
            Other.b + Other.w;
            Other.b + Other.w + Other.dw;
            Other.b + Other.w + Other.dw + Other.lw;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[1].statements;

    let expected_types = vec!["BYTE", "WORD", "DWORD", "LWORD", "WORD", "DWORD", "LWORD"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn pou_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM OtherPrg
        END_PROGRAM

        FUNCTION OtherFunc : INT
        END_FUNCTION

        FUNCTION_BLOCK OtherFuncBlock
        END_FUNCTION_BLOCK

        PROGRAM PRG
            OtherPrg;
            OtherFunc;
            OtherFuncBlock;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[3].statements;

    //Functions and Functionblocks should not resolve to a type
    let expected_types = vec!["OtherPrg", "OtherFunc", "OtherFuncBlock"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();
    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));

    assert_eq!(
        Some(&StatementAnnotation::Program { qualified_name: "OtherPrg".into() }),
        annotations.get(&statements[0])
    );
    assert_eq!(
        Some(&StatementAnnotation::Function {
            qualified_name: "OtherFunc".into(),
            return_type: "INT".into(),
            generic_name: None,
            call_name: None,
        }),
        annotations.get(&statements[1])
    );
    assert_eq!(
        Some(&StatementAnnotation::Type { type_name: "OtherFuncBlock".into() }),
        annotations.get(&statements[2])
    );
}

#[test]
fn assignment_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM PRG
            VAR
                x : INT;
                y : BYTE;
                z : LWORD;
            END_VAR

            x := y;
            z := x;
        END_PROGRAM",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec![VOID_TYPE, VOID_TYPE];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = &statements[0] {
        assert_eq!(annotations.get_type_or_void(left, &index).get_name(), "INT");
        assert_eq!(annotations.get_type_or_void(right, &index).get_name(), "BYTE");
    } else {
        panic!("expected assignment")
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = &statements[1] {
        assert_eq!(annotations.get_type_or_void(left, &index).get_name(), "LWORD");
        assert_eq!(annotations.get_type_or_void(right, &index).get_name(), "INT");
    } else {
        panic!("expected assignment")
    }
}

#[test]
fn qualified_expressions_to_structs_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        TYPE NextStruct: STRUCT
            b : BYTE;
            w : WORD;
            dw : DWORD;
            lw : LWORD;
        END_STRUCT
        END_TYPE

        TYPE MyStruct: STRUCT
            b : BYTE;
            w : WORD;
            dw : DWORD;
            lw : LWORD;
            next : NextStruct;
        END_STRUCT
        END_TYPE

        PROGRAM PRG
            VAR
                mys : MyStruct;
            END_VAR
            mys;
            mys.b;
            mys.w;
            mys.dw;
            mys.lw;
            mys.next;
            mys.next.b;
            mys.next.w;
            mys.next.dw;
            mys.next.lw;
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types =
        vec!["MyStruct", "BYTE", "WORD", "DWORD", "LWORD", "NextStruct", "BYTE", "WORD", "DWORD", "LWORD"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn qualified_expressions_to_inlined_structs_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM PRG
            VAR
                mys : STRUCT
                    b : BYTE;
                    w : WORD;
                    dw : DWORD;
                    lw : LWORD;
                END_STRUCT;
            END_VAR
            mys;
            mys.b;
            mys.w;
            mys.dw;
            mys.lw;
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["__PRG_mys", "BYTE", "WORD", "DWORD", "LWORD"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn function_expression_resolves_to_the_function_itself_not_its_return_type() {
    //GIVEN a reference to a function
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo : INT
        foo;
        END_FUNCTION

        PROGRAM PRG
            foo;
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    insta::assert_debug_snapshot!(annotations.get(&unit.implementations[0].statements[0]), @r#"
    Some(
        Variable {
            resulting_type: "INT",
            qualified_name: "foo.foo",
            constant: false,
            argument_type: ByVal(
                Return,
            ),
            auto_deref: None,
        },
    )
    "#);

    insta::assert_debug_snapshot!(annotations.get(&unit.implementations[1].statements[0]), @r#"
    Some(
        Function {
            return_type: "INT",
            qualified_name: "foo",
            generic_name: None,
            call_name: None,
        },
    )
    "#);
    insta::assert_debug_snapshot!(annotations.get_type(&unit.implementations[1].statements[0], &index), @r#"
    Some(
        DataType {
            name: "foo",
            initial_value: None,
            information: Struct {
                name: "foo",
                members: [
                    VariableIndexEntry {
                        name: "foo",
                        qualified_name: "foo.foo",
                        initial_value: None,
                        argument_type: ByVal(
                            Return,
                        ),
                        is_constant: false,
                        is_var_external: false,
                        is_retain: false,
                        data_type_name: "INT",
                        location_in_parent: 0,
                        linkage: Internal,
                        binding: None,
                        source_location: SourceLocation {
                            span: Range(1:17 - 1:20),
                            file: Some(
                                "<internal>",
                            ),
                        },
                        varargs: None,
                    },
                ],
                source: Pou(
                    Function,
                ),
            },
            nature: Any,
            location: SourceLocation {
                span: Range(1:17 - 1:20),
                file: Some(
                    "<internal>",
                ),
            },
            linkage: Internal,
        },
    )
    "#);
}

#[test]
fn function_call_expression_resolves_to_the_function_itself_not_its_return_type() {
    //GIVEN a reference to a function
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo : INT
        END_FUNCTION

        PROGRAM PRG
            foo();
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[1].statements;

    // THEN we expect it to be annotated with the function itself
    let foo_annotation = annotations.get(&statements[0]);
    assert_eq!(Some(&StatementAnnotation::Value { resulting_type: "INT".into() }), foo_annotation);

    // AND we expect no type to be associated with the expression
    let associated_type = annotations.get_type(&statements[0], &index);
    assert_eq!(index.find_effective_type_by_name("INT"), associated_type);

    // AND the reference itself should be ...
    let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = &statements[0]
    else {
        unreachable!()
    };
    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "INT".into(),
            qualified_name: "foo".into(),
            generic_name: None,
            call_name: None
        }),
        annotations.get(operator)
    );
}

#[test]
fn comparison_resolves_to_function_call() {
    //GIVEN a reference to a function
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM PRG
        VAR_TEMP
            a,b : STRING;
        END_VAR
        a = b;
        a < b;
        a <= b;
        a > b;
        a >= b;
        a <> b;
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    // THEN we expect it to be annotated with the new function call ast for comparison
    let annotation = annotations.get(&statements[0]);
    assert_snapshot!(format!("{annotation:#?}"));
    let annotation = annotations.get(&statements[1]);
    assert_snapshot!(format!("{annotation:#?}"));
    let annotation = annotations.get(&statements[2]);
    assert_snapshot!(format!("{annotation:#?}"));
    let annotation = annotations.get(&statements[3]);
    assert_snapshot!(format!("{annotation:#?}"));
    let annotation = annotations.get(&statements[4]);
    assert_snapshot!(format!("{annotation:#?}"));
}

#[test]
fn shadowed_function_is_annotated_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION foo : DINT
        END_FUNCTION

        PROGRAM prg
        foo();
        END_PROGRAM
        ",
        id_provider.clone(),
    );
    //WHEN the AST is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[1].statements;

    // THEN we expect it to be annotated with the function itself
    assert_type_and_hint!(&annotations, &index, &statements[0], "DINT", None);
}

#[test]
fn alias_and_subrange_expressions_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        TYPE MyAlias : INT; END_TYPE;
        TYPE MySubrange : INT(0..100); END_TYPE;

        PROGRAM PRG
            VAR
                i : INT;
                a : MyAlias;
                s : MySubrange;
            END_VAR
            i;
            a;
            s;
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["INT", "INT", "MySubrange"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn qualified_expressions_to_aliased_structs_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        TYPE NextStruct: STRUCT
            b : BYTE;
            w : WORD;
            dw : DWORD;
            lw : LWORD;
        END_STRUCT
        END_TYPE

        TYPE MyStruct: STRUCT
            b : BYTE;
            w : WORD;
            dw : DWORD;
            lw : LWORD;
            next : AliasedNextStruct;
        END_STRUCT
        END_TYPE

        TYPE AliasedMyStruct : MyStruct; END_TYPE
        TYPE AliasedNextStruct : NextStruct; END_TYPE

        PROGRAM PRG
            VAR
                mys : AliasedMyStruct;
            END_VAR
            mys;
            mys.b;
            mys.w;
            mys.dw;
            mys.lw;
            mys.next;
            mys.next.b;
            mys.next.w;
            mys.next.dw;
            mys.next.lw;
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types =
        vec!["MyStruct", "BYTE", "WORD", "DWORD", "LWORD", "NextStruct", "BYTE", "WORD", "DWORD", "LWORD"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn qualified_expressions_to_fbs_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION_BLOCK MyFb
            VAR_INPUT
                fb_b : SINT;
                fb_i : INT;
                fb_d : DINT;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM PRG
            VAR
                fb : MyFb;
            END_VAR
            fb;
            fb.fb_b;
            fb.fb_i;
            fb.fb_d;
       END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[1].statements;

    let expected_types = vec!["MyFb", "SINT", "INT", "DINT"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn qualified_expressions_dont_fallback_to_globals() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        VAR_GLOBAL
            x : DINT;
        END_VAR

        TYPE MyStruct: STRUCT
            y : INT;
        END_STRUCT
        END_TYPE

        PROGRAM PRG
            VAR P : MyStruct; END_VAR
            P.x;
            P.y;
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    assert_eq!(None, annotations.get(&statements[0]));
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            qualified_name: "MyStruct.y".into(),
            resulting_type: "INT".into(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            auto_deref: None,
        }),
        annotations.get(&statements[1])
    );
}

#[test]
fn function_parameter_assignments_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo : MyType
            VAR_INPUT
                x : INT;
            END_VAR
            VAR_OUTPUT
                y : SINT;
            END_VAR
        END_FUNCTION

        PROGRAM PRG
            foo(x := 3, y => 6);
        END_PROGRAM

        TYPE MyType: INT; END_TYPE
        ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[1].statements;

    assert_eq!(annotations.get_type_or_void(&statements[0], &index).get_name(), "INT");
    assert_eq!(annotations.get(&statements[0]), Some(&StatementAnnotation::value("INT")));
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, parameters, .. }), .. } =
        &statements[0]
    {
        //make sure the call's operator resolved correctly
        assert_eq!(annotations.get_type_or_void(operator, &index).get_name(), "foo");
        assert_eq!(
            annotations.get(operator),
            Some(&StatementAnnotation::Function {
                qualified_name: "foo".into(),
                return_type: "MyType".into(),
                generic_name: None,
                call_name: None,
            })
        );

        let param = &parameters.as_ref().unwrap();
        if let AstStatement::ExpressionList(expressions, ..) = param.get_stmt() {
            if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } =
                &expressions[0]
            {
                assert_eq!(annotations.get_type_or_void(left, &index).get_name(), "INT");
                assert_eq!(annotations.get_type_or_void(right, &index).get_name(), "DINT");
            } else {
                panic!("assignment expected")
            }
            if let AstNode { stmt: AstStatement::OutputAssignment(Assignment { left, right, .. }), .. } =
                &expressions[1]
            {
                assert_eq!(annotations.get_type_or_void(left, &index).get_name(), "SINT");
                assert_eq!(annotations.get_type_or_void(right, &index).get_name(), "DINT");
            } else {
                panic!("assignment expected")
            }
        } else {
            panic!("expression list expected")
        }
    } else {
        panic!("call statement");
    }
}

#[test]
fn nested_function_parameter_assignments_resolve_types() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo : INT
            VAR_INPUT
                x : INT;
                y : BOOL;
            END_VAR
        END_FUNCTION

        FUNCTION baz : DINT
            VAR_INPUT
                x : DINT;
                y : DINT;
            END_VAR
        END_FUNCTION


        PROGRAM PRG
            VAR r: REAL; END_VAR
            foo(x := baz(x := 200, y := FALSE), y := baz(x := 200, y := TRUE) + r);
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[2].statements;
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
        &statements[0]
    {
        let parameters = parameters.as_deref();
        //check the two parameters
        assert_parameter_assignment(parameters, 0, "INT", "DINT", &annotations, &index);
        assert_parameter_assignment(parameters, 1, "BOOL", "REAL", &annotations, &index);

        //check the inner call in the first parameter assignment of the outer call `x := baz(...)`
        if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
            get_expression_from_list(parameters, 0)
        {
            if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
                right.as_ref()
            {
                // the left side here should be `x` - so lets see if it got mixed up with the outer call's `x`
                assert_parameter_assignment(parameters.as_deref(), 0, "DINT", "DINT", &annotations, &index);
            } else {
                panic!("inner call")
            }
        } else {
            panic!("assignment");
        }
    } else {
        panic!("call statement")
    }
}

#[test]
fn type_initial_values_are_resolved() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE MyStruct : STRUCT
            x : INT := 20;
            y : BOOL := TRUE;
            z : STRING := 'abc';
        END_STRUCT
        END_TYPE
        ",
        id_provider.clone(),
    );

    let (mut annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    index.import(std::mem::take(&mut annotations.new_index));

    let UserTypeDeclaration { data_type, .. } = &unit.user_types[0];

    if let DataType::StructType { variables, .. } = data_type {
        assert_eq!(
            Some(&StatementAnnotation::value("DINT")),
            annotations.get(variables[0].initializer.as_ref().unwrap())
        );
        assert_eq!(
            Some(&StatementAnnotation::value("BOOL")),
            annotations.get(variables[1].initializer.as_ref().unwrap())
        );

        let _type_of_z = index.find_member("MyStruct", "z").unwrap().get_type_name();
        assert_eq!(
            Some(&StatementAnnotation::value(
                index.find_effective_type_by_name("__STRING_3").unwrap().get_name()
            )),
            annotations.get(variables[2].initializer.as_ref().unwrap())
        );
    } else {
        panic!("no datatype: {:#?}", data_type)
    }
}

#[test]
fn actions_are_resolved() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM prg
            foo;
            prg.foo;
        END_PROGRAM
        ACTIONS prg
            ACTION foo
            END_ACTION
        END_ACTIONS

        FUNCTION buz : INT
            prg.foo();
            prg.foo;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let foo_reference = &unit.implementations[0].statements[0];
    let annotation = annotations.get(foo_reference);
    assert_eq!(Some(&StatementAnnotation::Program { qualified_name: "prg.foo".into() }), annotation);
    let foo_reference = &unit.implementations[0].statements[1];
    let annotation = annotations.get(foo_reference);
    assert_eq!(Some(&StatementAnnotation::Program { qualified_name: "prg.foo".into() }), annotation);
    let method_call = &unit.implementations[2].statements[0];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = method_call {
        assert_eq!(
            Some(&StatementAnnotation::Program { qualified_name: "prg.foo".into() }),
            annotations.get(operator)
        );
        assert_eq!(None, annotations.get(method_call));
    } else {
        panic!("Unexpcted statemet : {:?}", method_call);
    }
}
#[test]
fn method_references_are_resolved() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION_BLOCK cls
        METHOD foo : INT
            foo;
        END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION buz : INT
        VAR cl : cls; END_VAR
        cl.foo();
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let foo_reference = &unit.implementations[0].statements[0];
    let annotation = annotations.get(foo_reference);
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            qualified_name: "cls.foo.foo".into(),
            resulting_type: "INT".into(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Return),
            auto_deref: None,
        }),
        annotation
    );
    let method_call = &unit.implementations[2].statements[0];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = method_call {
        assert_eq!(
            Some(&StatementAnnotation::Function {
                return_type: "INT".into(),
                qualified_name: "cls.foo".into(),
                generic_name: None,
                call_name: None,
            }),
            annotations.get(operator)
        );
        assert_eq!(Some(&StatementAnnotation::value("INT")), annotations.get(method_call));
    } else {
        panic!("Unexpcted statemet : {:?}", method_call);
    }
}

#[test]
fn bitaccess_is_resolved() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r"
    PROGRAM prg
        VAR
            a,b,c,d,e : INT;
        END_VAR
        a.0;
        b.%X1;
        c.%B2;
        d.%W3;
        e.%D4;
    END_PROGRAM
    ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["BOOL", "BOOL", "BYTE", "WORD", "DWORD"];
    let type_names: Vec<&str> =
        statements.iter().map(|s| annotations.get_type_or_void(s, &index).get_name()).collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

#[test]
fn variable_direct_access_type_resolved() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r"
    PROGRAM prg
        VAR
            a : INT;
        END_VAR
        a.%X1;
        a.%W2;
    END_PROGRAM
    ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    {
        let a_x1 = &statements[0];
        assert_type_and_hint!(&annotations, &index, a_x1, BOOL_TYPE, None);
        let AstNode {
            stmt:
                AstStatement::ReferenceExpr(ReferenceExpr {
                    access: ReferenceAccess::Member(x1),
                    base: Some(a),
                    ..
                }),
            ..
        } = a_x1
        else {
            unreachable!()
        };
        assert_type_and_hint!(&annotations, &index, a, INT_TYPE, None);
        assert_type_and_hint!(&annotations, &index, x1, BOOL_TYPE, None);
    }
    {
        let a_w2 = &statements[1];
        assert_type_and_hint!(&annotations, &index, a_w2, WORD_TYPE, None);
        let AstNode {
            stmt:
                AstStatement::ReferenceExpr(ReferenceExpr {
                    access: ReferenceAccess::Member(w2),
                    base: Some(a),
                    ..
                }),
            ..
        } = a_w2
        else {
            unreachable!()
        };
        assert_type_and_hint!(&annotations, &index, a, INT_TYPE, None);
        assert_type_and_hint!(&annotations, &index, w2, WORD_TYPE, None);
    }
}

#[test]
fn variable_direct_access_type_resolved2() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r"
    PROGRAM prg
        VAR
            a : INT;
            b : REAL;
            c : LREAL;
        END_VAR
        a.%Xa;
        a.%Xb;
        a.%Xc;
    END_PROGRAM
    ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_types = vec!["INT", "REAL", "LREAL"];
    let type_names: Vec<&str> = statements
        .iter()
        .map(|s| {
            let AstNode {
                stmt:
                    AstStatement::ReferenceExpr(ReferenceExpr {
                        access: ReferenceAccess::Member(reference), ..
                    }),
                ..
            } = s
            else {
                unreachable!("expected ReferenceExpr")
            };
            let AstNode { stmt: AstStatement::DirectAccess(DirectAccess { index, .. }), .. } =
                reference.as_ref()
            else {
                unreachable!("expected DirectAccess")
            };
            index
        })
        .map(|s| annotations.get_type_or_void(s, &index).get_name())
        .collect();

    assert_eq!(format!("{expected_types:?}"), format!("{type_names:?}"));
}

fn get_expression_from_list(stmt: Option<&AstNode>, index: usize) -> &AstNode {
    if let Some(AstStatement::ExpressionList(expressions, ..)) = stmt.map(|it| it.get_stmt()) {
        &expressions[index]
    } else {
        panic!("no expression_list, found {:#?}", stmt)
    }
}

fn assert_parameter_assignment(
    parameters: Option<&AstNode>,
    param_index: usize,
    left_type: &str,
    right_type: &str,
    annotations: &AnnotationMapImpl,
    index: &Index,
) {
    if let Some(AstStatement::ExpressionList(expressions)) = parameters.map(|it| it.get_stmt()) {
        if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } =
            &expressions[param_index]
        {
            assert_eq!(annotations.get_type_or_void(left, index).get_name(), left_type);
            assert_eq!(annotations.get_type_or_void(right, index).get_name(), right_type);
        } else {
            panic!("assignment expected")
        }
    } else {
        panic!("expression list expected")
    }
}

#[test]
fn const_flag_is_calculated_when_resolving_simple_references() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        VAR_GLOBAL CONSTANT
            cg : INT := 1;
        END_VAR

        VAR_GLOBAL
            g : INT := 1;
        END_VAR

        PROGRAM PRG
            VAR CONSTANT
                cl : INT;
            END_VAR

            VAR
                l : INT;
            END_VAR

            cg;
            g;
            cl;
            l;
       END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_consts = vec![true, false, true, false];
    let actual_consts: Vec<bool> = statements
        .iter()
        .map(|s| {
            if let Some(StatementAnnotation::Variable { constant, .. }) = annotations.get(s) {
                *constant
            } else {
                unreachable!()
            }
        })
        .collect();

    assert_eq!(format!("{expected_consts:?}"), format!("{actual_consts:?}"));
}

#[test]
fn const_flag_is_calculated_when_resolving_qualified_variables() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        TYPE NextStruct: STRUCT
            b : BYTE;
        END_STRUCT
        END_TYPE

        TYPE MyStruct: STRUCT
            b : BYTE;
            next : NextStruct;
        END_STRUCT
        END_TYPE

        PROGRAM PRG
            VAR
                mys : MyStruct;
            END_VAR
            VAR CONSTANT
                cmys : MyStruct;
            END_VAR

            cmys.b;
            mys.b;
            cmys.next.b;
            mys.next.b;
        END_PROGRAM",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_consts = vec![true, false, true, false];
    let actual_consts: Vec<bool> = statements
        .iter()
        .map(|s| {
            if let Some(StatementAnnotation::Variable { constant, .. }) = annotations.get(s) {
                *constant
            } else {
                unreachable!()
            }
        })
        .collect();

    assert_eq!(format!("{expected_consts:?}"), format!("{actual_consts:?}"));
}

#[test]
fn const_flag_is_calculated_when_resolving_qualified_variables_over_prgs() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        TYPE NextStruct: STRUCT
            b : BYTE;
        END_STRUCT
        END_TYPE

        TYPE MyStruct: STRUCT
            b : BYTE;
            next : NextStruct;
        END_STRUCT
        END_TYPE

        PROGRAM PRG
            other.mys.next.b;
            other.cmys.next.b;
        END_PROGRAM

        PROGRAM other
            VAR
                mys : MyStruct;
            END_VAR
            VAR CONSTANT
                cmys : MyStruct;
            END_VAR

        END_PROGRAM
        ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_consts = vec![false, true];
    let actual_consts: Vec<bool> = statements
        .iter()
        .map(|s| {
            if let Some(StatementAnnotation::Variable { constant, .. }) = annotations.get(s) {
                *constant
            } else {
                unreachable!()
            }
        })
        .collect();

    assert_eq!(format!("{expected_consts:?}"), format!("{actual_consts:?}"));
}

#[test]
fn const_flag_is_calculated_when_resolving_enum_literals() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
    TYPE Color: (red, green, yellow);
    END_TYPE

    PROGRAM other
        VAR
            state: (OPEN, CLOSE);
        END_VAR
        red;
        green;
        OPEN;
        state;
    END_PROGRAM
    ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[0].statements;

    let expected_consts = vec![true, true, true, false];
    let actual_consts: Vec<bool> = statements
        .iter()
        .map(|s| {
            if let Some(StatementAnnotation::Variable { constant, .. }) = annotations.get(s) {
                *constant
            } else {
                unreachable!()
            }
        })
        .collect();

    assert_eq!(format!("{expected_consts:?}"), format!("{actual_consts:?}"));
}

#[test]
fn global_enums_type_resolving() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "VAR_GLOBAL
            x : (a,b,c);
        END_VAR",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    //check the type-annotation of a,b,c's implicit initializers

    let initializer_types = index
        .get_all_enum_variants()
        .iter()
        .map(|it| {
            let const_exp = index
                .get_const_expressions()
                .get_constant_statement(it.initial_value.as_ref().unwrap())
                .unwrap();
            annotations.get_type(const_exp, &index).map(|it| it.get_name())
        })
        .collect::<Vec<Option<&str>>>();

    assert_eq!(vec![Some("DINT"), Some("__global_x"), Some("__global_x")], initializer_types);
}

#[test]
fn global_enums_type_resolving2() {
    let id_provider = IdProvider::default();
    let (unit, mut index) =
        index_with_ids(" TYPE MyEnum : BYTE (zero, aa, bb := 7, cc); END_TYPE", id_provider.clone());
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    //check the type-annotation of a,b,c's implicit initializers

    let initalizer_types = index
        .get_all_enum_variants()
        .iter()
        .map(|it| {
            let const_exp = index
                .get_const_expressions()
                .get_constant_statement(it.initial_value.as_ref().unwrap())
                .unwrap();
            (
                annotations.get_type(const_exp, &index).map(|it| it.get_name()),
                annotations.get_type_hint(const_exp, &index).map(|it| it.get_name()),
            )
        })
        .collect::<Vec<(Option<&str>, Option<&str>)>>();

    assert_eq!(
        vec![
            (Some("DINT"), Some("BYTE")),
            (Some("DINT"), Some("BYTE")),
            (Some("DINT"), Some("BYTE")),
            (Some("DINT"), Some("BYTE")),
        ],
        initalizer_types
    );
}

#[test]
fn global_lint_enums_type_resolving() {
    let id_provider = IdProvider::default();
    let (unit, mut index) =
        index_with_ids(" TYPE MyEnum : LINT (zero, aa, bb := 7, cc); END_TYPE", id_provider.clone());
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    //check the type-annotation of a,b,c's implicit initializers

    let initalizer_types = index
        .get_all_enum_variants()
        .iter()
        .map(|it| {
            let const_exp = index
                .get_const_expressions()
                .get_constant_statement(it.initial_value.as_ref().unwrap())
                .unwrap();
            (
                annotations.get_type(const_exp, &index).map(|it| it.get_name()),
                annotations.get_type_hint(const_exp, &index).map(|it| it.get_name()),
            )
        })
        .collect::<Vec<(Option<&str>, Option<&str>)>>();

    assert_eq!(
        vec![
            (Some("DINT"), Some("LINT")),
            (Some("MyEnum"), Some("LINT")),
            (Some("DINT"), Some("LINT")),
            (Some("MyEnum"), Some("LINT")),
        ],
        initalizer_types
    );
}

#[test]
fn enum_element_initialization_is_annotated_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) =
        index_with_ids(" TYPE MyEnum : BYTE (zero, aa, bb := 7, cc); END_TYPE ", id_provider.clone());

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let data_type = &unit.user_types[0].data_type;
    if let DataType::EnumType { elements, .. } = data_type {
        if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
            flatten_expression_list(elements)[2]
        {
            assert_type_and_hint!(&annotations, &index, right, "DINT", Some("BYTE"));
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }
}
#[test]
fn enum_initialization_is_annotated_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        " TYPE MyEnum : BYTE (zero, aa, bb := 7, cc); END_TYPE

        PROGRAM PRG
            VAR_TEMP
                x : MyEnum := 1;
                y : MyEnum := bb;
                z : MyEnum := cc;
            END_VAR


            x := aa;
            x := bb;
            x := cc;
        END_PROGRAM
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    let variables = &unit.pous[0].variable_blocks[0].variables;

    assert_type_and_hint!(
        &annotations,
        &index,
        variables[0].initializer.as_ref().unwrap(),
        "DINT",
        Some("MyEnum")
    );
    assert_type_and_hint!(
        &annotations,
        &index,
        variables[1].initializer.as_ref().unwrap(),
        "MyEnum",
        Some("MyEnum")
    );
    assert_type_and_hint!(
        &annotations,
        &index,
        variables[2].initializer.as_ref().unwrap(),
        "MyEnum",
        Some("MyEnum")
    );

    let statements = &unit.implementations[0].statements;
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[0] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[1] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[2] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
}

#[test]
fn struct_members_initializers_type_hint_test() {
    //GIVEN a struct with some initialization
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE MyStruct:
        STRUCT
          i : INT := 7;
          si : SINT := 7;
          b : BOOL := 1;
          r : REAL := 3.1415;
          lr : LREAL := 3.1415;
        END_STRUCT
        END_TYPE
       ",
        id_provider.clone(),
    );

    // WHEN this type is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN the members's initializers have correct type-hints
    if let DataType::StructType { variables, .. } = &unit.user_types[0].data_type {
        let hints: Vec<&str> = variables
            .iter()
            .map(|v| {
                annotations
                    .get_type_hint(v.initializer.as_ref().unwrap(), &index)
                    .map(crate::typesystem::DataType::get_name)
                    .unwrap()
            })
            .collect();

        assert_eq!(hints, vec!["INT", "SINT", "BOOL", "REAL", "LREAL"]);
    } else {
        unreachable!()
    }
}

#[test]
fn struct_member_explicit_initialization_test() {
    // GIVEN a struct-initialization with explicit assignments
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "FUNCTION main : DINT
        VAR
            x : myStruct;
        END_VAR
            x := (var1 := 1, var2 := 7);
        END_FUNCTION

        TYPE myStruct : STRUCT
                var1 : DINT;
                var2 : BYTE;
            END_STRUCT
        END_TYPE",
        id_provider.clone(),
    );

    // WHEN this type is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN the initializers assignments have correct annotations
    let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[0]
    else {
        unreachable!()
    };
    let AstStatement::ParenExpression(right) = right.get_stmt() else { panic!() };
    let AstStatement::ExpressionList(expressions) = right.get_stmt() else { unreachable!() };

    let AstStatement::Assignment(Assignment { left, .. }) = &expressions[0].get_stmt() else {
        unreachable!()
    };
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            resulting_type: "DINT".to_string(),
            qualified_name: "myStruct.var1".to_string(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            auto_deref: None,
        }),
        annotations.get(left)
    );

    let AstStatement::Assignment(Assignment { left, .. }) = &expressions[1].get_stmt() else {
        unreachable!()
    };
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            resulting_type: "BYTE".to_string(),
            qualified_name: "myStruct.var2".to_string(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            auto_deref: None,
        }),
        annotations.get(left)
    );
}

#[test]
fn program_members_initializers_type_hint_test() {
    //GIVEN a pou with some initialization
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM prg
          VAR_INPUT
            i : INT := 7;
            si : SINT := 7;
            b : BOOL := 1;
            r : REAL := 3.1415;
            lr : LREAL := 3.1415;
          END_VAR
        END_PROGRAM
      ",
        id_provider.clone(),
    );

    // WHEN it is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN the members's initializers have correct type-hints
    let Pou { variable_blocks: blocks, .. } = &unit.pous[0];
    let hints: Vec<&str> = blocks[0]
        .variables
        .iter()
        .map(|v| {
            annotations
                .get_type_hint(v.initializer.as_ref().unwrap(), &index)
                .map(crate::typesystem::DataType::get_name)
                .unwrap()
        })
        .collect();

    assert_eq!(hints, vec!["INT", "SINT", "BOOL", "REAL", "LREAL"]);
}

#[test]
fn data_type_initializers_type_hint_test() {
    //GIVEN a struct with some initialization
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE MyArray : ARRAY[0..2] OF INT := [1, 2, 3]; END_TYPE
       ",
        id_provider.clone(),
    );

    // WHEN this type is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN the members's initializers have correct type-hints
    if let Some(initializer) = &unit.user_types[0].initializer {
        assert_eq!(Some(index.get_type("MyArray").unwrap()), annotations.get_type_hint(initializer, &index));

        let initializer = index.get_type("MyArray").unwrap().initial_value.unwrap();
        if let AstNode {
            stmt: AstStatement::Literal(AstLiteral::Array(Array { elements: Some(exp_list) })),
            ..
        } = index.get_const_expressions().get_constant_statement(&initializer).unwrap()
        {
            if let AstStatement::ExpressionList(elements, ..) = exp_list.get_stmt() {
                for ele in elements {
                    assert_eq!(
                        index.get_type("INT").unwrap(),
                        annotations.get_type_hint(ele, &index).unwrap()
                    );
                }
            } else {
                unreachable!("{:#?}", unit)
            }
        } else {
            unreachable!("{:#?}", unit)
        }
    } else {
        unreachable!()
    }
}

#[test]
fn data_type_initializers_multiplied_statement_type_hint_test() {
    //GIVEN a struct with some initialization
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE MyArray : ARRAY[0..2] OF BYTE := [3(7)]; END_TYPE
        VAR_GLOBAL a : ARRAY[0..2] OF BYTE := [3(7)]; END_VAR
       ",
        id_provider.clone(),
    );

    // WHEN this type is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN the members's initializers have correct type-hints
    if let Some(my_array_initializer) = &unit.user_types[0].initializer {
        let my_array_type = index.get_type("MyArray").unwrap();
        assert_eq!(Some(my_array_type), annotations.get_type_hint(my_array_initializer, &index));

        let my_array_type_const_initializer = my_array_type.initial_value.unwrap();
        if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(multiplied_statement) })) =
            index
                .get_const_expressions()
                .get_constant_statement(&my_array_type_const_initializer)
                .unwrap()
                .get_stmt()
        {
            if let AstStatement::MultipliedStatement(MultipliedStatement { element: literal_seven, .. }) =
                multiplied_statement.get_stmt()
            {
                assert_eq!(
                    index.find_effective_type_by_name(BYTE_TYPE),
                    annotations.get_type_hint(literal_seven, &index)
                );
            }
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }

    //same checks for the global a
    if let Some(a_initializer) = &unit.global_vars[0].variables[0].initializer {
        let global = index.find_global_variable("a").unwrap();
        assert_eq!(
            index.find_effective_type_by_name(global.get_type_name()),
            annotations.get_type_hint(a_initializer, &index)
        );

        let global_var_const_initializer = global.initial_value.unwrap();
        if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(multiplied_statement) })) =
            index
                .get_const_expressions()
                .get_constant_statement(&global_var_const_initializer)
                .unwrap()
                .get_stmt()
        {
            if let AstStatement::MultipliedStatement(MultipliedStatement { element: literal_seven, .. }) =
                multiplied_statement.get_stmt()
            {
                assert_eq!(
                    index.find_effective_type_by_name(BYTE_TYPE),
                    annotations.get_type_hint(literal_seven, &index)
                );
            }
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }
}

#[test]
fn case_conditions_type_hint_test() {
    //GIVEN a Switch-Case statement
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM prg
        VAR
            x : BYTE;
            y : BYTE;
        END_VAR
        CASE x OF
            1: y := 1;
            2: y := 2;
            3: y := 3;
        ELSE
            y := 0;
        END_CASE
        END_PROGRAM
       ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN we want the case-bocks (1:, 2: , 3:) to have the type hint of the case-selector (x) - in this case BYTE

    //check if 'CASE x' got the type BYTE
    if let AstStatement::ControlStatement(AstControlStatement::Case(CaseStatement {
        selector,
        case_blocks,
        ..
    })) = &unit.implementations[0].statements[0].get_stmt()
    {
        let type_of_x = annotations.get_type(selector, &index).unwrap();

        assert_eq!(type_of_x, index.get_type(BYTE_TYPE).unwrap());

        for b in case_blocks {
            let type_hint = annotations.get_type_hint(b.condition.as_ref(), &index).unwrap();
            assert_eq!(type_hint, type_of_x);
        }
    } else {
        unreachable!()
    }
}

#[test]
fn range_type_min_max_type_hint_test() {
    //GIVEN a Switch-Case statement
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
            TYPE MyInt: SINT(0..100); END_TYPE
        ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN we want the range-limits (0 and 100) to have proper type-associations
    if let DataType::SubRangeType {
        bounds: Some(AstNode { stmt: AstStatement::RangeStatement(RangeStatement { start, end, .. }), .. }),
        ..
    } = &unit.user_types[0].data_type
    {
        //lets see if start and end got their type-annotations
        assert_eq!(
            annotations.get_type(start.as_ref(), &index),
            index.find_effective_type_by_name(DINT_TYPE)
        );
        assert_eq!(annotations.get_type(end.as_ref(), &index), index.find_effective_type_by_name(DINT_TYPE));

        //lets see if start and end got their type-HINT-annotations
        assert_eq!(
            annotations.get_type_hint(start.as_ref(), &index),
            index.find_effective_type_by_name(SINT_TYPE)
        );
        assert_eq!(
            annotations.get_type_hint(end.as_ref(), &index),
            index.find_effective_type_by_name(SINT_TYPE)
        );
    }
}

#[test]
fn struct_variable_initialization_annotates_initializer() {
    //GIVEN a STRUCT type and global variables of this type
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE MyStruct: STRUCT
          a: DINT; b: DINT;
        END_STRUCT END_TYPE

         VAR_GLOBAL
           a : MyStruct  := (a:=3, b:=5);
           b : MyStruct  := (a:=3);
         END_VAR
         ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN we want the whole initializer to have a type-hint of 'MyStruct'
    {
        let initializer = index
            .find_global_variable("a")
            .unwrap()
            .initial_value
            .and_then(|i| index.get_const_expressions().get_constant_statement(&i))
            .unwrap();

        let AstStatement::ParenExpression(initializer) = &initializer.stmt else { panic!() };
        assert_eq!(
            annotations.get_type_hint(initializer, &index),
            index.find_effective_type_by_name("MyStruct")
        );
    }
    {
        let initializer = index
            .find_global_variable("b")
            .unwrap()
            .initial_value
            .and_then(|i| index.get_const_expressions().get_constant_statement(&i))
            .unwrap();

        let AstStatement::ParenExpression(initializer) = &initializer.stmt else { panic!() };
        assert_eq!(
            annotations.get_type_hint(initializer, &index),
            index.find_effective_type_by_name("MyStruct")
        );
    }
}

#[test]
fn deep_struct_variable_initialization_annotates_initializer() {
    //GIVEN a 2 lvl-STRUCT type and global variables of this type
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE Point: STRUCT
          a: BYTE; b: SINT;
        END_STRUCT END_TYPE

        Type MyStruct: STRUCT
            v: Point; q: Point;
        END_STRUCT END_TYPE

         VAR_GLOBAL
           a : MyStruct  := (
               v := (a := 1, b := 2),
               q := (b := 3));
         END_VAR
         ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    // THEN we want the whole initializer to have a type-hint of 'MyStruct'
    let initializer = index
        .find_global_variable("a")
        .unwrap()
        .initial_value
        .and_then(|i| index.get_const_expressions().get_constant_statement(&i))
        .unwrap();

    let AstStatement::ParenExpression(initializer) = &initializer.stmt else { panic!() };
    assert_eq!(annotations.get_type_hint(initializer, &index), index.find_effective_type_by_name("MyStruct"));

    //check the initializer-part
    if let AstStatement::ExpressionList(expressions, ..) = initializer.get_stmt() {
        // v := (a := 1, b := 2)
        if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } =
            &expressions[0]
        {
            assert_eq!(annotations.get_type(left, &index), index.find_effective_type_by_name("Point"));
            assert_eq!(annotations.get_type_hint(right, &index), index.find_effective_type_by_name("Point"));

            // (a := 1, b := 2)
            let AstStatement::ParenExpression(right) = right.get_stmt() else { panic!() };
            if let AstStatement::ExpressionList(expressions, ..) = right.get_stmt() {
                // a := 1
                if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } =
                    &expressions[0]
                {
                    assert_eq!(
                        annotations.get_type(left.as_ref(), &index),
                        index.find_effective_type_by_name("BYTE")
                    );
                    assert_eq!(
                        annotations.get_type_hint(right.as_ref(), &index),
                        index.find_effective_type_by_name("BYTE")
                    );
                } else {
                    unreachable!()
                }

                // b := 2
                if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } =
                    &expressions[1]
                {
                    assert_eq!(
                        annotations.get_type(left.as_ref(), &index),
                        index.find_effective_type_by_name("SINT")
                    );
                    assert_eq!(
                        annotations.get_type_hint(right.as_ref(), &index),
                        index.find_effective_type_by_name("SINT")
                    );
                } else {
                    unreachable!()
                }
            } else {
                unreachable!()
            }
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }
}

#[test]
fn inouts_should_be_annotated_according_to_auto_deref() {
    //a program with in-out variables that get auto-deref'd
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM foo
            VAR_IN_OUT
                inout : DINT;
            END_VAR

            inout;
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let inout_ref = &unit.implementations[0].statements[0];

    // then accessing inout should be annotated with DINT, because it is auto-dereferenced
    assert_type_and_hint!(&annotations, &index, inout_ref, DINT_TYPE, None);
}

#[test]
fn action_call_should_be_annotated() {
    //a program with in-out variables that get auto-deref'd
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM prg
        VAR
            x : DINT;
        END_VAR
        prg.foo();
        END_PROGRAM
        ACTIONS prg
        ACTION foo
            x := 2;
        END_ACTION
        ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let action_call = &unit.implementations[0].statements[0];

    // then accessing inout should be annotated with DINT, because it is auto-dereferenced
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = action_call {
        let a = annotations.get(operator);
        assert_eq!(Some(&StatementAnnotation::Program { qualified_name: "prg.foo".to_string() }), a);
    }
}

#[test]
fn action_body_gets_resolved() {
    //a program with an action in it
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM prg
            VAR
                x : DINT;
            END_VAR
            prg.foo();
            END_PROGRAM
            ACTIONS prg
            ACTION foo
                x := 2;
            END_ACTION
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let x_assignment = &unit.implementations[1].statements[0];

    // then accessing inout should be annotated with DINT, because it is auto-dereferenced
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = x_assignment {
        let a = annotations.get(left);
        assert_eq!(
            Some(&StatementAnnotation::Variable {
                qualified_name: "prg.x".to_string(),
                resulting_type: "DINT".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local),
                auto_deref: None,
            }),
            a
        );

        let two = annotations.get(right);
        assert_eq!(Some(&StatementAnnotation::value(DINT_TYPE)), two);
    }
}

#[test]
fn class_method_gets_annotated() {
    //a class with a method with class-variables and method-variables
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
    CLASS MyClass
        VAR
            x, y : BYTE;
        END_VAR

        METHOD testMethod
            VAR_INPUT myMethodArg : DINT; END_VAR
            VAR myMethodLocalVar : SINT; END_VAR

            x;
            myMethodArg;
            y;
            myMethodLocalVar;
        END_METHOD
    END_CLASS
        ",
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let body = &unit.implementations[0].statements;

    // then accessing inout should be annotated with DINT, because it is auto-dereferenced
    assert_type_and_hint!(&annotations, &index, &body[0], "BYTE", None);
    assert_type_and_hint!(&annotations, &index, &body[1], "DINT", None);
    assert_type_and_hint!(&annotations, &index, &body[2], "BYTE", None);
    assert_type_and_hint!(&annotations, &index, &body[3], "SINT", None);
}

#[test]
fn nested_bitwise_access_resolves_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"PROGRAM prg
        VAR
        a : BOOL;
        x : LWORD;
        END_VAR
        (* Second bit of the second byte of the second word of the second dword of an lword*)
        a := x.%D1.%W1.%B1.%X1;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let assignment = &unit.implementations[0].statements[0];

    let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = assignment else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, right, "BOOL", Some("BOOL")); //strange

    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } =
        right.as_ref()
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, base, "BYTE", None);

    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } =
        base.as_ref()
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, base, "WORD", None);

    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } =
        base.as_ref()
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, base, "DWORD", None);

    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } =
        base.as_ref()
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, base, "LWORD", None);
}

#[test]
fn literals_passed_to_function_get_annotated() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        FUNCTION foo : STRING
            VAR_INPUT b : BYTE; in : STRING END_VAR

            foo := in;
        END_FUNCTION

        PROGRAM prg
            foo(77, 'abc');
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let call_stmt = &unit.implementations[1].statements[0];

    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = call_stmt {
        let parameters = flatten_expression_list(parameters.as_ref().as_ref().unwrap());
        assert_type_and_hint!(&annotations, &index, parameters[0], DINT_TYPE, Some(BYTE_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[1], "__STRING_3", Some("STRING"));
    } else {
        unreachable!();
    }
}

#[test]
fn array_accessor_in_struct_array_is_annotated() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        TYPE MyStruct:
        STRUCT
            arr1 : ARRAY[0..3] OF INT;
        END_STRUCT
        END_TYPE

        PROGRAM main
        VAR
            data : MyStruct;
            i : INT;
        END_VAR

        data.arr1[i];

        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // WHEN this code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let qr = &unit.implementations[0].statements[0];

    assert_type_and_hint!(&annotations, &index, qr, "INT", None);
    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } = qr else {
        panic!("expected ReferenceExpr for {:?}", qr);
    };
    assert_type_and_hint!(&annotations, &index, base, "__MyStruct_arr1", None);

    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } =
        base.as_ref()
    else {
        panic!("expected ReferenceExpr for {:?}", base);
    };
    assert_type_and_hint!(&annotations, &index, base, "MyStruct", None);
}

#[test]
fn type_hint_should_not_hint_to_the_effective_type_but_to_the_original() {
    //GIVEN a aliased type to INT and a variable declared as myInt
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        TYPE MyInt: INT(0..100); END_TYPE

        PROGRAM Main
        VAR
            x : MyInt;
        END_VAR
        x := 7;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    //WHEN we assign to this variable (x := 7)

    // THEN we want the hint for '7' to be MyInt, not INT
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = stmt {
        assert_type_and_hint!(&annotations, &index, left, "MyInt", None);
        assert_type_and_hint!(&annotations, &index, right, "DINT", Some("MyInt"));
    } else {
        unreachable!();
    }
}

#[test]
fn null_statement_should_get_a_valid_type_hint() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR
            x : POINTER TO BYTE;
        END_VAR
        x := NULL;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    let var_x_type = &unit.pous[0].variable_blocks[0].variables[0].data_type_declaration.get_name().unwrap();

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = stmt {
        assert_type_and_hint!(&annotations, &index, right, "VOID", Some(var_x_type));
    } else {
        unreachable!();
    }
}

#[test]
fn resolve_function_with_same_name_as_return_type() {
    //GIVEN a reference to a function with the same name as the return type
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION TIME : TIME
        END_FUNCTION

        PROGRAM PRG
            TIME();
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[1].statements;

    // THEN we expect it to be annotated with the function itself
    let function_annotation = annotations.get(&statements[0]);
    assert_eq!(Some(&StatementAnnotation::Value { resulting_type: "TIME".into() }), function_annotation);

    // AND we expect no type to be associated with the expression
    let associated_type = annotations.get_type(&statements[0], &index).unwrap();
    let effective_type = index.find_effective_type_by_name("TIME").unwrap();
    assert_eq!(effective_type, associated_type);
    // AND should be Integer
    assert!(matches!(effective_type.get_type_information(), DataTypeInformation::Integer { .. }))
}

#[test]
fn int_compare_should_resolve_to_bool() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM Main
        3 = 5;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let a_eq_b = &unit.implementations[0].statements[0];
    assert_eq!(
        Some(&StatementAnnotation::Value { resulting_type: "BOOL".to_string() }),
        annotations.get(a_eq_b),
    );
}

#[test]
fn string_compare_should_resolve_to_bool() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        FUNCTION STRING_EQUAL: BOOL
        VAR a,b : STRING; END_VAR

        END_FUNCTION;

        PROGRAM Main
        VAR
            a,b: STRING;
        END_VAR
        a = b;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let a_eq_b = &unit.implementations[1].statements[0];
    assert_debug_snapshot!(annotations.get(a_eq_b).unwrap());
}

#[test]
fn assigning_lword_to_ptr_will_annotate_correctly() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR
            a : POINTER TO INT;
            b : DWORD;
        END_VAR
        b := a;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let a_eq_b = &unit.implementations[0].statements[0];

    let ptr_type = unit.pous[0].variable_blocks[0].variables[0].data_type_declaration.get_name().unwrap();

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = a_eq_b {
        assert_type_and_hint!(&annotations, &index, left, DWORD_TYPE, None);
        assert_type_and_hint!(&annotations, &index, right, ptr_type, Some(DWORD_TYPE));
    }
}

#[test]
fn assigning_ptr_to_lword_will_annotate_correctly() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR
            a : POINTER TO INT;
            b : DWORD;
        END_VAR
        a := b;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let a_eq_b = &unit.implementations[0].statements[0];

    let ptr_type = unit.pous[0].variable_blocks[0].variables[0].data_type_declaration.get_name().unwrap();

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = a_eq_b {
        assert_type_and_hint!(&annotations, &index, left, ptr_type, None);
        assert_type_and_hint!(&annotations, &index, right, DWORD_TYPE, Some(ptr_type));
    }
}

#[test]
fn assigning_ptr_to_lword_will_annotate_correctly2() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR
            a : POINTER TO INT;
            b : DWORD;
        END_VAR
        b := a^;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let a_eq_b = &unit.implementations[0].statements[0];

    let ptr_type = unit.pous[0].variable_blocks[0].variables[0].data_type_declaration.get_name().unwrap();

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = a_eq_b {
        assert_type_and_hint!(&annotations, &index, left, DWORD_TYPE, None);
        assert_type_and_hint!(&annotations, &index, right, INT_TYPE, Some(DWORD_TYPE));

        if let AstNode {
            stmt:
                AstStatement::ReferenceExpr(ReferenceExpr {
                    access: ReferenceAccess::Deref,
                    base: Some(reference),
                    ..
                }),
            ..
        } = right.as_ref()
        {
            assert_type_and_hint!(&annotations, &index, reference, ptr_type, None);
        } else {
            unreachable!()
        }
    } else {
        unreachable!()
    }
}

#[test]
fn address_of_is_annotated_correctly() {
    //GIVEN a NULL assignment to a pointer
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR
            b : INT;
        END_VAR
        REF(b);
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // THEN we want the hint for 'NULL' to be POINTER TO BYTE
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    let s = &unit.implementations[0].statements[0];
    if let Some(&StatementAnnotation::Value { resulting_type }) = annotations.get(s).as_ref() {
        assert_eq!(
            Some(&DataTypeInformation::Pointer {
                inner_type_name: "INT".to_string(),
                name: "__POINTER_TO_INT".to_string(),
                auto_deref: None,
                type_safe: true,
                is_function: false,
            }),
            index.find_effective_type_info(resulting_type),
        );
    } else {
        unreachable!()
    }
}

#[test]
fn pointer_assignment_with_incompatible_types_hints_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "PROGRAM PRG
                VAR
                    x : INT;
                    pt : POINTER TO BYTE;
                END_VAR
                pt := REF(x);
            END_PROGRAM",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let assignment = &unit.implementations[0].statements[0];

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = assignment {
        assert_type_and_hint!(&annotations, &index, left, "__PRG_pt", None);
        assert_type_and_hint!(&annotations, &index, right, "__POINTER_TO_INT", Some("__PRG_pt"));
    }
}

#[test]
fn call_explicit_parameter_name_is_resolved() {
    //GIVEN
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR_INPUT
                a: INT;
                b: DINT;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM PRG
        VAR
            f : fb;
        END_VAR
            f(b:= 1, a:= 3);
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    // should be the call statement
    // should contain array access as operator
    let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
        &unit.implementations[1].statements[0]
    else {
        unreachable!("expected callstatement")
    };
    let AstNode { stmt: AstStatement::Assignment(Assignment { left: b, .. }), .. } =
        flatten_expression_list(parameters.as_ref().as_ref().unwrap())[0]
    else {
        unreachable!()
    };
    let AstNode { stmt: AstStatement::Assignment(Assignment { left: a, .. }), .. } =
        flatten_expression_list(parameters.as_ref().as_ref().unwrap())[1]
    else {
        unreachable!()
    };

    assert_eq!(
        Some(&StatementAnnotation::Variable {
            resulting_type: DINT_TYPE.to_string(),
            qualified_name: "fb.b".to_string(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            auto_deref: None,
        }),
        annotations.get(b.as_ref())
    );

    assert_eq!(
        Some(&StatementAnnotation::Variable {
            resulting_type: INT_TYPE.to_string(),
            qualified_name: "fb.a".to_string(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Input),
            auto_deref: None,
        }),
        annotations.get(a)
    );
}

#[test]
fn call_on_function_block_array() {
    //GIVEN
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
        END_FUNCTION_BLOCK

        PROGRAM PRG
        VAR
            fbs : ARRAY[1..2] OF fb;
        END_VAR
            fbs[1]();
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    // should be the call statement
    let statements = &unit.implementations[1].statements[0];
    // should contain array access as operator
    let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = statements else {
        unreachable!("expected callstatement")
    };
    assert!(matches!(
        operator.as_ref(),
        &AstNode {
            stmt: AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Index(_), .. }),
            ..
        }
    ),);

    let annotation = annotations.get(operator.as_ref());
    assert_eq!(Some(&StatementAnnotation::Value { resulting_type: "fb".into() }), annotation);
}

#[test]
fn and_statement_of_bools_results_in_bool() {
    //GIVEN
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM PRG
        VAR
            a,b : BOOL;
        END_VAR

            a AND b;
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let a_and_b = &unit.implementations[0].statements[0];
    // a AND b should be treated as i1
    assert_type_and_hint!(&annotations, &index, a_and_b, BOOL_TYPE, None);
}

#[test]
fn and_statement_of_dints_results_in_dint() {
    //GIVEN
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM PRG
        VAR
            a,b : DINT;
            c,d : INT;
        END_VAR

            a AND b;
            c AND d;
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    // a AND b should be treated as DINT
    assert_type_and_hint!(&annotations, &index, &unit.implementations[0].statements[0], DINT_TYPE, None);
    // c AND d should be treated as DINT
    assert_type_and_hint!(&annotations, &index, &unit.implementations[0].statements[0], DINT_TYPE, None);
}

#[test]
fn resolve_recursive_function_call() {
    //GIVEN
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo : DINT
        VAR_INPUT
            input1 : DINT;
        END_VAR
        VAR_IN_OUT
            inout1 : DINT;
        END_VAR
        VAR_OUTPUT
            output1 : DINT;
        END_VAR
        VAR
            var1, var2, var3 : DINT;
        END_VAR
            foo(input1 := var1, inout1 := var2, output1 => var3, );
            foo := var1;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let type_map = annotations.type_map;

    let call = &unit.implementations[0].statements[0];

    let AstStatement::CallStatement(data) = call.get_stmt() else {
        unreachable!();
    };

    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "DINT".into(),
            qualified_name: "foo".into(),
            generic_name: None,
            call_name: None
        }),
        type_map.get(&data.operator.get_id())
    );

    // insta::assert_snapshot!(annotated_types);
}

#[test]
fn resolve_recursive_program_call() {
    //GIVEN
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        PROGRAM mainProg
        VAR_INPUT
            input1 : DINT;
        END_VAR
        VAR_IN_OUT
            inout1 : DINT;
        END_VAR
        VAR_OUTPUT
            output1 : DINT;
        END_VAR
        VAR
            var1, var2, var3 : DINT;
        END_VAR
            mainProg(input1 := var1, inout1 := var2, output1 => var3, );
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let type_map = annotations.type_map;

    let call = &unit.implementations[0].statements[0];
    let AstStatement::CallStatement(data) = call.get_stmt() else {
        unreachable!();
    };

    assert_eq!(
        Some(&StatementAnnotation::Program { qualified_name: "mainProg".into() }),
        type_map.get(&data.operator.get_id())
    );

    // insta::assert_snapshot!(annotated_types);
}

#[test]
fn function_block_initialization_test() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
            FUNCTION_BLOCK TON
            VAR_INPUT
              PT: TIME;
            END_VAR
            END_FUNCTION_BLOCK


            PROGRAM main
            VAR
                timer : TON := (PT := T#0s);
            END_VAR
            END_PROGRAM
            ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    //PT will be a TIME variable, qualified name will be TON.PT
    let statement = unit.pous[1].variable_blocks[0].variables[0].initializer.as_ref().unwrap();
    let AstStatement::ParenExpression(expr) = statement.get_stmt() else { panic!() };
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } = expr.as_ref() {
        let left = left.as_ref();
        let annotation = annotations.get(left).unwrap();
        assert_eq!(
            annotation,
            &StatementAnnotation::Variable {
                resulting_type: "TIME".into(),
                qualified_name: "TON.PT".into(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Input),
                auto_deref: None,
            }
        )
    } else {
        unreachable!("Should be an assignment")
    }
}

#[test]
fn undeclared_varargs_type_hint_promoted_correctly() {
    // GIVEN a variadic function without type declarations
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
            FUNCTION variadic : BOOL
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM main
            VAR
                float: REAL := 3.0;
                double: LREAL := 4.0;
                u1: BOOL;
                u8: USINT := 255;
                short: INT := -3;
                long: DINT := 2_000_000_000;
                longlong: LINT := 16_000_000_000;
            END_VAR
                variadic(float, double, u1, u8, short, long, longlong, 'hello');
            END_PROGRAM
            ",
        id_provider.clone(),
    );

    // WHEN called with numerical types
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let call_stmt = &unit.implementations[1].statements[0];
    // THEN types smaller than LREAL/DINT get promoted while booleans and other types stay untouched.
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = call_stmt {
        let parameters = flatten_expression_list(parameters.as_ref().as_ref().unwrap());
        assert_type_and_hint!(&annotations, &index, parameters[0], REAL_TYPE, Some(LREAL_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[1], LREAL_TYPE, Some(LREAL_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[2], BOOL_TYPE, None);
        assert_type_and_hint!(&annotations, &index, parameters[3], USINT_TYPE, Some(UDINT_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[4], INT_TYPE, Some(DINT_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[5], DINT_TYPE, Some(DINT_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[6], LINT_TYPE, Some(LINT_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[7], "__STRING_5", None);
    } else {
        unreachable!();
    }
}

#[test]
fn passing_a_function_as_param_correctly_resolves_as_variable() {
    let id_provider = IdProvider::default();
    // GIVEN a function
    let (unit, mut index) = index_with_ids(
        r#"
        {external}
        FUNCTION printf : DINT
        VAR_IN_OUT
            format : STRING;
        END_VAR
        VAR_INPUT
            args: ...;
        END_VAR
        END_FUNCTION

        FUNCTION main : DINT
            printf('Value %d, %d, %d', main, main * 10, main * 100);
        END_FUNCTION
    "#,
        id_provider.clone(),
    );

    // WHEN calling another function with itself as parameter
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let call_stmt = &unit.implementations[1].statements[0];
    // THEN the type of the parameter resolves to the original function type
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = call_stmt {
        let parameters = flatten_expression_list(parameters.as_ref().as_ref().unwrap());
        assert_type_and_hint!(&annotations, &index, parameters[1], DINT_TYPE, Some(DINT_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[2], DINT_TYPE, Some(DINT_TYPE));
        assert_type_and_hint!(&annotations, &index, parameters[3], DINT_TYPE, Some(DINT_TYPE));
    } else {
        unreachable!()
    }
}

#[test]
fn resolve_return_variable_in_nested_call() {
    let id_provider = IdProvider::default();
    // GIVEN a call statement where we take the adr of the return-variable
    let src = "
        FUNCTION main : DINT
        VAR
            x1, x2 : DINT;
        END_VAR
        x1 := SMC_Read(
                    ValAddr := ADR(main));
        END_FUNCTION
        FUNCTION SMC_Read : DINT
        VAR_INPUT
            ValAddr : LWORD;
        END_VAR
        END_FUNCTION
          ";
    let (unit, mut index) = index_with_ids(src, id_provider.clone());

    // THEN we check if the adr(main) really resolved to the return-variable
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let ass = &unit.implementations[0].statements[0];

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = ass {
        if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
            right.as_ref()
        {
            let inner_ass = flatten_expression_list(parameters.as_ref().as_ref().unwrap())[0];
            if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = inner_ass {
                if let AstNode {
                    stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), ..
                } = right.as_ref()
                {
                    let main = flatten_expression_list(parameters.as_ref().as_ref().unwrap())[0];
                    let a = annotations.get(main).unwrap();
                    assert_eq!(
                        a,
                        &StatementAnnotation::Variable {
                            resulting_type: "DINT".to_string(),
                            qualified_name: "main.main".to_string(),
                            constant: false,
                            argument_type: ArgumentType::ByVal(VariableType::Return),
                            auto_deref: None,
                        }
                    )
                }
            }
        }
    }

    // AND we want a call passing the return-variable as apointer (actually the adress as a LWORD)
    // assert_snapshot!(codegen(src));   // TODO moved to codegen tests
}

#[test]
fn hardware_access_types_annotated() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        VAR_GLOBAL
            a AT %IB1.1 : BYTE;
            b AT %QW1.2 : INT;
            c AT %MD1.3 : DINT;
            d AT %GX1.4 : BOOL;
            e AT %IL2.1 : LINT;
        END_VAR
        PROGRAM prg
        VAR
          x1,x2 : BYTE;
          y1,y2 : INT;
          z1 : LINT;
        END_VAR
          x1 := %IB1.1;
          x2 := %QW1.2;
          y1 := %MD1.3;
          y2 := %GX1.4;
          z1 := %Il2.1;
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[0]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "BYTE",
            qualified_name: "__PI_1_1",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be assignment")
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[1]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "INT",
            qualified_name: "__PI_1_2",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be assignment")
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[2]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "DINT",
            qualified_name: "__M_1_3",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be assignment")
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[3]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "BOOL",
            qualified_name: "__G_1_4",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be assignment")
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[4]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "LINT",
            qualified_name: "__PI_2_1",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be assignment")
    }
}

#[test]
fn multiple_pointer_referencing_annotates_correctly() {
    let id_provider = IdProvider::default();
    // GIVEN a variable which is referenced multiple times with consecutive address operators
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM PRG
        VAR
            a : BYTE;
        END_VAR
            REF(REF(a));
        END_PROGRAM",
        id_provider.clone(),
    );
    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    index.import(std::mem::take(&mut annotations.new_index));

    // THEN it is correctly annotated with nested pointers
    let AstStatement::CallStatement(CallStatement { parameters, .. }) = &statements[0].get_stmt() else {
        unreachable!();
    };

    let AstStatement::CallStatement(CallStatement { parameters, .. }) =
        &parameters.as_ref().unwrap().get_stmt()
    else {
        unreachable!();
    };

    let parameters = parameters.as_ref().unwrap();

    assert_type_and_hint!(&annotations, &index, &parameters, "BYTE", Some("BYTE"));
}

#[test]
fn multiple_pointer_with_dereference_annotates_and_nests_correctly() {
    let id_provider = IdProvider::default();
    // GIVEN a parenthesized, double-pointer
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM PRG
        VAR
            a : BYTE;
        END_VAR
            (REF(REF(a)))^;
        END_PROGRAM",
        id_provider.clone(),
    );
    // WHEN it is dereferenced once
    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statement = &unit.implementations[0].statements[0];
    index.import(std::mem::take(&mut annotations.new_index));

    // (REF(REF(a)))^
    //  ^^^^^^^^^^^
    let AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Deref, base: Some(value) }) =
        statement.get_stmt()
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, value, "__POINTER_TO___POINTER_TO_BYTE", None);

    // (REF(REF(a)))^
    //      ^^^^^^
    let AstStatement::CallStatement(CallStatement { parameters, .. }) = value.get_stmt_peeled() else {
        unreachable!()
    };
    assert_type_and_hint!(
        &annotations,
        &index,
        parameters.as_ref().unwrap(),
        "__POINTER_TO_BYTE",
        Some("__POINTER_TO_BYTE")
    );

    // (REF(REF(a)))^
    //          ^
    let AstStatement::CallStatement(CallStatement { parameters, .. }) =
        parameters.as_ref().unwrap().get_stmt_peeled()
    else {
        unreachable!()
    };
    assert_type_and_hint!(&annotations, &index, parameters.as_ref().unwrap(), "BYTE", Some("BYTE"));
}

#[test]
fn multiple_negative_annotates_correctly() {
    let id_provider = IdProvider::default();
    // GIVEN a variable which is prefixed with two minus signs
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM PRG
        VAR
            a : DINT;
        END_VAR
            --a;
            -(-a);
        END_PROGRAM",
        id_provider.clone(),
    );

    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statements = &unit.implementations[0].statements;
    index.import(std::mem::take(&mut annotations.new_index));

    // THEN it is correctly annotated
    if let AstNode { stmt: AstStatement::UnaryExpression(UnaryExpression { value, .. }), .. } = &statements[0]
    {
        assert_type_and_hint!(&annotations, &index, value, DINT_TYPE, None);

        if let AstNode { stmt: AstStatement::UnaryExpression(UnaryExpression { value, .. }), .. } =
            &value.as_ref()
        {
            assert_type_and_hint!(&annotations, &index, value, DINT_TYPE, None);
        }
    }

    if let AstNode { stmt: AstStatement::UnaryExpression(UnaryExpression { value, .. }), .. } = &statements[1]
    {
        assert_type_and_hint!(&annotations, &index, value, DINT_TYPE, None);

        if let AstNode { stmt: AstStatement::UnaryExpression(UnaryExpression { value, .. }), .. } =
            &value.as_ref()
        {
            assert_type_and_hint!(&annotations, &index, value, DINT_TYPE, None);
        }
    }
}

#[test]
fn array_with_parenthesized_expression() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        "
        TYPE foo : STRUCT
            idx : DINT;
            val : DINT;
        END_STRUCT END_TYPE

        PROGRAM main
            VAR
                arr : ARRAY[1..2] OF foo := [(idx := 0, val := 0), (idx := 1, val := 1)];
            END_VAR
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    index.import(std::mem::take(&mut annotations.new_index));

    let container_name = &unit.implementations[0].name;
    let members = index.get_container_members(container_name);
    assert_eq!(1, members.len());

    let AstStatement::Literal(AstLiteral::Array(Array { elements })) = index
        .get_const_expressions()
        .maybe_get_constant_statement(&members[0].initial_value)
        .map(AstNode::get_stmt)
        .unwrap()
    else {
        panic!()
    };

    let AstStatement::ExpressionList(expressions) = elements.as_ref().unwrap().get_stmt() else { panic!() };

    // We want to verify if every expression within parentheses got a type-hint, e.g.
    // ARRAY[1..2] OF foo := [(idx := 0, val := 0), ...]
    //                        ^^^^^^^^^^^^^^^^^^^^ -> should have a type hint @ `foo`
    let target = index.find_effective_type_by_name("foo").unwrap();
    for expression in expressions.iter().map(AstNode::get_stmt) {
        let AstStatement::ParenExpression(expression) = expression else { panic!() };
        let hint = annotations.get_type_hint(expression, &index).unwrap();

        assert!(expression.is_expression_list());
        assert_eq!(target, hint);
    }
}

#[test]
fn array_of_struct_with_initial_values_annotated_correctly() {
    let id_provider = IdProvider::default();
    // GIVEN
    let (unit, mut index) = index_with_ids(
        "
        TYPE myStruct : STRUCT
                a, b : DINT;
                c : ARRAY[0..1] OF DINT;
            END_STRUCT
        END_TYPE

        PROGRAM main
        VAR
            arr : ARRAY[0..1] OF myStruct := [(a := 10, b := 20, c := [30, 40]), (a := 50, b := 60, c := [70, 80])];
        END_VAR
        END_PROGRAM",
        id_provider.clone(),
    );

    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    index.import(std::mem::take(&mut annotations.new_index));

    let container_name = &unit.implementations[0].name; // main
    let members = index.get_container_members(container_name);
    // there is only one member => main.arr
    assert_eq!(1, members.len());

    let AstStatement::Literal(AstLiteral::Array(array)) = index
        .get_const_expressions()
        .maybe_get_constant_statement(&members[0].initial_value)
        .map(|it| it.get_stmt())
        .unwrap()
    else {
        panic!()
    };
    let AstStatement::ExpressionList(expressions) = array.elements().unwrap().get_stmt() else { panic!() };

    // we initialized the array with 2 structs
    assert_eq!(2, expressions.len());
    let target_type =
        index.find_effective_type_by_name("myStruct").expect("at this point we should have the type");
    // each expression is an expression list and contains assignments for the struct fields (a, b, c)
    for e in expressions {
        // the expression list should be annotated with the structs type
        let type_hint = annotations.get_type_hint(e, &index).expect("we should have a type hint");
        assert_eq!(target_type, type_hint);

        // we have three assignments (a, b, c)
        let assignments = flatten_expression_list(e);
        assert_eq!(3, assignments.len());
        // the last expression of the list is the assignment to myStruct.c (array initialization)
        if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } =
            assignments.last().expect("this should be the array initialization for myStruct.c")
        {
            // the array initialization should be annotated with the correct type hint (myStruct.c type)
            let target_type = annotations.get_type(left, &index).expect("we should have the type");
            let array_init_type =
                annotations.get_type_hint(right, &index).expect("we should have a type hint");
            assert_eq!(target_type, array_init_type);
        } else {
            panic!("should be an assignment")
        }
    }
}

#[test]
fn parameter_down_cast_test() {
    //GIVEN some implicit downcasts in call-parameters
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo : INT
            VAR_INPUT
                i : SINT;
                ii : INT;
                di : DINT;
                li : LINT;
            END_VAR
        END_FUNCTION

        PROGRAM PRG
            VAR
                i : SINT;
                ii : INT;
                di : DINT;
                li : LINT;
            END_VAR
            foo(
                ii,     // downcast
                di,     // downcast
                li,     // downcast
                li);    // ok

            foo(
                i  := ii,     // downcast
                ii := di,     // downcast
                di := li,     // downcast
                li := li);    // ok
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    //WHEN the AST is annotated
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let statements = &unit.implementations[1].statements;

    // THEN check if downcasts are detected for implicit parameters
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
        &statements[0]
    {
        let parameters = flatten_expression_list(parameters.as_ref().as_ref().unwrap());
        assert_type_and_hint!(&annotations, &index, parameters[0], INT_TYPE, Some(SINT_TYPE)); // downcast from type to type-hint!
        assert_type_and_hint!(&annotations, &index, parameters[1], DINT_TYPE, Some(INT_TYPE)); // downcast!
        assert_type_and_hint!(&annotations, &index, parameters[2], LINT_TYPE, Some(DINT_TYPE)); // downcast!
        assert_type_and_hint!(&annotations, &index, parameters[3], LINT_TYPE, Some(LINT_TYPE));
        // ok!
    }

    // THEN check if downcasts are detected for explicit parameters
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
        &statements[1]
    {
        let parameters = flatten_expression_list(parameters.as_ref().as_ref().unwrap())
            .iter()
            .map(|it| {
                if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = it {
                    return right.as_ref();
                }
                unreachable!()
            })
            .collect::<Vec<_>>();
        assert_type_and_hint!(&annotations, &index, parameters[0], INT_TYPE, Some(SINT_TYPE)); // downcast from type to type-hint!
        assert_type_and_hint!(&annotations, &index, parameters[1], DINT_TYPE, Some(INT_TYPE)); // downcast!
        assert_type_and_hint!(&annotations, &index, parameters[2], LINT_TYPE, Some(DINT_TYPE)); // downcast!
        assert_type_and_hint!(&annotations, &index, parameters[3], LINT_TYPE, Some(LINT_TYPE));
        // ok!
    }
}

#[test]
fn mux_generic_with_strings_is_annotated_correctly() {
    let id_provider = IdProvider::default();
    // GIVEN
    let (unit, mut index) = index_with_ids(
        "
    PROGRAM main
    VAR
        str1 : STRING;
    END_VAR
    VAR_TEMP
        str2 : STRING := 'str2 ';
        str3 : STRING := 'str3 ';
        str4 : STRING := 'str4 ';
    END_VAR
        MUX(2, str2, str3, str4);
        str2;
    END_PROGRAM
        ",
        id_provider.clone(),
    );

    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    index.import(std::mem::take(&mut annotations.new_index));

    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
        &unit.implementations[0].statements[0]
    {
        let list = flatten_expression_list(parameters.as_ref().as_ref().unwrap());

        // MUX(2, str2, str3, str4)
        //     ~
        assert_type_and_hint!(&annotations, &index, list[0], "DINT", Some("DINT"));

        // MUX(2, str2, str3, str4)
        //        ~~~~
        assert_type_and_hint!(&annotations, &index, list[1], "STRING", Some("STRING"));

        // the reference "str2" on its own has no type-hint to string
        assert_type_and_hint!(&annotations, &index, &unit.implementations[0].statements[1], "STRING", None);
    } else {
        panic!("no call to be found")
    }
}

#[test]
fn array_passed_to_function_with_vla_param_is_annotated_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
        END_VAR
            arr[0];
        END_FUNCTION

        FUNCTION main : DINT
        VAR
            a : ARRAY[0..2] OF INT;
        END_VAR
            foo(a);
        END_FUNCTION",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    assert_type_and_hint!(&annotations, &index, stmt, "INT", None);
    if let AstStatement::ReferenceExpr(ReferenceExpr {
        access: ReferenceAccess::Index(_),
        base: Some(reference),
        ..
    }) = stmt.get_stmt()
    {
        assert_type_and_hint!(
            &annotations,
            &index,
            reference.as_ref(),
            "__foo_arr",
            Some("__foo_arr_vla_1_int")
        );
    } else {
        unreachable!()
    }

    let stmt = &unit.implementations[1].statements[0];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt {
        let Some(param) = parameters.as_ref() else { unreachable!() };

        assert_type_and_hint!(&annotations, &index, param, "__main_a", Some("__foo_arr"));
    } else {
        unreachable!()
    }
}

#[test]
fn vla_with_two_arrays() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
    FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
        END_VAR
            arr[0];
        END_FUNCTION

        FUNCTION main : DINT
        VAR
            a : ARRAY[0..2] OF INT;
            b : ARRAY[0..6] OF INT;
        END_VAR
            foo(a);
            foo(b);
        END_FUNCTION
    ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[1].statements[0];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt {
        let Some(param) = parameters.as_ref() else { unreachable!() };

        assert_type_and_hint!(&annotations, &index, param, "__main_a", Some("__foo_arr"));
    } else {
        unreachable!()
    }

    let stmt = &unit.implementations[1].statements[1];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt {
        let Some(param) = parameters.as_ref() else { unreachable!() };

        assert_type_and_hint!(&annotations, &index, param, "__main_b", Some("__foo_arr"));
    } else {
        unreachable!()
    }
}

#[test]
fn action_call_statement_parameters_are_annotated_with_a_type_hint() {
    let id_provider = IdProvider::default();
    // GIVEN
    let (unit, mut index) = index_with_ids(
        r#"
    FUNCTION_BLOCK fb_t
    VAR
        var1 : ARRAY[0..10] OF WSTRING;
        var2 : ARRAY[0..10] OF WSTRING;
    END_VAR
    VAR_INPUT
        in1 : DINT;
        in2 : LWORD;
    END_VAR
    END_FUNCTION_BLOCK

    ACTIONS fb_t
    ACTION foo
    END_ACTION
    END_ACTIONS

    FUNCTION main : DINT
    VAR
        fb: fb_t;
        str: STRING;
    END_VAR
        fb.foo(str, str);
    END_FUNCTION
    "#,
        id_provider.clone(),
    );

    let mut annotations = annotate_with_ids(&unit, &mut index, id_provider);
    index.import(std::mem::take(&mut annotations.new_index));

    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } =
        &unit.implementations[2].statements[0]
    {
        let list = flatten_expression_list(parameters.as_ref().as_ref().unwrap());

        assert_type_and_hint!(&annotations, &index, list[0], "STRING", Some("DINT"));
        assert_type_and_hint!(&annotations, &index, list[1], "STRING", Some("LWORD"));
    } else {
        panic!("no call to be found")
    }
}

#[test]
fn action_called_from_other_action_resolved() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        PROGRAM mainProg
        VAR
        END_VAR
            act1();
        END_PROGRAM

        ACTIONS
        ACTION act1
            act2();
        END_ACTION
        ACTION act2
            act1();
        END_ACTION
        END_ACTIONS
        "#,
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    //Actions are annotated corretly
    let AstStatement::CallStatement(CallStatement { operator, .. }) =
        unit.implementations[0].statements[0].get_stmt()
    else {
        unreachable!()
    };
    assert_eq!(annotations.get_call_name(operator).unwrap(), "mainProg.act1");

    let AstStatement::CallStatement(CallStatement { operator, .. }) =
        unit.implementations[1].statements[0].get_stmt()
    else {
        unreachable!()
    };
    assert_eq!(annotations.get_call_name(operator).unwrap(), "mainProg.act2");

    let AstStatement::CallStatement(CallStatement { operator, .. }) =
        unit.implementations[2].statements[0].get_stmt()
    else {
        unreachable!()
    };
    assert_eq!(annotations.get_call_name(operator).unwrap(), "mainProg.act1");
}

#[test]
fn vla_struct_reference_is_annotated_as_array() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
        END_VAR
            arr;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    let type_ = annotations.get_type(stmt, &index).expect("Couldn't find type");
    let type_hint = annotations.get_type_hint(stmt, &index).expect("Couldn't find type hint");

    assert_eq!(type_, index.get_type("__foo_arr").unwrap());

    assert_eq!(
        type_hint.clone().information,
        DataTypeInformation::Array {
            name: "__foo_arr_vla_1_int".to_string(),
            inner_type_name: "INT".to_string(),
            dimensions: vec![Dimension {
                start_offset: TypeSize::Undetermined,
                end_offset: TypeSize::Undetermined,
            }],
        },
    );
}

#[test]
fn vla_access_is_annotated_correctly() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
        END_VAR
            arr[0];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    if let AstStatement::ReferenceExpr(ReferenceExpr {
        access: ReferenceAccess::Index(_),
        base: Some(base),
        ..
    }) = stmt.get_stmt()
    {
        // entire statement resolves to INT
        assert_type_and_hint!(&annotations, &index, stmt, "INT", None);

        // reference is annotated with type and hint
        assert_type_and_hint!(&annotations, &index, base.as_ref(), "__foo_arr", Some("__foo_arr_vla_1_int"));
    } else {
        panic!("expected an array access, got none")
    }
}

#[test]
fn vla_write_access_is_annotated_correctly() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
        END_VAR
            arr[0] := 0;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } = stmt {
        if let AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Index(_),
            base: Some(reference),
            ..
        }) = left.get_stmt()
        {
            // entire statement resolves to INT
            assert_type_and_hint!(&annotations, &index, left.as_ref(), "INT", None);

            // reference is annotated with type and hint
            assert_type_and_hint!(
                &annotations,
                &index,
                reference.as_ref(),
                "__foo_arr",
                Some("__foo_arr_vla_1_int")
            );
        } else {
            panic!("expected an array access, got none")
        }
    }
}

#[test]
fn writing_value_read_from_vla_to_vla() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr1: ARRAY[*] OF INT;
            arr2: ARRAY[*] OF INT;
        END_VAR
            arr1[0] := arr2[1];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    // both VLA references should receive the same type hint
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = stmt {
        if let AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Index(_),
            base: Some(reference),
            ..
        }) = left.get_stmt()
        {
            // if let AstStatement { stmt: AstStatement::ArrayAccess(ArrayAccess { reference, ..}), ..} = left.as_ref() {
            // entire statement resolves to INT
            assert_type_and_hint!(&annotations, &index, left.as_ref(), "INT", None);

            // reference is annotated with type and hint
            assert_type_and_hint!(
                &annotations,
                &index,
                reference.as_ref(),
                "__foo_arr1",
                Some("__foo_arr1_vla_1_int")
            );
        } else {
            panic!("expected an array access, got none")
        }

        if let AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Index(_),
            base: Some(reference),
            ..
        }) = right.as_ref().get_stmt()
        {
            // entire statement resolves to INT
            assert_type_and_hint!(&annotations, &index, right.as_ref(), "INT", Some("INT"));

            // reference is annotated with type and hint
            assert_type_and_hint!(
                &annotations,
                &index,
                reference.as_ref(),
                "__foo_arr2",
                Some("__foo_arr2_vla_1_int")
            );
        } else {
            panic!("expected an array access, got none")
        }
    }
}

#[test]
fn address_of_works_on_vla() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
            address: LWORD;
        END_VAR
            address := REF(arr);
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt {
        let argument = parameters.as_ref().unwrap();
        if let AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Address,
            base: Some(reference),
            ..
        }) = argument.get_stmt()
        {
            // rhs of assignment resolves to LWORD
            assert_type_and_hint!(
                &annotations,
                &index,
                argument.as_ref(),
                "__POINTER_TO___foo_arr",
                Some("LWORD")
            );

            // unary expression resolves to pointer access to array of INT
            assert_type_and_hint!(
                &annotations,
                &index,
                reference.as_ref(),
                "__foo_arr",
                Some("__foo_arr_vla_1_int")
            );
        } else {
            panic!("expected an array access, got none")
        }
    }
}

#[test]
fn by_ref_vla_access_is_annotated_correctly() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_IN_OUT
            arr: ARRAY[*] OF INT;
        END_VAR
        VAR_INPUT {ref}
            arr2: ARRAY[*] OF INT;
        END_VAR
            arr[0];
            arr2[0];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    if let AstStatement::ReferenceExpr(ReferenceExpr {
        access: ReferenceAccess::Index(_),
        base: Some(reference),
        ..
    }) = stmt.get_stmt()
    {
        // entire statement resolves to INT
        assert_type_and_hint!(&annotations, &index, stmt, "INT", None);

        // reference is annotated with type and hint
        assert_type_and_hint!(
            &annotations,
            &index,
            reference.as_ref(),
            "__foo_arr",
            Some("__foo_arr_vla_1_int")
        );
    } else {
        panic!("expected an array access, got none")
    }

    let stmt = &unit.implementations[0].statements[1];

    if let AstStatement::ReferenceExpr(ReferenceExpr {
        access: ReferenceAccess::Index(_),
        base: Some(reference),
        ..
    }) = stmt.get_stmt()
    {
        // entire statement resolves to INT
        assert_type_and_hint!(&annotations, &index, stmt, "INT", None);

        // reference is annotated with type and hint
        assert_type_and_hint!(
            &annotations,
            &index,
            reference.as_ref(),
            "__foo_arr2",
            Some("__foo_arr2_vla_1_int")
        );
    } else {
        panic!("expected an array access, got none")
    }
}

#[test]
fn vla_call_statement() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..1] OF DINT;
        END_VAR
            foo(arr);
        END_FUNCTION

        FUNCTION foo : DINT
        VAR_INPUT
            vla: ARRAY[*] OF DINT;
        END_VAR
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt else {
        unreachable!();
    };

    let param = parameters.as_ref().unwrap();
    let statement = flatten_expression_list(param)[0];

    assert_type_and_hint!(&annotations, &index, statement, "__main_arr", Some("__foo_vla"));
}

#[test]
fn vla_call_statement_with_nested_arrays() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..1] OF ARRAY[0..1] OF DINT;
        END_VAR
            foo(arr[1]);
        END_FUNCTION

        FUNCTION foo : DINT
        VAR_INPUT
            vla: ARRAY[*] OF DINT;
        END_VAR
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt else {
        unreachable!();
    };

    let param = parameters.as_ref().unwrap();
    let statement = flatten_expression_list(param)[0];

    assert_type_and_hint!(&annotations, &index, statement, "__main_arr_", Some("__foo_vla"));
}

#[test]
fn multi_dimensional_vla_access_is_annotated_correctly() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*, *] OF INT;
        END_VAR
            arr[0, 1];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    if let AstStatement::ReferenceExpr(ReferenceExpr {
        access: ReferenceAccess::Index(_),
        base: Some(reference),
        ..
    }) = stmt.get_stmt()
    {
        // entire statement resolves to INT
        assert_type_and_hint!(&annotations, &index, stmt, "INT", None);

        // reference is annotated with type and hint
        assert_type_and_hint!(
            &annotations,
            &index,
            reference.as_ref(),
            "__foo_arr",
            Some("__foo_arr_vla_2_int")
        );
    } else {
        panic!("expected an array access, got none")
    }
}

#[test]
fn vla_access_assignment_receives_the_correct_type_hint() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*] OF INT;
        END_VAR
            foo := arr[0];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = stmt else {
        panic!("expected an assignment, got none")
    };
    // RHS resolves to INT and receives type-hint to DINT
    assert_type_and_hint!(&annotations, &index, right.as_ref(), "INT", Some("DINT"));
}

#[test]
fn multi_dim_vla_access_assignment_receives_the_correct_type_hint() {
    let id_provider = IdProvider::default();

    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION foo : DINT
        VAR_INPUT
            arr: ARRAY[*, *] OF INT;
        END_VAR
            foo := arr[0, 1];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];

    let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = stmt else {
        panic!("expected an assignment, got none")
    };
    // RHS resolves to INT and receives type-hint to DINT
    assert_type_and_hint!(&annotations, &index, right.as_ref(), "INT", Some("DINT"));
}

#[test]
fn function_call_resolves_correctly_to_pou_rather_than_local_variable() {
    let id_provider = IdProvider::default();

    // Verify that `a()` has an annotation on `C` rather than `A` or `B.a`
    let (unit, mut index) = index_with_ids(
        r"
        FUNCTION_BLOCK A
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK B
        VAR
            a : C;
        END_VAR

        a();
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK C
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[1].statements[0];

    let AstStatement::CallStatement(data) = stmt.get_stmt() else { unreachable!() };
    assert_type_and_hint!(&annotations, &index, &data.operator, "C", None);
}

#[test]
fn override_is_resolved() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        CLASS cls
            METHOD foo : INT
            END_METHOD

            METHOD bar : INT
            END_METHOD
        END_CLASS

        CLASS cls2 EXTENDS cls
            METHOD OVERRIDE foo : INT
            END_METHOD
        END_CLASS

        FUNCTION_BLOCK fb
        VAR
            myClass : cls2;
        END_VAR

        myClass.foo();
        myClass.bar();
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let method_call = &unit.implementations[5].statements[0];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = method_call {
        assert_eq!(
            Some(&StatementAnnotation::Function {
                return_type: "INT".to_string(),
                qualified_name: "cls2.foo".to_string(),
                generic_name: None,
                call_name: None,
            }),
            annotations.get(operator)
        );
    }
    let method_call = &unit.implementations[5].statements[1];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = method_call {
        assert_eq!(
            Some(&StatementAnnotation::Function {
                return_type: "INT".to_string(),
                qualified_name: "cls.bar".to_string(),
                generic_name: None,
                call_name: None,
            }),
            annotations.get(operator)
        );
    }
}

#[test]
fn override_in_grandparent_is_resolved() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        CLASS cls
        METHOD foo : INT
        END_METHOD
        METHOD bar : INT
        END_METHOD
        END_CLASS

        CLASS cls1 EXTENDS cls
        METHOD OVERRIDE foo : INT
        END_METHOD
        END_CLASS

        CLASS cls2 EXTENDS cls1
        METHOD OVERRIDE foo : INT
        END_METHOD
        END_CLASS

        FUNCTION_BLOCK fb
        VAR
            myClass : cls2;
        END_VAR

        myClass.foo();
        myClass.bar();
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let method_call = &unit.implementations[7].statements[0];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = method_call {
        assert_eq!(
            Some(&StatementAnnotation::Function {
                return_type: "INT".to_string(),
                qualified_name: "cls2.foo".to_string(),
                generic_name: None,
                call_name: None,
            }),
            annotations.get(operator)
        );
    }
    let method_call = &unit.implementations[7].statements[1];
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = method_call {
        assert_eq!(
            Some(&StatementAnnotation::Function {
                return_type: "INT".to_string(),
                qualified_name: "cls.bar".to_string(),
                generic_name: None,
                call_name: None,
            }),
            annotations.get(operator)
        );
    }
}

#[test]
fn annotate_variable_in_parent_class() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        CLASS cls1
        VAR
            LIGHT: BOOL;
        END_VAR
        END_CLASS

        FUNCTION_BLOCK cls2 EXTENDS cls1
        VAR
            Light2 : BOOL;
        END_VAR
            LIGHT := TRUE;
            Light2 := LIGHT;
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[1].statements[1]
    {
        let annotation = annotations.get(right);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls1.LIGHT".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[1].statements[1]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls2.Light2".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
}

#[test]
fn annotate_variable_in_grandparent_class() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        CLASS cls0
        VAR
            LIGHT: BOOL;
        END_VAR
        END_CLASS

        CLASS cls1 EXTENDS cls0
        END_CLASS

        FUNCTION_BLOCK cls2 EXTENDS cls1
            LIGHT := TRUE;
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[2].statements[0]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls0.LIGHT".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
}

#[test]
fn annotate_variable_in_field() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        CLASS cls0
        VAR
            LIGHT: BOOL;
        END_VAR
        END_CLASS

        CLASS cls1 EXTENDS cls0
        END_CLASS

        FUNCTION_BLOCK cls2 EXTENDS cls1
        END_FUNCTION_BLOCK

        PROGRAM prog
        VAR
            myClass : cls2;
        END_VAR

        myClass.LIGHT := TRUE;
        END_PROGRAM
        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[3].statements[0]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls0.LIGHT".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
}

#[test]
fn annotate_method_in_super() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        CLASS cls0
        VAR
            LIGHT: BOOL;
        END_VAR

        METHOD meth : DINT
            LIGHT := TRUE;
        END_METHOD
        END_CLASS

        CLASS cls1 EXTENDS cls0
        VAR
            LIGHT1: BOOL;
        END_VAR

        METHOD meth1 : DINT
            LIGHT := TRUE;
            LIGHT1 := TRUE;
        END_METHOD
        END_CLASS

        CLASS cls2 EXTENDS cls1
        VAR
            LIGHT2: BOOL;
        END_VAR
        METHOD meth2 : DINT
            LIGHT := TRUE;
            LIGHT1 := TRUE;
            LIGHT2 := TRUE;
        END_METHOD
        END_CLASS
        ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[2].statements[0]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls0.LIGHT".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[2].statements[1]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls1.LIGHT1".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[4].statements[0]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls0.LIGHT".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[4].statements[1]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls1.LIGHT1".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[4].statements[2]
    {
        let annotation = annotations.get(left);
        assert_eq!(
            &StatementAnnotation::Variable {
                resulting_type: "BOOL".to_string(),
                qualified_name: "cls2.LIGHT2".to_string(),
                constant: false,
                argument_type: ArgumentType::ByVal(VariableType::Local,),
                auto_deref: None,
            },
            annotation.unwrap()
        );
    }
}

// these test checks if builtin calls to GT, LT, GE, LE, EQ, NE are annotated correctly
#[test]
fn comparison_function_replacement_ast_is_identical_to_using_symbols() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
        FUNCTION foo: DINT
        VAR
            a: DINT;
            b: DINT;
            c: REAL;
            d: DATE;
        END_VAR
            a > b AND b > c AND c > d;
            GT(a, b, c, d);
            a <= b AND b <= c AND c <= d;
            LE(a, b, c, d);
        END_FUNCTION
    ",
        id_provider.clone(),
    );

    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    // check if a > b AND b > c AND c < d produces the same AST to GT(a, b, c, d)
    let stmt = &unit.implementations[0].statements[0];
    let AstNode { stmt: expected, .. } = stmt;

    let stmt = &unit.implementations[0].statements[1];
    let Some(StatementAnnotation::ReplacementAst { statement }) = annotations.get(stmt) else {
        unreachable!()
    };
    let AstNode { stmt: actual, .. } = statement;

    assert_eq!(format!("{:#?}", expected), format!("{:#?}", actual));

    // check if a <= b AND b <= c AND c <= d produces the same AST to LE(a, b, c, d)
    let stmt = &unit.implementations[0].statements[2];
    let AstNode { stmt: expected, .. } = stmt;

    let stmt = &unit.implementations[0].statements[3];
    let Some(StatementAnnotation::ReplacementAst { statement }) = annotations.get(stmt) else {
        unreachable!()
    };
    let AstNode { stmt: actual, .. } = statement;

    assert_eq!(format!("{:#?}", expected), format!("{:#?}", actual))
}

#[test]
fn builtin_gt_replacement_ast() {
    insta::assert_debug_snapshot!(generate_comparison_test("GT"));
}
#[test]
fn builtin_ge_replacement_ast() {
    insta::assert_debug_snapshot!(generate_comparison_test("GE"));
}

#[test]
fn builtin_eq_replacement_ast() {
    insta::assert_debug_snapshot!(generate_comparison_test("EQ"));
}

#[test]
fn builtin_lt_replacement_ast() {
    insta::assert_debug_snapshot!(generate_comparison_test("LT"));
}

#[test]
fn builtin_le_replacement_ast() {
    insta::assert_debug_snapshot!(generate_comparison_test("LE"));
}

#[test]
fn builtin_ne_replacement_ast() {
    insta::assert_debug_snapshot!(generate_comparison_test("NE"));
}

// Helper function to generate the comparison test
fn generate_comparison_test(operator: &str) -> StatementAnnotation {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        format!(
            "
            FUNCTION main : DINT
            VAR
                a : DINT;
                b : INT;
                c : LINT;
                d : LWORD;
            END_VAR
                {}(a, b, c, d);
            END_FUNCTION
            ",
            operator
        ),
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    let stmt = &unit.implementations[0].statements[0];
    annotations.get(stmt).unwrap().clone()
}

#[test]
fn builtin_add_replacement_ast() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
            FUNCTION main : DINT
            VAR
                a : DINT;
                b : INT;
                c : LINT;
                d : REAL;
            END_VAR
                ADD(a, b, c, d);
            END_FUNCTION
            ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    let stmt = &unit.implementations[0].statements[0];
    insta::assert_debug_snapshot!(annotations.get(stmt));
}

#[test]
fn builtin_add_doesnt_annotate_replacement_ast_when_called_with_incorrect_type_nature() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
            FUNCTION main : DINT
            VAR
                a : DINT;
                b : INT;
                c : STRING;
                d : TIME;
            END_VAR
                ADD(a, b, c, d);
            END_FUNCTION
            ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    let stmt = &unit.implementations[0].statements[0];
    if let Some(StatementAnnotation::ReplacementAst { statement }) = annotations.get(stmt) {
        panic!("Expected no replacement ast, got {:?}", statement)
    }
}

#[test]
fn hardware_address_in_body_resolves_to_global_var() {
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        "
            VAR_GLOBAL
                myVarOut AT %QX1.2.3 : BOOL;
                myVarIN AT %IX1.2.3 : BOOL;
            END_VAR
            FUNCTION main : DINT
            VAR
            END_VAR
                %QX1.2.3 := TRUE;
                myVarIn := %QX1.2.3;
            END_FUNCTION
            ",
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    let stmt = &unit.implementations[0].statements[0].get_stmt();
    if let AstStatement::Assignment(Assignment { left, .. }) = stmt {
        insta::assert_debug_snapshot!(annotations.get(left).unwrap(), @r#"
        Variable {
            resulting_type: "BOOL",
            qualified_name: "__PI_1_2_3",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Should be an assignment")
    }
    let stmt = &unit.implementations[0].statements[1].get_stmt();
    if let AstStatement::Assignment(Assignment { right, .. }) = stmt {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "BOOL",
            qualified_name: "__PI_1_2_3",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Should be an assignment")
    }
}

#[test]
fn internal_var_config_global_resolves() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        VAR_CONFIG
            prog.instance1.foo AT %IX1.2.1 : DINT;
        END_VAR

        FUNCTION_BLOCK FB
        VAR
            foo AT %I* : DINT;
        END_VAR
        END_FUNCTION_BLOCK

        PROGRAM prog
        VAR
            instance1: FB;
        END_VAR
            instance1();
        END_PROGRAM

        FUNCTION main : DINT
            %IX1.2.1 := 23;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    if let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } =
        &unit.implementations[2].statements[0]
    {
        insta::assert_debug_snapshot!(annotations.get(left).unwrap(), @r#"
        Variable {
            resulting_type: "DINT",
            qualified_name: "__PI_1_2_1",
            constant: false,
            argument_type: ByVal(
                Global,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be assignment")
    }
}

#[test]
fn reference_to_alloca_resolved() {
    let mut id_provider = IdProvider::default();
    let (mut unit, mut index) = index_with_ids(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
        END_VAR
        x := foo;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    unit.implementations[0].statements.insert(
        0,
        AstNode {
            stmt: AstStatement::AllocationStatement(Allocation {
                name: "foo".to_string(),
                reference_type: "DINT".to_string(),
                statement_scoped: true,
            }),
            id: id_provider.next_id(),
            location: SourceLocation::internal(),
            metadata: None,
        },
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    //Make sure the assignment is correctly resolved

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[1]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "DINT",
            qualified_name: "main.foo",
            constant: false,
            argument_type: ByVal(
                Temp,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be an assignment");
    }
}

#[test]
fn reference_to_alloca_nested_resolved() {
    let mut id_provider = IdProvider::default();
    let (mut unit, mut index) = index_with_ids(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
        END_VAR
        x := foo; //0 - Non resolvable
        // 1 - alloca foo added programatically
        x := foo; // 2 - Resolves to foo
        x := baz; // 3 - Non resolvable
        IF foo > 10 THEN // 4
            // 4-0 alloca baz added programatically
            x := baz; //4-1 Resolves to baz
        END_IF
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    unit.implementations[0].statements.insert(
        1,
        AstNode {
            stmt: AstStatement::AllocationStatement(Allocation {
                name: "foo".to_string(),
                reference_type: "DINT".to_string(),
                statement_scoped: true,
            }),
            id: id_provider.next_id(),
            location: SourceLocation::internal(),
            metadata: None,
        },
    );

    if let AstNode {
        stmt: AstStatement::ControlStatement(AstControlStatement::If(IfStatement { blocks, .. })),
        ..
    } = &mut unit.implementations[0].statements[4]
    {
        blocks[0].body.insert(
            0,
            AstNode {
                stmt: AstStatement::AllocationStatement(Allocation {
                    name: "baz".to_string(),
                    reference_type: "DINT".to_string(),
                    statement_scoped: true,
                }),
                id: id_provider.next_id(),
                location: SourceLocation::internal(),
                metadata: None,
            },
        );
    };

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    //Make sure the assignment is correctly resolved

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[0]
    {
        assert_eq!(annotations.get(right), None);
    } else {
        unreachable!("Must be an assignment");
    }

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[3]
    {
        assert_eq!(annotations.get(right), None);
    } else {
        unreachable!("Must be an assignment");
    }

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } =
        &unit.implementations[0].statements[2]
    {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "DINT",
            qualified_name: "main.foo",
            constant: false,
            argument_type: ByVal(
                Temp,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be an assignment");
    }

    let AstNode {
        stmt: AstStatement::ControlStatement(AstControlStatement::If(IfStatement { blocks, .. })),
        ..
    } = &unit.implementations[0].statements[4]
    else {
        unreachable!("Must be an if statetment");
    };

    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &blocks[0].body[1] {
        insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
        Variable {
            resulting_type: "DINT",
            qualified_name: "main.baz",
            constant: false,
            argument_type: ByVal(
                Temp,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Must be an assignment");
    }
}

#[test]
fn reference_inside_array_access_index_is_resolved() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION main : DINT
            VAR
                arr : ARRAY[1..5] OF DINT;
                idx : DINT;
            END_VAR

            arr[idx];
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];
    if let AstNode {
        stmt: AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Index(idx), .. }),
        ..
    } = stmt
    {
        insta::assert_debug_snapshot!(annotations.get(idx).unwrap(), @r#"
        Variable {
            resulting_type: "DINT",
            qualified_name: "main.idx",
            constant: false,
            argument_type: ByVal(
                Local,
            ),
            auto_deref: None,
        }
        "#);
    } else {
        unreachable!("Expected a reference expression")
    }
}

#[test]
fn global_namespace_operator_is_resolved() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        VAR_GLOBAL
            foo : DINT;
        END_VAR

        FUNCTION idk
            VAR_INPUT
                in : DINT;
            END_VAR
        END_FUNCTION

        FUNCTION main
            VAR
                foo : DINT;
            END_VAR

            .foo;
            idk(.foo);
            foo := .foo;
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    // .foo
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[1].statements[0];
    let AstNode {
        stmt: AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Global(node), .. }),
        ..
    } = stmt
    else {
        unreachable!()
    };

    insta::assert_debug_snapshot!(annotations.get(node).unwrap(), @r#"
    Variable {
        resulting_type: "DINT",
        qualified_name: "foo",
        constant: false,
        argument_type: ByVal(
            Global,
        ),
        auto_deref: None,
    }
    "#);

    // idk(.foo)
    let stmt = &unit.implementations[1].statements[1];
    let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = stmt else {
        unreachable!()
    };

    let param = parameters.as_ref().unwrap();
    let statement = flatten_expression_list(param)[0];

    insta::assert_debug_snapshot!(annotations.get(statement).unwrap(), @r#"
    Variable {
        resulting_type: "DINT",
        qualified_name: "foo",
        constant: false,
        argument_type: ByVal(
            Global,
        ),
        auto_deref: None,
    }
    "#);

    // foo := .foo
    let stmt = &unit.implementations[1].statements[2];
    let AstNode { stmt: AstStatement::Assignment(Assignment { left, right, .. }), .. } = stmt else {
        unreachable!()
    };

    insta::assert_debug_snapshot!(annotations.get(left).unwrap(), @r#"
    Variable {
        resulting_type: "DINT",
        qualified_name: "main.foo",
        constant: false,
        argument_type: ByVal(
            Local,
        ),
        auto_deref: None,
    }
    "#);

    insta::assert_debug_snapshot!(annotations.get(right).unwrap(), @r#"
    Variable {
        resulting_type: "DINT",
        qualified_name: "foo",
        constant: false,
        argument_type: ByVal(
            Global,
        ),
        auto_deref: None,
    }
    "#);
}

#[test]
fn global_namespace_operator_is_not_resolved() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION main
            .foo
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[0].statements[0];
    let AstNode {
        stmt: AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Global(node), .. }),
        ..
    } = stmt
    else {
        unreachable!()
    };

    assert_eq!(annotations.get(node), None);
}

#[test]
fn implicit_output_assignment_arguments_are_annotated() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR
                placeholder_one : DINT;
            END_VAR
            VAR_OUTPUT
                x : DINT;
                y : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                fb : fb;
                x_local : DINT := 1;
                y_local : BOOL := TRUE;
            END_VAR

            fb(x_local, y_local);
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[1].statements[0];
    let AstStatement::CallStatement(CallStatement { parameters, .. }) = stmt.get_stmt() else {
        unreachable!()
    };

    let AstStatement::ExpressionList(expressions) = &parameters.as_ref().unwrap().as_ref().stmt else {
        unreachable!()
    };

    insta::assert_debug_snapshot!(annotations.get_hint(&expressions[0]).unwrap(), @r#"
    Argument {
        resulting_type: "DINT",
        position: 1,
        depth: 0,
        pou: "fb",
    }
    "#);

    insta::assert_debug_snapshot!(annotations.get_hint(&expressions[1]).unwrap(), @r#"
    Argument {
        resulting_type: "BOOL",
        position: 2,
        depth: 0,
        pou: "fb",
    }
    "#);
}

#[test]
fn explicit_output_assignment_arguments_are_annotated() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE foo_struct : STRUCT
            bar : bar_struct;
        END_STRUCT END_TYPE

        TYPE bar_struct : STRUCT
            baz : DINT;
        END_STRUCT END_TYPE

        FUNCTION_BLOCK QUUX
            VAR
                placeholder_one : DINT;
            END_VAR
            VAR_INPUT
                x : DINT;
            END_VAR
            VAR
                placeholder_two : DINT;
            END_VAR
            VAR_OUTPUT
                Q : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION main : DINT
            VAR
                foo : foo_struct;
                f : QUUX;
            END_VAR

            f(x := 0, Q => foo.bar.baz.%W1.%B1.%X3);
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[1].statements[0];
    let AstStatement::CallStatement(CallStatement { parameters, .. }) = stmt.get_stmt() else {
        unreachable!()
    };

    let AstStatement::ExpressionList(expressions) = &parameters.as_ref().unwrap().as_ref().stmt else {
        unreachable!()
    };

    insta::assert_debug_snapshot!(annotations.get_hint(&expressions[0]), @r#"
    Some(
        Argument {
            resulting_type: "DINT",
            position: 1,
            depth: 0,
            pou: "QUUX",
        },
    )
    "#);

    insta::assert_debug_snapshot!(annotations.get_hint(&expressions[1]), @r#"
    Some(
        Argument {
            resulting_type: "BOOL",
            position: 3,
            depth: 0,
            pou: "QUUX",
        },
    )
    "#);
}

#[test]
fn program_call_declared_as_variable_is_annotated() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM ridiculous_chaining
            VAR
                z : DINT;
            END_VAR

            VAR_INPUT
                x, y : DINT;
            END_VAR
        END_PROGRAM

        FUNCTION main
            VAR
                x : DINT := 2;
                y : DINT := 2;
                chainer : ridiculous_chaining;
            END_VAR

            chainer(x, y);
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let stmt = &unit.implementations[1].statements[0];
    let AstStatement::CallStatement(CallStatement { operator, parameters, .. }) = stmt.get_stmt() else {
        unreachable!()
    };

    let AstStatement::ExpressionList(expressions) = &parameters.as_ref().unwrap().as_ref().stmt else {
        unreachable!()
    };

    insta::assert_debug_snapshot!(annotations.get(operator), @r#"
    Some(
        Variable {
            resulting_type: "ridiculous_chaining",
            qualified_name: "main.chainer",
            constant: false,
            argument_type: ByVal(
                Local,
            ),
            auto_deref: None,
        },
    )
    "#);

    insta::assert_debug_snapshot!(annotations.get_hint(&expressions[0]), @r#"
    Some(
        Argument {
            resulting_type: "DINT",
            position: 1,
            depth: 0,
            pou: "ridiculous_chaining",
        },
    )
    "#);

    insta::assert_debug_snapshot!(annotations.get_hint(&expressions[1]), @r#"
    Some(
        Argument {
            resulting_type: "DINT",
            position: 2,
            depth: 0,
            pou: "ridiculous_chaining",
        },
    )
    "#);
}

#[test]
fn this_in_assignments_in_methods() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR
                myvar : INT;
            END_VAR
            METHOD foo : INT
                this^.myvar := 8;
                myvar := this^.myvar;
            END_FUNCTION_BLOCK
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let AstStatement::Assignment(statement_1) = unit.implementations[0].statements[0].get_stmt() else {
        unreachable!()
    };
    let AstStatement::Assignment(statement_2) = unit.implementations[0].statements[1].get_stmt() else {
        unreachable!()
    };
    assert!(index.find_type("fb.__THIS").is_some());
    assert_type_and_hint!(&annotations, &index, &statement_1.left, "INT", None);
    assert_type_and_hint!(&annotations, &index, &statement_2.right, "INT", Some("INT"));
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(deref), .. }) = statement_1.left.get_stmt()
    else {
        unreachable!();
    };
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(this), .. }) = deref.get_stmt() else {
        unreachable!();
    };
    assert_type_and_hint!(&annotations, &index, this, "fb.__THIS", None);
}

#[test]
fn this_in_assignments() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR
                myvar : INT;
            END_VAR
                this^.myvar := 8;
                myvar := this^.myvar;
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let AstStatement::Assignment(statement_1) = unit.implementations[0].statements[0].get_stmt() else {
        unreachable!()
    };
    let AstStatement::Assignment(statement_2) = unit.implementations[0].statements[1].get_stmt() else {
        unreachable!()
    };
    assert!(index.find_type("fb.__THIS").is_some());
    assert_type_and_hint!(&annotations, &index, &statement_1.left, "INT", None);
    assert_type_and_hint!(&annotations, &index, &statement_2.right, "INT", Some("INT"));
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(deref), .. }) = statement_1.left.get_stmt()
    else {
        unreachable!();
    };
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(this), .. }) = deref.get_stmt() else {
        unreachable!();
    };
    assert_type_and_hint!(&annotations, &index, this, "fb.__THIS", None);
}

#[test]
fn this_should_not_be_in_programs() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        PROGRAM myProg
            VAR
                myvar : INT;
            END_VAR
                this^.myvar := 8;
        END_PROGRAM
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let AstStatement::Assignment(statement_1) = unit.implementations[0].statements[0].get_stmt() else {
        unreachable!()
    };
    assert!(index.find_type("myProg.__THIS").is_none());

    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(deref), .. }) = statement_1.left.get_stmt()
    else {
        unreachable!();
    };
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(this), .. }) = deref.get_stmt() else {
        unreachable!();
    };
    assert!(annotations.get(this).is_none());
}

#[test]
fn is_this_in_methods_of_function_blocks() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR
                myvar : INT;
            END_VAR
            METHOD foo : INT
            VAR
                myvar : INT;
            END_VAR
                this^.myvar := 8;
                myvar := this^.myvar;
            END_METHOD
            myvar := this^.myvar;
            foo();
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let AstStatement::Assignment(statement_1) = unit.implementations[0].statements[0].get_stmt() else {
        unreachable!()
    };
    let AstStatement::Assignment(statement_2) = unit.implementations[0].statements[1].get_stmt() else {
        unreachable!()
    };
    assert!(index.find_type("fb.__THIS").is_some());
    assert_type_and_hint!(&annotations, &index, &statement_1.left, "INT", None);
    assert_type_and_hint!(&annotations, &index, &statement_2.right, "INT", Some("INT"));
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(deref), .. }) = statement_1.left.get_stmt()
    else {
        unreachable!();
    };
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(this), .. }) = deref.get_stmt() else {
        unreachable!();
    };
    assert_type_and_hint!(&annotations, &index, this, "fb.__THIS", None);
    // assert_eq!(1, 2);
}

#[test]
fn just_this() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            this;
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statement = &unit.implementations[0].statements[0];
    assert!(index.find_type("fb.__THIS").is_some());
    assert_type_and_hint!(&annotations, &index, statement, "fb.__THIS", None);
}

#[test]
fn this_assignment() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR
                x : REF_TO fb;
            END_VAR
            x := this;
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    annotate_with_ids(&unit, &mut index, id_provider);
    let statement = &unit.implementations[0].statements[0];
    assert!(index.find_type("fb.__THIS").is_some());
    assert_debug_snapshot!(statement, @r#"
    Assignment {
        left: ReferenceExpr {
            kind: Member(
                Identifier {
                    name: "x",
                },
            ),
            base: None,
        },
        right: This,
    }
    "#);
}

#[test]
fn this_call() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK fb
            VAR
x:int;
            END_VAR
            x :=this^.x;
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    annotate_with_ids(&unit, &mut index, id_provider);
    assert!(index.find_type("fb.__THIS").is_some());
}

#[test]
fn this_as_function_parameter() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK FB_Test
            foo2(this);
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let statement = &unit.implementations[0].statements[0];
    let AstStatement::CallStatement(CallStatement { parameters: Some(param), .. }) = statement.get_stmt()
    else {
        unreachable!();
    };
    let Some(StatementAnnotation::Value { resulting_type, .. }) = annotations.get(param) else {
        unreachable!()
    };
    assert_eq!(resulting_type, "FB_Test.__THIS");
    assert!(index.find_type("fb_test.__THIS").is_some());
}

#[test]
fn this_in_conditionals() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK FB_Test
            VAR
                x : INT;
                bo: BOOL;
            END_VAR
            IF this^.bo THEN
                x := 1;
            END_IF
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let AstStatement::ControlStatement(AstControlStatement::If(IfStatement { blocks, .. })) =
        unit.implementations[0].statements[0].get_stmt()
    else {
        unreachable!();
    };
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(deref), .. }) = blocks[0].condition.get_stmt()
    else {
        unreachable!();
    };
    let AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }) = deref.get_stmt() else {
        unreachable!()
    };
    let StatementAnnotation::Value { resulting_type, .. } = annotations.get(base).expect("damn") else {
        unreachable!()
    };
    assert_eq!(resulting_type, "FB_Test.__THIS");
    assert!(index.find_type("fb_test.__THIS").is_some());
}

#[test]
fn named_arguments_are_annotated_with_location_and_depth() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        FUNCTION_BLOCK FbA
            VAR
                fillerA: DINT;
            END_VAR

            VAR_INPUT
                inA: DINT;
            END_VAR

            VAR_OUTPUT
                outA: DINT;
            END_VAR

            VAR_IN_OUT
                inoutA: DINT;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK FbB EXTENDS FbA
            VAR_INPUT
                inB: DINT;
            END_VAR

            VAR
                fillerB: DINT;
            END_VAR

            VAR_OUTPUT
                outB: DINT;
            END_VAR

            VAR_IN_OUT
                inoutB: DINT;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK FbC EXTENDS FbB
            VAR_INPUT
                inC: DINT;
            END_VAR

            VAR_OUTPUT
                outC: DINT;
            END_VAR

            VAR
                fillerC: DINT;
            END_VAR

            VAR_IN_OUT
                inoutC: DINT;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK FbD EXTENDS FbC
            VAR_INPUT
                inD: DINT;
            END_VAR

            VAR_OUTPUT
                outD: DINT;
            END_VAR

            VAR_IN_OUT
                inoutD: DINT;
            END_VAR

            VAR
                fillerD: DINT;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                instanceD: FbD;
                localOutVar: DINT;
                localInOutVar: DINT;
            END_VAR

            instanceD(
                inA := 1,
                outA => localOutVar,
                inoutA := localInOutVar,
                inB := 2,
                outB => localOutVar,
                inoutB := localInOutVar,
                inC := 3,
                outC => localOutVar,
                inoutC := localInOutVar,
                inD := 4,
                outD => localOutVar,
                inoutD := localInOutVar,
            );
        END_FUNCTION
        ",
        id_provider.clone(),
    );

    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let main = &unit.implementations.iter().find(|imp| imp.name == "main").unwrap();

    // instanceD(inA := 1, outA => localOutVar, ..., outD => localOutVar, inoutD := localInOutVar);
    //           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    let AstStatement::CallStatement(CallStatement { parameters, .. }) = main.statements[0].get_stmt() else {
        unreachable!()
    };

    let AstStatement::ExpressionList(args) = &parameters.as_ref().unwrap().as_ref().stmt else {
        unreachable!()
    };

    let tuple = args.iter().map(|arg| (arg.as_string(), annotations.get_hint(arg))).collect::<Vec<_>>();
    insta::assert_debug_snapshot!(tuple, @r#"
    [
        (
            "inA := 1",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 1,
                    depth: 3,
                    pou: "FbA",
                },
            ),
        ),
        (
            "outA => localOutVar",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 2,
                    depth: 3,
                    pou: "FbA",
                },
            ),
        ),
        (
            "inoutA := localInOutVar",
            Some(
                Argument {
                    resulting_type: "__auto_pointer_to_DINT",
                    position: 3,
                    depth: 3,
                    pou: "FbA",
                },
            ),
        ),
        (
            "inB := 2",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 0,
                    depth: 2,
                    pou: "FbB",
                },
            ),
        ),
        (
            "outB => localOutVar",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 2,
                    depth: 2,
                    pou: "FbB",
                },
            ),
        ),
        (
            "inoutB := localInOutVar",
            Some(
                Argument {
                    resulting_type: "__auto_pointer_to_DINT",
                    position: 3,
                    depth: 2,
                    pou: "FbB",
                },
            ),
        ),
        (
            "inC := 3",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 0,
                    depth: 1,
                    pou: "FbC",
                },
            ),
        ),
        (
            "outC => localOutVar",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 1,
                    depth: 1,
                    pou: "FbC",
                },
            ),
        ),
        (
            "inoutC := localInOutVar",
            Some(
                Argument {
                    resulting_type: "__auto_pointer_to_DINT",
                    position: 3,
                    depth: 1,
                    pou: "FbC",
                },
            ),
        ),
        (
            "inD := 4",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 0,
                    depth: 0,
                    pou: "FbD",
                },
            ),
        ),
        (
            "outD => localOutVar",
            Some(
                Argument {
                    resulting_type: "DINT",
                    position: 1,
                    depth: 0,
                    pou: "FbD",
                },
            ),
        ),
        (
            "inoutD := localInOutVar",
            Some(
                Argument {
                    resulting_type: "__auto_pointer_to_DINT",
                    position: 2,
                    depth: 0,
                    pou: "FbD",
                },
            ),
        ),
    ]
    "#);
}

#[test]
fn array_literal_passed_to_function_var_input_gets_type_hint_propagated() {
    // GIVEN a function with a VAR_INPUT array parameter and a call passing an array literal
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        r#"
        FUNCTION foo : DINT
            VAR_INPUT
                arr : ARRAY[1..5] OF DINT;
            END_VAR
            foo := arr[1];
        END_FUNCTION

        PROGRAM main
            foo([1, 2, 3, 4, 5]);
        END_PROGRAM
        "#,
        id_provider.clone(),
    );

    // WHEN the code is annotated
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);
    let call_stmt = &unit.implementations[1].statements[0];

    // THEN the array literal argument and its inner elements receive correct type hints
    if let AstNode { stmt: AstStatement::CallStatement(CallStatement { parameters, .. }), .. } = call_stmt {
        let parameters = flatten_expression_list(parameters.as_ref().as_ref().unwrap());
        let array_arg = parameters[0];

        // The top-level array literal should have an Argument type hint with the array type
        let hint = annotations.get_type_hint(array_arg, &index);
        assert!(hint.is_some(), "array literal argument should have a type hint");
        assert_eq!(hint.unwrap().get_name(), "__foo_arr");

        // Drill into the array literal's inner ExpressionList and check element hints
        if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) =
            array_arg.get_stmt()
        {
            // The ExpressionList itself should have the array type hint
            let list_hint = annotations.get_type_hint(elements, &index);
            assert!(list_hint.is_some(), "expression list inside array literal should have a type hint");
            assert_eq!(list_hint.unwrap().get_name(), "__foo_arr");

            // Each element in the expression list should have a DINT type hint
            if let AstStatement::ExpressionList(elems, ..) = elements.get_stmt() {
                for elem in elems {
                    assert_type_and_hint!(&annotations, &index, elem, DINT_TYPE, Some(DINT_TYPE));
                }
            } else {
                unreachable!("expected ExpressionList inside array literal");
            }
        } else {
            unreachable!("expected array literal as first argument");
        }
    } else {
        unreachable!("expected CallStatement");
    }
}

// Regression coverage for #1605: a local variable named `ref` (or any other name colliding with a
// builtin function) must resolve to the variable when used as the base of a qualified call like
// `ref.foo()`. The asymmetry between unqualified call resolution (function wins) and unqualified
// assignment resolution (variable wins) must be preserved.

/// Helper: extract the base of the operator of a CallStatement at `unit.implementations[impl_idx].statements[stmt_idx]`.
fn call_operator_base(unit: &plc_ast::ast::CompilationUnit, impl_idx: usize, stmt_idx: usize) -> &AstNode {
    let stmt = &unit.implementations[impl_idx].statements[stmt_idx];
    let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = stmt else {
        panic!("expected CallStatement, got {:?}", stmt);
    };
    let AstNode { stmt: AstStatement::ReferenceExpr(ReferenceExpr { base: Some(base), .. }), .. } =
        operator.as_ref()
    else {
        panic!("expected ReferenceExpr with base, got {:?}", operator);
    };
    base.as_ref()
}

/// Helper: extract the operator of a CallStatement at `unit.implementations[impl_idx].statements[stmt_idx]`.
fn call_operator(unit: &plc_ast::ast::CompilationUnit, impl_idx: usize, stmt_idx: usize) -> &AstNode {
    let stmt = &unit.implementations[impl_idx].statements[stmt_idx];
    let AstNode { stmt: AstStatement::CallStatement(CallStatement { operator, .. }), .. } = stmt else {
        panic!("expected CallStatement, got {:?}", stmt);
    };
    operator.as_ref()
}

#[test]
fn ref_builtin_resolves_to_function_with_plain_variable_arg() {
    // Pin the existing semantics: REF(x) on a plain variable annotates the operator as the REF
    // builtin. This must not change after the fix.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR x : INT; END_VAR
        REF(x);
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let operator = call_operator(&unit, 0, 0);
    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "__POINTER_TO_INT".into(),
            qualified_name: "REF".into(),
            generic_name: None,
            call_name: None,
        }),
        annotations.get(operator)
    );
}

#[test]
fn ref_builtin_still_resolves_when_no_variable_shadows_it() {
    // Same as above but inside a POU that has no `ref` variable at all — guard against any
    // accidental change to the unshadowed builtin path.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        PROGRAM Main
        VAR a : INT; END_VAR
        REF(a);
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let operator = call_operator(&unit, 0, 0);
    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "__POINTER_TO_INT".into(),
            qualified_name: "REF".into(),
            generic_name: None,
            call_name: None,
        }),
        annotations.get(operator)
    );
}

#[test]
fn unqualified_call_with_shadowed_function_name_resolves_to_function() {
    // Pre-existing rule the resolver intentionally encodes: when a local variable shares a name
    // with a function in the same scope, an unqualified call site `foo()` resolves to the function.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION foo : INT
            foo := 1;
        END_FUNCTION

        PROGRAM Main
        VAR foo : INT; END_VAR
        foo();
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let operator = call_operator(&unit, 1, 0);
    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "INT".into(),
            qualified_name: "foo".into(),
            generic_name: None,
            call_name: None,
        }),
        annotations.get(operator)
    );
}

#[test]
fn unqualified_assignment_with_shadowed_function_name_resolves_to_variable() {
    // Pre-existing rule the resolver intentionally encodes: when a local variable shares a name
    // with a function, an unqualified assignment LHS `foo := …` resolves to the variable. This
    // pins the asymmetry between call and assignment that the existing scope order encodes.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION foo : INT
            foo := 1;
        END_FUNCTION

        PROGRAM Main
        VAR foo : INT; END_VAR
        foo := 2;
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let assignment = &unit.implementations[1].statements[0];
    let AstNode { stmt: AstStatement::Assignment(Assignment { left, .. }), .. } = assignment else {
        panic!("expected Assignment, got {:?}", assignment);
    };
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            qualified_name: "Main.foo".into(),
            resulting_type: "INT".into(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Local),
            auto_deref: None,
        }),
        annotations.get(left.as_ref())
    );
}

#[test]
fn local_variable_named_ref_resolves_to_variable_in_call_operator() {
    // Regression for #1605: `ref.foo()` must resolve `ref` to the local variable, not to the
    // `REF` builtin.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION_BLOCK MyFb
        METHOD foo : INT
            foo := 1;
        END_METHOD
        END_FUNCTION_BLOCK

        PROGRAM Main
        VAR ref : MyFb; END_VAR
        ref.foo();
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let base = call_operator_base(&unit, 2, 0);
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            qualified_name: "Main.ref".into(),
            resulting_type: "MyFb".into(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Local),
            auto_deref: None,
        }),
        annotations.get(base)
    );
    let operator = call_operator(&unit, 2, 0);
    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "INT".into(),
            qualified_name: "MyFb.foo".into(),
            generic_name: None,
            call_name: None,
        }),
        annotations.get(operator)
    );
}

#[test]
fn uppercase_variable_named_ref_resolves_to_variable_in_call_operator() {
    // Same as the lowercase case — exercises the case-insensitive name lookup path.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION_BLOCK MyFb
        METHOD foo : INT
            foo := 1;
        END_METHOD
        END_FUNCTION_BLOCK

        PROGRAM Main
        VAR REF : MyFb; END_VAR
        REF.foo();
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let base = call_operator_base(&unit, 2, 0);
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            qualified_name: "Main.REF".into(),
            resulting_type: "MyFb".into(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Local),
            auto_deref: None,
        }),
        annotations.get(base)
    );
}

#[test]
fn fb_instance_shares_name_with_function_qualified_call() {
    // An FB instance whose name happens to collide with a global function should resolve to the
    // FB instance when used as the base of a qualified call. The user has flagged this as the
    // intended (post-fix) behaviour.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION foo : INT
            foo := 1;
        END_FUNCTION

        FUNCTION_BLOCK SomeFb
        METHOD bar : INT
            bar := 2;
        END_METHOD
        END_FUNCTION_BLOCK

        PROGRAM Main
        VAR foo : SomeFb; END_VAR
        foo.bar();
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    // implementations: [0]=foo, [1]=SomeFb, [2]=SomeFb.bar, [3]=Main
    let base = call_operator_base(&unit, 3, 0);
    assert_eq!(
        Some(&StatementAnnotation::Variable {
            qualified_name: "Main.foo".into(),
            resulting_type: "SomeFb".into(),
            constant: false,
            argument_type: ArgumentType::ByVal(VariableType::Local),
            auto_deref: None,
        }),
        annotations.get(base)
    );
}

#[test]
fn chained_qualified_call_resolves_through_recursive_bases() {
    // Stress the recursive base-context propagation in `visit_reference_expr`.
    // `h.inst.bar()`'s operator is a ReferenceExpr whose base is itself a
    // ReferenceExpr (`h.inst`). The fix's `default_scopes()` switch must hold
    // at every nested level so that:
    //   * `h`        resolves to the local variable (Variable scope)
    //   * `h.inst`   resolves to the struct field (FB instance) — base under
    //                default scopes, leaf `inst` likewise
    //   * `bar`      (the leaf of the outer ReferenceExpr) still resolves
    //                under `call_operator_scopes`, so the method wins.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION_BLOCK SomeFb
        METHOD bar : INT
            bar := 7;
        END_METHOD
        END_FUNCTION_BLOCK

        TYPE Holder : STRUCT inst : SomeFb; END_STRUCT END_TYPE

        PROGRAM Main
        VAR h : Holder; END_VAR
        h.inst.bar();
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);

    // implementations: [0]=SomeFb, [1]=SomeFb.bar, [2]=Main
    // The leaf `bar` must annotate as the method (call_operator_scopes wins).
    let operator = call_operator(&unit, 2, 0);
    assert!(
        matches!(annotations.get(operator), Some(StatementAnnotation::Function { qualified_name, .. }) if qualified_name == "SomeFb.bar"),
        "expected `bar` to resolve to method SomeFb.bar, got {:?}",
        annotations.get(operator),
    );

    // The base `h.inst` must annotate as the SomeFb-typed struct field.
    let base = call_operator_base(&unit, 2, 0);
    assert!(
        matches!(
            annotations.get(base),
            Some(StatementAnnotation::Variable { qualified_name, resulting_type, .. })
            if qualified_name == "Holder.inst" && resulting_type == "SomeFb"
        ),
        "expected `h.inst` to annotate as Holder.inst : SomeFb, got {:?}",
        annotations.get(base),
    );
}

#[test]
fn fb_instance_shares_name_with_function_direct_call() {
    // Current behaviour, intentionally pinned: when an FB instance's name collides with a
    // global function name and the user writes `foo()` (unqualified call), the function
    // wins. The fix in visit_reference_expr only affects ReferenceExpr-base resolution, so
    // this case is unchanged — `foo()` continues to resolve to the function (the existing
    // call_operator_scopes semantics). Any change to this assertion is deliberate and
    // should be motivated, not assumed safe.
    let id_provider = IdProvider::default();
    let (unit, index) = index_with_ids(
        r#"
        FUNCTION foo : INT
            foo := 1;
        END_FUNCTION

        FUNCTION_BLOCK SomeFb
        END_FUNCTION_BLOCK

        PROGRAM Main
        VAR foo : SomeFb; END_VAR
        foo();
        END_PROGRAM
        "#,
        id_provider.clone(),
    );
    let (annotations, ..) = TypeAnnotator::visit_unit(&index, &unit, id_provider);
    let operator = call_operator(&unit, 2, 0);
    assert_eq!(
        Some(&StatementAnnotation::Function {
            return_type: "INT".into(),
            qualified_name: "foo".into(),
            generic_name: None,
            call_name: None,
        }),
        annotations.get(operator)
    );
}

#[test]
fn enum_with_names_that_collide_with_pous_resolves_correctly() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
            TYPE
                MyEnum : (MyFunc, MyFuncBlock, MyMethod, MyAlias);
            END_TYPE

            PROGRAM mainProg
                VAR
                    e : MyEnum;
                END_VAR

                e := MyFunc;
                e := MyFuncBlock;
                e := MyMethod;
                e := MyAlias;

            END_PROGRAM

            TYPE
                MyAlias : INT;
            END_TYPE

            FUNCTION MyFunc
                // Does nothing
            END_FUNCTION

            FUNCTION_BLOCK MyFuncBlock
                METHOD PUBLIC MyMethod
                    // Does nothing
                END_METHOD
            END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    let statements = &unit.implementations[0].statements;
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[0] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[1] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[2] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
    if let AstNode { stmt: AstStatement::Assignment(Assignment { right, .. }), .. } = &statements[3] {
        assert_type_and_hint!(&annotations, &index, right.as_ref(), "MyEnum", Some("MyEnum"));
    } else {
        unreachable!()
    }
}

/// Lists the qualified name each argument and assignment value of the given unit binds to.
fn bound_values(unit: &CompilationUnit, annotations: &AnnotationMapImpl) -> String {
    let mut lines = vec![];
    for implementation in &unit.implementations {
        for statement in &implementation.statements {
            let values = match statement.get_stmt() {
                AstStatement::CallStatement(CallStatement { parameters: Some(parameters), .. }) => {
                    flatten_expression_list(parameters)
                        .into_iter()
                        .map(|argument| match argument.get_stmt() {
                            AstStatement::Assignment(Assignment { right, .. }) => right.as_ref(),
                            _ => argument,
                        })
                        .collect()
                }
                AstStatement::Assignment(Assignment { right, .. }) => vec![right.as_ref()],
                _ => vec![],
            };

            for value in values {
                let binding = match annotations.get(value) {
                    Some(StatementAnnotation::Variable { qualified_name, .. }) => qualified_name.clone(),
                    other => format!("{other:?}"),
                };
                lines.push(format!("{}: {binding}", implementation.name));
            }
        }
    }
    lines.join("\n")
}

#[test]
fn bare_name_in_argument_or_assignment_binds_by_target_type() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE FanMode : (Off, Idle, Full); END_TYPE
        TYPE PumpMode : (Stop, Run, Idle := 7); END_TYPE

        VAR_GLOBAL
            Idle : DINT := 300;
            gm : FanMode;
        END_VAR

        FUNCTION setM : DINT VAR_INPUT m : FanMode; END_VAR END_FUNCTION
        FUNCTION setD : DINT VAR_INPUT d : DINT; END_VAR END_FUNCTION
        FUNCTION setP : DINT VAR_INPUT p : PumpMode; END_VAR END_FUNCTION
        FUNCTION setDM : DINT VAR_INPUT d : DINT; m : FanMode; END_VAR END_FUNCTION
        FUNCTION setIO : DINT VAR_IN_OUT m : FanMode; END_VAR END_FUNCTION
        FUNCTION setRef : DINT VAR_INPUT r : REFERENCE TO FanMode; END_VAR END_FUNCTION
        FUNCTION setVar : DINT VAR_INPUT d : DINT; rest : DINT...; END_VAR END_FUNCTION
        FUNCTION_BLOCK fb VAR_INPUT m : FanMode; END_VAR END_FUNCTION_BLOCK
        FUNCTION_BLOCK fb_out VAR_OUTPUT q : DINT; END_VAR END_FUNCTION_BLOCK

        PROGRAM positional
            setM(Idle);
            setM((Idle));
        END_PROGRAM

        PROGRAM named
            setM(m := Idle);
        END_PROGRAM

        PROGRAM fb_input
        VAR inst : fb; END_VAR
            inst(Idle);
            inst(m := Idle);
        END_PROGRAM

        PROGRAM assignment
            gm := Idle;
        END_PROGRAM

        PROGRAM other_enum
            setP(Idle);
        END_PROGRAM

        PROGRAM two_parameters
            setDM(Idle, Idle);
            setDM(d := Idle, Idle);
        END_PROGRAM

        PROGRAM dint_parameter
        VAR lm : FanMode; END_VAR
            setD(Idle);
            lm := Idle;
        END_PROGRAM

        PROGRAM variable_of_target_type
        VAR Idle : FanMode; END_VAR
            setM(Idle);
        END_PROGRAM

        PROGRAM local_dint
        VAR Idle : DINT; END_VAR
            setM(Idle);
        END_PROGRAM

        PROGRAM local_value
        VAR v : DINT; END_VAR
            Idle := v;
        END_PROGRAM

        PROGRAM in_out
            setIO(Idle);
            setIO(m := Idle);
        END_PROGRAM

        PROGRAM multiplied
            setDM(2(Idle));
        END_PROGRAM

        PROGRAM variadic
        VAR lm : FanMode; END_VAR
            setVar(Idle, Idle);
            setVar(Idle, Idle, d := Idle);
        END_PROGRAM

        PROGRAM reference_input
        VAR lm : FanMode; END_VAR
            setRef(Idle);
            setRef(r := Idle);
        END_PROGRAM

        PROGRAM fb_output
        VAR inst : fb_out; lm : FanMode; END_VAR
            inst(q := Idle);
        END_PROGRAM

        FUNCTION by_reference_variables : DINT
        VAR_IN_OUT io : DINT; END_VAR
        VAR_OUTPUT o : DINT; END_VAR
        VAR lm : FanMode; END_VAR
            io := Idle;
            o := Idle;
        END_FUNCTION
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    assert_snapshot!(bound_values(&unit, &annotations), @"
    positional: FanMode.Idle
    positional: FanMode.Idle
    named: FanMode.Idle
    fb_input: FanMode.Idle
    fb_input: FanMode.Idle
    assignment: FanMode.Idle
    other_enum: PumpMode.Idle
    two_parameters: Idle
    two_parameters: FanMode.Idle
    two_parameters: Idle
    two_parameters: FanMode.Idle
    dint_parameter: Idle
    dint_parameter: FanMode.Idle
    variable_of_target_type: variable_of_target_type.Idle
    local_dint: local_dint.Idle
    local_value: local_value.v
    in_out: Idle
    in_out: Idle
    multiplied: Idle
    multiplied: Idle
    variadic: Idle
    variadic: Idle
    variadic: Idle
    variadic: Idle
    variadic: Idle
    reference_input: FanMode.Idle
    reference_input: FanMode.Idle
    fb_output: FanMode.Idle
    by_reference_variables: Idle
    by_reference_variables: Idle
    ");
}

#[test]
fn bare_name_in_a_structure_literal_of_a_type_initializer_keeps_the_default_binding() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE FanMode : (Off, Idle, Full); END_TYPE
        TYPE S : STRUCT b : FanMode; END_STRUCT END_TYPE
        TYPE MyS : S := (b := Idle); END_TYPE

        VAR_GLOBAL
            Idle : DINT := 300;
            b : FanMode;
        END_VAR
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    let my_s = unit.user_types.iter().find(|it| it.data_type.get_name() == Some("MyS")).unwrap();
    let initializer = my_s.initializer.as_ref().unwrap();
    let AstStatement::ParenExpression(member) = initializer.get_stmt() else { unreachable!() };
    let AstStatement::Assignment(Assignment { right, .. }) = member.get_stmt() else { unreachable!() };
    let binding = match annotations.get(right) {
        Some(StatementAnnotation::Variable { qualified_name, .. }) => qualified_name.clone(),
        other => format!("{other:?}"),
    };
    assert_snapshot!(binding, @"Idle");
}

#[test]
fn bare_name_binds_to_the_variable_of_the_enclosing_pou_before_an_enum_member() {
    let id_provider = IdProvider::default();
    let (unit, mut index) = index_with_ids(
        "
        TYPE FanMode : (Off, Idle, Full); END_TYPE
        TYPE PumpMode : (Stop, Run, Idle := 7); END_TYPE

        VAR_GLOBAL
            Idle : DINT := 300;
        END_VAR

        FUNCTION setM : DINT VAR_INPUT m : FanMode; END_VAR END_FUNCTION
        FUNCTION setD : DINT VAR_INPUT d : DINT; END_VAR END_FUNCTION

        FUNCTION_BLOCK owner
        VAR Idle : DINT := 42; END_VAR
            METHOD field_in_method
            VAR lm : FanMode; d : DINT; END_VAR
                setD(Idle);
                d := Idle;
                setM(Idle);
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK child EXTENDS owner
            METHOD base_field_in_method
            VAR lm : FanMode; END_VAR
                setD(Idle);
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK typed_field
        VAR Idle : FanMode := Full; END_VAR
            METHOD field_of_target_type
            VAR lp : PumpMode; END_VAR
                setM(Idle);
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK no_field
            METHOD global_in_method
            VAR lm : FanMode; END_VAR
                setD(Idle);
            END_METHOD
        END_FUNCTION_BLOCK
        ",
        id_provider.clone(),
    );
    let annotations = annotate_with_ids(&unit, &mut index, id_provider);

    assert_snapshot!(bound_values(&unit, &annotations), @"
    owner.field_in_method: owner.Idle
    owner.field_in_method: owner.Idle
    owner.field_in_method: owner.Idle
    child.base_field_in_method: owner.Idle
    typed_field.field_of_target_type: typed_field.Idle
    no_field.global_in_method: Idle
    ");
}
