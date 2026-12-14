# Array

Codegen can copy an array literal such as `[1, 2, 3]` from one constant. A literal with runtime values needs executable statements instead. In

```iecst
PROGRAM main
    VAR
        readings: ARRAY[0..2] OF DINT := [sample(), 0, sample()];
    END_VAR
END_PROGRAM
```

the init participant moves the initializer into `main__ctor` as `self.readings := [sample(), 0, sample()];`. The array lowerer then splits it into element assignments. Large repeated segments can become loops.

```mermaid
flowchart LR
    pre_index[pre_index] --> index[Index] --> post_index[post_index] --> pre_annotate[pre_annotate] --> annotate[Annotate] --> post_annotate[post_annotate]
    style post_annotate fill:#bfdbfe,stroke:#000,stroke-width:1px,stroke-dasharray:4 3,color:#0f172a
```

The participant runs once at `post_annotate`, after all other participants. It uses the index for target array types, evaluated bounds, and constant names. It does not need annotations, so it treats every element as one value.

For each unit, it first resolves the `(N)(value)` repetition form in declarations and bodies. It then lowers the array literal assignments of each body, including those inside the body of a control statement and inside a statement group that an earlier participant created. Finally, it adds a `VAR_TEMP` block for generated loop counters.

The participant rebuilds the index and annotations. Validation and codegen use these final results.


## Transformation

### Element lists

An assignment whose right side is an array literal is lowered only when one element is not constant: a variable, a call, or a struct literal such as `(x := 1)`, which codegen cannot evaluate inside an array. Each element becomes an assignment to its own position, counted from the lower bound of the array. The left side is the original reference with an index appended; the element expression is the parser's node and keeps its location:

```diff
-self.readings := [sample(), 0, sample()];
+self.readings[0] := sample();
+self.readings[1] := 0;
+self.readings[2] := sample();
```

A literal with only constant elements is left alone and takes the `memcpy` path of codegen. The lowerer decides without the index, so a reference to a constant counts as a runtime value here. Such a literal never reaches it in a constructor, though: the init participant has already replaced it by the version the constant evaluator folded, in which every constant is a number.

### Repetition

The spelling `n(value)` repeats one element `n` times. Fewer than 32 repetitions are unrolled into one assignment each, with the element expression copied into every one of them, so a call is called once per element. From 32 repetitions on, the participant emits a counted loop in the `WHILE TRUE` form that the [loop desugarer](01-loop-desugar.md) would have produced, since that participant will not run again. The counter is a `VAR_TEMP` variable of the POU named `__literal_idx`, one per POU and shared by all such loops of the same nesting level in it:

```diff
+VAR_TEMP
+    __literal_idx: DINT;
+END_VAR
-self.big := [40(sample())];
+__literal_idx := 1;
+WHILE TRUE DO
+    IF __literal_idx > 40 THEN
+        EXIT;
+    END_IF
+    self.big[__literal_idx] := sample();
+    __literal_idx := __literal_idx + 1;
+END_WHILE
```

for `big: ARRAY[1..40] OF DINT`. A literal may mix segments, `[2(a), b, 2(c)]`; each segment is lowered on its own at the position it occupies, and the threshold applies per segment, so `[10(v), 10(v), 10(v), 10(v)]` is unrolled into 40 assignments.

### Several dimensions

For `grid: ARRAY[0..1, 0..2] OF DINT`, the positions of the flat literal are converted into one index per dimension, the last dimension varying fastest and every index offset by its lower bound:

```diff
-self.grid := [sample(), 1, 2, 3, 4, sample()];
+self.grid[0, 0] := sample();
+self.grid[0, 1] := 1;
+self.grid[0, 2] := 2;
+self.grid[1, 0] := 3;
+self.grid[1, 1] := 4;
+self.grid[1, 2] := sample();
```

A repetition of at least 32 elements that fills a multi-dimensional array becomes nested loops. Each dimension gets a counter, named `__literal_idx_0`, `__literal_idx_1`, and so on. For `[40(sample())]` on `ARRAY[0..7, 1..5]`, the counters run over `0..7` and `1..5`. The innermost body assigns `self.big[__literal_idx_0, __literal_idx_1]`. A repetition that fills only part of such an array is unrolled.

### Arrays of arrays

An array of arrays, `rows: ARRAY[0..1] OF ARRAY[0..1] OF DINT`, has one array literal per element. The lowerer first assigns every inner literal to its element, and then lowers these assignments in the same way, one nesting level after the other. An inner literal with only constant elements stays whole:

```diff
-self.rows := [[sample(), 1], [3, 4]];
+self.rows[0][0] := sample();
+self.rows[0][1] := 1;
+self.rows[1] := [3, 4];
```

A generated loop of an inner level runs inside the loop of the outer level, so every level has its own counter: `__literal_idx` for the outer array, `__literal_idx_level1` for its elements, and so on. The element count is checked per level. A flat list for an array of arrays is not supported; codegen rejects it.

### Struct literal members

A struct literal can hold an array literal as the value of a member, `holder := (count := 1, values := [sample(), 2])`. Codegen cannot build such a member from runtime values, so the lowerer takes it out of the struct literal and assigns it on its own. A struct literal changes only the members that it names, so the result is the same. The new assignment is then lowered like every other array literal assignment:

```diff
-holder := (count := 1, values := [sample(), 2]);
+holder := (count := 1);
+holder.values[0] := sample();
+holder.values[1] := 2;
```

A struct literal in a struct literal is split in the same way, level by level. A struct literal with no member left is removed.

### Constant multipliers

A constant can specify the repeat count: `[(N)(0.5)]`. The parser treats this as a call to a parenthesized expression. The lowerer looks up `N` in the enclosing POU or globals. For an assignment in a constructor, the enclosing POU is the POU that the constructor initializes. If it is an integer constant, the call becomes a repetition node. This also applies to declaration initializers, which can then remain static data.

The generated loops, indices, and counters carry internal source locations; the copied left side and the element expressions keep the locations they had. An element assignment gets the location of its element. For a repetition that is unrolled, only the first copy gets it; the other copies are internal.

### Validation

The literal does not exist after the lowering, so the checks of a literal are split. The validator checks every element assignment that has a location like a statement of the user: the type of the element against the element type of the array, and the names in the element. This also applies in a constructor, where the declaration no longer holds the initializer. One checked copy per repetition avoids repeated diagnostics.

The lowerer counts the elements. A literal with more elements than the array is not lowered. Its assignment gets the location of the literal, and the validator rejects it as an array literal (E043). A literal with fewer elements is lowered, the remaining elements keep their default value, and the lowerer creates the warning (E127). The participant hands its diagnostics to the driver, which reports them before the validation results.


## Interactions

The [init participant](06-init.md) puts non-constant array initializers into constructors or the start of function bodies. The target is a member of the constructed POU or type (`self.readings`), a variable of the function, or a global variable in the constructor of the unit. The lowerer also handles the array literal assignments that the user writes in a body, at any nesting depth.

The [loop desugarer](01-loop-desugar.md) and the [control statement participant](04-control-statements.md) ran long before, so the generated `WHILE TRUE` loops and single-block `IF` guards are written directly in their final form.
