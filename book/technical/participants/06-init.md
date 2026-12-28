# Init

Codegen can place constant initial values in a global instance's static data. Other initialization needs executable code. In

```iecst
PROGRAM main
    VAR
        i: DINT := 1;
        counterInstance: Counter;
    END_VAR
END_PROGRAM
```

the `1` can be static data, but `counterInstance` can need member initialization, a method table address, reference bindings, and an `FB_INIT` call. The init participant generates constructor functions that perform this work through assignments and calls. In the same step it generates the destructor functions that call `FB_EXIT` when an instance ends.

```mermaid
flowchart LR
    pre_index[pre_index] --> index[Index] --> post_index[post_index] --> pre_annotate[pre_annotate] --> annotate[Annotate] --> post_annotate[post_annotate]
    style post_annotate fill:#bfdbfe,stroke:#000,stroke-width:1px,stroke-dasharray:4 3,color:#0f172a
```

The participant runs once at `post_annotate`. It uses the index to identify types, stateful POUs, and `FB_INIT` methods, and to read evaluated array bounds and literals. It does not need the annotation map.

For each unit, the participant first registers its POUs and types. It then visits types, globals, `VAR_CONFIG` entries, and POUs. It collects three kinds of statements: type and POU constructor bodies, initialization at the start of a POU body, and unit initialization.

The participant appends constructor POUs and inserts stack initialization at the start of existing bodies. It removes non-constant array initializers from declarations. It then appends the destructor POUs and inserts their calls on the exit paths of existing bodies, and rebuilds the index and annotations one time for both.


## Transformation

### Stateful POUs

A program, function block, or class gets a `<Name>__ctor` function with an instance parameter named `self`. It visits members in declaration order. For each member, it calls the type constructor before applying the member's initializer. A function block or class then sets its method table pointer. An `FB_INIT` method declared by the POU runs last.

The constructor of the intro example holds `self.i := 1;` and `Counter__ctor(self.counterInstance);`. The constructor of its `Counter` function block, with a member `limit: INT := 10` and an `FB_INIT` method, is:

```diff
+FUNCTION Counter__ctor
+    VAR_IN_OUT
+        self: Counter;
+    END_VAR
+
+    __Counter___vtable__ctor(self.__vtable);
+    self.limit := 10;
+    self.__vtable := ADR(__vtable_Counter_instance);
+    self.FB_INIT();
+END_FUNCTION
```

The generated POU has an internal kind, `Init`, that the index registers like a function; `FUNCTION` is only the closest spelling. A derived function block starts its constructor with a call to the base constructor on the injected base member, `Base__ctor(self.__Base)`, and skips that member during the walk, so that the base and its `FB_INIT` run exactly once.

### Unit constructor

A source unit with initialization statements gets a constructor named `__unit_<file>_<hash>__ctor`. Included files do not. The file name is normalized to identifier characters; the hash uses eight hex digits from the full path. The body initializes globals, applies `VAR_CONFIG` entries, then constructs program instances:

```diff
+FUNCTION __unit_main_st_<hash>__ctor
+    gVal := 3;
+    __vtable_Counter__ctor(__vtable_Counter_instance);
+    main.child.hw := %IX1.0;
+    main__ctor(main);
+END_FUNCTION
```

The method table instances are global variables that the polymorphism lowerer added in a block behind the user's own, so they are constructed here like any other global, after them. `VAR_GLOBAL CONSTANT` blocks are skipped, because their values are static data only. Globals from included files are skipped too, and globals in an `{external}` block are skipped unless `--generate-external-constructors` is set.

### Types

Every user type gets a constructor as well. A struct constructs and initializes its fields exactly like a POU does its members, and an enum, a subrange, or a renamed scalar with a default assigns `self` directly. An enum without a declared default assigns the variant that constant evaluation chose: for `TYPE Door: (Open := 8, Closed := 16); END_TYPE` that is `self := Door#Open`. Codegen zero-fills an aggregate on the stack, and the static data of an array has no element defaults, so this assignment is what gives such an enum member or element its default. An alias type such as `TYPE MyPoint: Point; END_TYPE` calls the constructor of the type it renames. A struct literal is decomposed into one assignment per leaf; for a struct `Line` with the fields `start: Point;` and `stop: Point := (x := 5);` the constructor is:

```diff
+FUNCTION Line__ctor
+    VAR_IN_OUT
+        self: Line;
+    END_VAR
+
+    Point__ctor(self.start);
+    Point__ctor(self.stop);
+    self.stop.x := 5;
+END_FUNCTION
```

Built-in types, generic types, and variable-length arrays get no constructor. Members and variables of a built-in type, such as the interface fat pointer, get no constructor call either. The types the pre-processor created for inline declarations, such as `__Refs_r` for the member `r` below, are user types too and get constructors like every other type; most of them are empty.

