use plc_ast::{
    ast::{AstNode, AstStatement},
    control_statements::AstControlStatement,
    literals::{Array, AstLiteral},
};
use plc_driver::parse_and_annotate;
use plc_source::SourceCode;

/// Helper: parse + annotate (runs the full pipeline including array lowering)
fn lower(src: &str) -> plc_driver::pipelines::AnnotatedProject {
    let src: SourceCode = src.into();
    let (_, project) = parse_and_annotate("test", vec![src]).unwrap();
    project
}

/// Finds an implementation by name in the project's annotated units.
fn find_impl_stmts<'a>(
    project: &'a plc_driver::pipelines::AnnotatedProject,
    name: &str,
) -> &'a [plc_ast::ast::AstNode] {
    for unit in &project.units {
        for imp in &unit.get_unit().implementations {
            if imp.name == name {
                return &imp.statements;
            }
        }
    }
    panic!("Implementation '{name}' not found");
}

/// Prints a statement list, one statement per line.
fn print(stmts: &[AstNode]) -> String {
    stmts.iter().map(AstNode::as_string).collect::<Vec<_>>().join("\n")
}

/// Returns true if the statement assigns an array literal that still has a repeat count.
fn is_multiplied_literal(stmt: &AstNode) -> bool {
    let AstStatement::Assignment(data) = stmt.get_stmt() else { return false };
    let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) = data.right.get_stmt()
    else {
        return false;
    };
    matches!(elements.get_stmt(), AstStatement::MultipliedStatement(..))
}

/// Returns the number of assignments in a statement list.
fn count_assignments(stmts: &[plc_ast::ast::AstNode]) -> usize {
    stmts.iter().filter(|s| matches!(s.get_stmt(), AstStatement::Assignment(..))).count()
}

/// Returns true if any statement is a FOR loop.
fn has_for_loop(stmts: &[plc_ast::ast::AstNode]) -> bool {
    stmts
        .iter()
        .any(|s| matches!(s.get_stmt(), AstStatement::ControlStatement(AstControlStatement::ForLoop(..))))
}

/// Returns true if any statement is a WHILE loop.
fn has_while_loop(stmts: &[plc_ast::ast::AstNode]) -> bool {
    stmts
        .iter()
        .any(|s| matches!(s.get_stmt(), AstStatement::ControlStatement(AstControlStatement::WhileLoop(..))))
}

