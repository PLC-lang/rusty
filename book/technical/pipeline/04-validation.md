# Validation

After resolution, the index describes declarations and the annotation map describes expressions. Validation uses both to check language rules. In

```iecst
PROGRAM main
    VAR
        sintVar: SINT;
        dintVar: DINT;
    END_VAR

    sintVar := dintVar;
    sintVar := unknown;
END_PROGRAM
```

the first assignment narrows a `DINT` to a `SINT`, which can lose data. The second uses an undeclared name. Validation reports a warning for the downcast and an error for the unknown reference.

```mermaid
flowchart LR
    parse[Parse] --> index[Index] --> annotate[Annotate] --> validate[Validate] --> codegen[Codegen] --> link[Link]
    style validate fill:#bfdbfe,stroke:#000,stroke-width:1px,stroke-dasharray:4 3,color:#0f172a
```

The stage receives the annotated project: the units after all lowering, the global index, and the annotation map. It produces no new data. Its only output is the list of diagnostics, which it hands to the diagnostician as it goes. If any diagnostic reached error severity, the run stops after the walk with "Compilation aborted due to critical errors"; otherwise the project goes on to codegen unchanged. `plc --check` runs the pipeline up to here and exits.


## Two sources of facts

The index describes declarations, such as parameter lists, constant variables, and base types. The annotation map identifies expressions and their types. Some checks need both. A private-member check uses the annotation to identify the member and the index to determine whether the current POU may access it.

The validator carries both, with the name of the POU or type it is in, in a small context that travels down the walk:

```rust,noplayground
pub struct ValidationContext<'s, T: AnnotationMap> {
    /// What every expression is and what it should become
    annotations: &'s T,

    /// What every name declares
    index: &'s Index,

    /// The POU or type whose declarations or body are being validated
    qualifier: Option<&'s str>,

    // ... other omitted fields
}
```

Every failed check produces a diagnostic. The content of a `Diagnostic` is a message, an error code, and where in the source it applies:

```rust,noplayground
pub struct DiagnosticsInner {
    /// The description of the problem, as shown to the user
    pub message: String,

    /// Where the problem is
    pub primary_location: SourceLocation,

    /// Other places that take part in it, such as the second declaration of a duplicate name
    pub secondary_locations: Option<Vec<SourceLocation>>,

    /// The code that identifies the rule, such as E037
    pub error_code: &'static str,

    // ... other omitted fields
}
```

The validator only collects these. What a code means for the build is decided later (see Severity and reporting below).


## Global validation

Some rules concern the project as a whole and cannot be checked file by file. For

```iecst
(* a.st *)
FUNCTION scale: DINT
END_FUNCTION

(* b.st *)
FUNCTION scale: DINT
END_FUNCTION
```

neither file is wrong on its own; the conflict only exists in the merged index. Global validation therefore runs once, before any unit is walked, and reads only the index. It checks that:

- **Names are unique** within their group: callables, types, and global variables. Every declaration of a duplicate is reported, with the others as secondary locations. Only generic functions can share a name, as overloads; a cluster is reported when it holds a non-generic declaration. Built-in names such as `ADD` count too. A built-in declaration has no source to show, so such a collision is reported only at the user's declaration, as the name of a built-in function.
- **Data structures are finite.** A struct that contains itself by value, an alias chain that loops, a subrange that is its own base type, or interfaces that extend each other are reported.
- **Template variables** (`AT %I*`) are configured exactly once in a `VAR_CONFIG` block.
- **Overflowing constants**, such as `TOO_BIG: SINT := 300`, are reported as a warning, with the reason the index stored.


## Per-unit validation

Everything else is checked unit by unit, in the order in which the units were parsed. Inside a unit the walk follows the shape of the compilation unit: the POU declarations first, then the user types, the `VAR_CONFIG` blocks, the global variable blocks, the implementations, and last the interfaces. Declarations and bodies are validated separately, as they are stored.

POU checks depend on the kind. A program cannot return a value, and a class cannot have input or output parameters. Inheritance checks require existing base types and interfaces, matching method signatures, and implementations for abstract methods. A method named `FB_EXIT` that declares the parameter `bInCopyCode` is checked for its signature: the parameter must be the single input, of type `BOOL`, and the method must return `BOOL`. Each other form with this parameter gets a warning (E166) at the parameter. A signature without `bInCopyCode` is not checked.