### References and pointers

A `REFERENCE TO` variable, an `AT` alias, and a hardware-mapped variable are initialized with `REF=`, because their initial value is an address, not a value; a `REF(...)` call in the initializer is unwrapped. A pointer keeps its `:=` with the `ADR` or `REF` call. Inside a stateful POU, a bare name in the initializer that is a member of that POU is qualified with `self.`:

```diff
 FUNCTION_BLOCK Refs
     VAR
         x: DINT;
         r: REFERENCE TO DINT REF= x;
         p: POINTER TO DINT := ADR(x);
     END_VAR
 END_FUNCTION_BLOCK
+FUNCTION Refs__ctor
+    VAR_IN_OUT
+        self: Refs;
+    END_VAR
+
+    __Refs___vtable__ctor(self.__vtable);
+    __Refs_r__ctor(self.r);
+    self.r REF= self.x;
+    __Refs_p__ctor(self.p);
+    self.p := ADR(self.x);
+    self.__vtable := ADR(__vtable_Refs_instance);
+END_FUNCTION
```

An alias `px AT x: DINT` gets `self.px REF= self.x` in the same way. For a variable declared `AT %IX1.2` the pre-processor has already injected the initializer `__PI_1_2`, the backing global of that address, so it gets `REF= __PI_1_2` here. A template address such as `%I*` gets no assignment in the POU constructor; the `VAR_CONFIG` entry that binds it becomes the assignment in the unit constructor shown above.

### Arrays

An array whose element type has a constructor gets a loop that constructs every element, one loop per dimension, so that defaults, method table pointers, and `FB_INIT` reach every element. The bounds are taken from the index as constants, because the declaration may name a constant of the declaring POU that does not resolve inside the constructor. The loop is written in the `WHILE TRUE` form that the loop desugarer would have produced, since that participant has already run:

```diff
 PROGRAM main
     VAR
         motors: ARRAY[0..3] OF Motor;
     END_VAR
 END_PROGRAM
+FUNCTION __main_motors__ctor
+    VAR_IN_OUT
+        self: __main_motors;
+    END_VAR
+
+    alloca __main_motors__idx0: DINT;
+    __main_motors__idx0 := 0;
+    WHILE TRUE DO
+        IF __main_motors__idx0 > 3 THEN
+            EXIT;
+        END_IF
+        Motor__ctor(self[__main_motors__idx0]);
+        __main_motors__idx0 := __main_motors__idx0 + 1;
+    END_WHILE
+END_FUNCTION
```

An array of a built-in type gets an empty constructor. An array literal that is not constant, such as `[five(), 2]`, cannot be static data: the participant assigns it in the constructor and removes it from the declaration, so codegen emits zeros for the global. A constant array literal stays in the declaration and is additionally assigned in the constructor, from the version the constant evaluator folded.

The constructor of a program or function block cannot read the instance in an array literal: the names in the literal are not qualified with `self`. An array initializer of an instance variable that reads the instance is therefore rejected. After the constructors are annotated, the participant looks at the array literals that the constructors of the unit assign. It reports each variable of the POU, also an inherited one, that the resolver could not resolve there, and each `THIS` and `SUPER`: "Unresolved constant `steps` variable: `start` is no const reference" (E033). The assignment stays in the constructor; the error stops the build before codegen. A name that does resolve in the constructor is not reported, for example a global variable, a type or a function, also when a variable of the POU has the same name.

A literal that the constant evaluator folds is assigned in its folded form, so the constants of the POU work in it, as elements and as repeat count. A literal that is not folded is assigned as written. A constant of the POU in it does not resolve and stops in codegen: `[START, global_value]` mixes a constant with a runtime value, and `[LIMITS[0], 1]` reads an element of a constant array. An array in `VAR_TEMP` or in a function or method is initialized in the body, where the variables of the POU itself are in scope.

### Stack variables

Function and method locals and outputs, and `VAR_TEMP` variables in any POU, are initialized at the start of the POU body. These statements use no `self.` prefix. A function also constructs its return value when needed: `FUNCTION useLine: Point` with `localLine: Line` starts with `Line__ctor(localLine);` and `Point__ctor(useLine);`. An output of a function or method is caller-owned storage like a return value, and gets the same treatment: codegen zero-fills it on entry, then the constructor call and the initializer assignment run. `VAR_IN_OUT` variables and variable length array outputs use caller-owned storage that the body must not reset, and get no constructor call; a `REFERENCE TO` or alias output is bound by the body and is not reset either.

### Linkage

For external or included types and POUs, the participant declares constructors without bodies. The linker must find their definitions in the library. Calls are still generated where the types are used. `--generate-external-constructors`, also implied by `--constructors-only`, generates bodies for `{external}` items. This lets a library be built from its external declarations.


