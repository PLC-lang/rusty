use driver::{parse_and_annotate, pipelines::AnnotatedProject, pipelines::AnnotatedUnit};
use plc_source::SourceCode;

fn lower(source: impl Into<SourceCode>) -> AnnotatedUnit {
    let (_, mut project): (_, AnnotatedProject) =
        parse_and_annotate("unit-test", vec![source.into()]).unwrap();

    project.units.remove(0)
}

fn lower_and_serialize_statements(source: impl Into<SourceCode>, pous: &[&str]) -> Vec<String> {
    let (_, project) = parse_and_annotate("unit-test", vec![source.into()]).unwrap();
    let unit = project.units[0].get_unit();

    let mut result = Vec::new();
    for pou in pous {
        result.push(format!("// Statements in {pou}"));
        let statements = &unit.implementations.iter().find(|it| &it.name == pou).unwrap().statements;

        for statement in statements {
            let statement = statement.as_string();
            let mut split_statements = statement.lines().peekable();

            if split_statements.peek().is_some() {
                for split_statement in split_statements {
                    result.push(split_statement.to_string());
                }
            } else {
                result.push(statement);
            }
        }
    }

    result
}

mod fatpointer {
    use plc::lowering::polymorphism::dispatch::interface::FATPOINTER_TYPE_NAME;

    #[test]
    fn is_generated_on_demand() {
        // Initially, no POU makes use of a interface as a variable
        {
            let source = r#"
                    INTERFACE IA
                    END_INTERFACE

                    FUNCTION_BLOCK FbA
                    END_FUNCTION_BLOCK
                "#;

            let annotated_unit = super::lower(source);
            let mut user_types = annotated_unit.get_unit().user_types.iter();
            assert!(!user_types.any(|ty| ty.data_type.get_name().unwrap() == FATPOINTER_TYPE_NAME));
        }

        // However, if the interface is used as a variable, a fat-pointer MUST be generated
        {
            let source = r#"
                    INTERFACE IA
                    END_INTERFACE

                    FUNCTION_BLOCK FbA
                        VAR
                            localVariable: IA;
                        END_VAR
                    END_FUNCTION_BLOCK
                "#;

            let annotated_unit = super::lower(source);
            let mut user_types = annotated_unit.get_unit().user_types.iter();
            assert!(user_types.any(|ty| ty.data_type.get_name().unwrap() == FATPOINTER_TYPE_NAME));
        }
    }

