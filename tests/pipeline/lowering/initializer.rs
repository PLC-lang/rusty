use std::rc::Rc;

use driver::pipelines::{AnnotatedProject, BuildPipeline};
use plc::lowering::polymorphism::PolymorphismLowerer;
use plc_ast::{ast::AstNode, visitor::AstVisitor};
use plc_diagnostics::diagnostician::Diagnostician;
use plc_source::SourceCode;

use plc_lowering::initializer::{Body, Initializer};

fn print_to_string(nodes: &[AstNode]) -> String {
    nodes.iter().map(|it| it.as_string()).collect::<Vec<_>>().join("\n")
}

fn print_body_to_string(body: &Body) -> String {
    match body {
        Body::Internal(nodes) => {
            if nodes.is_empty() {
                "".into()
            } else {
                format!(
                    r"intern:
{}",
                    print_to_string(nodes)
                )
            }
        }
        Body::External(nodes) => {
            if nodes.is_empty() {
                "".into()
            } else {
                format!(
                    r"extern:
{}",
                    print_to_string(nodes)
                )
            }
        }
        Body::None => "none".to_string(),
    }
}

fn parse_and_init(src: &str) -> Initializer {
    parse_and_init_internal(vec![src.into()], false)
}

fn parse_and_init_multi(sources: Vec<SourceCode>) -> Initializer {
    parse_and_init_internal(sources, false)
}

fn parse_and_init_internal(sources: Vec<SourceCode>, generate_externals: bool) -> Initializer {
    let diagnostician = Diagnostician::buffered();
    let mut pipeline = BuildPipeline::from_sources("test.st", sources, diagnostician).unwrap();
    pipeline.register_mut_participants(vec![Box::new(PolymorphismLowerer::new(
        pipeline.context.provider(),
        generate_externals,
    ))]);
    let AnnotatedProject { units, index, .. } = pipeline.parse_and_annotate().unwrap();
    // Visit the AST with the Initializer
    let mut initializer = Initializer::new(pipeline.context.provider(), generate_externals);
    initializer.index = Some(Rc::new(index));
    for unit in units {
        initializer.visit_compilation_unit(unit.get_unit());
    }
    initializer.index = None;
    initializer
}

fn parse_with_default_lowering(src: &str) -> AnnotatedProject {
    let diagnostician = Diagnostician::buffered();
    let sources: Vec<SourceCode> = vec![src.into()];
    let mut pipeline = BuildPipeline::from_sources("test.st", sources, diagnostician).unwrap();
    pipeline.register_default_mut_participants();
    pipeline.parse_and_annotate().unwrap()
}

fn lowered_implementation_body(project: &AnnotatedProject, implementation_name: &str) -> String {
    let implementation = project
        .units
        .iter()
        .flat_map(|unit| unit.get_unit().implementations.iter())
        .find(|implementation| implementation.name == implementation_name)
        .unwrap_or_else(|| panic!("implementation `{implementation_name}` not found"));

    print_to_string(&implementation.statements)
}

#[test]
fn inherited_function_block_base_constructor_is_emitted_once_after_full_lowering() {
    let src = r#"
        FUNCTION_BLOCK Base
        VAR
            x : DINT;
        END_VAR
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Child EXTENDS Base
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        VAR_GLOBAL
            gChild : Child;
        END_VAR
        "#;

    let project = parse_with_default_lowering(src);
    let body = lowered_implementation_body(&project, "Child__ctor");
    let base_ctor_calls = body.matches("Base__ctor(").count();

    assert_eq!(base_ctor_calls, 1, "Child__ctor should call Base__ctor exactly once; body:\n{body}");
}

#[test]
fn inherited_fb_init_is_not_called_again_after_base_constructor() {
    let src = r#"
        FUNCTION_BLOCK Base
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Child EXTENDS Base
        END_FUNCTION_BLOCK

        VAR_GLOBAL
            gChild : Child;
        END_VAR
        "#;

    let project = parse_with_default_lowering(src);
    let body = lowered_implementation_body(&project, "Child__ctor");

    assert!(body.contains("Base__ctor("), "Child__ctor should call Base__ctor; body:\n{body}");
    assert!(!body.contains("FB_INIT"), "Child__ctor must not call inherited FB_INIT again; body:\n{body}");
}

