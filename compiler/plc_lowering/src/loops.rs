//! Canonical loop lowering for the Structured Text AST.
//!
//! This module rewrites all loop constructs into a canonical core based on `WHILE TRUE DO ... END_WHILE`.
//!
//! ## `WHILE`
//!
//! A `WHILE` loop checks its condition before each iteration:
//!
//! ```st
//! WHILE <cond> DO
//!     <body>
//! END_WHILE
//! ```
//!
//! It is rewritten to:
//!
//! ```st
//! WHILE TRUE DO
//!     IF NOT <cond> THEN
//!         EXIT;
//!     END_IF
//!
//!     <body>
//! END_WHILE
//! ```
//!
//! This preserves the original pre-test semantics while making the loop body
//! explicit.
//!
//! ## `REPEAT`
//!
//! A `REPEAT` loop executes its body first and checks the condition afterwards:
//!
//! ```st
//! REPEAT
//!     <body>
//! UNTIL <cond>
//! END_REPEAT
//! ```
//!
//! A naive lowering to:
//!
//! ```st
//! WHILE TRUE DO
//!     <body>
//!     IF <cond> THEN
//!         EXIT;
//!     END_IF
//! END_WHILE
//! ```
//!
//! is incorrect in the presence of `CONTINUE`, because a `CONTINUE` inside `<body>` would skip the condition
//! check entirely. To preserve post-test semantics, this module introduces a synthetic boolean temporary:
//!
//! ```st
//! alloca __ran_once_N : BOOL;
//! WHILE TRUE DO
//!     IF __ran_once_N THEN
//!         IF <cond> THEN
//!             EXIT;
//!         END_IF
//!     END_IF
//!
//!     __ran_once_N := TRUE;
//!     <body>
//! END_WHILE
//! ```
//!
//! The first iteration always executes the body. From the second iteration on, the original `UNTIL` condition
//! is checked before re-entering the body.
//!
//! ## `FOR`
//!
//! A counted loop:
//!
//! ```st
//! FOR <ctrl> := <init> TO <final> [BY <step>] DO
//!     <body>
//! END_FOR
//! ```
//!
//! is lowered to a canonical `WHILE TRUE` loop with three synthetic temporaries:
//!
//! - `__ran_once_N` tracks whether the first iteration has already happened
//! - `__is_incrementing_N` remembers whether the step is positive
//! - `__next_N` holds the next counter value
//!
//! ```st
//! alloca __ran_once_N : BOOL;
//! alloca __is_incrementing_N : BOOL;
//! alloca __next_N : LINT;
//!
//! <ctrl> := <init>;
//! __is_incrementing_N := <step> > 0;
//!
//! WHILE TRUE DO
//!     __next_N := <ctrl>;
//!     IF __ran_once_N THEN
//!         __next_N := __next_N + <step>;
//!         <ctrl> := __next_N;
//!     END_IF
//!     __ran_once_N := TRUE;
//!
//!     IF __is_incrementing_N THEN
//!         IF __next_N > <final> THEN
//!             EXIT;
//!         END_IF
//!     ELSE
//!         IF __next_N < <final> THEN
//!             EXIT;
//!         END_IF
//!     END_IF
//!
//!     <body>
//! END_WHILE
//! ```
//!
//! The step is evaluated once per iteration, and the exit test compares `__next_N`, not the counter that the
//! assignment truncates to its width. The validator accepts only counter, start, end and step values that fit
//! in a `LINT`, so the sum in `__next_N` is exact when the counter and the step are narrower than 64 bits.
//! Every copy of `<ctrl>`, `<step>`, `<final>` and `__next_N` gets fresh node ids, so the resolver types each
//! use on its own.
//!
//! The validator never sees the original `FOR` or `WHILE`. The generated `WHILE TRUE` of a `FOR` carries the
//! original header as metadata; the header keeps the ids of the nodes in the lowered tree, so their annotations
//! give the final types. The guard of a `WHILE` carries the original condition as a mark, so the validator
//! checks the operand of the generated `NOT` as the loop condition.
//!
//! If `BY` is omitted, the step defaults to `1`. The step and end expressions remain part of the lowered tree
//! and are therefore evaluated where needed by later passes, matching the compiler's current semantics.
//!
//! ## Generated temporaries
//!
//! Compiler-generated names such as `__ran_once_N`, `__is_incrementing_N` and `__next_N` are unique per
//! desugared loop.
//! They are ordinary AST allocations used only to encode loop semantics explicitly for later stages.