    #[test]
    fn replaces_interface_typed_return_type() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION foo: IA
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower(source).get_unit().pous, @r#"
            [
                POU {
                    name: "foo",
                    variable_blocks: [
                        VariableBlock {
                            variables: [
                                Variable {
                                    name: "foo",
                                    data_type: DataTypeReference {
                                        referenced_type: "__FATPOINTER",
                                    },
                                },
                            ],
                            variable_block_type: InOut,
                        },
                    ],
                    pou_type: Function,
                    return_type: Some(
                        Aggregate {
                            referenced_type: "__FATPOINTER",
                        },
                    ),
                    interfaces: [],
                    properties: [],
                },
                POU {
                    name: "__itable_IA__ctor",
                    variable_blocks: [
                        VariableBlock {
                            variables: [
                                Variable {
                                    name: "self",
                                    data_type: DataTypeReference {
                                        referenced_type: "__itable_IA",
                                    },
                                },
                            ],
                            variable_block_type: InOut,
                        },
                    ],
                    pou_type: Init,
                    return_type: None,
                    interfaces: [],
                    properties: [],
                },
            ]
            "#);
    }

    #[test]
    fn replaces_interface_typed_variables() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION main
                    VAR
                        localVariable: IA;
                    END_VAR

                    VAR_INPUT
                        inVariable: IA;
                    END_VAR

                    VAR_OUTPUT
                        outVariable: IA;
                    END_VAR

                    VAR_IN_OUT
                        inOutVariable: IA;
                    END_VAR
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower(source).get_unit().pous[0].variable_blocks, @r#"
            [
                VariableBlock {
                    variables: [
                        Variable {
                            name: "localVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Local,
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "inVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Input(
                        ByVal,
                    ),
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "outVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Output,
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "inOutVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: InOut,
                },
            ]
            "#);
    }

    #[test]
    fn replaces_interface_typed_aliased_variables() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                TYPE
                    AliasedIA: IA;
                END_TYPE

                FUNCTION main
                    VAR
                        localVariable: AliasedIA;
                    END_VAR

                    VAR_INPUT
                        inVariable: AliasedIA;
                    END_VAR

                    VAR_OUTPUT
                        outVariable: AliasedIA;
                    END_VAR

                    VAR_IN_OUT
                        inOutVariable: AliasedIA;
                    END_VAR
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower(source).get_unit().pous[0].variable_blocks, @r#"
            [
                VariableBlock {
                    variables: [
                        Variable {
                            name: "localVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Local,
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "inVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Input(
                        ByVal,
                    ),
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "outVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Output,
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "inOutVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: InOut,
                },
            ]
            "#);
    }

    #[test]
    fn replaces_interface_typed_array_variables() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION main
                    VAR
                        localVariable: ARRAY[1..2] OF IA;
                        localVariableNested: ARRAY[1..2] OF ARRAY[3..4] OF IA;
                        localVariableNestedNested: ARRAY[1..2] OF ARRAY[3..4] OF ARRAY[5..6] OF IA;
                    END_VAR
                END_FUNCTION
            "#;

        // The variables reference compiler-generated array type names (e.g. `__main_localVariable`)
        // because the pre-processor extracts inline array definitions into `user_types`. The actual
        // IA → __FATPOINTER replacement is visible in the user_types snapshot below.
        let unit = super::lower(source);
        let compilation_unit = unit.get_unit();

        insta::assert_debug_snapshot!(compilation_unit.pous[0].variable_blocks, @r#"
            [
                VariableBlock {
                    variables: [
                        Variable {
                            name: "localVariable",
                            data_type: DataTypeReference {
                                referenced_type: "__main_localVariable",
                            },
                        },
                        Variable {
                            name: "localVariableNested",
                            data_type: DataTypeReference {
                                referenced_type: "__main_localVariableNested",
                            },
                        },
                        Variable {
                            name: "localVariableNestedNested",
                            data_type: DataTypeReference {
                                referenced_type: "__main_localVariableNestedNested",
                            },
                        },
                    ],
                    variable_block_type: Local,
                },
            ]
            "#);

        // Verify the inner element type was replaced with __FATPOINTER in the generated array
        // types. We extract just the (name, inner_type) pairs to keep the snapshot focused.
        let array_inner_types: Vec<_> = compilation_unit
            .user_types
            .iter()
            .filter_map(|ut| match &ut.data_type {
                plc_ast::ast::DataType::ArrayType { name, referenced_type, .. } => {
                    Some((name.as_deref().unwrap_or("?"), format!("{referenced_type:?}")))
                }
                _ => None,
            })
            .collect();
        insta::assert_debug_snapshot!(array_inner_types, @r#"
            [
                (
                    "__main_localVariable",
                    "DataTypeReference { referenced_type: \"__FATPOINTER\" }",
                ),
                (
                    "__main_localVariableNested_",
                    "DataTypeReference { referenced_type: \"__FATPOINTER\" }",
                ),
                (
                    "__main_localVariableNested",
                    "DataTypeReference { referenced_type: \"__main_localVariableNested_\" }",
                ),
                (
                    "__main_localVariableNestedNested__",
                    "DataTypeReference { referenced_type: \"__FATPOINTER\" }",
                ),
                (
                    "__main_localVariableNestedNested_",
                    "DataTypeReference { referenced_type: \"__main_localVariableNestedNested__\" }",
                ),
                (
                    "__main_localVariableNestedNested",
                    "DataTypeReference { referenced_type: \"__main_localVariableNestedNested_\" }",
                ),
            ]
            "#);
    }

    #[test]
    fn replaces_interface_typed_interface_method_signatures() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : IA
                        VAR_INPUT
                            in1 : IA;
                        END_VAR
                    END_METHOD
                END_INTERFACE
            "#;

        let unit = super::lower(source);
        let compilation_unit = unit.get_unit();
        let method = &compilation_unit.interfaces[0].methods[0];

        insta::assert_debug_snapshot!(method.variable_blocks, @r#"
            [
                VariableBlock {
                    variables: [
                        Variable {
                            name: "foo",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: InOut,
                },
                VariableBlock {
                    variables: [
                        Variable {
                            name: "in1",
                            data_type: DataTypeReference {
                                referenced_type: "__FATPOINTER",
                            },
                        },
                    ],
                    variable_block_type: Input(
                        ByVal,
                    ),
                },
            ]
            "#);

        insta::assert_debug_snapshot!(method.return_type, @r#"
            Some(
                Aggregate {
                    referenced_type: "__FATPOINTER",
                },
            )
            "#);
    }
}

mod assignments {
    #[test]
    fn simple() {
        let source = r#"
                INTERFACE IA
                    // intentionally empty
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    // intentionally empty
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        instance: FbA;
                        reference: IA;
                    END_VAR

                    reference := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "reference.data := ADR(instance)",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn qualified_lhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        reference: IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        fb: Container;
                        instance: FbA;
                    END_VAR

                    fb.reference := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(fb)",
                "FbA__ctor(instance)",
                "fb.reference.data := ADR(instance)",
                "fb.reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn qualified_rhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        instance: FbA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        fb: Container;
                    END_VAR

                    reference := fb.instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(fb)",
                "reference.data := ADR(fb.instance)",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn both_qualified() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK ContainerA
                    VAR
                        reference: IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK ContainerB
                    VAR
                        instance: FbA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        fb: ContainerA;
                        otherFb: ContainerB;
                    END_VAR

                    fb.reference := otherFb.instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "ContainerA__ctor(fb)",
                "ContainerB__ctor(otherFb)",
                "fb.reference.data := ADR(otherFb.instance)",
                "fb.reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn array_lhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references: ARRAY[1..2] OF IA;
                        instance: FbA;
                    END_VAR

                    references[1] := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "FbA__ctor(instance)",
                "references[1].data := ADR(instance)",
                "references[1].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn array_rhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        instances: ARRAY[1..2] OF FbA;
                    END_VAR

                    reference := instances[1];
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_instances__ctor(instances)",
                "reference.data := ADR(instances[1])",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn both_arrays() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references: ARRAY[1..2] OF IA;
                        instances: ARRAY[1..2] OF FbA;
                    END_VAR

                    references[1] := instances[2];
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "__main_instances__ctor(instances)",
                "references[1].data := ADR(instances[2])",
                "references[1].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn qualified_and_array() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK ContainerA
                    VAR
                        references: ARRAY[1..2] OF IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK ContainerB
                    VAR
                        instances: ARRAY[1..2] OF FbA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        fb: ContainerA;
                        otherFb: ContainerB;
                    END_VAR

                    fb.references[1] := otherFb.instances[2];
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "ContainerA__ctor(fb)",
                "ContainerB__ctor(otherFb)",
                "fb.references[1].data := ADR(otherFb.instances[2])",
                "fb.references[1].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn pointer_dereference_rhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        pointerToInstance: POINTER TO FbA;
                    END_VAR

                    reference := pointerToInstance^;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_pointerToInstance__ctor(pointerToInstance)",
                "reference.data := ADR(pointerToInstance^)",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn function_call_rhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION producer : FbA
                END_FUNCTION

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    reference := producer();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "alloca __producer0: FbA;",
                "producer(__producer0);",
                "reference.data := ADR(__producer0);",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn method_call_rhs() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Factory
                    METHOD producer : FbA
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        fb: Factory;
                    END_VAR

                    reference := fb.producer();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Factory__ctor(fb)",
                "alloca __producer0: FbA;",
                "fb.producer(__producer0);",
                "reference.data := ADR(__producer0);",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn multi_dimensional_array() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references: ARRAY[1..2, 1..2] OF IA;
                        instance: FbA;
                        i, j: DINT;
                    END_VAR

                    references[i, j] := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "FbA__ctor(instance)",
                "references[i, j].data := ADR(instance)",
                "references[i, j].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn array_of_array() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references: ARRAY[1..2] OF ARRAY[1..2] OF IA;
                        instance: FbA;
                        i, j: DINT;
                    END_VAR

                    references[i][j] := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "FbA__ctor(instance)",
                "references[i][j].data := ADR(instance)",
                "references[i][j].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn runtime_index() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION getIndex : DINT
                END_FUNCTION

                FUNCTION main
                    VAR
                        references: ARRAY[1..10] OF IA;
                        instance: FbA;
                    END_VAR

                    references[getIndex()] := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "FbA__ctor(instance)",
                "references[getIndex()].data := ADR(instance)",
                "references[getIndex()].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn nested_access_in_index() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    VAR
                        id: DINT;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references: ARRAY[0..10] OF IA;
                        instances: ARRAY[0..10] OF FbA;
                        instance: FbA;
                    END_VAR

                    references[instances[0].id] := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "__main_instances__ctor(instances)",
                "FbA__ctor(instance)",
                "references[instances[0].id].data := ADR(instance)",
                "references[instances[0].id].table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }
}

mod arguments {
    #[test]
    fn simple() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                    END_VAR

                    consumer(instance);
                    consumer(in1 := instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn mixed_args() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        x: DINT;
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                    END_VAR

                    consumer(42, instance);
                    consumer(x := 42, in1 := instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(42, __fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(x := 42, in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn multiple_interface_args() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                        in2: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instanceA: FbA;
                        instanceB: FbA;
                    END_VAR

                    consumer(instanceA, instanceB);
                    consumer(in1 := instanceA, in2 := instanceB);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instanceA)",
                "FbA__ctor(instanceB)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instanceA)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instanceB)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0, __fatpointer_1)",
                "alloca __fatpointer_2: __FATPOINTER",
                "__fatpointer_2.data := ADR(instanceA)",
                "__fatpointer_2.table := ADR(__itable_IA_FbA_instance)",
                "alloca __fatpointer_3: __FATPOINTER",
                "__fatpointer_3.data := ADR(instanceB)",
                "__fatpointer_3.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_2, in2 := __fatpointer_3)",
            ]
            "#);
    }

    #[test]
    fn different_interfaces() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                INTERFACE IB
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK FbB IMPLEMENTS IB
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                        in2: IB;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instanceA: FbA;
                        instanceB: FbB;
                    END_VAR

                    consumer(instanceA, instanceB);
                    consumer(in1 := instanceA, in2 := instanceB);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instanceA)",
                "FbB__ctor(instanceB)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instanceA)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instanceB)",
                "__fatpointer_1.table := ADR(__itable_IB_FbB_instance)",
                "consumer(__fatpointer_0, __fatpointer_1)",
                "alloca __fatpointer_2: __FATPOINTER",
                "__fatpointer_2.data := ADR(instanceA)",
                "__fatpointer_2.table := ADR(__itable_IA_FbA_instance)",
                "alloca __fatpointer_3: __FATPOINTER",
                "__fatpointer_3.data := ADR(instanceB)",
                "__fatpointer_3.table := ADR(__itable_IB_FbB_instance)",
                "consumer(in1 := __fatpointer_2, in2 := __fatpointer_3)",
            ]
            "#);
    }

    #[test]
    fn qualified_arg() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        instance: FbA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        fb: Container;
                    END_VAR

                    consumer(fb.instance);
                    consumer(in1 := fb.instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(fb)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(fb.instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(fb.instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn array_arg() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instances: ARRAY[1..2] OF FbA;
                    END_VAR

                    consumer(instances[1]);
                    consumer(in1 := instances[1]);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_instances__ctor(instances)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instances[1])",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instances[1])",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn qualified_and_array_arg() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        instances: ARRAY[1..2] OF FbA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        fb: Container;
                        i: DINT;
                    END_VAR

                    consumer(fb.instances[i]);
                    consumer(in1 := fb.instances[i]);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(fb)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(fb.instances[i])",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(fb.instances[i])",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn method_consumer() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Processor
                    METHOD consume
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        instance: FbA;
                        fb: Processor;
                    END_VAR

                    fb.consume(instance);
                    fb.consume(in1 := instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "Processor__ctor(fb)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "fb.consume(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "fb.consume(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn multiple_calls() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION consumer2
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                    END_VAR

                    consumer(instance);
                    consumer2(instance);
                    consumer(in1 := instance);
                    consumer2(in1 := instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer2(__fatpointer_1)",
                "alloca __fatpointer_2: __FATPOINTER",
                "__fatpointer_2.data := ADR(instance)",
                "__fatpointer_2.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_2)",
                "alloca __fatpointer_3: __FATPOINTER",
                "__fatpointer_3.data := ADR(instance)",
                "__fatpointer_3.table := ADR(__itable_IA_FbA_instance)",
                "consumer2(in1 := __fatpointer_3)",
            ]
            "#);
    }

    #[test]
    fn no_wrapping_needed() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    consumer(reference);
                    consumer(in1 := reference);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "consumer(reference)",
                "consumer(in1 := reference)",
            ]
            "#);
    }

    #[test]
    fn pointer_deref_arg() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        ptr: POINTER TO FbA;
                    END_VAR

                    consumer(ptr^);
                    consumer(in1 := ptr^);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_ptr__ctor(ptr)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(ptr^)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(ptr^)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn function_call_arg() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION producer : FbA
                END_FUNCTION

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    consumer(producer());
                    consumer(in1 := producer());
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "alloca __fatpointer_0: __FATPOINTER",
                "alloca __producer0: FbA;",
                "producer(__producer0);",
                "__fatpointer_0.data := ADR(__producer0);",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "alloca __producer1: FbA;",
                "producer(__producer1);",
                "__fatpointer_1.data := ADR(__producer1);",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn method_call_arg() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Factory
                    METHOD produce : FbA
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        fb: Factory;
                    END_VAR

                    consumer(fb.produce());
                    consumer(in1 := fb.produce());
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Factory__ctor(fb)",
                "alloca __fatpointer_0: __FATPOINTER",
                "alloca __produce0: FbA;",
                "fb.produce(__produce0);",
                "__fatpointer_0.data := ADR(__produce0);",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "alloca __produce1: FbA;",
                "fb.produce(__produce1);",
                "__fatpointer_1.data := ADR(__produce1);",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn nested_call() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION inner : IA
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION outer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                    END_VAR

                    outer(inner(instance));
                    outer(in1 := inner(in1 := instance));
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "alloca __inner0: __FATPOINTER;",
                "inner(__inner0, __fatpointer_0);",
                "outer(__inner0);",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "alloca __inner1: __FATPOINTER;",
                "inner(inner := __inner1, in1 := __fatpointer_1);",
                "outer(in1 := __inner1);",
            ]
            "#);
    }

    #[test]
    fn aggregate_return_consumer() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer : STRING
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                        result: STRING;
                    END_VAR

                    result := consumer(instance);
                    result := consumer(in1 := instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "alloca __consumer0: STRING;",
                "consumer(__consumer0, __fatpointer_0);",
                "result := __consumer0;",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "alloca __consumer1: STRING;",
                "consumer(consumer := __consumer1, in1 := __fatpointer_1);",
                "result := __consumer1;",
            ]
            "#);
    }

    /// Tests all three parameter directions (input, output, in-out) with both positional
    /// and named call syntax. Verifies that:
    /// - VAR_INPUT arguments wrapping works for concrete POUs passed where interface is expected
    /// - VAR_OUTPUT arguments (`=>`) pass interface-typed variables through unchanged
    /// - VAR_IN_OUT arguments pass interface-typed variables through unchanged
    #[test]
    fn all_parameter_directions() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR

                    VAR_OUTPUT
                        out1: IA;
                    END_VAR

                    VAR_IN_OUT
                        inout1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                        refOut: IA;
                        refInout: IA;
                    END_VAR

                    // Positional: only the concrete POU (input) needs wrapping;
                    // the interface-typed variables (output, inout) pass through unchanged.
                    consumer(instance, refOut, refInout);

                    // Named input: concrete POU wrapped in fat pointer.
                    consumer(in1 := instance);

                    // Named output: interface ref, no wrapping needed.
                    consumer(out1 => refOut);

                    // Named in-out: interface ref, no wrapping needed.
                    consumer(inout1 := refInout);

                    // All named together: only the input gets wrapped.
                    consumer(in1 := instance, out1 => refOut, inout1 := refInout);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_0, refOut, refInout)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_1)",
                "consumer(out1 => refOut)",
                "consumer(inout1 := refInout)",
                "alloca __fatpointer_2: __FATPOINTER",
                "__fatpointer_2.data := ADR(instance)",
                "__fatpointer_2.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := __fatpointer_2, out1 => refOut, inout1 := refInout)",
            ]
            "#);
    }

    #[test]
    fn multiplied_args() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_IN_OUT
                        n1, n2: DINT;
                    END_VAR

                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION consumer_interfaces
                    VAR_IN_OUT
                        inout1, inout2: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        d: DINT;
                        instance: FbA;
                        refInout: IA;
                    END_VAR

                    // `2(d)` fills two slots, so the concrete POU after it binds to the input.
                    consumer(2(d), instance);

                    // A multiplied argument shares one node between its slots and passes through unchanged.
                    consumer_interfaces(2(refInout));
                END_FUNCTION
            "#;

        // The serializer prints a multiplied argument without its multiplier, `2(d)` as `d`.
        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer(d, __fatpointer_0)",
                "consumer_interfaces(refInout)",
            ]
            "#);
    }

    #[test]
    fn nested_single_args() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                        in2: DINT;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                    END_VAR

                    // The node inside parentheses or a multiplier of 1 is wrapped in place. The
                    // serializer prints `1(x)` as `x`.
                    consumer((instance), 2);
                    consumer(1(instance), 2);
                    consumer(in1 := (instance), in2 := 2);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "consumer((__fatpointer_0), 2)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "consumer(__fatpointer_1, 2)",
                "alloca __fatpointer_2: __FATPOINTER",
                "__fatpointer_2.data := ADR(instance)",
                "__fatpointer_2.table := ADR(__itable_IA_FbA_instance)",
                "consumer(in1 := (__fatpointer_2), in2 := 2)",
            ]
            "#);
    }
}

