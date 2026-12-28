//! The initializer lowering module generates constructor functions (`__ctor`) for every
//! user-defined type and POU in a compilation unit. It traverses the AST to collect
//! initialization logic and injects it as new POU definitions before code generation.
//!
//! ## Constructor generation
//!
//! - Every user-defined type and stateful POU gets a constructor named `<TypeName>__ctor`.
//!   The constructor body contains assignments for fields with initializers and calls to
//!   nested type constructors.
//! - For types defined in other compilation units (sibling files, included or external units),
//!   constructor calls are emitted but no constructor POU is generated — codegen and the
//!   linker resolve the actual definition.
//!
//! ## Global initialization
//!
//! - Global variables are initialized in a per-module function called `__unit_<name>__ctor`,
//!   registered via LLVM's `.init_array` for automatic execution at startup.
//!
//! ## Stateless POUs
//!
//! - Functions and methods do not have persistent state. Their local variables are initialized
//!   on each call via a "stack constructor" that is prepended to the function body.
//!
//! ## Linkage behavior
//!
//! - **Included** (`-i`) types come from pre-built libraries. Their constructors are generated
//!   when the library itself is compiled, so this module only emits a declaration (`Body::External`)
//!   for them — never a definition.
//! - **External** types are defined in the same project but written in a different language (e.g. C).
//!   By default they get `Body::External` (declared). With `--generate-external-constructors`,
//!   the compiler generates constructor definitions for them as well.
//! - **Built-in** types have no constructor: none is generated and none is called.
//! - External variables are not re-initialized; they are assumed to be initialized externally.
//!
//! ## User-defined constructors
//!
//! - Stateful POUs may define an `FB_INIT` method that is called after the generated
//!   constructor body, acting as a user-defined initialization hook.

use std::rc::Rc;

use crate::{
    expressions::find_instance_reads,
    helper::{
        create_assignment, create_assignment_with_index, create_assignments_from_initializer_with_index,
        create_call_statement, create_member_reference, create_ref_assignment,
        create_ref_assignment_with_index, extract_ref_call_argument, get_unit_name, new_constructor,
        new_unit_constructor,
    },
    loops::helper as loop_helper,
};
use plc_ast::{
    ast::{
        Assignment, AstFactory, AstNode, AstStatement, AutoDerefType, CompilationUnit, DataType,
        DataTypeDeclaration, LinkageType, Operator, PouType, Variable, VariableBlockType,
    },
    literals::AstLiteral,
    provider::IdProvider,
    visitor::{AstVisitor, Walker},
};
use plc_diagnostics::diagnostics::Diagnostic;
use plc_index::{
    index::{const_expressions::ConstId, FxIndexMap, Index},
    typesystem::DataTypeInformation,
};
use plc_resolver::AnnotationMap;
use plc_source::source_location::SourceLocation;

#[derive(Debug, Clone)]
pub enum Body {
    Internal(Vec<AstNode>),
    External(Vec<AstNode>),
    /// Sentinel: no constructor will be generated for this type (generic, VLA, built-in).
    /// Inserted during pre-registration so that `apply_initialization` silently skips these entries.
    None,
}

#[derive(Debug)]
pub struct Initializer {
    pub id_provider: IdProvider,
    pub index: Option<Rc<Index>>,
    /// Stateful constructor per POU/struct
    pub constructors: FxIndexMap<String, Body>,
    /// User defined constructor names per POU/datatype
    pub user_defined_constructors: FxIndexMap<String, String>,
    /// Constructors for temp and stack variables per POU
    pub stack_constructor: FxIndexMap<String, Body>,
    /// Global constructor statements
    pub global_constructor: Vec<AstNode>,
    /// Current context during AST traversal
    context: Context,
    /// Flag to mark external functions for generation
    generate_externals: bool,
}

#[derive(Default, Debug)]
struct Context {
    current_pou: Option<String>,
    current_datatype: Option<String>,
    current_variable_block: Option<VariableBlockType>,
}

impl Context {
    fn enter_pou(&mut self, pou: &str) {
        self.current_pou = Some(pou.to_string());
    }
    fn exit_pou(&mut self) {
        self.current_pou = None;
    }
    fn enter_datatype(&mut self, datatype: &str) {
        self.current_datatype = Some(datatype.to_string());
    }
    fn exit_datatype(&mut self) {
        self.current_datatype = None;
    }
    fn enter_variable_block(&mut self, block: &plc_ast::ast::VariableBlock) {
        self.current_variable_block = Some(block.kind);
    }
    fn exit_variable_block(&mut self) {
        self.current_variable_block = None;
    }
}

