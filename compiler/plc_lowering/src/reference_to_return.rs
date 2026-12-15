//! # Reference To Return Lowering
//!
//! This module handles the lowering of functions that return a "REFERENCE TO" to hide additional processing
//! that creates a temporary variable and assigns the result to that instead so that no values are assigned
//! directly from the stack.
//!
//! The lowering mechanism works as follows:
//! 1. Functions with a `REFERENCE TO` return type will be lowered to a `VOID` return type.
//! 2. Functions with a `REFERENCE TO` return type will be given a new `VAR_INPUT` variable:
//!    `__{function_name}_return_val` that any return value of the function will be assigned to.
//! 3. Any POU that invokes a function with a `REFERENCE TO` return type will receive a new temporary
//!    variable that is then passed as the first parameter to the function.
//! 4. Any POU that invokes a function with a `REFERENCE TO` return type will then lower the call
//!    to that function from:
//!     ```ST
//!         refVal REF= exampleFunc(refVal);
//!     ```
//!     to the following:
//!     ```ST
//!         __exampleFunc_return_val_1 REF= __exampleFunc_return_val_store_1;
//!         exampleFunc(__exampleFunc_return_val_1, refVal);
//!         refVal REF= __exampleFunc_return_val_1;
//!     ```

use itertools::Itertools;
use plc::{
    index::Index,
    resolver::{AnnotationMap, AstAnnotations},
};
use plc_ast::{
    ast::{
        AccessModifier, ArgumentProperty, AstFactory, AstNode, AstStatement, AutoDerefType, CallStatement,
        CompilationUnit, DataType, DataTypeDeclaration, EmptyStatement, Implementation, Pou, PouType,
        ReferenceAccess, ReferenceExpr, UserTypeDeclaration, Variable, VariableBlock,
    },
    mut_visitor::{AstVisitorMut, WalkerMut},
    provider::IdProvider,
};
use plc_source::source_location::SourceLocation;

const PROPERTY_GET_PREFIX: &str = "__get_";
const PROPERTY_SET_PREFIX: &str = "__set_";

pub struct ReferenceToReturnParticipant {
    pub ids: IdProvider,
    pou_context: Vec<ReferenceToReturnPouContext>,
    implementation_context: Vec<ReferenceToReturnImplementationContext>,
}

impl ReferenceToReturnParticipant {
    pub fn new(ids: IdProvider) -> Self {
        Self { ids, pou_context: Vec::new(), implementation_context: Vec::new() }
    }

    pub fn gather_context(&mut self, units: &mut [CompilationUnit], annotations: Option<&AstAnnotations>) {
        // Pre-populate context with gathered setup information
        let mut context_gatherer = ReferenceToReturnContextGatherer::new(
            self.pou_context.clone(),
            self.implementation_context.clone(),
            annotations,
        );

        for unit in &mut *units {
            context_gatherer.visit_compilation_unit(unit);
        }

        self.pou_context = context_gatherer.pou_context;
        self.implementation_context = context_gatherer.implementation_context;
    }

    pub fn lower_reference_to_return(
        &mut self,
        units: &mut [CompilationUnit],
        index: Index,
        annotations: AstAnnotations,
    ) {
        self.gather_context(units, Some(&annotations));

        // Perform the lowering process
        let mut lowerer = ReferenceToReturnLowerer::new(
            self.ids.clone(),
            index,
            annotations,
            self.pou_context.clone(),
            self.implementation_context.clone(),
        );

        for unit in units {
            lowerer.visit_compilation_unit(unit);

            let mut new_user_types = vec![];
            for new_user_type in lowerer.new_user_types.drain(..) {
                new_user_types.push(new_user_type);
            }

            unit.user_types.append(&mut new_user_types);
        }

        self.ids = lowerer.ids.clone();
    }
}

pub struct ReferenceToReturnLowerer {
    ids: IdProvider,
    index: Index,
    annotations: AstAnnotations,
    pou_context: Vec<ReferenceToReturnPouContext>,
    implementation_context: Vec<ReferenceToReturnImplementationContext>,
    new_user_types: Vec<UserTypeDeclaration>,
    current_implementation_call_context: ReferenceToReturnImplementationCallContext,
    current_implementation_pou_context: ReferenceToReturnImplementationPouContext,
}

struct ReferenceToReturnContextGatherer<'a> {
    pou_context: Vec<ReferenceToReturnPouContext>,
    implementation_context: Vec<ReferenceToReturnImplementationContext>,
    current_implementation_context: Option<ReferenceToReturnImplementationContext>,
    annotations: Option<&'a AstAnnotations>,
}

impl<'a> ReferenceToReturnContextGatherer<'a> {
    pub fn new(
        pou_context: Vec<ReferenceToReturnPouContext>,
        implementation_context: Vec<ReferenceToReturnImplementationContext>,
        annotations: Option<&'a AstAnnotations>,
    ) -> Self {
        Self { pou_context, implementation_context, current_implementation_context: None, annotations }
    }

    fn get_call_statement_qualified_name(&self, call_statement: &CallStatement) -> Option<String> {
        let Some(annotations) = self.annotations else {
            unreachable!("annotations must be set to get call statement qualified name")
        };

        if let Some(Some(call_statement_name)) =
            annotations.get(&call_statement.operator).map(|it| it.qualified_name())
        {
            return Some(call_statement_name.to_string());
        }

        None
    }
}

impl<'a> Default for ReferenceToReturnContextGatherer<'a> {
    fn default() -> Self {
        Self::new(Vec::new(), Vec::new(), None)
    }
}

#[derive(Clone)]
pub struct ReferenceToReturnPouContext {
    pou_name: String,
    return_type: DataTypeDeclaration,
    return_type_inner_type: DataTypeDeclaration,
}

#[derive(Clone)]
pub struct ReferenceToReturnImplementationContext {
    implementation_name: String,
    calls_to_pous_with_reference_to_return: Vec<ReferenceToReturnImplementationContextCalls>,
}

#[derive(Clone)]
pub struct ReferenceToReturnImplementationContextCalls {
    name: String,
    count: usize,
}

pub struct ReferenceToReturnImplementationCallContext {
    pre_statements: Vec<AstNode>,
    in_context: bool,
    used_call_states: Vec<ReferenceToReturnImplementationContextCalls>,
    value_is_used: bool,
}

impl ReferenceToReturnImplementationCallContext {
    pub fn new() -> Self {
        Self {
            pre_statements: Vec::new(),
            in_context: false,
            used_call_states: Vec::new(),
            value_is_used: false,
        }
    }
}

impl Default for ReferenceToReturnImplementationCallContext {
    fn default() -> Self {
        Self::new()
    }
}

pub struct ReferenceToReturnImplementationPouContext {
    in_context: bool,
}