mod calls {
    #[test]
    fn no_args() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    reference.foo();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).foo^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn scalar_arg() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    reference.foo(42);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).foo^(reference.data^, 42)",
            ]
            "#);
    }

    #[test]
    fn multiple_args() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                        VAR_INPUT
                            x: DINT;
                            y: BOOL;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                        VAR_INPUT
                            x: DINT;
                            y: BOOL;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    reference.foo(42, TRUE);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).foo^(reference.data^, 42, TRUE)",
            ]
            "#);
    }

    #[test]
    fn return_value() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : DINT
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo : DINT
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        result: DINT;
                    END_VAR

                    result := reference.foo();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "result := __itable_IA#(reference.table^).foo^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn return_value_in_expression() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : DINT
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo : DINT
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        result: DINT;
                    END_VAR

                    result := reference.foo() + 1;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "result := __itable_IA#(reference.table^).foo^(reference.data^) + 1",
            ]
            "#);
    }

    #[test]
    fn qualified_base() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        reference: IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        fb: Container;
                    END_VAR

                    fb.reference.foo();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(fb)",
                "__itable_IA#(fb.reference.table^).foo^(fb.reference.data^)",
            ]
            "#);
    }

    #[test]
    fn array_base() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references: ARRAY[0..10] OF IA;
                        i: DINT;
                    END_VAR

                    references[i].foo();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "__itable_IA#(references[i].table^).foo^(references[i].data^)",
            ]
            "#);
    }

    #[test]
    fn qualified_and_array_base() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        references: ARRAY[0..10] OF IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        fb: Container;
                        i: DINT;
                    END_VAR

                    fb.references[i].foo();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(fb)",
                "__itable_IA#(fb.references[i].table^).foo^(fb.references[i].data^)",
            ]
            "#);
    }

    #[test]
    fn multiple_methods() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                    END_METHOD
                    METHOD bar
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                    END_METHOD
                    METHOD bar
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    reference.foo();
                    reference.bar();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).foo^(reference.data^)",
                "__itable_IA#(reference.table^).bar^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn positional_and_named() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                    END_VAR

                    reference.foo(42);
                    reference.foo(x := 42);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).foo^(reference.data^, 42)",
                "__itable_IA#(reference.table^).foo^(reference.data^, x := 42)",
            ]
            "#);
    }

    #[test]
    fn arg_needs_wrapping() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        instance: FbA;
                    END_VAR

                    reference.foo(instance);
                    reference.foo(in1 := instance);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "__itable_IA#(reference.table^).foo^(reference.data^, __fatpointer_0)",
                "alloca __fatpointer_1: __FATPOINTER",
                "__fatpointer_1.data := ADR(instance)",
                "__fatpointer_1.table := ADR(__itable_IA_FbA_instance)",
                "__itable_IA#(reference.table^).foo^(reference.data^, in1 := __fatpointer_1)",
            ]
            "#);
    }

    #[test]
    fn nested_interface_call_as_arg() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : DINT
                    END_METHOD
                    METHOD bar
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo : DINT
                    END_METHOD
                    METHOD bar
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        a: IA;
                        b: IA;
                    END_VAR

                    a.bar(b.foo());
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(a.table^).bar^(a.data^, __itable_IA#(b.table^).foo^(b.data^))",
            ]
            "#);
    }

    #[test]
    fn different_interfaces() {
        let source = r#"
                INTERFACE IA
                    METHOD foo
                    END_METHOD
                END_INTERFACE

                INTERFACE IB
                    METHOD bar
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK FbB IMPLEMENTS IB
                    METHOD bar
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        refA: IA;
                        refB: IB;
                    END_VAR

                    refA.foo();
                    refB.bar();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(refA.table^).foo^(refA.data^)",
                "__itable_IB#(refB.table^).bar^(refB.data^)",
            ]
            "#);
    }

    #[test]
    fn method_returns_concrete_assigned_to_interface() {
        let source = r#"
                INTERFACE IA
                    METHOD produce : DINT
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD produce : DINT
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference: IA;
                        result: DINT;
                    END_VAR

                    result := reference.produce();
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "result := __itable_IA#(reference.table^).produce^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn three_levels_nested() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : DINT
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo : DINT
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        a: IA;
                        b: IA;
                        c: IA;
                    END_VAR

                    a.foo(b.foo(c.foo(42)));
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(a.table^).foo^(a.data^, __itable_IA#(b.table^).foo^(b.data^, __itable_IA#(c.table^).foo^(c.data^, 42)))",
            ]
            "#);
    }

    #[test]
    fn nested_with_wrapping_and_return() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : DINT
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                    METHOD bar : DINT
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo : DINT
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                    METHOD bar : DINT
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        a: IA;
                        b: IA;
                        instance: FbA;
                        result: DINT;
                    END_VAR

                    result := a.foo(b.bar(instance));
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "alloca __fatpointer_0: __FATPOINTER",
                "__fatpointer_0.data := ADR(instance)",
                "__fatpointer_0.table := ADR(__itable_IA_FbA_instance)",
                "result := __itable_IA#(a.table^).foo^(a.data^, __itable_IA#(b.table^).bar^(b.data^, __fatpointer_0))",
            ]
            "#);
    }

    #[test]
    fn deep_nesting_with_qualified_and_array() {
        let source = r#"
                INTERFACE IA
                    METHOD foo : DINT
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD foo : DINT
                        VAR_INPUT
                            x: DINT;
                        END_VAR
                    END_METHOD
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        references: ARRAY[0..10] OF IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        a: Container;
                        b: Container;
                        i, j: DINT;
                    END_VAR

                    a.references[i].foo(b.references[j].foo(42));
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(a)",
                "Container__ctor(b)",
                "__itable_IA#(a.references[i].table^).foo^(a.references[i].data^, __itable_IA#(b.references[j].table^).foo^(b.references[j].data^, 42))",
            ]
            "#);
    }
}