Variable checks cover declared types, initializer compatibility, constant array bounds, and names that shadow base members. They also check restrictions on constant function block instances. The statement visitor checks initializers because they are expressions.

An implementation is walked statement by statement. The visitor is recursive and mirrors the tree: it visits the children of a node first, then applies the checks for the node itself. A reference is checked for resolution, visibility, and pointer access. An assignment compares the type of the value with the hint the resolver attached to it. A call is matched against the parameters of the callee from the index: argument count, direction of `:=` and `=>`, by-reference arguments, and required `VAR_IN_OUT` arguments. A call by a plain name that the resolver bound to a global function or program is compared with the POU of the call: when that POU has a method, an action, or a function block instance of the same name, own or inherited, the call warns with E167. The secondary locations are the member and the declaration of the function or program; a built-in function has no declaration to show. The message names both and the qualified spelling that calls the member, `THIS^.name` in a function block and `Program.name` in a program; a variable of a function or of a method has none. A binary expression with a date or time operand is checked against the table of combinations the standard defines: an undefined one is E156, a defined one whose standard library function is not declared is E073, and a duration combined with a bare integer warns with E157; the builtins `ADD`, `SUB`, `MUL`, and `DIV` apply the same check to their arguments, folded from the left, and report E156 as well for an argument that is neither a number nor a date or time value.

Where the type of a value differs from its hint, the value is converted, and a conversion that can change the value warns: a change of sign (E160), an integer that the float cannot hold exactly (E162), a float that loses its fraction (E163), a time or date mixed with another type (E164), and a number used as a `BOOL` (E165). The check runs at every assignment, argument and initializer, next to the size check of E067, and at both operands of a binary expression, where a sign change is E161. An operand that is reported keeps the result of its expression from being reported again. An untyped integer literal and a constant with a literal value are judged by their value instead of their type. A value assigned to a `BOOL` is folded first: an expression of untyped integer literals with the integer operators, or one typed literal, enum value, or integer constant that the resolver bound. A result other than 0 or 1 is an invalid assignment (E037) that names the value, and no conversion warning follows. An operation keeps its value only when the signed type that the resolver gave it holds the value of each operand and the result. The generated code converts the operands to that type before it computes, so the folded value is the value that the code computes. An enum value keeps only the low bits of the type in which the generated code creates its literal, then those of the base type of the enum, because the generated code stores only those bits. An enum value that refers to a value of another enum, such as `copied := Small#wrapped`, gets a copy of the literal of that value with the same node ID, so the two literals share their annotations. The resolver gives the literal of each enum value the base type of its enum as type hint, so the literal keeps the base type of the enum that is declared last. A constant, also one of an enum type, whose type does not hold its value is not folded, because the generated code keeps only the low bits of the value in that type. A constant that refers to another constant gets a copy of the resolved literal of that constant from the evaluator. The copy shares the type hint of that literal. The generated code creates the literal in that hint, or in the type of the literal when the hint is of another type class. Validation and codegen take this type from the same rule of the annotation map. So a constant is also not folded when that type does not hold the value, such as a wider constant that refers to an enum value out of the range of the base type. An initializer that the evaluator reports as an overflow (E039) has no value and is not folded. Arithmetic on a typed or named operand, a member access with a base, a `BOOL`, time, date, or pointer operand, a call, an overflow, and an output binding (`=>`) in a call are not folded, so they keep the checks above. An argument passed by reference is not converted. A builtin that the resolver replaces with an operation, such as `ADD(a, b)` with `a + b`, is checked through that operation, so it warns like the operator.