impl ReferenceToReturnImplementationPouContext {
    pub fn new() -> Self {
        Self { in_context: false }
    }
}

impl Default for ReferenceToReturnImplementationPouContext {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> AstVisitorMut for ReferenceToReturnContextGatherer<'a> {
    fn visit_compilation_unit(&mut self, unit: &mut CompilationUnit) {
        unit.walk(self);
    }

    fn visit_pou(&mut self, pou: &mut Pou) {
        pou.walk(self);

        if matches!(pou.kind, PouType::Function | PouType::Method { .. })
            && pou.return_type.as_ref().is_some_and(|return_type| match return_type {
                DataTypeDeclaration::Definition { data_type, .. } => {
                    matches!(
                        data_type.as_ref(),
                        DataType::PointerType { auto_deref: Some(AutoDerefType::Reference), .. }
                    )
                }
                _ => false,
            })
        {
            let return_type = pou.return_type.clone().expect("return type is evaluated by the check above");
            let return_type_inner_type = match &return_type {
                DataTypeDeclaration::Definition { data_type, .. } => match data_type.as_ref() {
                    DataType::PointerType { referenced_type, .. } => *referenced_type.clone(),
                    _ => unreachable!("must be a pointer type"),
                },
                _ => unreachable!("must be reference"),
            };

            self.pou_context.push(ReferenceToReturnPouContext {
                pou_name: pou.name.to_string(),
                return_type,
                return_type_inner_type,
            });
        }
    }

    fn visit_implementation(&mut self, implementation: &mut Implementation) {
        self.current_implementation_context = Some(ReferenceToReturnImplementationContext {
            implementation_name: implementation.name.to_string(),
            calls_to_pous_with_reference_to_return: Vec::new(),
        });

        implementation.walk(self);

        if let Some(current_implementation_context) = &self.current_implementation_context {
            if !current_implementation_context.calls_to_pous_with_reference_to_return.is_empty() {
                self.implementation_context.push(current_implementation_context.clone());
            }
        }

        self.current_implementation_context = None;
    }

    fn visit_call_statement(&mut self, node: &mut AstNode) {
        if let AstStatement::CallStatement(call_statement) = &mut node.stmt {
            if self.annotations.is_some() {
                if let Some(context) = self.pou_context.iter().find(|it| {
                    // If the pou name is qualified, we are dealing with a method and need to perform the check differently
                    if let Some(qualified_name) = self.get_call_statement_qualified_name(call_statement) {
                        return it.pou_name == qualified_name;
                    }

                    false
                }) {
                    if let Some(current_implementation_context) = &mut self.current_implementation_context {
                        let call_statement_name = context.pou_name.to_string();
                        let element = current_implementation_context
                            .calls_to_pous_with_reference_to_return
                            .iter_mut()
                            .find(|it| it.name == call_statement_name);

                        if let Some(element) = element {
                            element.count += 1;
                        } else {
                            current_implementation_context.calls_to_pous_with_reference_to_return.push(
                                ReferenceToReturnImplementationContextCalls {
                                    name: call_statement_name,
                                    count: 1,
                                },
                            );
                        }
                    };
                }
            }

            call_statement.operator.walk(self);
            if let Some(call_statement_parameters) = &mut call_statement.parameters {
                call_statement_parameters.walk(self);
            }
        }
    }
}

impl AstVisitorMut for ReferenceToReturnLowerer {
    fn visit_compilation_unit(&mut self, unit: &mut CompilationUnit) {
        unit.walk(self);
    }

    fn visit_pou(&mut self, pou: &mut Pou) {
        pou.walk(self);

        if self.pou_original_return_type_is_reference_to(&pou.name) {
            // Steal the return type
            let cloned_return_type = pou
                .return_type
                .clone()
                .expect("this absolutely must be present to enter this conditional block");
            pou.return_type = None;

            let location = SourceLocation::from(&cloned_return_type);

            // Construct the by reference variable used to fetch the return data
            let current_context = self
                .pou_context
                .iter()
                .find(|it| it.pou_name == pou.name)
                .expect("context is required for this action");
            let return_type_inner_type = current_context.return_type_inner_type.clone();

            let new_data_type_name = format!("__{}{}", pou.name, self.get_return_variable_name_for_pou(pou));
            let new_data_type = DataTypeDeclaration::Reference {
                referenced_type: new_data_type_name.clone(),
                location: location.clone(),
            };

            let new_user_type = UserTypeDeclaration {
                data_type: DataType::PointerType {
                    name: Some(new_data_type_name),
                    referenced_type: Box::new(return_type_inner_type.clone()),
                    auto_deref: Some(AutoDerefType::Reference),
                    type_safe: true,
                    is_function: false,
                },
                initializer: None,
                location: location.clone(),
                scope: None,
                linkage: pou.linkage,
            };

            self.new_user_types.push(new_user_type);

            // Construct the by reference variable used to return data
            let reference_variable = Variable {
                name: self.get_return_variable_name_for_pou(pou),
                data_type_declaration: new_data_type,
                initializer: None,
                address: None,
                location: location.clone(),
                is_synthetic_return_ref: true,
            };

            // If there is no input block by val
            if !pou.variable_blocks.iter().any(|it| it.is_input_by_val()) {
                // then we need to add one
                pou.variable_blocks.push(VariableBlock {
                    variables: Vec::new(),
                    kind: plc_ast::ast::VariableBlockType::Input(ArgumentProperty::ByVal),
                    constant: false,
                    retain: false,
                    linkage: plc_ast::ast::LinkageType::Internal,
                    location,
                    access: AccessModifier::Public,
                });
            }

            pou.variable_blocks.iter_mut().for_each(|block| {
                // Assumption is made that only one of these blocks exists
                if block.is_input_by_val() {
                    block.variables.insert(0, reference_variable.clone());
                }
            });
        }

        if let Some(calls) = self.get_all_pous_that_return_reference_to_for_implementation_of_pou(pou) {
            for call_context in calls {
                let call = call_context.name;
                let count = call_context.count;

                let current_context =
                    self.pou_context.iter().find(|it| it.pou_name == call).expect("this context must exist");
                let return_type_for_call = current_context.return_type.clone();
                let return_type_inner_type_for_call = current_context.return_type_inner_type.clone();
                let return_type_for_call_location = return_type_for_call.get_location().clone();

                let mut reference_variables = Vec::new();
                let mut reference_store_variables = Vec::new();

                // Construct the by reference variable used to fetch the return data
                for i in 1..(count + 1) {
                    let new_data_type_name =
                        format!("__{}{}_{i}", pou.name, self.get_return_variable_name(&call));
                    let new_data_type = DataTypeDeclaration::Reference {
                        referenced_type: new_data_type_name.clone(),
                        location: return_type_for_call_location.clone(),
                    };

                    let new_user_type = UserTypeDeclaration {
                        data_type: DataType::PointerType {
                            name: Some(new_data_type_name.clone()),
                            referenced_type: Box::new(return_type_inner_type_for_call.clone()),
                            auto_deref: Some(AutoDerefType::Reference),
                            type_safe: true,
                            is_function: false,
                        },
                        initializer: None,
                        location: return_type_for_call_location.clone(),
                        scope: None,
                        linkage: pou.linkage,
                    };

                    self.new_user_types.push(new_user_type);

                    reference_variables.push(Variable {
                        name: format!("{}_{i}", self.get_return_variable_name(&call)),
                        data_type_declaration: new_data_type.clone(),
                        initializer: None,
                        address: None,
                        location: return_type_for_call_location.clone(),
                        is_synthetic_return_ref: false,
                    });

                    reference_store_variables.push(Variable {
                        name: format!("{}_{i}", self.get_return_variable_name_store(&call)),
                        data_type_declaration: return_type_inner_type_for_call.clone(),
                        initializer: None,
                        address: None,
                        location: return_type_for_call_location.clone(),
                        is_synthetic_return_ref: false,
                    });
                }

                // If there is no input block by val
                if !pou.variable_blocks.iter().any(|it| it.is_temp()) {
                    // then we need to add one
                    pou.variable_blocks.push(VariableBlock {
                        variables: Vec::new(),
                        kind: plc_ast::ast::VariableBlockType::Temp,
                        constant: false,
                        retain: false,
                        linkage: plc_ast::ast::LinkageType::Internal,
                        location: return_type_for_call_location.clone(),
                        access: AccessModifier::Private,
                    });
                }

                pou.variable_blocks.iter_mut().for_each(|block| {
                    // Assumption is made that only one of these blocks exists
                    if block.is_temp() {
                        block.variables.append(&mut reference_variables);
                        block.variables.append(&mut reference_store_variables);
                    }
                });
            }
        }
    }