#[test]
fn child_ctor_does_not_double_initialize_base_when_no_fb_init_exists() {
    // Isolates issue #1 (duplicate `Base__ctor` from the synthetic `__Base` member walk):
    // neither POU declares `FB_INIT`, so only the base-ctor duplication can regress here.
    let src = r#"
        FUNCTION_BLOCK Base
        VAR
            x : DINT;
        END_VAR
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Child EXTENDS Base
        END_FUNCTION_BLOCK

        VAR_GLOBAL
            gChild : Child;
        END_VAR
        "#;

    let project = parse_with_default_lowering(src);
    let body = lowered_implementation_body(&project, "Child__ctor");

    insta::assert_snapshot!(body, @"
        Base__ctor(self.__Base)
        self.__Base.__vtable := ADR(__vtable_Child_instance)
        ");
}

#[test]
fn fb_init_is_emitted_only_at_the_level_that_declares_it() {
    // Multi-level chain with `FB_INIT` only at the leaf. Verifies that switching
    // `find_method` -> `find_pou` did not regress the legitimate emit at the
    // declaring level, and that intermediate levels stay clean.
    let src = r#"
        FUNCTION_BLOCK Base
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Mid EXTENDS Base
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Leaf EXTENDS Mid
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        VAR_GLOBAL
            gLeaf : Leaf;
        END_VAR
        "#;

    let project = parse_with_default_lowering(src);
    insta::assert_snapshot!(lowered_implementation_body(&project, "Base__ctor"), @"
        __Base___vtable__ctor(self.__vtable)
        self.__vtable := ADR(__vtable_Base_instance)
        ");
    insta::assert_snapshot!(lowered_implementation_body(&project, "Mid__ctor"), @"
        Base__ctor(self.__Base)
        self.__Base.__vtable := ADR(__vtable_Mid_instance)
        ");
    insta::assert_snapshot!(lowered_implementation_body(&project, "Leaf__ctor"), @"
        Mid__ctor(self.__Mid)
        self.__Mid.__Base.__vtable := ADR(__vtable_Leaf_instance)
        self.FB_INIT()
        ");
}

#[test]
fn each_level_calls_only_its_own_fb_init() {
    // Multi-level chain with `FB_INIT` declared at every level. Each ctor must
    // emit exactly one FB_INIT call (its own) and one base-ctor chain call.
    let src = r#"
        FUNCTION_BLOCK Base
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Mid EXTENDS Base
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Leaf EXTENDS Mid
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        VAR_GLOBAL
            gLeaf : Leaf;
        END_VAR
        "#;

    let project = parse_with_default_lowering(src);
    insta::assert_snapshot!(lowered_implementation_body(&project, "Base__ctor"), @"
        __Base___vtable__ctor(self.__vtable)
        self.__vtable := ADR(__vtable_Base_instance)
        self.FB_INIT()
        ");
    insta::assert_snapshot!(lowered_implementation_body(&project, "Mid__ctor"), @"
        Base__ctor(self.__Base)
        self.__Base.__vtable := ADR(__vtable_Mid_instance)
        self.FB_INIT()
        ");
    insta::assert_snapshot!(lowered_implementation_body(&project, "Leaf__ctor"), @"
        Mid__ctor(self.__Mid)
        self.__Mid.__Base.__vtable := ADR(__vtable_Leaf_instance)
        self.FB_INIT()
        ");
}

#[test]
fn struct_gets_imlicit_initializer_and_constructor() {
    let src = r#"
        TYPE MyStruct : STRUCT
            a : INT := 5;
            b : REAL := 3.14;
            c : BOOL := TRUE;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Expecting a function declaration: void MyStruct__ctor(MyStruct* self)
    // Expecting assignments inside the constructor: self->a = 5; self->b = 3.14; self->c = 1;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyStruct").unwrap()), @r"
        intern:
        self.a := 5
        self.b := 3.14
        self.c := TRUE
        ");
}

#[test]
fn nested_structs_get_initializers_and_constructors() {
    let src = r#"
        TYPE InnerStruct : STRUCT
            x : INT := 10;
            y : INT := 20;
        END_STRUCT
        END_TYPE

        TYPE OuterStruct : STRUCT
            inner : InnerStruct;
            z : REAL := 2.71;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for constructors
    // Expecting a function declaration: void InnerStruct__ctor(InnerStruct* self)
    // Expecting assignments inside the constructor: self->x = 10; self->y = 20;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("InnerStruct").unwrap()), @r"
        intern:
        self.x := 10
        self.y := 20
        ");
    // Expecting a function declaration: void OuterStruct__ctor(OuterStruct* self)
    // Expecting a call to InnerStruct__ctor(&self->inner);
    // Expecting an assignment: self->z = 2.71;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("OuterStruct").unwrap()), @"
        intern:
        InnerStruct__ctor(self.inner)
        self.z := 2.71
        ");
}

#[test]
fn nested_structs_with_values_get_initializers_and_constructors() {
    let src = r#"
        TYPE InnerStruct : STRUCT
            x : INT := 10;
            y : INT := 20;
        END_STRUCT
        END_TYPE

        TYPE OuterStruct : STRUCT
            inner : InnerStruct := (x := 1, y := 2);
            inner2 : InnerStruct := (y := 3);
            z : REAL := 2.71;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for constructors
    // Expecting a function declaration: void InnerStruct__ctor(InnerStruct* self)
    // Expecting assignments inside the constructor: self->x = 10; self->y = 20;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("InnerStruct").unwrap()), @r"
        intern:
        self.x := 10
        self.y := 20
        ");
    // Expecting a function declaration: void OuterStruct__ctor(OuterStruct* self)
    // Expecting a call to InnerStruct__ctor(&self->inner);
    // Expecting a call to InnerStruct__ctor(&self->inner2);
    // Expecting assignments: self->inner.x = 1; self->inner.y = 2;
    // Expecting assignments: self->inner2.y = 3;
    // Expecting an assignment: self->z = 2.71;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("OuterStruct").unwrap()), @"
        intern:
        InnerStruct__ctor(self.inner)
        self.inner.x := 1
        self.inner.y := 2
        InnerStruct__ctor(self.inner2)
        self.inner2.y := 3
        self.z := 2.71
        ");
}

#[test]
fn variable_with_pointer_initializer_is_added_to_constructor() {
    let src = r#"
        VAR_GLOBAL
            gVar : INT;
            myStructVar : MyStruct;
        END_VAR
        TYPE MyStruct : STRUCT
            a : INT := 5;
            b : POINTER TO INT := ADR(gVar);
            c : BOOL := TRUE;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for constructor
    // Expecting a function declaration: void MyStruct__ctor(MyStruct* self)
    // Expecting assignments inside the constructor: self->a = 5; self->c = 1;
    // Expecting an assignment: self->b = &gVar;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyStruct").unwrap()), @"
        intern:
        self.a := 5
        __MyStruct_b__ctor(self.b)
        self.b := ADR(gVar)
        self.c := TRUE
        ");
}

#[test]
fn enum_default_values_in_struct() {
    let src = r#"
        TYPE MyEnum : (Option1, Option2, Option3) := Option3; END_TYPE
        TYPE MyStruct : STRUCT
            e : MyEnum := Option2;
            n : INT := 42;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyEnum").unwrap()), @r"
        intern:
        self := Option3
        ");
    // Expecting a function declaration: void MyStruct__ctor(MyStruct* self)
    // Expecting a call to MyEnum__ctor(&self->e);
    // Expecting an assignment: self->e = 1;
    // Expecting an assignment: self->n = 42;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyStruct").unwrap()), @"
        intern:
        MyEnum__ctor(self.e)
        self.e := Option2
        self.n := 42
        ");
}

#[test]
fn enum_without_explicit_default_assigns_default_variant() {
    let src = r#"
        TYPE NoZero : (r := 3, g := 7); END_TYPE
        TYPE WithZero : (a := 1, b := 0); END_TYPE
        TYPE MyStruct : STRUCT
            n : NoZero;
            e : NoZero := g;
            w : WithZero;
            i : (x := 4, y := 5);
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("NoZero").unwrap()), @"
        intern:
        self := NoZero#r
        ");
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("WithZero").unwrap()), @"
        intern:
        self := WithZero#b
        ");
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__MyStruct_i").unwrap()), @"
        intern:
        self := __MyStruct_i#x
        ");
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyStruct").unwrap()), @"
        intern:
        NoZero__ctor(self.n)
        NoZero__ctor(self.e)
        self.e := g
        WithZero__ctor(self.w)
        __MyStruct_i__ctor(self.i)
        ");
}

#[test]
fn nested_struct_with_different_default_values() {
    let src = r#"
        VAR_GLOBAL
            gVar : INT := 10;
        END_VAR

        TYPE InnerStruct : STRUCT
            a : INT := 1;
            b : POINTER TO INT := ADR(gVar);
        END_STRUCT
        END_TYPE

        TYPE InnerStruct2 : STRUCT
            c : INT := 4;
            d : INT := 5;
            inner : InnerStruct := (a := 6);
            inner2 : InnerStruct := (b := ADR(gVar));
        END_STRUCT
        END_TYPE

        TYPE OuterStruct : STRUCT
            e : INT := 0;
            inner : InnerStruct2 := (a := 1, b := 2, inner := (a := 3));
            inner2 : InnerStruct2 := (d := 8, inner := (b := ADR(gVar)));
            inner3 : InnerStruct2 := (inner (a := 9));
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for constructors
    // Expecting a function declaration: void InnerStruct__ctor(InnerStruct* self)
    // Expecting assignments inside the constructor: self->a = 1; self->b = &gVar;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("InnerStruct").unwrap()), @"
        intern:
        self.a := 1
        __InnerStruct_b__ctor(self.b)
        self.b := ADR(gVar)
        ");
    // Expecting a function declaration: void InnerStruct2__ctor(InnerStruct2* self)
    // Expecting a call to InnerStruct__ctor(&self->inner);
    // Expecting a call to InnerStruct__ctor(&self->inner2);
    // Expecting assignments: self->c = 4; self->d = 5;
    // Expecting assignments: self->inner.a = 6; self->inner2.b = &gvar;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("InnerStruct2").unwrap()), @"
        intern:
        self.c := 4
        self.d := 5
        InnerStruct__ctor(self.inner)
        self.inner.a := 6
        InnerStruct__ctor(self.inner2)
        self.inner2.b := ADR(gVar)
        ");
    // Expecting a function declaration: void OuterStruct__ctor(OuterStruct* self)
    // Expecting a call to InnerStruct2__ctor(&self->inner);
    // Expecting a call to InnerStruct2__ctor(&self->inner2);
    // Expecting a call to InnerStruct2__ctor(&self->inner3);
    // Expecting an assignment: self->e = 0;
    // Expecting assignments: self->inner.a = 1; self->inner.b = 2; self->inner.inner.a = 3;
    // Expecting assignments: self->inner2.d = 8; self->inner2.inner.b = &gVar;
    // Expecting assignments: self->inner3.inner.a = 9;
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("OuterStruct").unwrap()), @"
        intern:
        self.e := 0
        InnerStruct2__ctor(self.inner)
        self.inner.a := 1
        self.inner.b := 2
        self.inner.inner.a := 3
        InnerStruct2__ctor(self.inner2)
        self.inner2.d := 8
        self.inner2.inner.b := ADR(gVar)
        InnerStruct2__ctor(self.inner3)
        self.inner3 := (inner(a := 9))
        ");
}

#[test]
fn global_constructor_is_generated() {
    let src = r#"
        VAR_GLOBAL
            gVar1 : INT := 10;
            gVar2 : REAL;
            gStructVar : MyStruct;
        END_VAR

        TYPE MyStruct : STRUCT
            a : INT := 5;
            b : POINTER TO INT := ADR(gVar1);
            c : BOOL := TRUE;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for global constructor
    // Expecting a call to MyStruct__ctor(&gStructVar);
    insta::assert_snapshot!(print_to_string(&initializer.global_constructor), @"
        gVar1 := 10
        MyStruct__ctor(gStructVar)
        ");
}

#[test]
fn function_constructors_have_the_function_name() {
    let src = r#"
        FUNCTION MyFunction : INT
        VAR
            localStruct : MyStruct;
        END_VAR
        END_FUNCTION

        TYPE MyStruct : STRUCT
            a : INT := 5;
            b : BOOL := TRUE;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for function constructor on the stack
    // Expecting a call to MyStruct__ctor(&localStruct);
    insta::assert_snapshot!(print_body_to_string(initializer.stack_constructor.get("MyFunction").unwrap()), @"
        intern:
        MyStruct__ctor(localStruct)
        ");
}

#[test]
fn function_and_method_outputs_are_in_stack_constructor() {
    let src = r#"
        TYPE MyStruct : STRUCT
            a : INT := 5;
        END_STRUCT
        END_TYPE
        TYPE MyInt : INT; END_TYPE
        TYPE MyPtr : POINTER TO INT := ADR(gVar); END_TYPE
        VAR_GLOBAL
            gVar : INT;
        END_VAR

        FUNCTION MyFunction
        VAR_OUTPUT
            outStruct : MyStruct;
            outAlias : MyInt;
            outPointer : MyPtr;
            outDefault : INT := 3;
        END_VAR
        END_FUNCTION

        FUNCTION_BLOCK MyFb
            METHOD MyMethod
            VAR_OUTPUT
                outStruct : MyStruct;
                outDefault : INT := 3;
            END_VAR
            END_METHOD
        END_FUNCTION_BLOCK
        "#;

    let initializer = parse_and_init(src);
    // Outputs of a function are stack variables: every user type gets a constructor call and a
    // declared default an assignment, exactly like a local
    insta::assert_snapshot!(print_body_to_string(initializer.stack_constructor.get("MyFunction").unwrap()), @"
        intern:
        MyStruct__ctor(outStruct)
        MyInt__ctor(outAlias)
        MyPtr__ctor(outPointer)
        outDefault := 3
        ");
    insta::assert_snapshot!(print_body_to_string(initializer.stack_constructor.get("MyFb.MyMethod").unwrap()), @"
        intern:
        MyStruct__ctor(outStruct)
        outDefault := 3
        ");
}

#[test]
fn program_temp_variables_are_in_stack_constructor() {
    let src = r#"
        PROGRAM MyProgram
        VAR_TEMP
            tempStruct : MyStruct;
        END_VAR
        VAR
            localStruct : MyStruct;
        END_VAR
        END_PROGRAM

        TYPE MyStruct : STRUCT
            a : INT := 5;
            b : BOOL := TRUE;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Check for program constructor on the stack
    // Expecting a call to MyStruct__ctor(&localStruct);
    insta::assert_snapshot!(print_body_to_string(initializer.stack_constructor.get("MyProgram").unwrap()), @"
        intern:
        MyStruct__ctor(tempStruct)
        ");
    // Check for program constructor
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyProgram").unwrap()), @"
        intern:
        MyStruct__ctor(self.localStruct)
        ");
}

#[test]
fn programs_are_globals() {
    let src = r#"
        PROGRAM MyProgram
        VAR
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // Check for program constructor
    // Expecting a call to MyProgram__ctor(&progStruct);
    insta::assert_snapshot!(print_to_string(&initializer.global_constructor), @"MyProgram__ctor(MyProgram)");
}

#[test]
fn external_structs_and_variables_are_not_initialized() {
    let src = r#"
        VAR_GLOBAL
            internalVar : MyExtStruct;
        END_VAR

        {external}
        VAR_GLOBAL
            extVar : MyExtStruct;
        END_VAR

        {external}
        TYPE MyExtStruct : STRUCT
            a : INT := 5;
            b : BOOL := TRUE;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Only the internal global variable gets a constructor call.
    // The external global variable is skipped (its owning module initializes it).
    insta::assert_snapshot!(print_to_string(&initializer.global_constructor), @"
        MyExtStruct__ctor(internalVar)
        ");
    // Check that no constructor is generated for MyExtStruct
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyExtStruct").unwrap()), @r"
        extern:
        self.a := 5
        self.b := TRUE
        ");
}

#[test]
fn external_struct_ctor_called_in_program() {
    let src = r#"
        {external}
        TYPE MyExtStruct : STRUCT
            a : INT := 5;
            b : BOOL := TRUE;
        END_STRUCT
        END_TYPE

        PROGRAM MyProgram
        VAR
            extVar : MyExtStruct;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // Check for program constructor
    // Expecting a call to MyExtStruct__ctor(&extVar);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyProgram").unwrap()), @"
        intern:
        MyExtStruct__ctor(self.extVar)
        ");
}

#[test]
fn function_block_fb_init_called_in_constructor() {
    let src = r#"
        FUNCTION_BLOCK MyFB
        VAR
            fbVar : INT;
        END_VAR
        METHOD FB_INIT : VOID
            fbVar := 1;
        END_METHOD
        END_FUNCTION_BLOCK
        "#;
    let initializer = parse_and_init(src);
    // Check for FB_INIT call in constructor
    // Expecting a call to MyFB.FB_INIT(&self);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyFB").unwrap()), @"
        intern:
        __MyFB___vtable__ctor(self.__vtable)
        self.__vtable := ADR(__vtable_MyFB_instance)
        self.FB_INIT()
        ");
}

#[test]
fn function_block_inheritance_chain_called_in_constructor() {
    let src = r#"
        FUNCTION_BLOCK MyBaseFB
        VAR
            baseVar : INT := 5;
        END_VAR
        METHOD baseMeth
        END_METHOD
        METHOD overrideMeth
        END_METHOD
        END_FUNCTION_BLOCK
        FUNCTION_BLOCK MyFB EXTENDS MyBaseFB
        VAR
            fbVar : INT := 10;
        END_VAR
        METHOD FB_INIT : VOID
            fbVar := 1;
        END_METHOD
        METHOD overrideMeth
        END_METHOD
        METHOD localMeth
        END_METHOD
        END_FUNCTION_BLOCK
        "#;
    let initializer = parse_and_init(src);
    // Check that there's a constructor function for MyBaseFB
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyBaseFB").unwrap()), @"
        intern:
        __MyBaseFB___vtable__ctor(self.__vtable)
        self.baseVar := 5
        self.__vtable := ADR(__vtable_MyBaseFB_instance)
        ");
    // Check that the constructor for MyFB calls the base FB constructor
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyFB").unwrap()), @"
        intern:
        MyBaseFB__ctor(self.__MyBaseFB)
        self.fbVar := 10
        self.__vtable := ADR(__vtable_MyFB_instance)
        self.FB_INIT()
        ");
    // Check that there's a constructor function for the vtables
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__vtable_MyBaseFB").unwrap()), @"
        intern:
        ____vtable_MyBaseFB___body__ctor(self.__body)
        self.__body := ADR(MyBaseFB)
        ____vtable_MyBaseFB_baseMeth__ctor(self.baseMeth)
        self.baseMeth := ADR(MyBaseFB.baseMeth)
        ____vtable_MyBaseFB_overrideMeth__ctor(self.overrideMeth)
        self.overrideMeth := ADR(MyBaseFB.overrideMeth)
        ");
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__vtable_MyFB").unwrap()), @"
        intern:
        ____vtable_MyFB___body__ctor(self.__body)
        self.__body := ADR(MyFB)
        ____vtable_MyFB_baseMeth__ctor(self.baseMeth)
        self.baseMeth := ADR(MyBaseFB.baseMeth)
        ____vtable_MyFB_overrideMeth__ctor(self.overrideMeth)
        self.overrideMeth := ADR(MyFB.overrideMeth)
        ____vtable_MyFB_FB_INIT__ctor(self.FB_INIT)
        self.FB_INIT := ADR(MyFB.FB_INIT)
        ____vtable_MyFB_localMeth__ctor(self.localMeth)
        self.localMeth := ADR(MyFB.localMeth)
        ");
}

#[test]
fn reference_to_local_variable_is_qualified_in_initializer() {
    let src = r#"
        VAR_GLOBAL
            globalVar : INT;
        END_VAR

        FUNCTION_BLOCK foo
        VAR
            i : INT;
            pi: REF_TO INT := REF(i);
            pglobal: REF_TO INT := REF(globalVar);
        END_VAR
        END_FUNCTION_BLOCK
        "#;
    let initializer = parse_and_init(src);
    // Check that local references are qualified with 'self.' but global references are not
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("foo").unwrap()), @"
        intern:
        __foo___vtable__ctor(self.__vtable)
        __foo_pi__ctor(self.pi)
        self.pi := REF(self.i)
        __foo_pglobal__ctor(self.pglobal)
        self.pglobal := REF(globalVar)
        self.__vtable := ADR(__vtable_foo_instance)
        ");
}

/// Test that verifies constructor generation when base and child FBs are in separate files.
/// This is similar to the lit test at tests/lit/multi/constructors/src
///
/// Note: constructor names use the `__ctor` suffix (double underscore).
#[test]
fn child_constructor_calls_parent_constructor_across_files() {
    let base: SourceCode = SourceCode::new(
        r#"
            FUNCTION_BLOCK baseFb
                VAR_OUTPUT
                    x : DINT;
                    y : REFERENCE TO DINT REF= x;
                END_VAR

                METHOD FB_INIT
                    THIS^.x := 10;
                    THIS^.y := THIS^.x + 1; //x and y are 11
                END_METHOD
            END_FUNCTION_BLOCK
            "#,
        "base.st",
    );

    let child: SourceCode = SourceCode::new(
        r#"
            FUNCTION_BLOCK child EXTENDS baseFb
                THIS^.x := This^.x + 5; // x is now 16
                THIS^.y := THIS^.y + 2; // y is now 18
            END_FUNCTION_BLOCK
            "#,
        "child.st",
    );

    let main: SourceCode = SourceCode::new(
        r#"
            VAR_GLOBAL
                childInst : child;
            END_VAR

            FUNCTION main : DINT
                childInst();
                main := childInst.y + childInst.x; // Should be 36 (18 + 18)
            END_FUNCTION
            "#,
        "main.st",
    );

    let initializer = parse_and_init_multi(vec![base, child, main]);

    // baseFb constructor properly initializes vtable, reference field 'y', and calls FB_INIT
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("baseFb").unwrap()), @"
        intern:
        __baseFb___vtable__ctor(self.__vtable)
        __baseFb_y__ctor(self.y)
        self.y REF= self.x
        self.__vtable := ADR(__vtable_baseFb_instance)
        self.FB_INIT()
        ");

    // child constructor calls baseFb__ctor first, then sets up its own vtable.
    // It must not call the inherited FB_INIT again; baseFb__ctor already does that.
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("child").unwrap()), @"
        intern:
        baseFb__ctor(self.__baseFb)
        self.__vtable := ADR(__vtable_child_instance)
        ");
}

/// Test that alias variables (AT syntax) in method local variables are properly initialized
/// with REF= assignment. This tests the case where a method has `px AT x : DINT` which should
/// generate `px REF= x` in the stack constructor (REF= assigns the address without dereferencing).
#[test]
fn alias_variable_in_method_wrapped_in_adr() {
    let src = r#"
            FUNCTION_BLOCK foo
                METHOD bar
                    VAR
                        x : DINT;
                        px AT x : DINT;
                    END_VAR
                END_METHOD
            END_FUNCTION_BLOCK
            "#;

    let initializer = parse_and_init(src);

    // The method's stack constructor should initialize px with REF= x
    insta::assert_snapshot!(print_body_to_string(initializer.stack_constructor.get("foo.bar").unwrap()), @"
        intern:
        __foo.bar_px__ctor(px)
        px REF= x
        ");
}

/// Test that alias variables in function blocks are properly initialized with REF=
#[test]
fn alias_variable_in_function_block_wrapped_in_adr() {
    let src = r#"
            FUNCTION_BLOCK foo
            VAR
                x : DINT;
                px AT x : DINT;
            END_VAR
            END_FUNCTION_BLOCK
            "#;

    let initializer = parse_and_init(src);

    // The constructor should initialize px with REF= self.x
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("foo").unwrap()), @"
        intern:
        __foo___vtable__ctor(self.__vtable)
        __foo_px__ctor(self.px)
        self.px REF= self.x
        self.__vtable := ADR(__vtable_foo_instance)
        ");
}

/// Test that nested struct members are properly initialized with their constructors.
/// When a struct contains a member of another struct type, the member's constructor
/// should be called to ensure all nested members are initialized properly.
#[test]
fn nested_struct_member_initialization() {
    let src = r#"
            FUNCTION_BLOCK Inner
            VAR
                value : DINT := 42;
            END_VAR
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK Outer
            VAR
                inner : Inner;
            END_VAR
            END_FUNCTION_BLOCK
            "#;

    let initializer = parse_and_init(src);

    // Inner constructor should initialize its member
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("Inner").unwrap()), @"
        intern:
        __Inner___vtable__ctor(self.__vtable)
        self.value := 42
        self.__vtable := ADR(__vtable_Inner_instance)
        ");

    // Outer constructor should call Inner__ctor for the inner member, then initialize its own vtable
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("Outer").unwrap()), @"
        intern:
        __Outer___vtable__ctor(self.__vtable)
        Inner__ctor(self.inner)
        self.__vtable := ADR(__vtable_Outer_instance)
        ");
}

/// Test that reference variables in function blocks are properly initialized with REF= assignment
/// and that the RHS references to local variables are qualified with 'self.'
#[test]
fn reference_variable_in_fb_local_reference_qualified() {
    let src = r#"
            FUNCTION_BLOCK baseFb
                VAR_OUTPUT
                    x : DINT;
                    y : REFERENCE TO DINT REF= x;
                END_VAR
            END_FUNCTION_BLOCK
            "#;

    let initializer = parse_and_init(src);

    // baseFb constructor should initialize reference 'y' with qualified reference 'self.x'
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("baseFb").unwrap()), @"
        intern:
        __baseFb___vtable__ctor(self.__vtable)
        __baseFb_y__ctor(self.y)
        self.y REF= self.x
        self.__vtable := ADR(__vtable_baseFb_instance)
        ");
}

#[test]
fn reference_types_in_struct_field_initializers() {
    let src = r#"
        VAR_GLOBAL
            gInt : DINT;
        END_VAR

        TYPE RefStruct : STRUCT
            r : REFERENCE TO DINT := REF(gInt);
            rt : REF_TO DINT := REF(gInt);
            p : POINTER TO DINT := ADR(gInt);
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    let body = print_body_to_string(initializer.constructors.get("RefStruct").unwrap());

    assert!(body.contains("self.r REF= gInt"));
    assert!(!body.contains("self.r := REF(gInt)"));

    assert!(body.contains("self.rt := REF(gInt)"));
    assert!(!body.contains("self.rt REF= gInt"));

    assert!(body.contains("self.p := ADR(gInt)"));
    assert!(!body.contains("self.p REF= gInt"));
}

#[test]
fn reference_types_in_fb_variable_initializers() {
    let src = r#"
        FUNCTION_BLOCK RefVars
        VAR
            x : DINT;
            r : REFERENCE TO DINT := REF(x);
            rt : REF_TO DINT := REF(x);
            p : POINTER TO DINT := ADR(x);
        END_VAR
        END_FUNCTION_BLOCK
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("RefVars").unwrap()), @r"
        intern:
        __RefVars___vtable__ctor(self.__vtable)
        __RefVars_r__ctor(self.r)
        self.r REF= self.x
        __RefVars_rt__ctor(self.rt)
        self.rt := REF(self.x)
        __RefVars_p__ctor(self.p)
        self.p := ADR(self.x)
        self.__vtable := ADR(__vtable_RefVars_instance)
        ");
}

#[test]
fn alias_at_identifier_vs_hardware_address() {
    let src = r#"
        VAR_GLOBAL
            target : DINT;
            alias_ident AT target : DINT;
            alias_hw AT %IX1.2 : DINT;
        END_VAR
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_to_string(&initializer.global_constructor), @r"
        __global_alias_ident__ctor(alias_ident)
        alias_ident REF= target
        __global_alias_hw__ctor(alias_hw)
        alias_hw REF= __PI_1_2
        ");
}

#[test]
fn struct_literal_qualifies_local_references_in_stateful_pou() {
    let src = r#"
        TYPE MyStruct : STRUCT
            field : DINT;
        END_STRUCT
        END_TYPE

        FUNCTION_BLOCK Foo
        VAR
            local : DINT;
            s : MyStruct := (field := local);
        END_VAR
        END_FUNCTION_BLOCK
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("Foo").unwrap()), @r"
        intern:
        __Foo___vtable__ctor(self.__vtable)
        MyStruct__ctor(self.s)
        self.s.field := self.local
        self.__vtable := ADR(__vtable_Foo_instance)
        ");
}

#[test]
fn struct_with_stateful_pou_member_gets_nested_ctor_call() {
    let src = r#"
        TYPE MyStruct : STRUCT
            fb : FbA := (x := 10);
        END_STRUCT
        END_TYPE

        FUNCTION_BLOCK FbA
        VAR
            x : DINT;
        END_VAR
        END_FUNCTION_BLOCK
        "#;

    let initializer = parse_and_init(src);
    // MyStruct's constructor calls FbA's constructor for its member, then applies the override
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyStruct").unwrap()), @r"
        intern:
        FbA__ctor(self.fb)
        self.fb.x := 10
        ");
    // FbA gets its own constructor with vtable initialization
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("FbA").unwrap()), @r"
        intern:
        __FbA___vtable__ctor(self.__vtable)
        self.__vtable := ADR(__vtable_FbA_instance)
        ");
}

#[test]
fn ref_in_struct_literal_with_parens_uses_ref_assignment() {
    let src = r#"
        VAR_GLOBAL
            g : DINT;
            s : MyStruct := (r := (REF(g)));
        END_VAR

        TYPE MyStruct : STRUCT
            r : REFERENCE TO DINT;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_to_string(&initializer.global_constructor), @r"
        MyStruct__ctor(s)
        s.r REF= g
        ");
}

#[test]
fn fb_with_fb_init_calls_user_defined_constructor() {
    let src = r#"
        FUNCTION_BLOCK MyFb
        VAR
            x : DINT := 10;
        END_VAR
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyFb").unwrap()), @r"
        intern:
        __MyFb___vtable__ctor(self.__vtable)
        self.x := 10
        self.__vtable := ADR(__vtable_MyFb_instance)
        self.FB_INIT()
        ");
}

#[test]
fn fb_without_fb_init_has_no_user_defined_call() {
    let src = r#"
        FUNCTION_BLOCK MyFb
        VAR
            x : DINT := 10;
        END_VAR
        END_FUNCTION_BLOCK
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyFb").unwrap()), @r"
        intern:
        __MyFb___vtable__ctor(self.__vtable)
        self.x := 10
        self.__vtable := ADR(__vtable_MyFb_instance)
        ");
}

#[test]
fn class_with_fb_init_calls_user_defined_constructor() {
    let src = r#"
        CLASS MyClass
        VAR
            x : DINT := 5;
        END_VAR
            METHOD FB_INIT
            END_METHOD
        END_CLASS
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyClass").unwrap()), @r"
        intern:
        __MyClass___vtable__ctor(self.__vtable)
        self.x := 5
        self.__vtable := ADR(__vtable_MyClass_instance)
        self.FB_INIT()
        ");
}

#[test]
fn program_with_fb_init_calls_user_defined_constructor() {
    let src = r#"
        PROGRAM MyProg
        VAR
            x : DINT := 10;
        END_VAR
            METHOD FB_INIT
            END_METHOD
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("MyProg").unwrap()), @r"
        intern:
        self.x := 10
        self.FB_INIT()
        ");
}