impl AstVisitor for Initializer {
    /// Generates the constructor body for a POU. For stateful POUs (programs, function blocks,
    /// classes) this includes base class ctor calls, member ctor calls, vtable assignment, and
    /// user-defined `FB_INIT` hooks. For programs, also registers a call in the global constructor.
    /// For stateless POUs with a struct return type, adds a ctor call to the stack constructor.
    fn visit_pou(&mut self, pou: &plc_ast::ast::Pou) {
        self.context.enter_pou(pou.name.as_str());
        if pou.is_stateful() {
            self.user_defined_constructors.insert(pou.name.clone(), "FB_INIT".to_string());
        }
        // Skip generic POUs
        if pou.is_generic() {
            self.constructors.insert(pou.name.clone(), Body::None);
            self.context.exit_pou();
            return;
        }
        if pou.linkage == plc_ast::ast::LinkageType::BuiltIn {
            self.constructors.insert(pou.name.clone(), Body::None);
            self.context.exit_pou();
            return;
        }

        let constructor_body = self.constructor_body_for_linkage(pou.linkage);
        if pou.is_stateful() {
            self.constructors.insert(pou.name.clone(), constructor_body.clone());
        }
        self.stack_constructor.insert(pou.name.clone(), constructor_body);
        // If the POU has a base class, call the base constructor first
        if let Some(super_class) = &pou.super_class {
            let base_ctor_call =
                self.create_ctor_call(&super_class.name, &format!("__{}", super_class.name), Some("self"));
            self.add_to_current_constructor(vec![base_ctor_call]);
        }
        pou.walk(self);
        // If the POU is a function block or a class, add an assignment to the vtable
        if pou.is_function_block() || pou.is_class() {
            let rhs = create_call_statement(
                "ADR",
                &format!("__vtable_{}_instance", pou.name),
                None,
                self.id_provider.clone(),
                &SourceLocation::internal(),
            );
            let vtable_assignment =
                create_assignment("__vtable", Some("self"), &rhs, self.id_provider.clone());
            self.add_to_current_constructor(vec![vtable_assignment]);
        }
        // call the user defined constructor here
        if let Some(user_defined_ctor_call) = self.get_user_defined_constructor_call(&pou.name, "self") {
            self.add_to_current_constructor(vec![user_defined_ctor_call]);
        }
        // If a program, add a constructor call to the global variables
        if pou.is_program() {
            let call = self.create_ctor_call(&pou.name, pou.get_return_name(), None);
            self.global_constructor.push(call);
        }
        // If a stateless POU with a named return type, add constructor call for the return value
        if !pou.is_stateful() {
            if let Some(return_type) = &pou.return_type {
                if let Some(return_type_name) = return_type.get_name() {
                    let has_constructor = self.constructors.contains_key(return_type_name)
                        || self
                            .index
                            .as_ref()
                            .and_then(|idx| idx.find_type(return_type_name))
                            .is_some_and(|dt| !dt.linkage.is_built_in());
                    if has_constructor {
                        let call = self.create_ctor_call(return_type_name, pou.get_return_name(), None);
                        self.add_to_current_stack_constructor(vec![call]);
                    }
                }
            }
        }
        self.context.exit_pou();
    }

    /// Property variable blocks belong to the lowered getter/setter method POUs, not to the
    /// parent FB. Skip them here to avoid generating spurious `self.<local>` initializers in the
    /// FB constructor.
    fn visit_property(&mut self, _property: &plc_ast::ast::PropertyBlock) {}

    fn visit_variable_block(&mut self, block: &plc_ast::ast::VariableBlock) {
        if block.constant {
            return;
        }
        // Included global variables are always initialized by their owning library.
        // External globals are initialized by their owning module unless
        // `generate_externals` is set.
        if block.kind.is_global() {
            if block.linkage == LinkageType::Include {
                return;
            }
            if block.linkage == LinkageType::External && !self.generate_externals {
                return;
            }
        }
        self.context.enter_variable_block(block);
        block.walk(self);
        self.context.exit_variable_block();
    }

    fn visit_config_variable(&mut self, config_variable: &plc_ast::ast::ConfigVariable) {
        // VAR_CONFIG entries create assignments from the variable reference to its hardware address
        // For example: prog.instance1.foo := %IX1.2.1
        // These assignments are added to the global constructor
        let assignment = AstFactory::create_assignment(
            config_variable.reference.clone(),
            config_variable.address.clone(),
            self.id_provider.next_id(),
        );
        self.global_constructor.push(assignment);
    }

    /// Processes a single variable declaration, generating constructor calls for member types
    /// and lowering initializer expressions into the appropriate constructor body.
    fn visit_variable(&mut self, variable: &plc_ast::ast::Variable) {
        let index = self.index.as_ref().expect("index is set at this stage");
        let variable_block_type =
            self.context.current_variable_block.expect("variable block is set at this stage");
        if is_injected_base_member(variable, self.context.current_pou.as_deref(), index) {
            return;
        }
        // Find if the parent is stateful
        let is_stateful = if let Some(pou_name) = &self.context.current_pou {
            index.find_pou(pou_name).is_some_and(|it| it.is_stateful())
        } else {
            true
        };
        let mut stmts = vec![];
        let base = Self::get_base_ident(&variable_block_type, is_stateful);
        let is_vla = variable
            .data_type_declaration
            .get_referenced_type()
            .is_some_and(|it| index.get_type_information_or_void(it).is_vla());
        if !variable_block_type.is_inout() && !is_vla {
            if let Some(constructor) = variable
                .data_type_declaration
                .get_referenced_type()
                .and_then(|it| self.get_constructor_call(it, base, variable.get_name()))
            {
                stmts.push(constructor);
            }
        }
        // Determine if we need to create an initializer
        // For alias/reference variables (AT x), if there's no explicit initializer, we use the AT target (address)
        // BUT only if the address is a simple identifier (not a hardware address like %I* or %QX1.2.1)
        let folded_initializer = variable
            .initializer
            .as_ref()
            .and_then(|it| self.folded_array_initializer(it, self.initial_value_id(variable.get_name())));
        let initializer_to_use = if folded_initializer.is_some() {
            folded_initializer.as_ref()
        } else if variable.initializer.is_some() {
            variable.initializer.as_ref()
        } else if is_alias_or_reference_variable(variable, index)
            && variable.address.as_ref().is_some_and(is_simple_identifier_address)
        {
            // For alias/reference variables with simple identifier AT targets, use the address as implicit initializer
            variable.address.as_ref()
        } else {
            None
        };

        if let Some(initializer) = initializer_to_use {
            // Qualify the initializer with the POU name if needed
            let initializer = if let Some(initializer_name) = initializer.get_flat_reference_name() {
                if let Some(pou_name) = self.context.current_pou.as_ref() {
                    if self.index.as_ref().unwrap().find_member(pou_name, initializer_name).is_some() {
                        let base_ref =
                            base.map(|it| create_member_reference(it, self.id_provider.clone(), None));
                        create_member_reference(initializer_name, self.id_provider.clone(), base_ref)
                    } else {
                        initializer.to_owned()
                    }
                } else {
                    initializer.to_owned()
                }
            } else {
                initializer.to_owned()
            };
            // For alias variables (AT syntax) and REFERENCE TO variables, we need REF= assignment
            // to properly set up the reference/alias relationship
            let init_policy = InitLoweringPolicy::for_variable(variable, &initializer, index);
            match init_policy {
                InitLoweringPolicy::RefAssign(ref_rhs) => {
                    let assignment = create_ref_assignment_with_index(
                        variable.get_name(),
                        base,
                        &ref_rhs,
                        self.id_provider.clone(),
                        self.index.as_ref().map(|idx| idx.as_ref()),
                        self.context.current_pou.as_deref(),
                    );
                    stmts.push(assignment);
                }
                InitLoweringPolicy::StructDecompose => {
                    let decomposed = create_assignments_from_initializer_with_index(
                        variable.get_name(),
                        base,
                        &Some(initializer.clone()),
                        self.id_provider.clone(),
                        self.index.as_ref().map(|idx| idx.as_ref()),
                        self.context.current_pou.as_deref(),
                    );
                    stmts.extend(decomposed);
                }
                InitLoweringPolicy::DirectAssign => {
                    let assignment = create_assignment_with_index(
                        variable.get_name(),
                        base,
                        &initializer,
                        self.id_provider.clone(),
                        self.index.as_ref().map(|idx| idx.as_ref()),
                        self.context.current_pou.as_deref(),
                    );
                    stmts.push(assignment);
                }
            }
        }
        if Self::is_stack_variable(&variable_block_type, is_stateful) || variable_block_type.is_inout() {
            self.add_to_current_stack_constructor(stmts);
        } else {
            self.add_to_current_constructor(stmts);
        }
    }