    fn visit_implementation(&mut self, implementation: &mut Implementation) {
        // Enter context
        self.current_implementation_pou_context.in_context =
            self.pou_original_return_type_is_reference_to(&implementation.name);

        implementation.walk(self);

        // Exit context
        self.current_implementation_pou_context.in_context = false;
        self.current_implementation_call_context.used_call_states = Vec::new();
    }

    fn visit_statement_list(&mut self, stmts: &mut Vec<AstNode>) {
        // Handle the implementation changes for implementations that invoke "reference to" functions
        for node in stmts {
            self.current_implementation_call_context.in_context = true;

            node.walk(self);

            if !self.current_implementation_call_context.pre_statements.is_empty() {
                let mut combined_expressions = Vec::new();
                combined_expressions.append(&mut self.current_implementation_call_context.pre_statements);
                combined_expressions.push(node.clone());

                // Need to assign a new id if we're stealing this node
                node.id = self.ids.next_id();
                node.stmt = AstStatement::ExpressionList(combined_expressions);
            }

            // Clean up
            self.current_implementation_call_context.in_context = false;
            self.current_implementation_call_context.pre_statements = Vec::new();
            self.current_implementation_call_context.value_is_used = false;
        }
    }

    fn visit_call_statement(&mut self, node: &mut AstNode) {
        // We need to split the assignment process into three statements and return a list statement
        let mut replacement_call_statement: Option<AstStatement> = None;

        if let AstStatement::CallStatement(call_statement) = &mut node.stmt {
            if self.current_implementation_call_context.in_context
                && self.call_statement_referenced_pou_is_reference_to_return(call_statement)
            {
                let call_statement_name = self
                    .annotations
                    .get(&call_statement.operator)
                    .map(|it| it.qualified_name())
                    .expect("this must have an annotation")
                    .expect("this must have a qualified name")
                    .to_string();

                let current_index = self.get_and_bump_index_for_current_call_state(call_statement);
                let return_variable_name =
                    format!("{}_{}", self.get_return_variable_name(&call_statement_name), current_index);
                let return_variable_name_store = format!(
                    "{}_{}",
                    self.get_return_variable_name_store(&call_statement_name),
                    current_index
                );

                // Construct the new parameter
                let param = AstFactory::create_member_reference(
                    AstFactory::create_identifier(
                        return_variable_name.to_string(),
                        node.location.clone(),
                        self.ids.next_id(),
                    ),
                    None,
                    self.ids.next_id(),
                );

                // Construct the temp variable assignment
                let left = AstFactory::create_member_reference(
                    AstFactory::create_identifier(
                        return_variable_name.to_string(),
                        node.location.clone(),
                        self.ids.next_id(),
                    ),
                    None,
                    self.ids.next_id(),
                );

                let right = AstFactory::create_member_reference(
                    AstFactory::create_identifier(
                        return_variable_name_store,
                        node.location.clone(),
                        self.ids.next_id(),
                    ),
                    None,
                    self.ids.next_id(),
                );

                let ref_assignment = AstFactory::create_ref_assignment(left, right, self.ids.next_id());
                self.current_implementation_call_context.pre_statements.push(ref_assignment);

                // A dispatched call already passes the instance as its first argument
                let insert_at = usize::from(matches!(
                    &call_statement.operator.stmt,
                    AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Deref, .. })
                ));

                // We edit the call statement in place
                replacement_call_statement = {
                    let mut operator = *call_statement.operator.clone();
                    let mut parameters = if let Some(expression_list) = &call_statement.parameters {
                        let expression_list = expression_list.clone();
                        match expression_list.stmt {
                            AstStatement::ExpressionList(mut expressions) => {
                                expressions.insert(insert_at.min(expressions.len()), param);
                                AstFactory::create_expression_list(
                                    expressions,
                                    node.location.clone(),
                                    self.ids.next_id(),
                                )
                            }
                            _ => AstFactory::create_expression_list(
                                if insert_at == 0 {
                                    vec![param, *expression_list]
                                } else {
                                    vec![*expression_list, param]
                                },
                                node.location.clone(),
                                self.ids.next_id(),
                            ),
                        }
                    } else {
                        AstFactory::create_expression_list(
                            vec![param],
                            node.location.clone(),
                            self.ids.next_id(),
                        )
                    };

                    // Ensure we check the operator and parameters for further possible lowering
                    operator.walk(self);
                    parameters.walk(self);

                    /* ------------
                        FIXME (anbt): We should perform this lowering at an earlier stage to simplify this code.

                        Example:
                        ```ST
                            foo(bar(baz()));

                            // Should be lowered to:
                            __baz := baz();
                            __bar := bar(__baz);
                            foo(__bar);
                        ```
                    ------------ */

                    self.current_implementation_call_context.pre_statements.push(
                        AstFactory::create_call_statement(
                            operator,
                            Some(parameters),
                            self.ids.next_id(),
                            node.location.clone(),
                        ),
                    );

                    // Return the member reference to the pointer in place of the function
                    Some(
                        AstFactory::create_member_reference(
                            AstFactory::create_identifier(
                                return_variable_name.to_string(),
                                node.location.clone(),
                                self.ids.next_id(),
                            ),
                            None,
                            self.ids.next_id(),
                        )
                        .stmt,
                    )
                };
            } else {
                // We should still walk the call statement to ensure that we catch any downstream references
                call_statement.operator.walk(self);
                if let Some(parameters) = &mut call_statement.parameters {
                    let original_value_usage = self.current_implementation_call_context.value_is_used;

                    // If we're inside of a parameter list, then the value is definitely being used
                    self.current_implementation_call_context.value_is_used = true;
                    parameters.walk(self);

                    // Exit context
                    self.current_implementation_call_context.value_is_used = original_value_usage;
                }
            }
        }

        if let Some(replacement_call_statement) = replacement_call_statement {
            node.stmt = replacement_call_statement;
        }
    }

    fn visit_ref_assignment(&mut self, node: &mut AstNode) {
        let mut replacement_statement: Option<AstStatement> = None;

        if let AstStatement::RefAssignment(assignment) = &mut node.stmt {
            if self.current_implementation_call_context.in_context
                && self.node_is_call_statement_with_referenced_pou_that_is_reference_to_return(
                    assignment.right.get_node_peeled(),
                )
            {
                self.current_implementation_call_context.value_is_used = true;
            } else if self.current_implementation_pou_context.in_context {
                if let Some(Some(name)) = self.annotations.get(&assignment.left).map(|it| it.qualified_name())
                {
                    if self.parent_pou_is_reference_to(name)
                        && self.current_statement_is_return_statement(name)
                    {
                        let return_name =
                            if let Some(parent_name) = find_parent_of_fully_qualified_variable(name) {
                                if remove_property_prefix(&de_qualify_name(&parent_name))
                                    == remove_property_prefix(&de_qualify_name(name))
                                {
                                    self.get_return_variable_name(&parent_name)
                                } else {
                                    self.get_return_variable_name(name)
                                }
                            } else {
                                self.get_return_variable_name(name)
                            };

                        let mut replacement_assignment = assignment.clone();

                        let member_reference = AstFactory::create_member_reference(
                            AstFactory::create_identifier(
                                return_name,
                                assignment.left.location.clone(),
                                self.ids.next_id(),
                            ),
                            None,
                            self.ids.next_id(),
                        );

                        replacement_assignment.left = Box::new(member_reference);
                        replacement_statement = Some(AstStatement::Assignment(replacement_assignment));
                    }
                }
            }

            assignment.left.walk(self);
            assignment.right.walk(self);
        }

        if let Some(replacement_statement) = replacement_statement {
            node.stmt = replacement_statement;
        }
    }

    fn visit_assignment(&mut self, node: &mut AstNode) {
        let mut replacement_statement: Option<AstStatement> = None;

        if let AstStatement::Assignment(assignment) = &mut node.stmt {
            if self.current_implementation_call_context.in_context
                && self.node_is_call_statement_with_referenced_pou_that_is_reference_to_return(
                    assignment.right.get_node_peeled(),
                )
            {
                self.current_implementation_call_context.value_is_used = true;
            } else if self.current_implementation_pou_context.in_context {
                if let Some(Some(name)) = self.annotations.get(&assignment.left).map(|it| it.qualified_name())
                {
                    if self.parent_pou_is_reference_to(name)
                        && self.current_statement_is_return_statement(name)
                    {
                        // Special handling for properties, we remove any return assignments (as we examine this at a property level)
                        replacement_statement = Some(AstStatement::EmptyStatement(EmptyStatement {}));
                    }
                }
            }

            assignment.left.walk(self);
            assignment.right.walk(self);
        }

        if let Some(replacement_statement) = replacement_statement {
            node.stmt = replacement_statement;
        }
    }
}