#[test]
fn struct_member_with_hardware_address_initialized_in_constructor() {
    let src = r#"
        TYPE NodeB : STRUCT
            c AT %IX1.2.3.4 : BOOL;
        END_STRUCT
        END_TYPE

        TYPE NodeA : STRUCT
            b : NodeB;
        END_STRUCT
        END_TYPE

        VAR_GLOBAL
            myNode : NodeA;
        END_VAR
        "#;

    let initializer = parse_and_init(src);
    // NodeB's constructor should initialize its hardware-mapped field with REF=
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("NodeB").unwrap()), @r"
        intern:
        __NodeB_c__ctor(self.c)
        self.c REF= __PI_1_2_3_4
        ");
    // NodeA's constructor should call NodeB's constructor for its member
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("NodeA").unwrap()), @r"
        intern:
        NodeB__ctor(self.b)
        ");
    // Global constructor should call NodeA's constructor
    insta::assert_snapshot!(print_to_string(&initializer.global_constructor), @"NodeA__ctor(myNode)");
}

#[test]
fn array_of_function_blocks_constructs_every_element() {
    let src = r#"
        FUNCTION_BLOCK MyFb
        VAR
            x : INT := 7;
        END_VAR
            METHOD FB_INIT
            END_METHOD
        END_FUNCTION_BLOCK

        PROGRAM prog
        VAR
            arr : ARRAY[0..15] OF MyFb;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // The array member ctor must construct its elements (vtable, defaults, FB_INIT)
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__prog_arr").unwrap()), @"
        intern:
        alloca __prog_arr__idx0: DINT
        __prog_arr__idx0 := 0
        WHILE TRUE DO
            IF __prog_arr__idx0 > 15 THEN
                EXIT;
            END_IF
            MyFb__ctor(self[__prog_arr__idx0])
            __prog_arr__idx0 := __prog_arr__idx0 + 1
        END_WHILE
        ");
}