/// Tests for interface dispatch lowering inside control flow bodies (IF, CASE, FOR, etc.).
mod control {
    #[test]
    fn assignment_inside_if_branches() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbAlpha IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK FbBravo IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        selector: DINT;
                        alpha: FbAlpha;
                        bravo: FbBravo;
                        reference: IA;
                    END_VAR

                    IF selector = 1 THEN
                        reference := alpha;
                    ELSE
                        reference := bravo;
                    END_IF;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @"
            // Statements in main
            FbAlpha__ctor(alpha)
            FbBravo__ctor(bravo)
            IF selector = 1 THEN
                reference.data := ADR(alpha)
                reference.table := ADR(__itable_IA_FbAlpha_instance)
            ELSE
                reference.data := ADR(bravo)
                reference.table := ADR(__itable_IA_FbBravo_instance)
            END_IF
            ");
    }

    #[test]
    fn assignment_inside_case_branches() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbAlpha IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK FbBravo IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK FbCharlie IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        selector: DINT;
                        alpha: FbAlpha;
                        bravo: FbBravo;
                        charlie: FbCharlie;
                        reference: IA;
                    END_VAR

                    CASE selector OF
                        1: reference := alpha;
                        2: reference := bravo;
                    ELSE
                        reference := charlie;
                    END_CASE;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @"
            // Statements in main
            FbAlpha__ctor(alpha)
            FbBravo__ctor(bravo)
            FbCharlie__ctor(charlie)
            CASE selector OF
                1:
                    reference.data := ADR(alpha)
                    reference.table := ADR(__itable_IA_FbAlpha_instance)
                2:
                    reference.data := ADR(bravo)
                    reference.table := ADR(__itable_IA_FbBravo_instance)
                ELSE
                    reference.data := ADR(charlie)
                    reference.table := ADR(__itable_IA_FbCharlie_instance)
            END_CASE
            ");
    }

    #[test]
    fn assignment_inside_for_loop() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        instances: ARRAY[0..2] OF FbA;
                        references: ARRAY[0..2] OF IA;
                        i: DINT;
                    END_VAR

                    FOR i := 0 TO 2 DO
                        references[i] := instances[i];
                    END_FOR;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @"
            // Statements in main
            __main_instances__ctor(instances)
            __main_references__ctor(references)
            alloca __ran_once_0: BOOL
            alloca __is_incrementing_0: BOOL
            alloca __next_0: LINT
            i := 0
            __is_incrementing_0 := TRUE
            WHILE TRUE DO
                __next_0 := i
                IF __ran_once_0 THEN
                    __next_0 := __next_0 + 1
                    i := __next_0
                END_IF
                __ran_once_0 := TRUE
                IF __is_incrementing_0 THEN
                    IF __next_0 > 2 THEN
                        EXIT;
                    END_IF
                ELSE
                    IF __next_0 < 2 THEN
                        EXIT;
                    END_IF
                END_IF
                references[i].data := ADR(instances[i])
                references[i].table := ADR(__itable_IA_FbA_instance)
            END_WHILE
            ");
    }

    #[test]
    fn call_with_wrapping_inside_if() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        flag: BOOL;
                        instance: FbA;
                    END_VAR

                    IF flag THEN
                        consumer(instance);
                    END_IF;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @r"
            // Statements in main
            FbA__ctor(instance)
            IF flag THEN
                alloca __fatpointer_0: __FATPOINTER
                __fatpointer_0.data := ADR(instance)
                __fatpointer_0.table := ADR(__itable_IA_FbA_instance)
                consumer(__fatpointer_0)
            END_IF
            ");
    }

    #[test]
    fn interface_to_interface_assignment() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        refA: IA;
                        refB: IA;
                    END_VAR

                    refB := refA;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @"
            // Statements in main
            refB := refA
            ");
    }

    #[test]
    fn call_argument_wrapping_in_if_condition() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer : BOOL
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instance: FbA;
                        x: DINT;
                    END_VAR

                    IF consumer(instance) THEN
                        x := 1;
                    END_IF;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @r"
            // Statements in main
            FbA__ctor(instance)
            alloca __fatpointer_0: __FATPOINTER
            __fatpointer_0.data := ADR(instance)
            __fatpointer_0.table := ADR(__itable_IA_FbA_instance)
            IF consumer(__fatpointer_0) THEN
                x := 1
            END_IF
            ");
    }

    // FIXME: A dedicated loop desugarer (running before this pass) that rewrites WHILE/FOR
    // into `WHILE TRUE DO IF NOT <cond> THEN EXIT END_IF <body> END_WHILE` would fix this:
    // the condition ends up inside the loop body where our preamble mechanism handles it
    // correctly. The AggregateLowerer already does a similar WHILE transformation, but it
    // runs later and is arguably the wrong place for structural loop rewrites.
    #[test]
    fn call_argument_wrapping_in_while_condition() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                END_FUNCTION_BLOCK

                FUNCTION consumer : BOOL
                    VAR_INPUT
                        in1: IA;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        instances: ARRAY[0..9] OF FbA;
                        i: DINT;
                    END_VAR

                    WHILE consumer(instances[i]) DO
                        i := i + 1;
                    END_WHILE;
                END_FUNCTION
            "#;

        // The preamble must be inside the loop so `instances[i]` is re-evaluated each
        // iteration. This requires restructuring WHILE into WHILE TRUE + EXIT.
        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @"
            // Statements in main
            __main_instances__ctor(instances)
            WHILE TRUE DO
                alloca __fatpointer_0: __FATPOINTER
                __fatpointer_0.data := ADR(instances[i])
                __fatpointer_0.table := ADR(__itable_IA_FbA_instance)
                IF NOT consumer(__fatpointer_0) THEN
                    EXIT;
                END_IF
                i := i + 1
            END_WHILE
            ");
    }
}