use std::{
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

use plc_ast::{
    ast::{AstFactory, AstNode, CompilationUnit, Operator},
    control_statements::{ForLoopStatement, LoopStatement},
    mut_visitor::{clone_with_new_ids, AstVisitorMut, WalkerMut},
    provider::IdProvider,
};
use plc_source::source_location::SourceLocation;

pub struct LoopDesugarer {
    ids: IdProvider,
}

struct WhileDesugarer {
    ids: IdProvider,
}

struct RepeatDesugarer {
    ids: IdProvider,
    counter: Rc<AtomicUsize>,

    /// A preamble and its replacement loop
    replacement: Option<(AstNode, AstNode)>,
}

struct ForDesugarer {
    ids: IdProvider,
    counter: Rc<AtomicUsize>,

    /// Preamble statements followed by the replacement loop
    replacement: Option<Vec<AstNode>>,
}

impl LoopDesugarer {
    pub fn new(ids: IdProvider) -> Self {
        Self { ids }
    }

    pub fn desugar(&self, units: &mut [CompilationUnit]) {
        let counter = Rc::new(AtomicUsize::new(0));

        let mut whiled = WhileDesugarer { ids: self.ids.clone() };
        let mut repeatd =
            RepeatDesugarer { ids: self.ids.clone(), counter: counter.clone(), replacement: None };
        let mut ford = ForDesugarer { ids: self.ids.clone(), counter, replacement: None };

        for unit in units {
            whiled.visit_compilation_unit(unit);
            repeatd.visit_compilation_unit(unit);
            ford.visit_compilation_unit(unit);
        }
    }
}

impl AstVisitorMut for WhileDesugarer {
    fn visit_while_loop_statement(&mut self, stmt: &mut LoopStatement) {
        // First, visit the body itself to desugar nested loops (if any)
        self.visit_statement_list(&mut stmt.body);

        // Preserve the original condition location so stepping can still land on the user-written
        // `WHILE <cond>` header, but make the canonical loop scaffolding internal.
        let prev_cond_loc = stmt.condition.location.clone();

        // Swap the condition with a synthetic literal `TRUE`.
        let prev_cond = std::mem::replace(
            &mut stmt.condition,
            Box::new(helper::create_internal_literal_true(&mut self.ids)),
        );

        // Hide the canonical backedge from source-level debugging.
        stmt.end_location = SourceLocation::internal();

        // Create a synthetic guard whose wrapper is internal, while the reused user condition keeps
        // its original location. The guard carries the user condition, with its ids, for the validator.
        let condition = prev_cond.as_ref().clone();
        let negated_cond =
            AstFactory::create_unary_expression(Operator::Not, *prev_cond, prev_cond_loc, self.ids.next_id());
        let if_guard =
            helper::create_if_then_exit(self.ids.clone(), negated_cond).with_metadata(condition.into());

        // Prepend the body with the if guard
        stmt.body.insert(0, if_guard);
    }
}

impl AstVisitorMut for RepeatDesugarer {
    fn visit_statement_list(&mut self, stmts: &mut Vec<AstNode>) {
        let statements = std::mem::take(stmts);
        let mut new_statements = Vec::with_capacity(statements.len());

        for mut statement in statements {
            statement.walk(self);

            match self.replacement.take() {
                Some((alloca, mut while_loop)) => {
                    while_loop.location = statement.location.clone();

                    new_statements.push(alloca);
                    new_statements.push(while_loop);
                }

                None => new_statements.push(statement),
            };
        }

        *stmts = new_statements;
    }

    fn visit_repeat_loop_statement(&mut self, stmt: &mut LoopStatement) {
        // First, visit the body itself to desugar nested loops (if any)
        self.visit_statement_list(&mut stmt.body);

        // Take the repeat condition and body.
        let cond = std::mem::take(&mut stmt.condition);
        let mut body = std::mem::take(&mut stmt.body);

        // Create a temporary variable to track first iteration.
        let counter = self.counter.fetch_add(1, Ordering::SeqCst);
        let (alloca, ran_once_ref) =
            helper::create_alloca(&mut self.ids, "BOOL", format!("__ran_once_{counter}"));

        // Only the user-authored `UNTIL <cond>` check should stay visible in debug info. The
        // surrounding gating `IF __ran_once_N THEN ...` is synthetic and therefore internal.
        let if_guard = helper::create_if_then(
            self.ids.clone(),
            ran_once_ref.clone(),
            vec![helper::create_if_then_exit(self.ids.clone(), *cond)],
            SourceLocation::internal(),
        );

        // Synthetic `__ran_once_N := TRUE` should not inherit any user source location.
        let ran_once_assignment = helper::create_internal_assignment(
            ran_once_ref,
            helper::create_internal_literal_true(&mut self.ids),
            &mut self.ids,
        );

        // Prepend the if guard and `__ran_once_N := TRUE` assignment before the actual body.
        body.insert(0, if_guard);
        body.insert(1, ran_once_assignment);

        debug_assert!(self.replacement.is_none());
        self.replacement = Some((alloca, helper::create_while_true_loop(&mut self.ids, body)));
    }
}

impl AstVisitorMut for ForDesugarer {
    fn visit_statement_list(&mut self, stmts: &mut Vec<AstNode>) {
        let statements = std::mem::take(stmts);
        let mut new_statements = Vec::with_capacity(statements.len());

        for mut statement in statements {
            statement.walk(self);

            match self.replacement.take() {
                Some(mut replacement) => {
                    if let Some(while_loop) = replacement.last_mut() {
                        while_loop.location = statement.location.clone();
                    }
                    new_statements.extend(replacement)
                }
                None => new_statements.push(statement),
            };
        }

        *stmts = new_statements;
    }

    fn visit_for_loop_statement(&mut self, stmt: &mut ForLoopStatement) {
        // First, visit the body itself to desugar nested loops (if any)
        self.visit_statement_list(&mut stmt.body);

        // Take the for loop components and original body.
        let counter = *std::mem::take(&mut stmt.counter);
        let start = *std::mem::take(&mut stmt.start);
        let end = *std::mem::take(&mut stmt.end);
        let by_step = stmt.by_step.take().map(|step| *step);
        let mut body = std::mem::take(&mut stmt.body);

        // Create temporaries tracking whether the loop already ran, which comparison branch to use and the
        // next counter value.
        let num = self.counter.fetch_add(1, Ordering::SeqCst);
        let (ran_once_alloca, ran_once_ref) =
            helper::create_alloca(&mut self.ids, "BOOL", format!("__ran_once_{num}"));
        let (is_incrementing_alloca, is_incrementing_ref) =
            helper::create_alloca(&mut self.ids, "BOOL", format!("__is_incrementing_{num}"));
        let (next_alloca, next_ref) = helper::create_alloca(&mut self.ids, "LINT", format!("__next_{num}"));

        // Normalize the step expression so omitted `BY` becomes a literal `1`.
        let has_explicit_step = by_step.is_some();
        let step = by_step.unwrap_or_else(|| helper::create_literal_integer(&mut self.ids, 1));
        let zero = helper::create_literal_integer(&mut self.ids, 0);

        // Copy the counter to `__next_N` at the top of every iteration. After the first one, add the step
        // to the copy and store it in the counter, which can truncate it. Every copy of the counter, step,
        // end and `__next_N` gets fresh ids, so the resolver types each use on its own.
        let copied_counter = clone_with_new_ids(&counter, &mut self.ids);
        let summed_step = clone_with_new_ids(&step, &mut self.ids);
        let header = helper::create_for_header(
            copied_counter.clone(),
            start.clone(),
            end.clone(),
            has_explicit_step.then(|| summed_step.clone()),
            &mut self.ids,
        );

        let next_copy = helper::create_internal_assignment(
            clone_with_new_ids(&next_ref, &mut self.ids),
            copied_counter,
            &mut self.ids,
        );
        let next_sum = helper::create_internal_binary_expression(
            clone_with_new_ids(&next_ref, &mut self.ids),
            Operator::Plus,
            summed_step,
            &mut self.ids,
        );
        let increment_guard = helper::create_if_then(
            self.ids.clone(),
            ran_once_ref.clone(),
            vec![
                helper::create_internal_assignment(
                    clone_with_new_ids(&next_ref, &mut self.ids),
                    next_sum,
                    &mut self.ids,
                ),
                helper::create_internal_assignment(
                    clone_with_new_ids(&counter, &mut self.ids),
                    clone_with_new_ids(&next_ref, &mut self.ids),
                    &mut self.ids,
                ),
            ],
            SourceLocation::internal(),
        );

        // Mark that the loop has already executed once.
        let ran_once_assignment = helper::create_internal_assignment(
            ran_once_ref,
            helper::create_internal_literal_true(&mut self.ids),
            &mut self.ids,
        );

        // Compute the comparison direction once before entering the replacement loop.
        let is_incrementing_value = if has_explicit_step {
            helper::create_internal_binary_expression(step, Operator::Greater, zero, &mut self.ids)
        } else {
            helper::create_internal_literal_true(&mut self.ids)
        };
        let is_incrementing_assignment = helper::create_internal_assignment(
            is_incrementing_ref.clone(),
            is_incrementing_value,
            &mut self.ids,
        );

        // Exit once the next value has moved past the end bound for the chosen direction. The comparisons
        // point at the user-written `FOR <ctrl> := ... TO <end>` header, and `__next_N` in them at the
        // counter, so their conversion warnings point at the source.
        let bound_location = counter.get_location().span(&end.get_location());
        let mut compared_next = clone_with_new_ids(&next_ref, &mut self.ids);
        compared_next.location = counter.get_location();
        let incrementing_exit = helper::create_if_then_exit(
            self.ids.clone(),
            helper::create_bound_comparison(
                clone_with_new_ids(&compared_next, &mut self.ids),
                Operator::Greater,
                clone_with_new_ids(&end, &mut self.ids),
                bound_location.clone(),
                &mut self.ids,
            ),
        );
        let decrementing_exit = helper::create_if_then_exit(
            self.ids.clone(),
            helper::create_bound_comparison(
                compared_next,
                Operator::Less,
                end,
                bound_location,
                &mut self.ids,
            ),
        );
        let bound_guard = helper::create_if_then_else(
            self.ids.clone(),
            is_incrementing_ref,
            vec![incrementing_exit],
            vec![decrementing_exit],
            SourceLocation::internal(),
        );

        // Prepend the desugared loop control flow ahead of the original body.
        body.insert(0, next_copy);
        body.insert(1, increment_guard);
        body.insert(2, ran_once_assignment);
        body.insert(3, bound_guard);

        debug_assert!(self.replacement.is_none());
        // Replace the original for loop with its preamble and a `WHILE TRUE` loop, which carries the header
        // for the validator.
        self.replacement = Some(vec![
            ran_once_alloca,
            is_incrementing_alloca,
            next_alloca,
            AstFactory::create_assignment(counter, start, self.ids.next_id()),
            is_incrementing_assignment,
            helper::create_while_true_loop(&mut self.ids, body).with_metadata(header.into()),
        ]);
    }
}

pub(crate) mod helper {
    use plc_ast::{
        ast::{Allocation, AstFactory, AstNode, AstStatement, Operator},
        control_statements::{ConditionalBlock, ForLoopStatement, IfStatement, LoopStatement},
        literals::AstLiteral,
        provider::IdProvider,
    };
    use plc_source::source_location::SourceLocation;

    /// Creates a `FOR` node with an empty body that holds the header values of a desugared loop, so the
    /// validator can check them.
    pub fn create_for_header(
        counter: AstNode,
        start: AstNode,
        end: AstNode,
        step: Option<AstNode>,
        ids: &mut IdProvider,
    ) -> AstNode {
        let location = counter.get_location().span(&end.get_location());
        let header = ForLoopStatement {
            counter: Box::new(counter),
            start: Box::new(start),
            end: Box::new(end),
            by_step: step.map(Box::new),
            body: Vec::new(),
            end_location: SourceLocation::internal(),
        };

        AstFactory::create_for_loop(header, location, ids.next_id())
    }

    pub fn create_internal_literal_true(ids: &mut IdProvider) -> AstNode {
        AstFactory::create_literal(AstLiteral::Bool(true), SourceLocation::internal(), ids.next_id())
    }

    pub fn create_if_then(
        mut ids: IdProvider,
        condition: AstNode,
        body: Vec<AstNode>,
        location: SourceLocation,
    ) -> AstNode {
        AstFactory::create_if_statement(
            IfStatement {
                blocks: vec![ConditionalBlock { condition: Box::new(condition), body }],
                else_block: Vec::new(),
                end_location: location.clone(),
            },
            location,
            ids.next_id(),
        )
    }

    pub fn create_if_then_else(
        mut ids: IdProvider,
        condition: AstNode,
        body: Vec<AstNode>,
        else_body: Vec<AstNode>,
        location: SourceLocation,
    ) -> AstNode {
        AstFactory::create_if_statement(
            IfStatement {
                blocks: vec![ConditionalBlock { condition: Box::new(condition), body }],
                else_block: else_body,
                end_location: location.clone(),
            },
            location,
            ids.next_id(),
        )
    }

    /// Creates `<left> <operator> <right>` with the given location, so the validator checks its operand
    /// conversions and a debugger stops on that location.
    pub fn create_bound_comparison(
        left: AstNode,
        operator: Operator,
        right: AstNode,
        location: SourceLocation,
        ids: &mut IdProvider,
    ) -> AstNode {
        let mut comparison = AstFactory::create_binary_expression(left, operator, right, ids.next_id());
        comparison.location = location;
        comparison
    }

    pub fn create_if_then_exit(mut ids: IdProvider, condition: AstNode) -> AstNode {
        let location = SourceLocation::internal();
        AstFactory::create_if_statement(
            IfStatement {
                blocks: vec![ConditionalBlock {
                    condition: Box::new(condition),
                    body: vec![AstFactory::create_exit_statement(SourceLocation::internal(), ids.next_id())],
                }],
                else_block: Vec::new(),
                end_location: location.clone(),
            },
            location,
            ids.next_id(),
        )
    }

    pub fn create_while_true_loop(ids: &mut IdProvider, body: Vec<AstNode>) -> AstNode {
        let statement = LoopStatement {
            condition: Box::new(create_internal_literal_true(ids)),
            body,
            end_location: SourceLocation::internal(),
        };

        AstFactory::create_while_statement(statement, SourceLocation::internal(), ids.next_id())
    }

    pub fn create_internal_binary_expression(
        left: AstNode,
        operator: Operator,
        right: AstNode,
        ids: &mut IdProvider,
    ) -> AstNode {
        let mut expr = AstFactory::create_binary_expression(left, operator, right, ids.next_id());
        expr.location = SourceLocation::internal();
        expr
    }

    pub fn create_internal_assignment(left: AstNode, right: AstNode, ids: &mut IdProvider) -> AstNode {
        let mut assignment = AstFactory::create_assignment(left, right, ids.next_id());
        assignment.location = SourceLocation::internal();
        assignment
    }

    pub fn create_literal_integer(ids: &mut IdProvider, value: i128) -> AstNode {
        AstFactory::create_literal(AstLiteral::Integer(value), SourceLocation::internal(), ids.next_id())
    }

    pub fn create_alloca(ids: &mut IdProvider, ty: &str, name: String) -> (AstNode, AstNode) {
        let alloca = AstNode {
            stmt: AstStatement::AllocationStatement(Allocation {
                name: name.to_string(),
                reference_type: String::from(ty),
                // Loop bookkeeping values (`__ran_once_*` etc.) cross iterations; the
                // slot must live for the whole function.
                statement_scoped: false,
            }),
            id: ids.next_id(),
            location: SourceLocation::internal(),
            metadata: None,
        };
        let ident = AstFactory::create_member_reference(
            AstFactory::create_identifier(name, SourceLocation::internal(), ids.next_id()),
            None,
            ids.next_id(),
        );

        (alloca, ident)
    }
}