#[test]
fn array_of_structs_constructs_every_element() {
    let src = r#"
        TYPE Point : STRUCT
            x : DINT := 11;
            y : DINT := 22;
        END_STRUCT
        END_TYPE

        PROGRAM prog
        VAR
            arr : ARRAY[0..3] OF Point;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // The array member ctor must apply element defaults via the element ctor
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__prog_arr").unwrap()), @"
        intern:
        alloca __prog_arr__idx0: DINT
        __prog_arr__idx0 := 0
        WHILE TRUE DO
            IF __prog_arr__idx0 > 3 THEN
                EXIT;
            END_IF
            Point__ctor(self[__prog_arr__idx0])
            __prog_arr__idx0 := __prog_arr__idx0 + 1
        END_WHILE
        ");
}

#[test]
fn named_array_type_of_function_blocks_constructs_every_element() {
    let src = r#"
        FUNCTION_BLOCK MyFb
        VAR
            x : INT := 7;
        END_VAR
        END_FUNCTION_BLOCK

        TYPE FbArr : ARRAY[0..3] OF MyFb; END_TYPE

        PROGRAM prog
        VAR
            arr : FbArr;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // Named array type ctors must construct their elements
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("FbArr").unwrap()), @"
        intern:
        alloca FbArr__idx0: DINT
        FbArr__idx0 := 0
        WHILE TRUE DO
            IF FbArr__idx0 > 3 THEN
                EXIT;
            END_IF
            MyFb__ctor(self[FbArr__idx0])
            FbArr__idx0 := FbArr__idx0 + 1
        END_WHILE
        ");
}