impl ReferenceToReturnLowerer {
    pub fn new(
        ids: IdProvider,
        index: Index,
        annotations: AstAnnotations,
        pou_context: Vec<ReferenceToReturnPouContext>,
        implementation_context: Vec<ReferenceToReturnImplementationContext>,
    ) -> Self {
        Self {
            ids,
            index,
            annotations,
            pou_context,
            implementation_context,
            new_user_types: Vec::new(),
            current_implementation_call_context: ReferenceToReturnImplementationCallContext::new(),
            current_implementation_pou_context: ReferenceToReturnImplementationPouContext::new(),
        }
    }

    fn pou_original_return_type_is_reference_to(&self, name: &str) -> bool {
        self.pou_context.iter().any(|it| it.pou_name == name)
    }

    fn parent_pou_is_reference_to(&self, name: &str) -> bool {
        if let Some(parent_name) = find_parent_of_fully_qualified_variable(name) {
            self.pou_original_return_type_is_reference_to(&parent_name)
        } else {
            false
        }
    }

    fn current_statement_is_return_statement(&self, name: &str) -> bool {
        let Some(variable) = self.index.find_fully_qualified_variable(name) else {
            unreachable!("this must have a variable index entry")
        };

        // Unfortunately this convoluted check is required because property returns are not explicitly decorated with this information
        variable.is_return() || {
            if let Some(parent_name) = find_parent_of_fully_qualified_variable(name) {
                // e.g:                             |Parent| fb.__get_myVariable    |Statement| fb.__get_myVariable.myVariable
                //  Dequalify Step:                 |Parent| __get_myVariable       |Statement| myVariable
                //  Remove Property Prefix Step:    |Parent| myVariable             |Statement| myVariable
                //  Equality succeeds/(fails):      This is (not) a return statement
                remove_property_prefix(&de_qualify_name(&parent_name))
                    == remove_property_prefix(&de_qualify_name(name))
            } else {
                false
            }
        }
    }

    fn get_all_pous_that_return_reference_to_for_implementation_of_pou(
        &self,
        pou: &Pou,
    ) -> Option<Vec<ReferenceToReturnImplementationContextCalls>> {
        if let Some(implementation_with_to_reference_to_pous) =
            self.implementation_context.iter().find(|it| it.implementation_name == pou.name)
        {
            return Some(
                implementation_with_to_reference_to_pous.calls_to_pous_with_reference_to_return.clone(),
            );
        }

        None
    }

    fn get_return_variable_name_for_pou(&self, pou: &Pou) -> String {
        self.get_return_variable_name(&pou.name)
    }