mod comparisons {
    #[test]
    fn zero_comparison_compares_data_field() {
        let source = r#"
                INTERFACE IA
                END_INTERFACE

                FUNCTION main
                    VAR
                        reference: IA;
                        result: BOOL;
                        value: DINT;
                    END_VAR

                    result := reference = 0;
                    result := reference <> 0;
                    result := 0 = reference;
                    result := 0 <> reference;
                    result := value = 0;
                END_FUNCTION
            "#;

        insta::assert_snapshot!(super::lower_and_serialize_statements(source, &["main"]).join("\n"), @"
            // Statements in main
            result := reference.data = 0
            result := reference.data <> 0
            result := 0 = reference.data
            result := 0 <> reference.data
            result := value = 0
            ");
    }
}

mod upcast {
    mod assignments {
        #[test]
        fn simple() {
            // IB extends IA: refIA := refIB should copy .data and read .table
            // through __upcast_IA on the IB itable.
            let source = r#"
                    INTERFACE IA
                        METHOD foo END_METHOD
                    END_INTERFACE

                    INTERFACE IB EXTENDS IA
                        METHOD bar END_METHOD
                    END_INTERFACE

                    FUNCTION_BLOCK FbA IMPLEMENTS IB
                        METHOD foo END_METHOD
                        METHOD bar END_METHOD
                    END_FUNCTION_BLOCK

                    FUNCTION main
                        VAR
                            refA: IA;
                            refB: IB;
                        END_VAR

                        refA := refB;
                    END_FUNCTION
                "#;

            insta::assert_debug_snapshot!(super::super::lower_and_serialize_statements(source, &["main"]), @r#"
                [
                    "// Statements in main",
                    "refA.data := refB.data",
                    "refA.table := __itable_IB#(refB.table^).__upcast_IA",
                ]
                "#);
        }

        #[test]
        fn transitive() {
            // IC extends IB extends IA: refIA := refIC should use a single
            // __upcast_IA read (flattened), not chain through IB.
            let source = r#"
                    INTERFACE IA
                        METHOD foo END_METHOD
                    END_INTERFACE

                    INTERFACE IB EXTENDS IA
                        METHOD bar END_METHOD
                    END_INTERFACE

                    INTERFACE IC EXTENDS IB
                        METHOD baz END_METHOD
                    END_INTERFACE

                    FUNCTION_BLOCK FbA IMPLEMENTS IC
                        METHOD foo END_METHOD
                        METHOD bar END_METHOD
                        METHOD baz END_METHOD
                    END_FUNCTION_BLOCK

                    FUNCTION main
                        VAR
                            refA: IA;
                            refC: IC;
                        END_VAR

                        refA := refC;
                    END_FUNCTION
                "#;

            insta::assert_debug_snapshot!(super::super::lower_and_serialize_statements(source, &["main"]), @r#"
                [
                    "// Statements in main",
                    "refA.data := refC.data",
                    "refA.table := __itable_IC#(refC.table^).__upcast_IA",
                ]
                "#);
        }

        #[test]
        fn same_interface_unchanged() {
            // Same interface assignment should remain a plain memcpy (no upcast).
            let source = r#"
                    INTERFACE IA
                        METHOD foo END_METHOD
                    END_INTERFACE

                    FUNCTION_BLOCK FbA IMPLEMENTS IA
                        METHOD foo END_METHOD
                    END_FUNCTION_BLOCK

                    FUNCTION main
                        VAR
                            refA1: IA;
                            refA2: IA;
                        END_VAR

                        refA1 := refA2;
                    END_FUNCTION
                "#;

            insta::assert_debug_snapshot!(super::super::lower_and_serialize_statements(source, &["main"]), @r#"
                [
                    "// Statements in main",
                    "refA1 := refA2",
                ]
                "#);
        }
    }

    mod arguments {
        #[test]
        fn simple() {
            // Passing refIB where IA is expected should allocate a temp fat pointer
            // with upcasted table.
            let source = r#"
                    INTERFACE IA
                        METHOD foo END_METHOD
                    END_INTERFACE

                    INTERFACE IB EXTENDS IA
                        METHOD bar END_METHOD
                    END_INTERFACE

                    FUNCTION_BLOCK FbA IMPLEMENTS IB
                        METHOD foo END_METHOD
                        METHOD bar END_METHOD
                    END_FUNCTION_BLOCK

                    FUNCTION consumer
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_FUNCTION

                    FUNCTION main
                        VAR
                            refB: IB;
                        END_VAR

                        consumer(refB);
                    END_FUNCTION
                "#;

            insta::assert_debug_snapshot!(super::super::lower_and_serialize_statements(source, &["main"]), @r#"
                [
                    "// Statements in main",
                    "alloca __fatpointer_0: __FATPOINTER",
                    "__fatpointer_0.data := refB.data",
                    "__fatpointer_0.table := __itable_IB#(refB.table^).__upcast_IA",
                    "consumer(__fatpointer_0)",
                ]
                "#);
        }

        #[test]
        fn named() {
            // Named argument syntax: consumer(in1 := refIB) where in1: IA.
            let source = r#"
                    INTERFACE IA
                        METHOD foo END_METHOD
                    END_INTERFACE

                    INTERFACE IB EXTENDS IA
                        METHOD bar END_METHOD
                    END_INTERFACE

                    FUNCTION_BLOCK FbA IMPLEMENTS IB
                        METHOD foo END_METHOD
                        METHOD bar END_METHOD
                    END_FUNCTION_BLOCK

                    FUNCTION consumer
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_FUNCTION

                    FUNCTION main
                        VAR
                            refB: IB;
                        END_VAR

                        consumer(in1 := refB);
                    END_FUNCTION
                "#;

            insta::assert_debug_snapshot!(super::super::lower_and_serialize_statements(source, &["main"]), @r#"
                [
                    "// Statements in main",
                    "alloca __fatpointer_0: __FATPOINTER",
                    "__fatpointer_0.data := refB.data",
                    "__fatpointer_0.table := __itable_IB#(refB.table^).__upcast_IA",
                    "consumer(in1 := __fatpointer_0)",
                ]
                "#);
        }

        #[test]
        fn same_interface_no_wrap() {
            // Passing refIA where IA is expected: no wrapping needed.
            let source = r#"
                    INTERFACE IA
                        METHOD foo END_METHOD
                    END_INTERFACE

                    FUNCTION_BLOCK FbA IMPLEMENTS IA
                        METHOD foo END_METHOD
                    END_FUNCTION_BLOCK

                    FUNCTION consumer
                        VAR_INPUT
                            in1: IA;
                        END_VAR
                    END_FUNCTION

                    FUNCTION main
                        VAR
                            refA: IA;
                        END_VAR

                        consumer(refA);
                        consumer(in1 := refA);
                    END_FUNCTION
                "#;

            insta::assert_debug_snapshot!(super::super::lower_and_serialize_statements(source, &["main"]), @r#"
                [
                    "// Statements in main",
                    "consumer(refA)",
                    "consumer(in1 := refA)",
                ]
                "#);
        }
    }
}

mod properties {
    #[test]
    fn property_get_through_interface() {
        // A standalone property get through an interface reference.
        // Should lower to an itable indirect call to __get_foo.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                    END_VAR

                    reference.foo;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).__get_foo^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn property_set_through_interface() {
        // Setting a property through an interface reference.
        // Should lower to an itable indirect call to __set_foo with the value as argument.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                    END_VAR

                    reference.foo := 5;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).__set_foo^(reference.data^, 5)",
            ]
            "#);
    }

    #[test]
    fn property_get_in_assignment() {
        // Getting a property through an interface and assigning it to a local variable.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                        result : DINT;
                    END_VAR

                    result := reference.foo;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "result := __itable_IA#(reference.table^).__get_foo^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn property_get_in_expression() {
        // Using a property getter in a binary expression.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                        result : DINT;
                    END_VAR

                    result := reference.foo + 1;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "result := __itable_IA#(reference.table^).__get_foo^(reference.data^) + 1",
            ]
            "#);
    }

    #[test]
    fn property_self_assignment_through_interface() {
        // Self-assignment: reference.foo := reference.foo
        // Should produce a setter whose argument is the getter, both through the itable.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                    END_VAR

                    reference.foo := reference.foo;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).__set_foo^(reference.data^, __itable_IA#(reference.table^).__get_foo^(reference.data^))",
            ]
            "#);
    }

    #[test]
    fn property_get_as_function_argument() {
        // Passing a property getter result as an argument to a function.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION consumer
                    VAR_INPUT
                        x : DINT;
                    END_VAR
                END_FUNCTION

                FUNCTION main
                    VAR
                        reference : IA;
                    END_VAR

                    consumer(reference.foo);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "consumer(__itable_IA#(reference.table^).__get_foo^(reference.data^))",
            ]
            "#);
    }

