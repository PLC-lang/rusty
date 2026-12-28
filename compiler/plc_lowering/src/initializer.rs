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

use crate::{helper::find_instance_reads, loops::helper as loop_helper};
use plc::{
    index::{const_expressions::ConstId, FxIndexMap, Index},
    lowering::helper::{
        create_assignment, create_assignment_with_index, create_assignments_from_initializer_with_index,
        create_call_statement, create_member_reference, create_ref_assignment,
        create_ref_assignment_with_index, extract_ref_call_argument, get_unit_name, new_constructor,
        new_unit_constructor,
    },
    resolver::AnnotationMap,
    typesystem::DataTypeInformation,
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
use plc_source::source_location::SourceLocation;

#[derive(Debug, Clone)]
enum Body {
    Internal(Vec<AstNode>),
    External(Vec<AstNode>),
    /// Sentinel: no constructor will be generated for this type (generic, VLA, built-in).
    /// Inserted during pre-registration so that `apply_initialization` silently skips these entries.
    None,
}

#[derive(Debug)]
pub struct Initializer {
    pub id_provider: IdProvider,
    index: Option<Rc<Index>>,
    /// Stateful constructor per POU/struct
    constructors: FxIndexMap<String, Body>,
    /// User defined constructor names per POU/datatype
    user_defined_constructors: FxIndexMap<String, String>,
    /// Constructors for temp and stack variables per POU
    stack_constructor: FxIndexMap<String, Body>,
    /// Global constructor statements
    global_constructor: Vec<AstNode>,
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
                // A variable length array is not a valid field, validation reports it
                let type_name = variable.data_type_declaration.get_referenced_type();
                if type_name.is_some_and(|it| index.get_type_information_or_void(it).is_vla()) {
                    continue;
                }

                // First, check if the field's type has a constructor and generate a call if needed
                if let Some(type_name) = type_name {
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
        !crate::helper::is_const_expression(elements, Some(index), pou_name)
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use plc::lowering::polymorphism::PolymorphismLowerer;
    use plc_ast::{ast::AstNode, visitor::AstVisitor};
    use plc_diagnostics::diagnostician::Diagnostician;
    use plc_driver::pipelines::{AnnotatedProject, BuildPipeline};
    use plc_source::SourceCode;

    use crate::initializer::Initializer;

    fn print_to_string(nodes: &[AstNode]) -> String {
        nodes.iter().map(|it| it.as_string()).collect::<Vec<_>>().join("\n")
    }

    fn print_body_to_string(body: &super::Body) -> String {
        match body {
            super::Body::Internal(nodes) => {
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
            super::Body::External(nodes) => {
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
            super::Body::None => "none".to_string(),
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
        let mut initializer = super::Initializer::new(pipeline.context.provider(), generate_externals);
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
        assert!(
            !body.contains("FB_INIT"),
            "Child__ctor must not call inherited FB_INIT again; body:\n{body}"
        );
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
}