    /// Generates the constructor body for a user-defined type. Handles alias types (typedef
    /// chains) by calling the parent type's constructor, and struct types by delegating to
    /// `visit_data_type`. Also lowers any explicit initializer into an assignment; an enum
    /// without one assigns its default variant instead.
    fn visit_user_type_declaration(&mut self, user_type: &plc_ast::ast::UserTypeDeclaration) {
        let name = user_type.data_type.get_name().expect("name is set at this stage");
        self.context.enter_datatype(name);
        // Generic and VLA types don't need constructors. We register Body::None so that
        // apply_initialization skips POU generation for them (see Body::None => {}).
        // Built-in types are not registered at all, so no constructor calls are created for them.
        if user_type.data_type.is_generic() {
            self.constructors.insert(name.to_string(), Body::None);
            self.context.exit_datatype();
            return;
        }
        let index = self.index.as_ref().expect("index is set at this stage");
        if index.get_type_information_or_void(name).is_vla() {
            self.constructors.insert(name.to_string(), Body::None);
            self.context.exit_datatype();
            return;
        }
        if user_type.linkage == plc_ast::ast::LinkageType::BuiltIn {
            self.context.exit_datatype();
            return;
        }

        let constructor_body = self.constructor_body_for_linkage(user_type.linkage);
        self.constructors.insert(name.to_string(), constructor_body);

        // For alias types (typedefs), call the parent type's constructor first
        // This handles typedef chains like: mysubtype2 -> mysubtype -> mytypedefstruct
        if let DataType::SubRangeType { referenced_type, bounds: None, .. } = &user_type.data_type {
            // This is a typedef (alias) without bounds - call the parent constructor
            let has_parent_ctor = self.constructors.contains_key(referenced_type)
                || index.find_type(referenced_type).is_some_and(|dt| !dt.linkage.is_built_in());
            if has_parent_ctor {
                let parent_ctor_call = self.create_ctor_call(referenced_type, "self", None);
                self.add_to_current_constructor(vec![parent_ctor_call]);
            }
        }

        self.visit_data_type(&user_type.data_type);
        let mut stmts = vec![];
        // Explicitly add the initializer call here
        if let Some(initializer) = &user_type.initializer {
            let const_id =
                self.index.as_ref().and_then(|idx| idx.find_type(name)).and_then(|dt| dt.initial_value);
            let folded_initializer = self.folded_array_initializer(initializer, const_id);
            let initializer = folded_initializer.as_ref().unwrap_or(initializer);
            let assignment = create_assignment("self", None, initializer, self.id_provider.clone());
            stmts.push(assignment);
        } else if let Some(default_variant) = self.enum_default_variant(name) {
            stmts.push(create_assignment("self", None, &default_variant, self.id_provider.clone()));
        }
        self.add_to_current_constructor(stmts);
        self.context.exit_datatype();
    }