/// Returns true if any top-level assignment has a `LiteralArray` on the RHS.
fn has_literal_array(stmts: &[plc_ast::ast::AstNode]) -> bool {
    stmts.iter().any(|s| {
        if let AstStatement::Assignment(data) = s.get_stmt() {
            matches!(data.right.get_stmt(), AstStatement::Literal(plc_ast::literals::AstLiteral::Array(..)))
        } else {
            false
        }
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// Guard: constant arrays are NOT lowered (handled at codegen via memcpy)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn constant_int_array_is_not_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR arr : ARRAY[0..4] OF DINT := [5(42)]; END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(has_literal_array(stmts), "Constant array should NOT be lowered");
}

#[test]
fn constant_expression_list_is_not_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR arr : ARRAY[0..2] OF DINT := [10, 20, 30]; END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(has_literal_array(stmts), "Constant expression list array should NOT be lowered");
}

#[test]
fn const_variable_as_multiplier_is_rewritten_and_not_lowered() {
    // `[(NB_BOOL)(0.0033)]` is parsed as a CallStatement but should be rewritten
    // into a MultipliedStatement when NB_BOOL is a constant integer. Since all
    // elements are constant REALs, the result should NOT be lowered further.
    let project = lower(
        "
        VAR_GLOBAL CONSTANT
            NB_BOOL : DINT := 12;
        END_VAR

        FUNCTION main : DINT
        VAR
            MAX_TIME_BOOL : ARRAY [1..NB_BOOL] OF REAL := [(NB_BOOL)(0.0033)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(has_literal_array(stmts), "Constant multiplied array should NOT be lowered");
}

#[test]
fn const_variable_as_multiplier_in_global_is_rewritten() {
    // Same rewrite for global constant arrays with `[(CONST)(value)]` syntax.
    let project = lower(
        "
        VAR_GLOBAL CONSTANT
            NB_BOOL : DINT := 12;
            MAX_TIME_BOOL : ARRAY [1..NB_BOOL] OF REAL := [(NB_BOOL)(0.0033)];
        END_VAR

        FUNCTION main : DINT
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert_eq!(count_assignments(stmts), 1);
}

#[test]
fn const_variable_as_multiplier_with_non_constant_element_is_lowered() {
    // `[(N)(ADR(x))]` — the multiplier is a constant but the element is a runtime
    // value (function call).  The CallStatement should be rewritten to a
    // MultipliedStatement, then lowered into individual assignments.
    let project = lower(
        "
        VAR_GLOBAL CONSTANT
            N : DINT := 3;
        END_VAR

        FUNCTION main : DINT
        VAR
            x : DINT;
            arr : ARRAY[0..2] OF REF_TO DINT := [(N)(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "Non-constant elements should be lowered");
    assert_eq!(count_assignments(stmts), 3 + 1); // 3 element assignments + return assignment
}

#[test]
fn local_const_variable_as_multiplier_is_rewritten_and_not_lowered() {
    // `[(N)(42)]` where N is a POU-local `VAR CONSTANT` should be rewritten
    // into a MultipliedStatement.  Since all elements are constant, the result
    // should NOT be lowered further.
    let project = lower(
        "
        FUNCTION main : DINT
        VAR CONSTANT
            N : DINT := 5;
        END_VAR
        VAR
            arr : ARRAY [0..4] OF DINT := [(N)(42)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(has_literal_array(stmts), "Local constant multiplied array should NOT be lowered");
}

#[test]
fn local_const_variable_as_multiplier_with_non_constant_element_is_lowered() {
    // `[(N)(ADR(x))]` where N is a POU-local `VAR CONSTANT` — the multiplier
    // resolves to a constant but the element is a runtime value, so the array
    // should be lowered into individual assignments.
    let project = lower(
        "
        FUNCTION main : DINT
        VAR CONSTANT
            N : DINT := 3;
        END_VAR
        VAR
            x : DINT;
            arr : ARRAY[0..2] OF REF_TO DINT := [(N)(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "Non-constant elements should be lowered");
    assert_eq!(count_assignments(stmts), 3 + 1); // 3 element assignments + return assignment
}

#[test]
fn local_const_variable_as_multiplier_in_stateful_pou_is_rewritten() {
    // The constructor of a stateful POU resolves `N` as a constant of that POU.
    let project = lower(
        "
        PROGRAM prog
        VAR CONSTANT
            N : DINT := 3;
        END_VAR
        VAR
            x : DINT;
            constant_elements : ARRAY[0..2] OF DINT := [(N)(42)];
            variable_elements : ARRAY[0..2] OF DINT := [(N)(x)];
        END_VAR
        END_PROGRAM
        ",
    );
    let stmts = find_impl_stmts(&project, "prog__ctor");

    // The constant elements stay one literal, the variable elements become 3 assignments
    assert_eq!(stmts.iter().filter(|stmt| is_multiplied_literal(stmt)).count(), 1);
    assert_eq!(count_assignments(stmts), 1 + 3);
}

#[test]
fn local_const_variable_as_multiplier_is_rewritten_next_to_a_variable_named_self() {
    // Only a constructor has a `self` that names the type to resolve `N` in.
    let project = lower(
        "
        FUNCTION main : DINT
        VAR CONSTANT
            N : DINT := 3;
        END_VAR
        VAR
            self : DINT;
            arr : ARRAY[0..2] OF DINT := [(N)(42)];
        END_VAR
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");

    assert_eq!(stmts.iter().filter(|stmt| is_multiplied_literal(stmt)).count(), 1);
}

// ═══════════════════════════════════════════════════════════════════════════
// Function calls (ADR, etc.) — runtime values, must be lowered
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn small_adr_array_is_unrolled() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            arr : ARRAY[0..2] OF REF_TO DINT := [3(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "ADR() array should be lowered");
    // 3 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 4);
    assert!(!has_for_loop(stmts), "Small arrays should be unrolled");
}

#[test]
fn large_adr_array_uses_while_loop() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            arr : ARRAY[0..99] OF REF_TO DINT := [100(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "ADR() array should be lowered");
    assert!(!has_for_loop(stmts), "Array lowering must not synthesize FOR loops");
    assert!(has_while_loop(stmts), "Large ADR arrays should use a counted WHILE loop");
    // Counter initialization + `main := 0` as direct assignments.
    assert_eq!(count_assignments(stmts), 2);
}

#[test]
fn adr_expression_list_is_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            a : DINT;
            b : DINT;
            c : DINT;
            arr : ARRAY[0..2] OF REF_TO DINT := [ADR(a), ADR(b), ADR(c)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "ADR expression list should be lowered");
    // 3 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 4);
}

/// Verify that FB member array non-constant initializers are lowered into
/// indexed assignments in the constructor body.
#[test]
fn fb_member_array_non_const_initializer_is_lowered() {
    let project = lower(
        "
        FUNCTION_BLOCK Foo
        VAR
            x : DINT;
            arr : ARRAY[0..2] OF REF_TO DINT := [3(ADR(x))];
        END_VAR
        END_FUNCTION_BLOCK
        ",
    );
    let stmts = find_impl_stmts(&project, "Foo__ctor");
    assert!(!has_literal_array(stmts), "FB member non-const array should be lowered");
    // 3 indexed assignments for arr + 1 init for x
    assert_eq!(count_assignments(stmts), 4);
}

/// Verify that a global array with variable elements is lowered in the
/// constructor of its unit.
#[test]
fn global_array_variable_elements_are_lowered() {
    let project = lower(
        "
        VAR_GLOBAL
            g : DINT;
            garr : ARRAY[0..1] OF DINT := [2(g)];
        END_VAR
        ",
    );
    let unit_ctor = project
        .units
        .iter()
        .flat_map(|unit| unit.get_unit().implementations.iter())
        .find(|implementation| implementation.name.starts_with("__unit_"))
        .expect("the unit has a constructor");

    insta::assert_snapshot!(print(&unit_ctor.statements), @r"
    __global_garr__ctor(garr)
    garr[0] := g
    garr[1] := g
    ");
}

/// Verify that the variables of a stateful POU are qualified with `self` in
/// the element assignments of its constructor.
#[test]
fn stateful_pou_array_variable_elements_are_qualified() {
    let project = lower(
        "
        TYPE MyStruct : STRUCT
            field : DINT;
            values : ARRAY[0..1] OF DINT;
        END_STRUCT
        END_TYPE

        VAR_GLOBAL
            global : DINT;
        END_VAR

        FUNCTION_BLOCK Foo
        VAR_INPUT
            input : DINT;
        END_VAR
        VAR CONSTANT
            fixed : DINT := 1;
        END_VAR
        VAR
            local : DINT;
            multiplied : ARRAY[0..1] OF DINT := [2(local)];
            list : ARRAY[0..3] OF DINT := [local, input, fixed, global];
            expression : ARRAY[0..1] OF DINT := [local + input, -local];
            nested_access : ARRAY[0..1] OF DINT := [list[local], s.field];
            structs : ARRAY[0..0] OF MyStruct := [(field := local)];
            s : MyStruct := (values := [2(local)]);
        END_VAR
        VAR_TEMP
            temp : ARRAY[0..1] OF DINT := [2(local)];
        END_VAR
        END_FUNCTION_BLOCK
        ",
    );

    insta::assert_snapshot!(print(find_impl_stmts(&project, "Foo__ctor")), @r"
    __Foo___vtable__ctor(self.__vtable)
    __Foo_multiplied__ctor(self.multiplied)
    self.multiplied[0] := self.local
    self.multiplied[1] := self.local
    __Foo_list__ctor(self.list)
    self.list[0] := self.local
    self.list[1] := self.input
    self.list[2] := self.fixed
    self.list[3] := global
    __Foo_expression__ctor(self.expression)
    self.expression[0] := self.local + self.input
    self.expression[1] := -self.local
    __Foo_nested_access__ctor(self.nested_access)
    self.nested_access[0] := self.list[self.local]
    self.nested_access[1] := self.s.field
    __Foo_structs__ctor(self.structs)
    self.structs[0] := (field := self.local)
    MyStruct__ctor(self.s)
    self.s.values[0] := self.local
    self.s.values[1] := self.local
    self.__vtable := ADR(__vtable_Foo_instance)
    ");
    // A temporary array is initialized in the body, where the names resolve without a qualifier
    insta::assert_snapshot!(print(find_impl_stmts(&project, "Foo")), @r"
    __Foo_temp__ctor(temp)
    temp[0] := local
    temp[1] := local
    ");
}

/// Verify that calls, `THIS`, `SUPER`, output arguments and bit accesses in the elements of a
/// stateful POU reach the instance through `self`.
#[test]
fn stateful_pou_array_elements_reach_the_instance() {
    let project = lower(
        "
        FUNCTION_BLOCK Base
        VAR
            inherited : DINT;
        END_VAR
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Inner
        METHOD get : DINT
        END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Foo EXTENDS Base
        VAR
            local : DINT;
            flags : DWORD;
            inner : Inner;
            methods : ARRAY[0..1] OF DINT := [own(local), inner.get()];
            keywords : ARRAY[0..1] OF DINT := [THIS^.local, SUPER^.inherited];
            outputs : ARRAY[0..0] OF DINT := [own(a := 1, o => local)];
            bits : ARRAY[0..0] OF BOOL := [flags.%Xlocal];
        END_VAR
        METHOD own : DINT
        VAR_INPUT
            a : DINT;
        END_VAR
        VAR_OUTPUT
            o : DINT;
        END_VAR
        END_METHOD
        END_FUNCTION_BLOCK
        ",
    );

    insta::assert_snapshot!(print(find_impl_stmts(&project, "Foo__ctor")), @r"
    Base__ctor(self.__Base)
    Inner__ctor(self.inner)
    __Foo_methods__ctor(self.methods)
    self.methods[0] := self.own(self.local)
    self.methods[1] := self.inner.get()
    __Foo_keywords__ctor(self.keywords)
    self.keywords[0] := self.local
    self.keywords[1] := self.__Base.inherited
    __Foo_outputs__ctor(self.outputs)
    self.outputs[0] := self.own(a := 1, o => self.local)
    __Foo_bits__ctor(self.bits)
    self.bits[0] := self.flags.self.local
    self.__Base.__vtable := ADR(__vtable_Foo_instance)
    ");
}

/// Verify that the literal of an array of arrays is lowered level by level, and that the
/// generated loop of each level has its own counter.
#[test]
fn nested_array_literal_is_lowered_at_every_level() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            rows : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[x, 1], [3, x]];
            filled : ARRAY[0..39] OF ARRAY[1..40] OF DINT := [40([40(x)])];
        END_VAR
        END_FUNCTION
        ",
    );

    insta::assert_snapshot!(print(find_impl_stmts(&project, "main")), @r"
    __main_rows__ctor(rows)
    rows[0][0] := x
    rows[0][1] := 1
    rows[1][0] := 3
    rows[1][1] := x
    __main_filled__ctor(filled)
    __literal_idx := 0
    WHILE TRUE DO
        IF __literal_idx > 39 THEN
            EXIT;
        END_IF
        __literal_idx_level1 := 1
        WHILE TRUE DO
            IF __literal_idx_level1 > 40 THEN
                EXIT;
            END_IF
            filled[__literal_idx][__literal_idx_level1] := x
            __literal_idx_level1 := __literal_idx_level1 + 1
        END_WHILE
        __literal_idx := __literal_idx + 1
    END_WHILE
    ");
}

/// Verify that a struct literal member with a runtime array literal is assigned on its own, and
/// that the other members stay in the struct literal.
#[test]
fn struct_literal_member_with_runtime_array_literal_is_split() {
    let project = lower(
        "
        TYPE Holder : STRUCT
            count : DINT;
            values : ARRAY[0..1] OF DINT;
        END_STRUCT END_TYPE

        TYPE Outer : STRUCT
            id : DINT;
            inner : Holder;
        END_STRUCT END_TYPE

        FUNCTION main : DINT
        VAR
            x : DINT;
            holder : Holder;
            holders : ARRAY[0..1] OF Holder;
            outer : Outer;
        END_VAR
            holder := (count := 1, values := [x, 2]);
            holder := (values := [3, 4]);
            holders := [(count := x, values := [x, 2]), (count := 1)];
            outer := (id := 1, inner := (count := 2, values := [x, x]));
        END_FUNCTION
        ",
    );

    insta::assert_snapshot!(print(find_impl_stmts(&project, "main")), @r"
    Holder__ctor(holder)
    __main_holders__ctor(holders)
    Outer__ctor(outer)
    holder := (count := 1)
    holder.values[0] := x
    holder.values[1] := 2
    holder := (values := )
    holders[0] := (count := x)
    holders[0].values[0] := x
    holders[0].values[1] := 2
    holders[1] := (count := 1)
    outer := (id := 1)
    outer.inner := (count := 2)
    outer.inner.values[0] := x
    outer.inner.values[1] := x
    ");
}

/// Verify that an array literal assignment inside the body of a control statement is lowered.
#[test]
fn array_literal_in_control_statement_body_is_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            arr : ARRAY[0..1] OF DINT;
        END_VAR
            IF x > 0 THEN
                arr := [x, 1];
            ELSE
                arr := [2(x)];
            END_IF
            CASE x OF
                1: arr := [x, 2];
            END_CASE
            WHILE x < 2 DO
                arr := [x, 3];
            END_WHILE
        END_FUNCTION
        ",
    );

    insta::assert_snapshot!(print(find_impl_stmts(&project, "main")), @r"
    __main_arr__ctor(arr)
    IF x > 0 THEN
        arr[0] := x
        arr[1] := 1
    ELSE
        arr[0] := x
        arr[1] := x
    END_IF
    CASE x OF
        1:
            arr[0] := x
            arr[1] := 2
    END_CASE
    WHILE TRUE DO
        IF NOT x < 2 THEN
            EXIT;
        END_IF
        arr[0] := x
        arr[1] := 3
    END_WHILE
    ");
}

// ═══════════════════════════════════════════════════════════════════════════
// Struct literals — constant data but codegen can't handle them in arrays yet
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn small_struct_array_is_unrolled() {
    let project = lower(
        "
        TYPE MyStruct : STRUCT a : DINT; b : DINT; END_STRUCT END_TYPE

        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..2] OF MyStruct := [3((a := 5, b := 10))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "Struct literal array should be lowered");
    // 3 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 4);
    assert!(!has_for_loop(stmts));
}

#[test]
fn large_struct_array_uses_while_loop() {
    let project = lower(
        "
        TYPE MyStruct : STRUCT a : DINT; END_STRUCT END_TYPE

        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..99] OF MyStruct := [100((a := 7))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "Struct literal array should be lowered");
    assert!(!has_for_loop(stmts), "Array lowering must not synthesize FOR loops");
    assert!(has_while_loop(stmts), "Large struct arrays should use a counted WHILE loop");
    assert_eq!(count_assignments(stmts), 2); // counter initialization + `main := 0`
}

#[test]
fn struct_expression_list_is_lowered() {
    let project = lower(
        "
        TYPE MyStruct : STRUCT a : DINT; b : DINT; END_STRUCT END_TYPE

        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..1] OF MyStruct := [(a := 1, b := 2), (a := 3, b := 4)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts));
    // 2 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 3);
}

// ═══════════════════════════════════════════════════════════════════════════
// Variable references — runtime values, must be lowered
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn variable_as_element_value_is_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            a : DINT := 42;
            arr : ARRAY[0..2] OF DINT := [3(a)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "Variable-element array should be lowered");
    // 3 indexed assignments + `a := 42` + `main := 0`
    assert_eq!(count_assignments(stmts), 5);
}

#[test]
fn variable_elements_in_expression_list_are_lowered() {
    // The array uses an expression list where each element is a variable
    // reference (`[a, a, a]`), so the initializer is non-constant and must
    // be lowered into indexed runtime assignments.
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            a : DINT := 42;
            arr : ARRAY[0..2] OF DINT := [a, a, a];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts), "Variable-element expression list should be lowered");
    // 3 indexed assignments + `a := 42` + `main := 0`
    assert_eq!(count_assignments(stmts), 5);
}

/// Verify that only the non-constant array is lowered while the constant one is left as-is.
#[test]
fn shared_type_non_const_is_lowered_const_is_not() {
    let project = lower(
        "
        TYPE tarr : ARRAY[0..2] OF DINT; END_TYPE

        FUNCTION main : DINT
        VAR
            seed : DINT := 42;
            lowered_arr : tarr := [3(seed)];
            const_arr : tarr := [3(7)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );

    let stmts = find_impl_stmts(&project, "main");
    // 3 indexed assignments for lowered_arr + `seed := 42` + const_arr literal assignment + `main := 0`
    assert_eq!(count_assignments(stmts), 6);
    // const_arr's literal array assignment is still present
    assert!(has_literal_array(stmts), "Constant array should remain as literal");
}

// ═══════════════════════════════════════════════════════════════════════════
// Mixed segments
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn mixed_adr_segments_are_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            y : DINT;
            arr : ARRAY[0..4] OF REF_TO DINT := [2(ADR(x)), ADR(y), 2(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts));
    // 2 + 1 + 2 = 5 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 6);
}

// ═══════════════════════════════════════════════════════════════════════════
// Non-zero offset
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn nonzero_offset_adr_array_is_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            arr : ARRAY[5..7] OF REF_TO DINT := [3(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts));
    // 3 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 4);
}

// ═══════════════════════════════════════════════════════════════════════════
// Multi-dimensional with non-constant expressions
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn multi_dim_adr_array_is_lowered() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            arr : ARRAY[0..1, 0..2] OF REF_TO DINT := [6(ADR(x))];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts));
    // 6 indexed assignments + `main := 0`
    assert_eq!(count_assignments(stmts), 7);
}

// ═══════════════════════════════════════════════════════════════════════════
// Type-level with non-constant expressions
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn type_level_struct_array_ctor_is_lowered() {
    let project = lower(
        "
        TYPE MyStruct : STRUCT a : DINT; END_STRUCT END_TYPE
        TYPE tarr : ARRAY[0..2] OF MyStruct := [3((a := 42))]; END_TYPE

        FUNCTION main : DINT
        VAR arr : tarr; END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "tarr__ctor");
    assert!(!has_literal_array(stmts));
    // 3 indexed assignments + the element construction loop's counter initialization
    assert_eq!(count_assignments(stmts), 4);
}

/// Verify that type-level struct array initializers are lowered in the constructor body.
#[test]
fn type_level_struct_array_is_lowered_in_ctor() {
    let project = lower(
        "
        TYPE MyStruct : STRUCT a : DINT; END_STRUCT END_TYPE
        TYPE tarr : ARRAY[0..2] OF MyStruct := [3((a := 42))]; END_TYPE

        FUNCTION main : DINT
        VAR arr : tarr; END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "tarr__ctor");
    assert!(!has_literal_array(stmts), "Type-level struct array should be lowered");
    // 3 indexed assignments + the element construction loop's counter initialization
    assert_eq!(count_assignments(stmts), 4);
}

// ═══════════════════════════════════════════════════════════════════════════
// flat_to_indices unit tests
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn flat_to_indices_2d_zero_based() {
    use crate::array_lowering::{ArrayInfo, DimInfo};
    let info = ArrayInfo { dims: vec![DimInfo { start: 0, size: 3 }, DimInfo { start: 0, size: 3 }] };
    assert_eq!(info.flat_to_indices(0), vec![0, 0]);
    assert_eq!(info.flat_to_indices(1), vec![0, 1]);
    assert_eq!(info.flat_to_indices(2), vec![0, 2]);
    assert_eq!(info.flat_to_indices(3), vec![1, 0]);
    assert_eq!(info.flat_to_indices(5), vec![1, 2]);
    assert_eq!(info.flat_to_indices(8), vec![2, 2]);
}

#[test]
fn flat_to_indices_2d_nonzero_start() {
    use crate::array_lowering::{ArrayInfo, DimInfo};
    let info = ArrayInfo { dims: vec![DimInfo { start: 1, size: 3 }, DimInfo { start: 5, size: 3 }] };
    assert_eq!(info.flat_to_indices(0), vec![1, 5]);
    assert_eq!(info.flat_to_indices(1), vec![1, 6]);
    assert_eq!(info.flat_to_indices(3), vec![2, 5]);
    assert_eq!(info.flat_to_indices(8), vec![3, 7]);
}

#[test]
fn flat_to_indices_3d() {
    use crate::array_lowering::{ArrayInfo, DimInfo};
    let info = ArrayInfo {
        dims: vec![
            DimInfo { start: 0, size: 3 },
            DimInfo { start: 0, size: 3 },
            DimInfo { start: 0, size: 3 },
        ],
    };
    assert_eq!(info.flat_to_indices(0), vec![0, 0, 0]);
    assert_eq!(info.flat_to_indices(1), vec![0, 0, 1]);
    assert_eq!(info.flat_to_indices(2), vec![0, 0, 2]);
    assert_eq!(info.flat_to_indices(3), vec![0, 1, 0]);
    assert_eq!(info.flat_to_indices(9), vec![1, 0, 0]);
    assert_eq!(info.flat_to_indices(26), vec![2, 2, 2]);
}

/// `LOOP_THRESHOLD` (32) is checked per `MultipliedStatement` segment, not
/// against the total element count. An initializer split into multiple
/// sub-threshold segments - e.g. `[10(v), 10(v), 10(v), 10(v)]` totalling 40
/// elements - is fully unrolled into 40 individual assignments instead of
/// emitting a generated loop, because each segment's count (10) is below the
/// threshold. This documents the current behaviour so that any future fix is
/// intentional.
#[test]
fn multi_segment_above_threshold_is_unrolled_per_segment() {
    let project = lower(
        "
        FUNCTION main : DINT
        VAR
            v : DINT := 1;
            arr : ARRAY[0..39] OF DINT := [10(v), 10(v), 10(v), 10(v)];
        END_VAR
            main := 0;
        END_FUNCTION
        ",
    );
    let stmts = find_impl_stmts(&project, "main");
    assert!(!has_literal_array(stmts));
    // Each of the 4 segments (count=10, below threshold=32) is unrolled
    // individually, producing 40 assignments rather than a generated loop.
    // A fix would need to apply the threshold to the *total* element count.
    assert!(!has_while_loop(stmts), "Each segment is below threshold so no loop is emitted");
    assert!(!has_for_loop(stmts), "Array lowering must not synthesize FOR loops");
    // 40 indexed assignments + `v := 1` + `main := 0`
    assert_eq!(count_assignments(stmts), 42);
}

// ═══════════════════════════════════════════════════════════════════════════
// Element construction loop bounds (PRG-4730)
// ═══════════════════════════════════════════════════════════════════════════

/// The bounds the generated element construction loop was built with, read back out of the
/// constructor body. The body has the shape
///
/// ```st
/// __idx0 := <lo>;
/// WHILE TRUE DO
///     IF __idx0 > <hi> THEN EXIT; END_IF
///     ...
/// END_WHILE
/// ```
///
/// so the lower bound is the counter initialization and the upper bound is the right hand
/// side of the exit guard. Both must be literals: the constructor is a POU of its own, and a
/// bound that still named a constant of the declaring POU would not resolve inside it.
fn element_ctor_loop_bounds(stmts: &[plc_ast::ast::AstNode]) -> (i128, i128) {
    use plc_ast::ast::AstStatement;
    use plc_ast::control_statements::AstControlStatement;
    use plc_ast::literals::AstLiteral;

    let literal_int = |node: &plc_ast::ast::AstNode| match node.get_stmt() {
        AstStatement::Literal(AstLiteral::Integer(value)) => Some(*value),
        _ => None,
    };

    let start = stmts
        .iter()
        .find_map(|statement| match statement.get_stmt() {
            AstStatement::Assignment(data) => literal_int(&data.right),
            _ => None,
        })
        .expect("the counter is initialized with a literal lower bound");

    let while_loop = stmts
        .iter()
        .find_map(|statement| match statement.get_stmt() {
            AstStatement::ControlStatement(AstControlStatement::WhileLoop(data)) => Some(data),
            _ => None,
        })
        .expect("the element construction loop is a WHILE loop");

    let end = while_loop
        .body
        .iter()
        .find_map(|statement| match statement.get_stmt() {
            AstStatement::ControlStatement(AstControlStatement::If(data)) => {
                let condition = data.blocks.first()?.condition.as_ref();
                match condition.get_stmt() {
                    AstStatement::BinaryExpression(binary) => literal_int(&binary.right),
                    _ => None,
                }
            }
            _ => None,
        })
        .expect("the exit guard compares the counter against a literal upper bound");

    (start, end)
}

/// A bound naming a POU-local `VAR CONSTANT` has to reach the generated constructor as a
/// literal. It used to be copied over as the identifier, which does not resolve there, and
/// the resulting comparison was annotated as a call to a non-existent `DINT_GREATER`.
#[test]
fn element_ctor_loop_resolves_a_pou_local_constant_bound() {
    let project = lower(
        "
        PROGRAM prog
        VAR CONSTANT five : DINT := 5; END_VAR
        VAR arr : ARRAY[1..five] OF STRING[63]; END_VAR
        END_PROGRAM
        ",
    );

    let stmts = find_impl_stmts(&project, "__prog_arr__ctor");
    assert_eq!(element_ctor_loop_bounds(stmts), (1, 5));
}

/// The same for a global constant, which resolved before this fix as well. Kept so that a
/// change to the bound resolution shows up for both kinds of constant.
#[test]
fn element_ctor_loop_resolves_a_global_constant_bound() {
    let project = lower(
        "
        VAR_GLOBAL CONSTANT five : DINT := 5; END_VAR

        PROGRAM prog
        VAR arr : ARRAY[1..five] OF STRING[63]; END_VAR
        END_PROGRAM
        ",
    );

    let stmts = find_impl_stmts(&project, "__prog_arr__ctor");
    assert_eq!(element_ctor_loop_bounds(stmts), (1, 5));
}

/// A bound given as an expression over a POU-local constant is const-evaluated by the index,
/// so the constructor sees the computed value.
#[test]
fn element_ctor_loop_resolves_an_expression_over_a_local_constant() {
    let project = lower(
        "
        PROGRAM prog
        VAR CONSTANT two : DINT := 2; END_VAR
        VAR arr : ARRAY[two..two * 3] OF STRING[63]; END_VAR
        END_PROGRAM
        ",
    );

    let stmts = find_impl_stmts(&project, "__prog_arr__ctor");
    assert_eq!(element_ctor_loop_bounds(stmts), (2, 6));
}

/// One loop per dimension, each with its own resolved bounds. The outer loop is the one that
/// appears at the top level of the constructor body; the inner one sits in its body.
#[test]
fn element_ctor_loops_resolve_every_dimension() {
    use plc_ast::ast::AstStatement;
    use plc_ast::control_statements::AstControlStatement;

    let project = lower(
        "
        PROGRAM prog
        VAR CONSTANT two : DINT := 2; five : DINT := 5; END_VAR
        VAR arr : ARRAY[1..two, 2..five] OF STRING[63]; END_VAR
        END_PROGRAM
        ",
    );

    let stmts = find_impl_stmts(&project, "__prog_arr__ctor");
    assert_eq!(element_ctor_loop_bounds(stmts), (1, 2), "outer dimension");

    let outer = stmts
        .iter()
        .find_map(|statement| match statement.get_stmt() {
            AstStatement::ControlStatement(AstControlStatement::WhileLoop(data)) => Some(data),
            _ => None,
        })
        .expect("the outer dimension is a WHILE loop");
    assert_eq!(element_ctor_loop_bounds(&outer.body), (2, 5), "inner dimension");
}

/// An array of a type that needs no construction still gets a constructor, but its body
/// carries no element construction loop, so a local constant bound has nowhere to leak to.
#[test]
fn an_array_of_a_type_without_a_constructor_gets_no_element_ctor_loop() {
    let project = lower(
        "
        PROGRAM prog
        VAR CONSTANT five : DINT := 5; END_VAR
        VAR arr : ARRAY[1..five] OF DINT; END_VAR
        END_PROGRAM
        ",
    );

    let stmts = find_impl_stmts(&project, "__prog_arr__ctor");
    assert!(!has_while_loop(stmts), "an array of DINT needs no per-element construction");
}