    fn get_return_variable_name(&self, name: &str) -> String {
        let name = name.replace(".", "_");

        if name.starts_with("__") {
            format!("{}_return_val", name)
        } else {
            format!("__{}_return_val", name)
        }
    }

    fn get_return_variable_name_store(&self, name: &str) -> String {
        format!("{}_store", self.get_return_variable_name(name))
    }

    fn node_is_call_statement_with_referenced_pou_that_is_reference_to_return(&self, node: &AstNode) -> bool {
        match &node.stmt {
            AstStatement::CallStatement(call_statement) => {
                self.call_statement_referenced_pou_is_reference_to_return(call_statement)
            }
            AstStatement::ReferenceExpr(reference_expr) => {
                if let Some(base) = &reference_expr.base {
                    return self.node_is_call_statement_with_referenced_pou_that_is_reference_to_return(base);
                }

                false
            }
            _ => false,
        }
    }

    fn call_statement_referenced_pou_is_reference_to_return(&self, call_statement: &CallStatement) -> bool {
        if let Some(Some(call_statement_name)) =
            self.annotations.get(&call_statement.operator).map(|it| it.qualified_name())
        {
            if self.pou_original_return_type_is_reference_to(call_statement_name) {
                return true;
            }
        }

        false
    }

    fn get_and_bump_index_for_current_call_state(&mut self, call_statement: &CallStatement) -> usize {
        if let Some(Some(call_statement_name)) =
            self.annotations.get(&call_statement.operator).map(|it| it.qualified_name())
        {
            if self.pou_original_return_type_is_reference_to(call_statement_name) {
                let element = self
                    .current_implementation_call_context
                    .used_call_states
                    .iter_mut()
                    .find(|it| it.name == call_statement_name);

                if let Some(element) = element {
                    element.count += 1;

                    return element.count;
                } else {
                    self.current_implementation_call_context.used_call_states.push(
                        ReferenceToReturnImplementationContextCalls {
                            name: call_statement_name.to_string(),
                            count: 1,
                        },
                    );

                    return 1;
                }
            }
        }

        unreachable!("This is being called from somewhere it shouldn't be called from!")
    }
}

fn find_parent_of_fully_qualified_variable(fully_qualified_name: &str) -> Option<String> {
    let segments: Vec<&str> = fully_qualified_name.split('.').collect();
    if segments.len() > 1 {
        // the last segment is the name, everything before ist qualifier
        // e.g. MyClass.MyMethod.x --> qualifier: "MyClass.MyMethod", name: "x"
        Some(segments.iter().take(segments.len() - 1).join("."))
    } else {
        None
    }
}

fn de_qualify_name(name: &str) -> String {
    if name.contains('.') {
        return name.rsplit(".").next().unwrap().to_string();
    }

    name.to_string()
}

fn remove_property_prefix(name: &str) -> String {
    if name.contains(PROPERTY_GET_PREFIX) {
        return name.replace(PROPERTY_GET_PREFIX, "");
    }

    if name.contains(PROPERTY_SET_PREFIX) {
        return name.replace(PROPERTY_SET_PREFIX, "");
    }

    name.to_string()
}

#[cfg(test)]
mod tests {
    use insta::assert_snapshot;
    use plc_ast::{
        ast::{ArgumentProperty, LinkageType, VariableBlockType},
        ser::AstSerializer,
    };
    use plc_driver::parse_and_annotate;
    use plc_source::SourceCode;

    #[test]
    fn reference_to_function_is_lowered_to_void_with_temporary_return() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR
                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR
                tmpVal := 11;
                refVal REF= tmpVal;
                refVal REF= referenceFunc(refVal);
                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        /*
            Lowered code:
            ```ST
            FUNCTION referenceFunc
                VAR_INPUT
                    __referenceFunc_return_val : REFERENCE TO INT;
                    in	: REFERENCE TO INT;
                END_VAR
                in := in + 1;
                __referenceFunc_return_val := in;
            END_FUNCTION

            FUNCTION main
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR
                VAR_TEMP
                    __referenceFunc_return_val : REFERENCE TO INT;
                    __referenceFunc_return_val_store : INT;
                END_VAR
                tmpVal := 11;
                refVal REF= tmpVal;
                __referenceFunc_return_val REF= __referenceFunc_return_val_store;
                referenceFunc(__referenceFunc_return_val, refVal);
                refVal REF= __referenceFunc_return_val;
                conVal := refVal;
            END_FUNCTION
            ```
        */

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let pous = &unit.pous;
        let implementations = &unit.implementations;

        // 1. Function "referenceFunc" should now have no return type after lowering
        let ref_func_pou =
            pous.iter().find(|i| i.name == "referenceFunc").expect("referenceFunc pou should exist");

        assert_eq!(ref_func_pou.return_type, None);

        // 2. Function "referenceFunc" should have a new `VAR_INPUT` variable: `__referenceFunc_return_val`
        let ref_func_var_in_out_block = ref_func_pou
            .variable_blocks
            .iter()
            .find(|p| p.kind == VariableBlockType::Input(ArgumentProperty::ByVal))
            .expect("referenceFunc inout block should exist");