    /// Processes a struct data type's fields, generating constructor calls for fields whose
    /// types have constructors, and lowering field initializers into assignments.
    /// For array types, generates a loop calling the element type's constructor on every
    /// element so that defaults, vtable pointers, and `FB_INIT` reach each array element.
    fn visit_data_type(&mut self, data_type: &plc_ast::ast::DataType) {
        if let plc_ast::ast::DataType::ArrayType { referenced_type, is_variable_length: false, .. } =
            data_type
        {
            let index = self.index.as_ref().expect("index is set at this stage");

            // Only arrays of types with constructors need per-element construction.
            let Some(element_type) = referenced_type.get_referenced_type() else { return };
            let has_constructor = self.constructors.contains_key(element_type)
                || index
                    .find_type(element_type)
                    .is_some_and(|dt| !dt.linkage.is_built_in() && !dt.is_interface());
            if !has_constructor {
                return;
            }

            let Some(array_type) = self.context.current_datatype.clone() else { return };
            if let Some(ctor_loop) = self.create_element_ctor_loop(&array_type, element_type) {
                self.add_to_current_constructor(ctor_loop);
            }
        }
        if let plc_ast::ast::DataType::StructType { variables, .. } = data_type {
            let index = self.index.as_ref().expect("index is set at this stage");
            let mut constructor = vec![];
            for variable in variables.iter() {
                // First, check if the field's type has a constructor and generate a call if needed
                if let Some(type_name) = variable.data_type_declaration.get_referenced_type() {
                    let has_constructor = self.constructors.contains_key(type_name)
                        || index.find_type(type_name).is_some_and(|dt| !dt.linkage.is_built_in());
                    if has_constructor {
                        constructor.push(self.create_ctor_call(type_name, variable.get_name(), Some("self")));
                    }
                }

                let folded_initializer = variable.initializer.as_ref().and_then(|it| {
                    self.folded_array_initializer(it, self.initial_value_id(variable.get_name()))
                });
                if let Some(initializer) = folded_initializer.as_ref().or(variable.initializer.as_ref()) {
                    let init_policy = InitLoweringPolicy::for_struct_field(variable, initializer, index);
                    match init_policy {
                        InitLoweringPolicy::RefAssign(ref_rhs) => {
                            let assignment = create_ref_assignment(
                                variable.get_name(),
                                Some("self"),
                                &ref_rhs,
                                self.id_provider.clone(),
                            );
                            constructor.push(assignment);
                        }
                        InitLoweringPolicy::StructDecompose => {
                            let decomposed = create_assignments_from_initializer_with_index(
                                variable.get_name(),
                                Some("self"),
                                &Some(initializer.clone()),
                                self.id_provider.clone(),
                                self.index.as_ref().map(|idx| idx.as_ref()),
                                self.context.current_pou.as_deref(),
                            );
                            constructor.extend(decomposed);
                        }
                        InitLoweringPolicy::DirectAssign => {
                            let assignment = create_assignment(
                                variable.get_name(),
                                Some("self"),
                                initializer,
                                self.id_provider.clone(),
                            );
                            constructor.push(assignment);
                        }
                    }
                }
            }
            self.add_to_current_constructor(constructor);
        }
    }
}

/// Policy describing how an initializer is lowered into constructor assignments.
#[derive(Debug, Clone)]
enum InitLoweringPolicy {
    /// Emit a `REF=` assignment for alias/reference variables or reference-typed fields.
    RefAssign(Box<AstNode>),
    /// Decompose a struct literal into per-field assignments.
    StructDecompose,
    /// Emit a standard `:=` assignment without decomposition.
    DirectAssign,
}

impl InitLoweringPolicy {
    /// Determines the lowering policy for a variable initializer.
    ///
    /// Resolution order:
    /// 1) Alias/reference variables always use `REF=`. For REFERENCE TO, unwrap `REF(...)` if present.
    /// 2) Struct literals on struct types are decomposed into per-field assignments.
    /// 3) Everything else becomes a direct `:=` assignment.
    fn for_variable(variable: &Variable, initializer: &AstNode, index: &Index) -> Self {
        if is_alias_or_reference_variable(variable, index) {
            let is_reference_to = variable
                .data_type_declaration
                .get_referenced_type()
                .and_then(|tn| index.find_effective_type_info(tn))
                .is_some_and(|ti| ti.is_reference_to());

            let ref_rhs = if is_reference_to {
                extract_ref_call_argument(initializer).unwrap_or(initializer).clone()
            } else {
                initializer.clone()
            };

            return InitLoweringPolicy::RefAssign(Box::new(ref_rhs));
        }

        if is_struct_type(variable, index) && initializer.is_struct_literal_initializer() {
            InitLoweringPolicy::StructDecompose
        } else {
            InitLoweringPolicy::DirectAssign
        }
    }

    /// Determines the lowering policy for struct-field initializers inside constructors.
    ///
    /// Resolution order:
    /// 1) Struct literals on struct-typed fields are decomposed.
    /// 2) Alias-typed fields (e.g. hardware-mapped `AT %IX...`) use `REF=`.
    /// 3) Reference-typed fields use `REF=` (unwrapping `REF(...)` if present).
    /// 4) Otherwise use direct `:=` assignment.
    fn for_struct_field(variable: &Variable, initializer: &AstNode, index: &Index) -> Self {
        if is_struct_type(variable, index) && initializer.is_struct_literal_initializer() {
            InitLoweringPolicy::StructDecompose
        } else if is_alias_type(variable, index) {
            InitLoweringPolicy::RefAssign(Box::new(initializer.clone()))
        } else if is_reference_type(variable, index) {
            let ref_rhs = extract_ref_call_argument(initializer).unwrap_or(initializer).clone();
            InitLoweringPolicy::RefAssign(Box::new(ref_rhs))
        } else {
            InitLoweringPolicy::DirectAssign
        }
    }
}

fn is_struct_type(variable: &Variable, index: &Index) -> bool {
    variable
        .data_type_declaration
        .get_referenced_type()
        .and_then(|tn| index.find_effective_type_info(tn))
        .is_some_and(|ti| ti.is_struct())
}

fn is_reference_type(variable: &Variable, index: &Index) -> bool {
    variable
        .data_type_declaration
        .get_referenced_type()
        .and_then(|tn| index.find_effective_type_info(tn))
        .is_some_and(|ti| ti.is_reference_to())
}

fn is_alias_type(variable: &Variable, index: &Index) -> bool {
    // Check inline definition first (before pre-processing resolves the type name)
    if let DataTypeDeclaration::Definition { data_type, .. } = &variable.data_type_declaration {
        if let DataType::PointerType { auto_deref: Some(AutoDerefType::Alias), .. } = data_type.as_ref() {
            return true;
        }
    }

    // Fall back to index lookup for pre-processed types
    variable
        .data_type_declaration
        .get_referenced_type()
        .and_then(|tn| index.find_effective_type_info(tn))
        .is_some_and(|ti| ti.is_alias())
}