### Destructors

A constructor exists for every type. A destructor exists only for a type that needs cleanup: a function block, class, or program that declares `FB_EXIT`, and a type that owns an instance of such a type as a member, a struct field, an array element, or through its base. The check follows the types in the index, and a member that is a pointer, a reference, or a `VAR_IN_OUT` ends it, because such a member does not own an instance. A project that declares no `FB_EXIT` therefore gets no destructor and no destructor call.

The destructor `<Name>__dtor` is the mirror of the constructor. It calls the `FB_EXIT` method that the POU declares itself, then the destructors of the members in reverse declaration order, then the destructor of the base on the injected base member. Members and a base that need no cleanup get no call. In the example `Base` needs cleanup too:

```diff
 FUNCTION_BLOCK Client EXTENDS Base
     VAR
         primary: Connection;
         backup: Connection;
     END_VAR

     METHOD FB_EXIT
     END_METHOD
 END_FUNCTION_BLOCK
+FUNCTION Client__dtor
+    VAR_IN_OUT
+        self: Client;
+    END_VAR
+
+    self.FB_EXIT();
+    Connection__dtor(self.backup);
+    Connection__dtor(self.primary);
+    Base__dtor(self.__Base);
+END_FUNCTION
```

The generated POU has the internal kind `Exit`. `FB_EXIT` is called with no arguments, so a declared input gets its default value. The call is direct, not through the method table, and each level of an inheritance chain calls only its own `FB_EXIT`. A struct type calls the destructors of its fields in reverse order, an alias type calls the destructor of the type it renames, and an array type runs the same loop as its constructor, in ascending order, with the destructor of the element type.

A unit whose programs or globals need cleanup gets a destructor named `__unit_<file>_<hash>__dtor` of kind `ProjectExit`. Its order is the reverse of the unit constructor: the program instances first, then the globals, each from the last declaration to the first.

```diff
+FUNCTION __unit_main_st_<hash>__dtor
+    main__dtor(main);
+    Connection__dtor(gConnection);
+END_FUNCTION
```

The variables that are constructed at the start of each call are destructed on each path that leaves the body. These are the locals of a function or method, the `VAR_TEMP` variables of every POU, and the return value of a function. The participant inserts the destructor calls before every `RETURN`, at any depth, and at the end of the body: the return value first, then the variables in reverse declaration order. A conditional return of a graphical program becomes a branch that holds the calls and an unconditional `RETURN`.

```diff
 FUNCTION work: DINT
     VAR
         connection: Connection;
     END_VAR

+    Connection__ctor(connection);
     IF failed THEN
+        Connection__dtor(connection);
         RETURN;
     END_IF
+    Connection__dtor(connection);
 END_FUNCTION
```

Outputs and `VAR_IN_OUT` variables of a function or method are storage of the caller and get no destructor call, and an input that is passed by value is a plain copy that was not constructed. The body of an action runs with the instance of its POU and gets no calls of its own.

Destructors follow the linkage rules of constructors. For an external or included type that needs cleanup, the participant declares the destructor without a body, and `--generate-external-constructors` generates the bodies for `{external}` items.


## Interactions

The participant depends on three earlier participants. The polymorphism lowerer (`post_index`) added the `__vtable` member, the `__vtable_<Name>` struct types, and the `__vtable_<Name>_instance` globals that the constructors assign and construct. The inheritance lowerer (`pre_index`) injected the `__<Base>` member that the base constructor call addresses. The reference-to-return participant is registered directly before it and generates new types and variables at `post_annotate`, and the init participant runs after it so that those get constructors too.

Pre-processing supplies names for inline types. Constant evaluation supplies array bounds and folded array literals.

Every later participant sees the constructors as ordinary POUs and processes their bodies. The inheritance lowerer rewrites the `self.__vtable` assignment of a derived block into `self.__Base.__vtable`, and the array lowerer turns the assignment of an array literal with non-constant elements in a constructor into one assignment per element.

[Codegen](../pipeline/05-codegen.md#initialization) handles constructor bodies with a few special rules. In `Init` and `ProjectInit`, assignment to an alias or `REFERENCE TO` stores an address. This permits `VAR_CONFIG` to bind hardware storage. Constructors and destructors have no debug information, and codegen errors identify their type. Validation skips POU-level checks for the four generated kinds `Init`, `ProjectInit`, `Exit`, and `ProjectExit`.

A unit that uses another unit's type calls its constructor and, when the type needs cleanup, its destructor; the linker supplies the definitions. Merging units into one LLVM module also combines their `llvm.global_ctors` and `llvm.global_dtors` entries. The [Initializers](../internals/07-initializers.md) chapter follows this work alongside static initialization.