#[test]
fn nested_array_of_function_blocks_constructs_inner_arrays() {
    let src = r#"
        FUNCTION_BLOCK MyFb
        VAR
            x : INT := 7;
        END_VAR
        END_FUNCTION_BLOCK

        PROGRAM prog
        VAR
            narr : ARRAY[0..1] OF ARRAY[0..2] OF MyFb;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // The outer array ctor must construct each inner array
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__prog_narr").unwrap()), @"
        intern:
        alloca __prog_narr__idx0: DINT
        __prog_narr__idx0 := 0
        WHILE TRUE DO
            IF __prog_narr__idx0 > 1 THEN
                EXIT;
            END_IF
            __prog_narr___ctor(self[__prog_narr__idx0])
            __prog_narr__idx0 := __prog_narr__idx0 + 1
        END_WHILE
        ");
    // The inner array ctor must construct its elements
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__prog_narr_").unwrap()), @"
        intern:
        alloca __prog_narr___idx0: DINT
        __prog_narr___idx0 := 0
        WHILE TRUE DO
            IF __prog_narr___idx0 > 2 THEN
                EXIT;
            END_IF
            MyFb__ctor(self[__prog_narr___idx0])
            __prog_narr___idx0 := __prog_narr___idx0 + 1
        END_WHILE
        ");
}