/// Checks if a variable is an alias or reference variable that needs ADR() wrapping
/// (declared with AT syntax, e.g., `px AT x : DINT`, or `REFERENCE TO ... REF= ...`)
fn is_alias_or_reference_variable(variable: &Variable, index: &Index) -> bool {
    // First try to check the inline definition (before pre-processing)
    if let DataTypeDeclaration::Definition { data_type, .. } = &variable.data_type_declaration {
        if let DataType::PointerType { auto_deref: Some(auto_deref), .. } = data_type.as_ref() {
            return matches!(auto_deref, AutoDerefType::Alias | AutoDerefType::Reference);
        }
    }

    // If the type was pre-processed to a reference, look it up in the index
    if let Some(type_name) = variable.data_type_declaration.get_referenced_type() {
        if let Some(type_info) = index.find_effective_type_info(type_name) {
            return type_info.is_alias() || type_info.is_reference_to();
        }
    }

    false
}

/// Checks if an address node is a simple identifier (not a hardware address like %I* or %QX1.2.1)
fn is_simple_identifier_address(address: &AstNode) -> bool {
    matches!(address.get_stmt(), plc_ast::ast::AstStatement::Identifier(_))
}

/// Inheritance lowering injects a hidden `__<Super>` member into derived POUs (see
/// `inheritance.rs`). The derived constructor already emits an explicit base-constructor call
/// before walking members, so this synthetic field must not be initialized as a regular member
/// as well.
pub(crate) fn is_injected_base_member(variable: &Variable, current_pou: Option<&str>, index: &Index) -> bool {
    let Some(current_pou) = current_pou else { return false };
    let Some(super_class) = index.find_pou(current_pou).and_then(|pou| pou.get_super_class()) else {
        return false;
    };

    variable.location.is_internal()
        && variable.get_name() == format!("__{super_class}")
        && variable
            .data_type_declaration
            .get_referenced_type()
            .is_some_and(|referenced_type| referenced_type == super_class)
}

impl Initializer {
    pub fn new(id_provider: IdProvider, generate_externals: bool) -> Initializer {
        Initializer {
            id_provider,
            index: None,
            constructors: Default::default(),
            user_defined_constructors: Default::default(),
            stack_constructor: Default::default(),
            global_constructor: Default::default(),
            context: Default::default(),
            generate_externals,
        }
    }

    /// Visits the given unit and collects all initialization logic, then applies it to the unit
    /// Adds a new constructor for each struct/POU with initialization logic
    /// Adds constructor calls for stack variables to each function
    /// Adds a global constructor function with global variable initializations
    pub fn apply_initialization(mut self, mut unit: CompilationUnit, index: Rc<Index>) -> CompilationUnit {
        // Set the index
        self.index = Some(index.clone());
        // Pre-pass: register all constructors for all types before visiting variables
        // This ensures that when we encounter a member variable of a struct type during
        // traversal, we can generate a constructor call for it.
        self.pre_register_all_constructors(&unit);
        // Now do the main traversal to generate initialization logic
        self.visit_compilation_unit(&unit);

        // Strip non-constant array initializers from declarations. The init lowerer
        // has consumed them into constructor body assignments; keeping them would
        // cause the data-type generator to fail evaluating runtime expressions as
        // compile-time constants.
        strip_non_const_array_initializers(&mut unit, &index);

        self.index = None;
        // Add each constructor function to the unit as a new function
        for (name, body) in self.constructors {
            match body {
                Body::Internal(nodes) => {
                    let (pou, implementation) = new_constructor(
                        &name,
                        LinkageType::Internal,
                        PouType::Init,
                        nodes,
                        self.id_provider.clone(),
                    );
                    unit.pous.push(pou);
                    unit.implementations.push(implementation);
                }
                Body::External(nodes) => {
                    let (pou, implementation) = new_constructor(
                        &name,
                        LinkageType::External,
                        PouType::Init,
                        nodes,
                        self.id_provider.clone(),
                    );
                    unit.pous.push(pou);
                    unit.implementations.push(implementation);
                }
                Body::None => {}
            }
        }
        // Add the construction calls for stack variables to each function
        for (name, elements) in self.stack_constructor.into_iter() {
            if let Some(implementation) = unit.implementations.iter_mut().find(|it| it.name.as_str() == name)
            {
                match elements {
                    Body::Internal(nodes) => {
                        implementation.statements.splice(0..0, nodes);
                    }
                    Body::External(nodes) => {
                        implementation.statements.splice(0..0, nodes);
                    }
                    Body::None => {}
                }
            }
        }
        let should_generate_constructor = match unit.linkage {
            LinkageType::Internal => true,
            LinkageType::External if self.generate_externals => true,
            _ => false,
        };
        // Add a global constructor function with the global constructor calls
        if !self.global_constructor.is_empty() && should_generate_constructor {
            let unit_name = get_unit_name(&unit);
            let (pou, implementation) =
                new_unit_constructor(&unit_name, self.global_constructor, self.id_provider.clone());
            unit.pous.push(pou);
            unit.implementations.push(implementation);
        }

        unit
    }

    /// Returns the appropriate constructor body variant based on the type's linkage.
    /// - Internal types get `Body::Internal` (defined).
    /// - External types get `Body::Internal` when `generate_externals` is set, otherwise `Body::External` (declared).
    /// - Included types always get `Body::External` — their constructors are built with the library.
    /// - Built-in types get `Body::None` (no constructor).
    fn constructor_body_for_linkage(&self, linkage: LinkageType) -> Body {
        match linkage {
            LinkageType::Internal => Body::Internal(vec![]),
            LinkageType::External if self.generate_externals => Body::Internal(vec![]),
            LinkageType::External | LinkageType::Include => Body::External(vec![]),
            LinkageType::BuiltIn => Body::None,
        }
    }