    #[test]
    fn property_and_method_calls_mixed() {
        // An interface has both a method and a property. Both are called through the
        // interface reference and should dispatch through the same itable.
        let source = r#"
                INTERFACE IA
                    METHOD bar : DINT END_METHOD

                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD bar : DINT END_METHOD

                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                        result : DINT;
                    END_VAR

                    reference.bar();
                    result := reference.foo;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).bar^(reference.data^)",
                "result := __itable_IA#(reference.table^).__get_foo^(reference.data^)",
            ]
            "#);
    }

    #[test]
    fn property_through_qualified_interface() {
        // Accessing a property through a qualified path: container.reference.foo
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK Container
                    VAR
                        reference : IA;
                    END_VAR
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        container : Container;
                        result : DINT;
                    END_VAR

                    result := container.reference.foo;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "Container__ctor(container)",
                "result := __itable_IA#(container.reference.table^).__get_foo^(container.reference.data^)",
            ]
            "#);
    }

    #[test]
    fn property_through_array_of_interfaces() {
        // Accessing a property through an array of interface references.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT
                    END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        references : ARRAY[0..10] OF IA;
                        i : DINT;
                        result : DINT;
                    END_VAR

                    result := references[i].foo;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__main_references__ctor(references)",
                "result := __itable_IA#(references[i].table^).__get_foo^(references[i].data^)",
            ]
            "#);
    }

    #[test]
    fn property_assignment_expands_for_interface_variable() {
        // Assigning a concrete POU instance (that has properties) to an interface variable.
        // Verifies normal fat-pointer expansion still works when the POU has properties.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                        instance : FbA;
                    END_VAR

                    reference := instance;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instance)",
                "reference.data := ADR(instance)",
                "reference.table := ADR(__itable_IA_FbA_instance)",
            ]
            "#);
    }

    #[test]
    fn property_assignment_uses_correct_itable_for_overridden_pou() {
        // Assigning different concrete POU instances to the same interface variable.
        // FbB extends FbA and overrides the getter. Each assignment should use the
        // correct itable instance for the .table field.
        let source = r#"
                INTERFACE IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    PROPERTY_GET foo: DINT END_PROPERTY
                    PROPERTY_SET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION_BLOCK FbB EXTENDS FbA
                    PROPERTY_GET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                        instanceA : FbA;
                        instanceB : FbB;
                    END_VAR

                    reference := instanceA;
                    reference := instanceB;
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "FbA__ctor(instanceA)",
                "FbB__ctor(instanceB)",
                "reference.data := ADR(instanceA)",
                "reference.table := ADR(__itable_IA_FbA_instance)",
                "reference.data := ADR(instanceB)",
                "reference.table := ADR(__itable_IA_FbB_instance)",
            ]
            "#);
    }

    #[test]
    fn property_get_nested_in_interface_method_call() {
        // Using a property getter as an argument to an interface method call.
        // reference.bar(reference.foo) where bar is a method and foo is a property.
        let source = r#"
                INTERFACE IA
                    METHOD bar
                        VAR_INPUT
                            x : DINT;
                        END_VAR
                    END_METHOD

                    PROPERTY_GET foo: DINT END_PROPERTY
                END_INTERFACE

                FUNCTION_BLOCK FbA IMPLEMENTS IA
                    METHOD bar
                        VAR_INPUT
                            x : DINT;
                        END_VAR
                    END_METHOD

                    PROPERTY_GET foo: DINT END_PROPERTY
                END_FUNCTION_BLOCK

                FUNCTION main
                    VAR
                        reference : IA;
                    END_VAR

                    reference.bar(reference.foo);
                END_FUNCTION
            "#;

        insta::assert_debug_snapshot!(super::lower_and_serialize_statements(source, &["main"]), @r#"
            [
                "// Statements in main",
                "__itable_IA#(reference.table^).bar^(reference.data^, __itable_IA#(reference.table^).__get_foo^(reference.data^))",
            ]
            "#);
    }
}