        assert_snapshot!(AstSerializer::format_variable_block(ref_func_var_in_out_block, unit), @"
        VAR_INPUT
            __referenceFunc_return_val : REFERENCE TO INT;
            in : REFERENCE TO INT;
        END_VAR
        ");

        // 3. Function "referenceFunc" should now assign the return value to `__referenceFunc_return_val` as the final statement
        let ref_func_implementation = implementations
            .iter()
            .find(|i| i.name == "referenceFunc")
            .expect("referenceFunc implementation should exist");

        let ref_func_ret_statement =
            &ref_func_implementation.statements[ref_func_implementation.statements.len() - 1];
        assert_snapshot!(AstSerializer::format(ref_func_ret_statement), @"__referenceFunc_return_val := in");

        // 4. Function "main" should now have a new `VAR_TEMP` variable: `__referenceFunc_return_val`
        let main_pou = pous.iter().find(|i| i.name == "main").expect("main pou should exist");

        let main_temp_block = main_pou
            .variable_blocks
            .iter()
            .find(|p| p.kind == VariableBlockType::Temp)
            .expect("main temp block should exist");

        assert_snapshot!(AstSerializer::format_variable_block(main_temp_block, unit), @"
        VAR_TEMP
            __referenceFunc_return_val_1 : REFERENCE TO INT;
            __referenceFunc_return_val_store_1 : INT;
        END_VAR
        ");

        // 5. Function "main" should lower `refVal REF= referenceFunc(refVal);`
        // Into three statements:
        //   `__referenceFunc_return_val REF= __referenceFunc_return_val_store;`
        //   `referenceFunc(__referenceFunc_return_val, refVal);`
        //   `refVal REF= __referenceFunc_return_val;`
        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refVal);
        refVal REF= __referenceFunc_return_val_1;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_called_twice() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refA   : REFERENCE TO INT;
                    refB   : REFERENCE TO INT;
                    valA   : INT;
                    valB   : INT;
                    tmpA   : INT;
                    tmpB   : INT;
                END_VAR

                tmpA := 10;
                tmpB := 20;
                refA REF= tmpA;
                refB REF= tmpB;

                refA REF= referenceFunc(refA);
                refB REF= referenceFunc(refB);

                valA := refA;
                valB := refB;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refA__ctor(refA);
        __main_refB__ctor(refB);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        __main__referenceFunc_return_val_2__ctor(__referenceFunc_return_val_2);
        tmpA := 10;
        tmpB := 20;
        refA REF= tmpA;
        refB REF= tmpB;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refA);
        refA REF= __referenceFunc_return_val_1;
        __referenceFunc_return_val_2 REF= __referenceFunc_return_val_store_2;
        referenceFunc(__referenceFunc_return_val_2, refB);
        refB REF= __referenceFunc_return_val_2;
        valA := refA;
        valB := refB;
        ");
    }

    #[test]
    fn reference_to_return_inside_case() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                    sel    : INT := 1;
                END_VAR

                tmpVal := 10;
                refVal REF= tmpVal;

                CASE sel OF
                    1:
                        refVal REF= referenceFunc(refVal);
                    2:
                        tmpVal := 99;
                END_CASE;

                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        sel := 1;
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 10;
        refVal REF= tmpVal;
        CASE sel OF
            1:
                __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
                referenceFunc(__referenceFunc_return_val_1, refVal);
                refVal REF= __referenceFunc_return_val_1;
            2:
                tmpVal := 99
        END_CASE;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_inside_for_loop() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                    i      : INT;
                END_VAR

                tmpVal := 0;
                refVal REF= tmpVal;

                FOR i := 1 TO 5 DO
                    refVal REF= referenceFunc(refVal);
                END_FOR;

                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 0;
        refVal REF= tmpVal;
        alloca __ran_once_0: BOOL;
        alloca __is_incrementing_0: BOOL;
        alloca __next_0: LINT;
        i := 1;
        __is_incrementing_0 := TRUE;
        WHILE TRUE DO
            __next_0 := i
            IF __ran_once_0 THEN
                __next_0 := __next_0 + 1
                i := __next_0
            END_IF
            __ran_once_0 := TRUE
            IF __is_incrementing_0 THEN
                IF __next_0 > 5 THEN
                    EXIT;
                END_IF
            ELSE
                IF __next_0 < 5 THEN
                    EXIT;
                END_IF
            END_IF
            __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
            referenceFunc(__referenceFunc_return_val_1, refVal);
            refVal REF= __referenceFunc_return_val_1;
        END_WHILE;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_inside_if() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                    flag   : BOOL := TRUE;
                END_VAR

                tmpVal := 11;
                refVal REF= tmpVal;

                IF flag THEN
                    refVal REF= referenceFunc(refVal);
                END_IF;

                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        flag := TRUE;
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        IF flag THEN
            __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
            referenceFunc(__referenceFunc_return_val_1, refVal);
            refVal REF= __referenceFunc_return_val_1;
        END_IF;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_inside_while_loop() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 0;
                refVal REF= tmpVal;

                WHILE tmpVal < 3 DO
                    refVal REF= referenceFunc(refVal);
                END_WHILE;

                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 0;
        refVal REF= tmpVal;
        WHILE TRUE DO
            IF NOT tmpVal < 3 THEN
                EXIT;
            END_IF
            __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
            referenceFunc(__referenceFunc_return_val_1, refVal);
            refVal REF= __referenceFunc_return_val_1;
        END_WHILE;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_multiple_different_functions() {
        let src: SourceCode = r#"
            FUNCTION addOne : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                addOne REF= in;
            END_FUNCTION

            FUNCTION doubleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 2;
                doubleIt REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 5;
                refVal REF= tmpVal;
                refVal REF= addOne(refVal);
                refVal REF= doubleIt(refVal);
                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__addOne_return_val_1__ctor(__addOne_return_val_1);
        __main__doubleIt_return_val_1__ctor(__doubleIt_return_val_1);
        tmpVal := 5;
        refVal REF= tmpVal;
        __addOne_return_val_1 REF= __addOne_return_val_store_1;
        addOne(__addOne_return_val_1, refVal);
        refVal REF= __addOne_return_val_1;
        __doubleIt_return_val_1 REF= __doubleIt_return_val_store_1;
        doubleIt(__doubleIt_return_val_1, refVal);
        refVal REF= __doubleIt_return_val_1;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_nested_call() {
        let src: SourceCode = r#"
            FUNCTION addOne : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                addOne REF= in;
            END_FUNCTION

            FUNCTION doubleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 2;
                doubleIt REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 5;
                refVal REF= tmpVal;
                refVal REF= doubleIt(addOne(refVal));
                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__doubleIt_return_val_1__ctor(__doubleIt_return_val_1);
        __main__addOne_return_val_1__ctor(__addOne_return_val_1);
        tmpVal := 5;
        refVal REF= tmpVal;
        __doubleIt_return_val_1 REF= __doubleIt_return_val_store_1;
        __addOne_return_val_1 REF= __addOne_return_val_store_1;
        addOne(__addOne_return_val_1, refVal);
        doubleIt(__doubleIt_return_val_1, __addOne_return_val_1);
        refVal REF= __doubleIt_return_val_1;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_double_nested_call() {
        let src: SourceCode = r#"
            FUNCTION addOne : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                addOne REF= in;
            END_FUNCTION

            FUNCTION doubleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 2;
                doubleIt REF= in;
            END_FUNCTION

            FUNCTION tripleIt : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in * 3;
                tripleIt REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 5;
                refVal REF= tmpVal;
                refVal REF= tripleIt(doubleIt(addOne(refVal)));
                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__tripleIt_return_val_1__ctor(__tripleIt_return_val_1);
        __main__doubleIt_return_val_1__ctor(__doubleIt_return_val_1);
        __main__addOne_return_val_1__ctor(__addOne_return_val_1);
        tmpVal := 5;
        refVal REF= tmpVal;
        __tripleIt_return_val_1 REF= __tripleIt_return_val_store_1;
        __doubleIt_return_val_1 REF= __doubleIt_return_val_store_1;
        __addOne_return_val_1 REF= __addOne_return_val_store_1;
        addOne(__addOne_return_val_1, refVal);
        doubleIt(__doubleIt_return_val_1, __addOne_return_val_1);
        tripleIt(__tripleIt_return_val_1, __doubleIt_return_val_1);
        refVal REF= __tripleIt_return_val_1;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_not_last_statement() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR
                VAR
                    dummy : INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
                dummy := 0; // this is the last statement, so the REF= above won't be lowered
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 11;
                refVal REF= tmpVal;
                refVal REF= referenceFunc(refVal);
                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refVal);
        refVal REF= __referenceFunc_return_val_1;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_return_standalone_call() {
        let src: SourceCode = r#"
            FUNCTION referenceFunc : REFERENCE TO INT
                VAR_INPUT
                    in	: REFERENCE TO INT;
                END_VAR

                in := in + 1;
                referenceFunc REF= in;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    refVal : REFERENCE TO INT;
                    conVal : INT;
                    tmpVal : INT;
                END_VAR

                tmpVal := 11;
                refVal REF= tmpVal;

                // Call without capturing the return - should still compile & run with the
                // rewritten void signature (the side effect on `in` still matters)
                referenceFunc(refVal);

                conVal := refVal;
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let main_implementation =
            implementations.iter().find(|i| i.name == "main").expect("main implementation should exist");

        let ref_eq_call_func_statement = &main_implementation.statements;
        assert_snapshot!(AstSerializer::format_nodes(ref_eq_call_func_statement), @"
        __main_refVal__ctor(refVal);
        __main__referenceFunc_return_val_1__ctor(__referenceFunc_return_val_1);
        tmpVal := 11;
        refVal REF= tmpVal;
        __referenceFunc_return_val_1 REF= __referenceFunc_return_val_store_1;
        referenceFunc(__referenceFunc_return_val_1, refVal);
        __referenceFunc_return_val_1;
        conVal := refVal;
        ");
    }

    #[test]
    fn reference_to_property_is_lowered_to_void_with_temporary_return() {
        let src: SourceCode = r#"
            PROGRAM test
            VAR
                fb : fb;
                y : INT;
            END_VAR

            y := fb.myStructuredVar.x;

            END_PROGRAM
            FUNCTION_BLOCK fb
            VAR
                _myStructuredVar : structuredTypeOrFb;
            END_VAR

            PROPERTY_GET myStructuredVar : REFERENCE TO structuredTypeOrFb
                myStructuredVar REF= _myStructuredVar;
            END_PROPERTY

            END_FUNCTION_BLOCK

            TYPE structuredTypeOrFb :
                STRUCT
                    x	: INT := 42;
                END_STRUCT
            END_TYPE
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let pous = &unit.pous;
        let implementations = &unit.implementations;

        let method = pous
            .iter()
            .find(|i| i.name == "fb.__get_myStructuredVar")
            .expect("__get_myStructuredVar pou should exist");

        assert_eq!(method.return_type, None);

        let input_block = method
            .variable_blocks
            .iter()
            .find(|p| p.kind == VariableBlockType::Input(ArgumentProperty::ByVal))
            .expect("__get_myStructuredVar inout block should exist");

        assert_snapshot!(AstSerializer::format_variable_block(input_block, unit), @"
        VAR_INPUT
            __fb___get_myStructuredVar_return_val : REFERENCE TO structuredTypeOrFb;
        END_VAR
        ");

        let implementation = implementations
            .iter()
            .find(|i| i.name == "fb.__get_myStructuredVar")
            .expect("__get_myStructuredVar implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&implementation.statements), @"
        __fb.__get_myStructuredVar_myStructuredVar__ctor(myStructuredVar);
        __fb___get_myStructuredVar_return_val := _myStructuredVar;
        ");

        let test_method = pous.iter().find(|i| i.name == "test").expect("test pou should exist");

        let test_temp_block = test_method
            .variable_blocks
            .iter()
            .find(|p| p.kind == VariableBlockType::Temp)
            .expect("test temp block should exist");

        assert_snapshot!(AstSerializer::format_variable_block(test_temp_block, unit), @"
        VAR_TEMP
            __fb___get_myStructuredVar_return_val_1 : REFERENCE TO structuredTypeOrFb;
            __fb___get_myStructuredVar_return_val_store_1 : structuredTypeOrFb;
        END_VAR
        ");

        let test_implementation =
            implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb___get_myStructuredVar_return_val_1__ctor(__fb___get_myStructuredVar_return_val_1);
        structuredTypeOrFb__ctor(__fb___get_myStructuredVar_return_val_store_1);
        __fb___get_myStructuredVar_return_val_1 REF= __fb___get_myStructuredVar_return_val_store_1;
        fb.__get_myStructuredVar(__fb___get_myStructuredVar_return_val_1);
        y := __fb___get_myStructuredVar_return_val_1.x;
        ");
    }

    #[test]
    fn reference_to_property_is_lowered_to_void_with_temporary_return_inside_call() {
        let src: SourceCode = r#"
            {external}
            FUNCTION printf : DINT
            VAR_IN_OUT
                format: STRING;
            END_VAR
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM test
            VAR
                fb : fb;
                tempStruct_store : structuredTypeOrFb;
                tempStruct : REFERENCE TO structuredTypeOrFb;
            END_VAR

            tempStruct REF= tempStruct_store;
            tempStruct.x := 51;

            fb.myStructuredVar := tempStruct;
            printf('%d$N', fb.myStructuredVar.x);

            END_PROGRAM
            FUNCTION_BLOCK fb
            VAR
                _myStructuredVar : structuredTypeOrFb;
            END_VAR

            PROPERTY_GET myStructuredVar : REFERENCE TO structuredTypeOrFb
                myStructuredVar REF= _myStructuredVar;
            END_PROPERTY

            PROPERTY_SET myStructuredVar : REFERENCE TO structuredTypeOrFb
                _myStructuredVar := myStructuredVar;
            END_PROPERTY

            END_FUNCTION_BLOCK

            TYPE structuredTypeOrFb :
                STRUCT
                    x	: INT := 42;
                END_STRUCT
            END_TYPE
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;

        let set_implementation = implementations
            .iter()
            .find(|i| i.name == "fb.__set_myStructuredVar")
            .expect("fb.__set_myStructuredVar implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&set_implementation.statements), @"_myStructuredVar := myStructuredVar;");

        let get_implementation = implementations
            .iter()
            .find(|i| i.name == "fb.__get_myStructuredVar")
            .expect("fb.__get_myStructuredVar implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&get_implementation.statements), @"
        __fb.__get_myStructuredVar_myStructuredVar__ctor(myStructuredVar);
        __fb___get_myStructuredVar_return_val := _myStructuredVar;
        ");

        let test_implementation =
            implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb___get_myStructuredVar_return_val_1__ctor(__fb___get_myStructuredVar_return_val_1);
        structuredTypeOrFb__ctor(__fb___get_myStructuredVar_return_val_store_1);
        tempStruct REF= tempStruct_store;
        tempStruct.x := 51;
        fb.__set_myStructuredVar(tempStruct);
        __fb___get_myStructuredVar_return_val_1 REF= __fb___get_myStructuredVar_return_val_store_1;
        fb.__get_myStructuredVar(__fb___get_myStructuredVar_return_val_1);
        printf('%d
        ', __fb___get_myStructuredVar_return_val_1.x);
        ");
    }

    #[test]
    fn reference_to_property_is_lowered_to_void_with_temporary_return_inside_call_if_chained() {
        let src: SourceCode = r#"
            {external}
            FUNCTION printf : DINT
            VAR_IN_OUT
                format: STRING;
            END_VAR
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM test
            VAR
                fb : fb;
                y : INT;
                tempStruct_store : structuredTypeOrFb;
                tempStruct2_store : structuredTypeOrFb2;
                tempStruct : REFERENCE TO structuredTypeOrFb;
            END_VAR

            y := 51;
            tempStruct2_store.x REF= y;
            tempStruct_store.subType REF= tempStruct2_store;
            tempStruct REF= tempStruct_store;

            fb.myStructuredVar := tempStruct;
            printf('%d$N', fb.myStructuredVar.subType.x);

            END_PROGRAM
            FUNCTION_BLOCK fb
            VAR
                _myStructuredVar : structuredTypeOrFb;
            END_VAR

            PROPERTY_GET myStructuredVar : REFERENCE TO structuredTypeOrFb
                myStructuredVar REF= _myStructuredVar;
            END_PROPERTY

            PROPERTY_SET myStructuredVar : REFERENCE TO structuredTypeOrFb
                _myStructuredVar := myStructuredVar;
            END_PROPERTY

            END_FUNCTION_BLOCK

            TYPE structuredTypeOrFb :
                STRUCT
                    subType	: REFERENCE TO structuredTypeOrFb2;
                END_STRUCT
            END_TYPE

            TYPE structuredTypeOrFb2 :
                STRUCT
                    x : REFERENCE TO INT;
                END_STRUCT
            END_TYPE
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;
        let test_implementation =
            implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb___get_myStructuredVar_return_val_1__ctor(__fb___get_myStructuredVar_return_val_1);
        structuredTypeOrFb__ctor(__fb___get_myStructuredVar_return_val_store_1);
        y := 51;
        tempStruct2_store.x REF= y;
        tempStruct_store.subType REF= tempStruct2_store;
        tempStruct REF= tempStruct_store;
        fb.__set_myStructuredVar(tempStruct);
        __fb___get_myStructuredVar_return_val_1 REF= __fb___get_myStructuredVar_return_val_store_1;
        fb.__get_myStructuredVar(__fb___get_myStructuredVar_return_val_1);
        printf('%d
        ', __fb___get_myStructuredVar_return_val_1.subType.x);
        ");
    }

    #[test]
    fn reference_to_property_is_lowered_to_void_with_temporary_return_correctly_with_colliding_methods() {
        let src: SourceCode = r#"
            {external}
            FUNCTION printf : DINT
            VAR_IN_OUT
                format: STRING;
            END_VAR
            VAR_INPUT
                args: ...;
            END_VAR
            END_FUNCTION

            PROGRAM test
                VAR
                    fb1 : fb1;
                    fb1_value_store : INT;

                    fb2 : fb2;
                    fb2_value_store : STRING;
                END_VAR

                fb1_value_store := 51;
                fb1.value := fb1_value_store;

                fb2_value_store := 'Hello';
                fb2.value := fb2_value_store;

                // CHECK: FB1-Value: 51
                printf('FB1-Value: %d$N', fb1.value);

                // CHECK: FB2-Value: Hello
                printf('FB2-Value: %d$N', fb2.value);
            END_PROGRAM

            // Integer Container
            FUNCTION_BLOCK fb1
                VAR
                    _value	: INT;
                END_VAR

                PROPERTY_GET value : REFERENCE TO INT
                    value REF= _value;
                END_PROPERTY

                PROPERTY_SET value : REFERENCE TO INT
                    _value := value;
                END_PROPERTY
            END_FUNCTION_BLOCK

            // String Container
            FUNCTION_BLOCK fb2
                VAR
                    _value	: STRING;
                END_VAR

                PROPERTY_GET value : REFERENCE TO STRING
                    value REF= _value;
                END_PROPERTY

                PROPERTY_SET value : REFERENCE TO STRING
                    _value := value;
                END_PROPERTY
            END_FUNCTION_BLOCK
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let implementations = &unit.implementations;
        let test_implementation =
            implementations.iter().find(|i| i.name == "test").expect("test implementation should exist");

        assert_snapshot!(AstSerializer::format_nodes(&test_implementation.statements), @"
        __test__fb1___get_value_return_val_1__ctor(__fb1___get_value_return_val_1);
        __test__fb2___get_value_return_val_1__ctor(__fb2___get_value_return_val_1);
        fb1_value_store := 51;
        fb1.__set_value(fb1_value_store);
        fb2_value_store := 'Hello';
        fb2.__set_value(fb2_value_store);
        __fb1___get_value_return_val_1 REF= __fb1___get_value_return_val_store_1;
        fb1.__get_value(__fb1___get_value_return_val_1);
        printf('FB1-Value: %d
        ', __fb1___get_value_return_val_1);
        __fb2___get_value_return_val_1 REF= __fb2___get_value_return_val_store_1;
        fb2.__get_value(__fb2___get_value_return_val_1);
        printf('FB2-Value: %d
        ', __fb2___get_value_return_val_1);
        ");
    }

    #[test]
    fn generated_return_types_take_the_linkage_of_their_pou() {
        let src: SourceCode = r#"
            {external}
            FUNCTION externalFunc : REFERENCE TO INT
                VAR_INPUT
                    in : REFERENCE TO INT;
                END_VAR
            END_FUNCTION

            FUNCTION main
                VAR
                    refVal : REFERENCE TO INT;
                END_VAR
                refVal REF= externalFunc(refVal);
            END_FUNCTION
            "#
        .into();

        let (_, project) = parse_and_annotate("test", vec![src]).expect("must parse and annotation");
        let unit = &project.units[0].get_unit();
        let linkage_of = |name: &str| {
            unit.user_types
                .iter()
                .find(|it| it.data_type.get_name() == Some(name))
                .map(|it| it.linkage)
                .expect("generated type should exist")
        };

        assert_eq!(linkage_of("__externalFunc__externalFunc_return_val"), LinkageType::External);
        assert_eq!(linkage_of("__main__externalFunc_return_val_1"), LinkageType::Internal);
    }
}