    /// Pre-register all constructors for all POUs and struct types in the compilation unit.
    /// This ensures that when we visit member variables of a struct type, the constructor
    /// for that type has already been registered, so we can generate a constructor call.
    fn pre_register_all_constructors(&mut self, unit: &CompilationUnit) {
        // Register all POUs
        for pou in &unit.pous {
            self.pre_register_pou_constructor(pou);
        }
        // Register all user-defined types (structs), except built-in types without constructors
        for user_type in unit.user_types.iter().filter(|it| !it.linkage.is_built_in()) {
            if let Some(name) = user_type.data_type.get_name() {
                self.constructors.entry(name.to_string()).or_insert(Body::None);
            }
        }
    }

    /// Register a single POU's constructor in the constructors map.
    /// Generic and built-in POUs are registered with `Body::None` so that
    /// `apply_initialization` skips constructor POU generation for them.
    fn pre_register_pou_constructor(&mut self, pou: &plc_ast::ast::Pou) {
        if pou.is_generic() {
            self.constructors.insert(pou.name.clone(), Body::None);
            return;
        }

        if pou.linkage == LinkageType::BuiltIn {
            self.constructors.insert(pou.name.clone(), Body::None);
            return;
        }

        if pou.is_stateful() {
            self.constructors.entry(pou.name.clone()).or_insert(Body::None);
        }
    }

    /// Appends statements to the stack constructor of the current POU. Stack constructors
    /// are prepended to the function body and initialize local variables on each call.
    fn add_to_current_stack_constructor(&mut self, node: Vec<AstNode>) {
        if node.is_empty() {
            return;
        }
        if let Some(current_pou) = self.context.current_pou.as_ref() {
            if let Some(Body::Internal(nodes) | Body::External(nodes)) =
                self.stack_constructor.get_mut(current_pou)
            {
                nodes.extend(node);
            } else {
                log::debug!(
                    "Dropping {} init statement(s) for `{current_pou}`: no stack constructor entry",
                    node.len()
                );
            }
        } else {
            log::debug!("Dropping {} init statement(s): no current POU in context", node.len());
        }
    }

    /// Appends statements to the constructor of the current POU or datatype, or to the
    /// global constructor if we're in a global variable block.
    fn add_to_current_constructor(&mut self, node: Vec<AstNode>) {
        if node.is_empty() {
            return;
        }
        if let Some(current_struct) =
            self.context.current_pou.as_ref().or(self.context.current_datatype.as_ref())
        {
            if let Some(Body::Internal(nodes) | Body::External(nodes)) =
                self.constructors.get_mut(current_struct)
            {
                nodes.extend(node)
            } else {
                log::debug!(
                    "Dropping {} init statement(s) for `{current_struct}`: no constructor entry",
                    node.len()
                );
            }
        } else if self.context.current_variable_block.is_some_and(|it| it.is_global()) {
            // Global constructor
            self.global_constructor.extend(node);
        } else {
            log::debug!("Dropping {} init statement(s): no current POU/datatype in context", node.len());
        }
    }

    /// For array-literal initializers, prefer the const-evaluator's folded statement over the
    /// raw AST — the raw tree may contain constant expressions (e.g. `UDINT#0 + UDINT#1`)
    /// which codegen's literal generator cannot evaluate.
    fn folded_array_initializer(&self, raw: &AstNode, const_id: Option<ConstId>) -> Option<AstNode> {
        if !matches!(raw.get_stmt(), AstStatement::Literal(AstLiteral::Array(_))) {
            return None;
        }
        let index = self.index.as_ref()?;
        index.get_const_expressions().get_resolved_constant_statement(&const_id?).cloned()
    }

    /// Finds the const-expression id of a variable's initial value (POU/struct member or global).
    fn initial_value_id(&self, variable_name: &str) -> Option<ConstId> {
        let index = self.index.as_ref()?;
        self.context
            .current_pou
            .as_deref()
            .or(self.context.current_datatype.as_deref())
            .and_then(|container| index.find_member(container, variable_name))
            .or_else(|| index.find_global_variable(variable_name))?
            .initial_value
    }

    /// Builds the per-element construction loop for an array type's constructor, see
    /// [`create_element_call_loop`].
    fn create_element_ctor_loop(&mut self, array_type: &str, element_type: &str) -> Option<Vec<AstNode>> {
        let index = self.index.as_ref()?;
        create_element_call_loop(
            index,
            &mut self.id_provider,
            array_type,
            array_type,
            &format!("{element_type}__ctor"),
        )
    }

    /// Returns `<enum_name>#<variant>` for the variant constant evaluation chose as the default of
    /// the enum, or `None` if `enum_name` is not an enum. Stack aggregates are zero-filled and arrays
    /// have no element defaults in static data, so this assignment is what gives such an enum
    /// member or element its default.
    fn enum_default_variant(&mut self, enum_name: &str) -> Option<AstNode> {
        let index = self.index.as_ref()?;
        let data_type = index.find_type(enum_name)?;
        let DataTypeInformation::Enum { variants, .. } = data_type.get_type_information() else {
            return None;
        };
        let default = data_type.initial_value?;
        let variant = variants.iter().find(|it| it.initial_value == Some(default))?.get_name().to_string();

        let enum_reference = create_member_reference(enum_name, self.id_provider.clone(), None);
        let variant =
            AstFactory::create_identifier(&variant, SourceLocation::internal(), self.id_provider.next_id());
        Some(AstFactory::create_cast_statement(
            enum_reference,
            variant,
            &SourceLocation::internal(),
            self.id_provider.next_id(),
        ))
    }