That match takes the parameter at the place of the argument in the call. The [resolver](03-resolver.md#calls) and codegen take the first parameter that no name claims, which is a different parameter as soon as a call mixes named and positional arguments. The by-reference checks therefore read a mixed call of a POU with a by-reference parameter against the wrong parameter: they report an argument that the resolver binds to an input, and they pass a value that the resolver binds to a `VAR_IN_OUT`. Control statements check their conditions and walk their bodies. For

```iecst
FUNCTION_BLOCK Buffer
    VAR_INPUT
        limit: INT;
    END_VAR
    VAR_IN_OUT
        target: DINT;
    END_VAR
    VAR
        count: DINT;
    END_VAR
END_FUNCTION_BLOCK

ACTIONS Buffer
    ACTION reset
        count := 0;
    END_ACTION
END_ACTIONS

PROGRAM main
    VAR CONSTANT
        MAX: DINT := 10;
    END_VAR
    VAR
        bufferInstance: Buffer;
        i: DINT;
        text: STRING;
    END_VAR

    MAX := 11;
    text := i;
    bufferInstance(limit := 5);
    bufferInstance.count := 3;
    bufferInstance.reset;
END_PROGRAM
```

the body of `main` produces one diagnostic per statement, each from a different combination of the two sources:

```
    MAX := 11;
    ^^^                           E036  annotation: main.MAX is a constant variable
    text := i;
    ^^^^^^^^^                     E037  annotation: i is DINT, its hint is STRING; the index says the types are not compatible
    bufferInstance(limit := 5);
    ^^^^^^^^^^^^^^                E030  index: Buffer has the VAR_IN_OUT target, and no argument was matched to it
    bufferInstance.count := 3;
                   ^^^^^          E049  annotation: Buffer.count is a local variable; index: main is neither Buffer nor a child of it
    bufferInstance.reset;
                   ^^^^^          E095  annotation: the reference resolves to the action Buffer.reset, but the statement is not a call
```

Declarations with external or include linkage belong to another compilation and are skipped. Generated nodes with internal locations are trusted. Built-ins use placeholder parameter types, so general argument checks do not always apply. Built-ins such as `ADR`, `REF`, and `SEL` provide their own validation rules. These rules run for a call that the resolver bound to the built-in, not for each call with its name, so a method or action named `add` is checked against its own parameters. `MOD`, `AND`, `OR`, `XOR`, and `NOT` check the natures of their arguments themselves: an argument that is neither a number nor a duration for `MOD`, or neither a bit value nor an integer for the other four, is E062. `MOD` reports E156 as well for a duration paired with a number or with a duration of the other type.


## Severity and reporting

Every diagnostic carries an error code, and the code decides how serious it is. A registry maps each code to a default severity: `E048` (unresolved reference) is an error, `E067` (implicit downcast) is a warning, `E060` (a hint to use direct access) is informational, and a few codes are ignored by default. `plc explain E067` prints the description behind a code. The defaults can be overridden per project with a JSON file passed as `--error-config`:

```json
{ "error": ["E067"], "ignore": ["E048"] }
```

With this file the downcast in the introduction aborts the compilation and the unknown name is not reported.

The validator reports diagnostics after global validation and after each unit. The diagnostician assigns severity, resolves source locations, and renders messages in the selected `--error-format`. The stage keeps the highest severity across batches and stops after the last unit if it is an error.


## Validation in participants

Not every rule can wait for this stage. Some checks must run before lowering removes the original construct. Properties become methods, interface variables become pointer structs, and generic calls become concrete calls. The final validator cannot recover all original rules from those forms.

Those rules are checked by the participant itself, before it rewrites the tree. The participant keeps its diagnostics until the last `post_annotate` hook has run, and the stage handles them before global validation, so they appear at the top of the output.

The [init participant](../participants/06-init.md) checks its own result in the same way: once its constructors are annotated, it reports the variables of an instance that a constructor cannot resolve in an array literal.

A participant can also keep the original construct as metadata on the node that replaces it. The [loop desugarer](../participants/01-loop-desugar.md) does this for the header of a `FOR` and the condition of a `WHILE`, so the validator checks them in the lowered tree, with their final types. The [generic lowerer](../participants/08-generic.md) does it for the operator of a call that it renames to an implementation, so the validator still knows the name as written.

> [!NOTE]
> **Developer note.** Participants rewrite the source tree in place. Checks that need the original construct must run before that rewrite. The [Driver](00-driver.md) chapter explains the hook order.


## Where it lives

| What | Where |
|---|---|
| Validator | `src/validation.rs`, `src/validation/` |
| Diagnostics | `compiler/plc_diagnostics` |
| Validate step | `compiler/plc_driver` |


## What's next

If no error stops the run, the lowered project proceeds to [Codegen](05-codegen.md). Its expressions have types and conversion hints, but still need memory layouts and LLVM instructions.