#[test]
fn multi_dimensional_array_of_structs_constructs_every_element() {
    let src = r#"
        TYPE Point : STRUCT
            x : DINT := 11;
        END_STRUCT
        END_TYPE

        PROGRAM prog
        VAR
            marr : ARRAY[0..1, 0..2] OF Point;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // Multi-dimensional array ctors must construct every element (one loop per dimension)
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__prog_marr").unwrap()), @"
        intern:
        alloca __prog_marr__idx0: DINT
        __prog_marr__idx0 := 0
        WHILE TRUE DO
            IF __prog_marr__idx0 > 1 THEN
                EXIT;
            END_IF
            alloca __prog_marr__idx1: DINT
            __prog_marr__idx1 := 0
            WHILE TRUE DO
                IF __prog_marr__idx1 > 2 THEN
                    EXIT;
                END_IF
                Point__ctor(self[__prog_marr__idx0, __prog_marr__idx1])
                __prog_marr__idx1 := __prog_marr__idx1 + 1
            END_WHILE
            __prog_marr__idx0 := __prog_marr__idx0 + 1
        END_WHILE
        ");
}

#[test]
fn struct_with_array_of_function_blocks_field_constructs_elements() {
    let src = r#"
        FUNCTION_BLOCK MyFb
        VAR
            x : INT := 7;
        END_VAR
        END_FUNCTION_BLOCK

        TYPE Holder : STRUCT
            arr : ARRAY[0..2] OF MyFb;
        END_STRUCT
        END_TYPE
        "#;

    let initializer = parse_and_init(src);
    // Array-typed struct field ctors must construct their elements
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__Holder_arr").unwrap()), @"
        intern:
        alloca __Holder_arr__idx0: DINT
        __Holder_arr__idx0 := 0
        WHILE TRUE DO
            IF __Holder_arr__idx0 > 2 THEN
                EXIT;
            END_IF
            MyFb__ctor(self[__Holder_arr__idx0])
            __Holder_arr__idx0 := __Holder_arr__idx0 + 1
        END_WHILE
        ");
}

#[test]
fn array_of_builtin_elements_needs_no_element_construction() {
    let src = r#"
        PROGRAM prog
        VAR
            arr : ARRAY[0..3] OF DINT;
        END_VAR
        END_PROGRAM
        "#;

    let initializer = parse_and_init(src);
    // Arrays of built-in elements must not emit element ctor calls; the body stays empty
    insta::assert_snapshot!(print_body_to_string(initializer.constructors.get("__prog_arr").unwrap()), @"");
}