    /// Creates a call statement to the constructor of the given type: `<type_name>__ctor(<var_name>)`.
    fn create_ctor_call(&self, type_name: &str, var_name: &str, base: Option<&str>) -> AstNode {
        create_call_statement(
            &format!("{type_name}__ctor"),
            var_name,
            base,
            self.id_provider.clone(),
            &SourceLocation::internal(),
        )
    }

    /// Returns a constructor call for `type_name` if it needs one. Checks the current unit's
    /// registered constructors first, then falls back to the global index for types defined
    /// in other compilation units (stateful POUs or any non-built-in user-defined type).
    fn get_constructor_call(&self, type_name: &str, base: Option<&str>, var_name: &str) -> Option<AstNode> {
        let should_create_call = if self.constructors.contains_key(type_name)
            || self
                .index
                .as_ref()
                .and_then(|idx| idx.find_pou(type_name))
                .is_some_and(|pou| pou.is_stateful())
        {
            true
        } else {
            // Check the global index for user-defined types from other compilation units.
            // Any non-built-in type gets a constructor during its own unit's lowering pass.
            // We only emit the call here — the constructor declaration is handled by codegen.
            // We use find_type (not find_effective_type_by_name) to avoid resolving aliases,
            // which would lose the original type's linkage.
            self.index
                .as_ref()
                .and_then(|idx| idx.find_type(type_name))
                .is_some_and(|dt| !dt.linkage.is_built_in() && !dt.is_interface())
        };

        if should_create_call {
            Some(self.create_ctor_call(type_name, var_name, base))
        } else {
            None
        }
    }

    /// Returns a call to the user-defined constructor (e.g. `FB_INIT`) for the given type,
    /// if one is registered and exists as a method in the index.
    fn get_user_defined_constructor_call(&mut self, type_name: &str, var_name: &str) -> Option<AstNode> {
        if let Some(index) = self.index.as_ref() {
            // Search for the user defined constructor for the given struct.
            // Use `find_pou` (exact match), not `find_method` (which walks the super class):
            // an inherited FB_INIT is already invoked by the base ctor we emitted in
            // `visit_pou`, and recursing here would call it a second time.
            if let Some(user_defined_ctor_name) = self.user_defined_constructors.get(type_name) {
                if let Some(_pou) = index.find_pou(&format!("{type_name}.{user_defined_ctor_name}")) {
                    // Create an explicit base reference (e.g., "self")
                    // Wrap in a ReferenceExpr with Member access for consistency
                    let base_ident = AstFactory::create_identifier(
                        var_name,
                        SourceLocation::internal(),
                        self.id_provider.next_id(),
                    );
                    let base =
                        AstFactory::create_member_reference(base_ident, None, self.id_provider.next_id());

                    // Create member reference with explicit base: member(FB_INIT) base(self)
                    let op =
                        create_member_reference(user_defined_ctor_name, self.id_provider.clone(), Some(base));
                    let call = AstFactory::create_call_statement(
                        op,
                        None,
                        self.id_provider.next_id(),
                        SourceLocation::internal(),
                    );
                    return Some(call);
                }
            }
        }
        None
    }

    /// Temps, and locals and outputs of a stateless POU, live on the stack and are initialized on
    /// every call; an output of a function or method is reset through the caller's address.
    fn is_stack_variable(variable_block_type: &VariableBlockType, is_stateful: bool) -> bool {
        variable_block_type.is_temp()
            || ((variable_block_type.is_local() || variable_block_type.is_output()) && !is_stateful)
    }

    fn get_base_ident(variable_block_type: &VariableBlockType, is_stateful: bool) -> Option<&str> {
        if Self::is_stack_variable(variable_block_type, is_stateful)
            || variable_block_type.is_inout()
            || variable_block_type.is_global()
        {
            None
        } else {
            Some("self")
        }
    }
}

/// Builds a loop that calls `function` on every element of the array `self`, one loop per
/// dimension with the call innermost:
/// ```st
/// __idx0 := <lo>;
/// WHILE TRUE DO
///     IF __idx0 > <hi> THEN EXIT; END_IF
///     <function>(self[__idx0, ...]);
///     __idx0 := __idx0 + 1;
/// END_WHILE
/// ```
/// The loops are emitted in the canonical `WHILE TRUE` form directly because the
/// `LoopDesugarer` pass has already run by the time constructors and destructors are generated.
/// Returns `None` when the bounds cannot be resolved to constants (invalid declarations
/// are left to validation).
pub(crate) fn create_element_call_loop(
    index: &Index,
    id_provider: &mut IdProvider,
    array_type: &str,
    counter_prefix: &str,
    function: &str,
) -> Option<Vec<AstNode>> {
    // The bounds come from the index rather than from the declaration, because the
    // declaration may name a constant of the declaring POU (`ARRAY[1..five]`). The
    // constructor is a POU of its own, so such a name does not resolve inside it, and
    // copying the expression here left a comparison against an unresolvable operand.
    // The index holds the bounds already const-evaluated, so literals can be emitted.
    let dimensions: Vec<(i64, i64)> = {
        let DataTypeInformation::Array { dimensions, .. } =
            index.find_effective_type_by_name(array_type)?.get_type_information()
        else {
            return None;
        };

        dimensions
            .iter()
            .map(|dimension| {
                // `as_int_value` reports an undetermined bound as the pointer size, which
                // would silently produce a loop over the wrong range.
                if dimension.is_undetermined() {
                    return None;
                }
                Some((
                    dimension.start_offset.as_int_value(index).ok()?,
                    dimension.end_offset.as_int_value(index).ok()?,
                ))
            })
            .collect::<Option<Vec<_>>>()?
    };

    // One counter per dimension. The counter names carry a prefix: allocation scopes are
    // resolved by name across implementations, so they must be unique per generated function.
    let counters: Vec<(AstNode, AstNode)> = (0..dimensions.len())
        .map(|dim| loop_helper::create_alloca(id_provider, "DINT", format!("{counter_prefix}__idx{dim}")))
        .collect();

    // `<function>(self[__idx0, __idx1, ...])`
    let counter_refs: Vec<AstNode> = counters.iter().map(|(_, reference)| reference.clone()).collect();
    let subscript = if counter_refs.len() == 1 {
        counter_refs.into_iter().next().expect("exactly one counter")
    } else {
        AstFactory::create_expression_list(counter_refs, SourceLocation::internal(), id_provider.next_id())
    };
    let element_access = AstFactory::create_index_reference(
        subscript,
        Some(create_member_reference("self", id_provider.clone(), None)),
        id_provider.next_id(),
        SourceLocation::internal(),
    );
    let operator = create_member_reference(function, id_provider.clone(), None);
    let call = AstFactory::create_call_statement(
        operator,
        Some(element_access),
        id_provider.next_id(),
        SourceLocation::internal(),
    );

    // Wrap the call in one loop per dimension, innermost dimension first.
    let mut statements = vec![call];
    for ((alloca, counter), (start, end)) in counters.into_iter().zip(dimensions.iter()).rev() {
        // IF __idx > <hi> THEN EXIT; END_IF
        let bound_guard = loop_helper::create_if_then_exit(
            id_provider.clone(),
            loop_helper::create_internal_binary_expression(
                counter.clone(),
                Operator::Greater,
                loop_helper::create_literal_integer(id_provider, *end as i128),
                id_provider,
            ),
        );

        // __idx := __idx + 1
        let increment = loop_helper::create_internal_assignment(
            counter.clone(),
            loop_helper::create_internal_binary_expression(
                counter.clone(),
                Operator::Plus,
                loop_helper::create_literal_integer(id_provider, 1),
                id_provider,
            ),
            id_provider,
        );

        let mut body = vec![bound_guard];
        body.append(&mut statements);
        body.push(increment);

        statements = vec![
            alloca,
            loop_helper::create_internal_assignment(
                counter,
                loop_helper::create_literal_integer(id_provider, *start as i128),
                id_provider,
            ),
            loop_helper::create_while_true_loop(id_provider, body),
        ];
    }

    Some(statements)
}

/// Strips non-constant array literal initializers from variable and type
/// declarations. The init lowerer has consumed them into constructor body
/// assignments; keeping them would cause the data-type generator to fail
/// evaluating runtime expressions as compile-time constants.
fn strip_non_const_array_initializers(unit: &mut CompilationUnit, index: &Index) {
    for pou in &mut unit.pous {
        let pou_name = pou.name.clone();
        for block in &mut pou.variable_blocks {
            if block.constant {
                continue;
            }
            for var in &mut block.variables {
                if var
                    .initializer
                    .as_ref()
                    .is_some_and(|init| is_non_const_array_literal(init, index, Some(&pou_name)))
                {
                    var.initializer = None;
                }
            }
        }
    }

    for udt in &mut unit.user_types {
        if udt.initializer.as_ref().is_some_and(|init| is_non_const_array_literal(init, index, None)) {
            udt.initializer = None;
        }
    }

    for block in &mut unit.global_vars {
        if block.constant {
            continue;
        }
        for var in &mut block.variables {
            if var.initializer.as_ref().is_some_and(|init| is_non_const_array_literal(init, index, None)) {
                var.initializer = None;
            }
        }
    }
}

/// Returns a diagnostic for every read of an instance that its constructor in `unit` cannot
/// resolve. A constructor assigns an array literal as written, where the names of the instance
/// are not in scope; a name that resolves there, such as a global variable, is not reported.
pub fn find_unresolved_instance_reads(
    unit: &CompilationUnit,
    index: &Index,
    annotations: &impl AnnotationMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    // Only a constructor that this unit defines assigns the initializers
    let constructors = unit.implementations.iter().filter(|implementation| {
        implementation.pou_type == PouType::Init && !implementation.linkage.is_external_or_included()
    });

    for implementation in constructors {
        let Some(pou_name) = implementation
            .name
            .strip_suffix("__ctor")
            .filter(|name| index.find_pou(name).is_some_and(|pou| pou.is_stateful()))
        else {
            continue;
        };

        for statement in &implementation.statements {
            let AstStatement::Assignment(Assignment { left, right }) = statement.get_stmt() else {
                continue;
            };
            if !right.is_literal_array() {
                continue;
            }

            let variable_name = left.get_flat_reference_name().unwrap_or_default();
            let unresolved = find_instance_reads(right, index, pou_name)
                .into_iter()
                .filter(|read| is_this_or_super(read) || annotations.get(read).is_none());
            diagnostics.extend(unresolved.map(|read| unresolved_instance_read(variable_name, read)));
        }
    }

    diagnostics
}

fn is_this_or_super(node: &AstNode) -> bool {
    matches!(node.get_stmt(), AstStatement::This | AstStatement::Super(_))
}

fn unresolved_instance_read(variable_name: &str, read: &AstNode) -> Diagnostic {
    let name = match read.get_stmt() {
        AstStatement::This => "THIS",
        AstStatement::Super(_) => "SUPER",
        _ => read.get_flat_reference_name().unwrap_or_default(),
    };

    Diagnostic::new(format!("Unresolved constant `{variable_name}` variable: `{name}` is no const reference"))
        .with_error_code("E033")
        .with_location(read.get_location())
}

/// Returns `true` if `node` is an array literal containing non-constant expressions.
fn is_non_const_array_literal(node: &AstNode, index: &Index, pou_name: Option<&str>) -> bool {
    use plc_ast::ast::AstStatement;
    use plc_ast::literals::{Array, AstLiteral};

    if let AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) = node.get_stmt() {
        !crate::expressions::is_const_expression(elements, Some(index), pou_name)
    } else {
        false
    }
}
