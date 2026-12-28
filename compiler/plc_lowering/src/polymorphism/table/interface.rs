//! Interface table (itable) generation for polymorphic interface dispatch.
//!
//! This module generates the data structures needed to dispatch method calls through interfaces at
//! runtime. While virtual tables (vtables, see [`super::pou`]) handle dispatch within a POU's own
//! inheritance chain, interface tables handle the case where a POU implements one or more
//! interfaces. The generation can be broken down into two parts:
//!
//! # 1. Itable Struct Definitions
//! For every interface declaration, a struct type named `__itable_<Interface>` is generated whose
//! fields are function pointers — one per method declared or inherited by the interface. For
//! example, given:
//! ```text
//! INTERFACE IA
//!     METHOD foo END_METHOD
//! END_INTERFACE
//!
//! INTERFACE IB EXTENDS IA
//!     METHOD bar END_METHOD
//! END_INTERFACE
//! ```
//! the following struct types are generated:
//! ```text
//! __itable_IA { foo: __FPOINTER IA.foo }
//! __itable_IB { __upcast_IA: POINTER TO __VOID, foo: __FPOINTER IA.foo, bar: __FPOINTER IB.bar }
//! ```
//! Note that inherited methods (from parent interfaces) appear first, followed by the interface's
//! own declarations, and duplicate method names are deduplicated (first occurrence wins).
//!
//! Each itable struct also includes `__upcast_<Ancestor>` pointer fields (one per proper ancestor
//! interface, sorted alphabetically) before the function pointer fields. These enable O(1)
//! interface upcasting at runtime — when a child interface variable is assigned to a parent
//! interface variable, the correct parent itable pointer is read directly from the upcast field
//! rather than requiring a runtime lookup. Root interfaces have no upcast fields.
//!
//! # 2. Itable Global Instances
//! For every (interface, POU) pair where the POU transitively implements the interface — either
//! directly via `IMPLEMENTS` or indirectly through its `EXTENDS` chain — a global variable is
//! generated. Each instance is named `__itable_<Interface>_<POU>_instance` and its initializer
//! fills every function-pointer slot with `ADR(<ConcreteMethod>)`, where the concrete method is
//! resolved by walking the POU's inheritance chain to find the most-derived implementation.
//!
//! For example:
//! ```text
//! FUNCTION_BLOCK FbA IMPLEMENTS IA
//!     METHOD foo END_METHOD
//! END_FUNCTION_BLOCK
//!
//! FUNCTION_BLOCK FbB EXTENDS FbA
//!     METHOD foo END_METHOD  (* override *)
//! END_FUNCTION_BLOCK
//! ```
//! produces:
//! ```text
//! __itable_IA_FbA_instance : __itable_IA := (foo := ADR(FbA.foo))
//! __itable_IA_FbB_instance : __itable_IA := (foo := ADR(FbB.foo))
//! ```

use plc_ast::{
    ast::{
        AstFactory, AstNode, CompilationUnit, DataType, DataTypeDeclaration, LinkageType,
        UserTypeDeclaration, Variable, VariableBlock,
    },
    provider::IdProvider,
};
use plc_source::source_location::SourceLocation;

use plc_index::index::{Index, InterfaceIndexEntry, PouIndexEntry};

/// Generates interface-dispatch tables (itables) for all interfaces and their implementing POUs.
pub struct InterfaceTableGenerator {
    ids: IdProvider,
    generate_external_constructors: bool,
}

impl InterfaceTableGenerator {
    pub fn new(ids: IdProvider, generate_external_constructors: bool) -> Self {
        Self { ids, generate_external_constructors }
    }

    /// Generates itable definitions and instances for every compilation unit.
    pub fn generate(&mut self, index: &Index, units: &mut [CompilationUnit]) {
        for unit in units.iter_mut() {
            let definitions = self.generate_itable_definitions(index, unit);
            let (internal_instances, external_instances) = self.generate_itable_instances(index, unit);

            unit.user_types.extend(definitions);
            if !internal_instances.is_empty() {
                unit.global_vars.push(VariableBlock::global().with_variables(internal_instances));
            }
            if !external_instances.is_empty() {
                unit.global_vars.push(
                    VariableBlock::global()
                        .with_linkage(LinkageType::External)
                        .with_variables(external_instances),
                );
            }
        }
    }

    /// Creates `__itable_<interface>` struct definitions for every interface declared in this unit.
    fn generate_itable_definitions(
        &mut self,
        index: &Index,
        unit: &CompilationUnit,
    ) -> Vec<UserTypeDeclaration> {
        let mut definitions = Vec::new();

        for ast_iface in &unit.interfaces {
            let Some(interface) = index.find_interface(&ast_iface.ident.name) else { continue };
            let location = SourceLocation::internal_in_unit(unit.file.get_name());
            let mut members = Vec::new();

            // Upcast pointer fields for each ancestor interface (excluding self), sorted alphabetically.
            for ancestor_name in helper::collect_ancestor_interfaces(index, interface) {
                members.push(helper::create_upcast_field(ancestor_name, &location));
            }

            for method in interface.get_deduplicated_methods(index) {
                let member = Variable {
                    name: method.get_call_name().to_string(),
                    data_type_declaration: DataTypeDeclaration::Definition {
                        data_type: Box::new(helper::create_function_pointer(
                            method.get_name().to_string(),
                            location.clone(),
                        )),
                        location: location.clone(),
                        scope: None,
                    },
                    initializer: None,
                    address: None,
                    location: location.clone(),
                };

                members.push(member);
            }

            let definition = UserTypeDeclaration {
                data_type: DataType::StructType {
                    name: Some(helper::get_itable_name(interface.get_name())),
                    variables: members,
                },
                initializer: None,
                location: location.clone(),
                scope: None,
                linkage: self.itable_definition_linkage(index, unit, interface.get_name()),
            };

            definitions.push(definition);
        }

        definitions
    }

    /// Determines the linkage of the itable struct definition for an interface. An interface declared
    /// in an included or external unit keeps the linkage of its unit, so its constructor is only
    /// declared. In an internal unit the struct is External when the library provides all
    /// implementors (and thus the struct constructor), and Internal otherwise, including for an
    /// interface-only file.
    fn itable_definition_linkage(
        &self,
        index: &Index,
        unit: &CompilationUnit,
        interface_name: &str,
    ) -> LinkageType {
        if !super::is_internal_instance(unit.linkage, self.generate_external_constructors) {
            return unit.linkage;
        }

        let mut has_external = false;

        for ast_pou in unit.pous.iter().filter(|p| p.kind.is_class() || p.kind.is_function_block()) {
            let Some(pou) = index.find_pou(&ast_pou.name) else { continue };
            if !helper::collect_interfaces_for_pou(index, pou).contains(interface_name) {
                continue;
            }

            if super::is_internal_instance(ast_pou.linkage, self.generate_external_constructors) {
                return LinkageType::Internal;
            }
            has_external = true;
        }

        if has_external {
            LinkageType::External
        } else {
            LinkageType::Internal
        }
    }

    /// Creates `__itable_<interface>_<pou>_instance := (...)` variables for each (interface, POU) pair.
    /// Returns `(internal, external)` — internal instances are defined in this unit, external
    /// instances are declared here but expected to be provided by a library at link time.
    fn generate_itable_instances(
        &mut self,
        index: &Index,
        unit: &CompilationUnit,
    ) -> (Vec<Variable>, Vec<Variable>) {
        let mut internal_instances = Vec::new();
        let mut external_instances = Vec::new();
        let unit_file = unit.file.get_name();

        // Iterate over POUs defined in this unit that can implement interfaces
        let unit_pous = unit.pous.iter().filter(|p| p.kind.is_class() || p.kind.is_function_block());
        for ast_pou in unit_pous {
            let Some(pou) = index.find_pou(&ast_pou.name) else { continue };

            for iface_name in helper::collect_interfaces_for_pou(index, pou) {
                let Some(interface) = index.find_interface(iface_name) else { continue };
                let instance = self.generate_itable_instance(index, interface, pou, unit_file);

                if super::is_internal_instance(ast_pou.linkage, self.generate_external_constructors) {
                    internal_instances.push(instance);
                } else {
                    external_instances.push(instance);
                }
            }
        }

        internal_instances.sort_by(|a, b| a.name.cmp(&b.name));
        external_instances.sort_by(|a, b| a.name.cmp(&b.name));
        (internal_instances, external_instances)
    }

    /// Creates a single `__itable_<interface>_<pou>_instance := (...)` variable
    fn generate_itable_instance(
        &mut self,
        index: &Index,
        interface: &InterfaceIndexEntry,
        pou: &PouIndexEntry,
        unit_file: Option<&'static str>,
    ) -> Variable {
        let location = SourceLocation::internal_in_unit(unit_file);
        let pou_name = pou.get_name();

        let mut assignments = Vec::new();

        // Upcast assignments for each ancestor interface (excluding self), sorted alphabetically.
        for ancestor_name in helper::collect_ancestor_interfaces(index, interface) {
            let field_name = helper::get_upcast_field_name(ancestor_name);
            let itable_instance_name = helper::get_itable_instance_name(ancestor_name, pou_name);

            let left = AstFactory::create_member_reference(
                AstFactory::create_identifier(&field_name, SourceLocation::internal(), self.ids.next_id()),
                None,
                self.ids.next_id(),
            );
            let right = self.generate_adr_call(&itable_instance_name);

            assignments.push(AstFactory::create_assignment(left, right, self.ids.next_id()));
        }

        for method in interface.get_deduplicated_methods(index) {
            let method_call_name = method.get_call_name();

            // Find the concrete implementation by walking the POU's inheritance chain.
            // If no concrete method is found the POU has an incomplete implementation which
            // will be caught by validation; we simply skip the assignment here.
            let Some(concrete_method) = index.find_method(pou_name, method_call_name) else {
                continue;
            };

            // Build: <method_name> := ADR(<pou>.<method>)
            let left = AstFactory::create_member_reference(
                AstFactory::create_identifier(
                    method_call_name,
                    SourceLocation::internal(),
                    self.ids.next_id(),
                ),
                None,
                self.ids.next_id(),
            );

            let right = self.generate_adr_call(concrete_method.get_name());
            let assignment = AstFactory::create_assignment(left, right, self.ids.next_id());

            assignments.push(assignment);
        }

        // Build the initializer: (foo := ADR(...), bar := ADR(...))
        let initializer = AstFactory::create_paren_expression(
            AstFactory::create_expression_list(assignments, location.clone(), self.ids.next_id()),
            location.clone(),
            self.ids.next_id(),
        );

        Variable {
            name: helper::get_itable_instance_name(interface.get_name(), pou_name),
            data_type_declaration: DataTypeDeclaration::Reference {
                referenced_type: helper::get_itable_name(interface.get_name()),
                location: location.clone(),
            },
            initializer: Some(initializer),
            address: None,
            location,
        }
    }

    /// Creates an AST node of form `ADR(<qualified_name>)`.
    fn generate_adr_call(&mut self, qualified_name: &str) -> AstNode {
        let operator = AstFactory::create_member_reference(
            AstFactory::create_identifier("ADR", SourceLocation::internal(), self.ids.next_id()),
            None,
            self.ids.next_id(),
        );

        let names: Vec<&str> = qualified_name.split('.').collect();
        debug_assert!(!names.is_empty() && names.len() <= 2, "expected either <pou> or <pou>.<method>");

        let argument = match (names.first(), names.get(1)) {
            (Some(name_pou), None) => AstFactory::create_member_reference(
                AstFactory::create_identifier(*name_pou, SourceLocation::internal(), self.ids.next_id()),
                None,
                self.ids.next_id(),
            ),

            (Some(name_pou), Some(name_method)) => AstFactory::create_member_reference(
                AstFactory::create_identifier(*name_method, SourceLocation::internal(), self.ids.next_id()),
                Some(AstFactory::create_member_reference(
                    AstFactory::create_identifier(*name_pou, SourceLocation::internal(), self.ids.next_id()),
                    None,
                    self.ids.next_id(),
                )),
                self.ids.next_id(),
            ),

            _ => unreachable!(),
        };

        AstFactory::create_call_statement(
            operator,
            Some(argument),
            self.ids.next_id(),
            SourceLocation::internal(),
        )
    }
}

/// Internal helper functions for itable name generation, method deduplication, and interface
/// obligation collection.
pub mod helper {
    use plc_ast::ast::{DataType, DataTypeDeclaration, Variable};
    use plc_source::source_location::SourceLocation;
    use rustc_hash::FxHashSet;

    use plc_index::{
        index::{Index, InterfaceIndexEntry, PouIndexEntry},
        typesystem::VOID_INTERNAL_NAME,
    };

    pub fn get_itable_name(interface_name: &str) -> String {
        format!("__itable_{interface_name}")
    }

    pub fn get_itable_instance_name(interface_name: &str, pou_name: &str) -> String {
        format!("__itable_{interface_name}_{pou_name}_instance")
    }

    pub fn get_upcast_field_name(ancestor_interface_name: &str) -> String {
        format!("__upcast_{ancestor_interface_name}")
    }

    /// Returns the names of all proper ancestor interfaces (excluding self) for the given interface,
    /// sorted alphabetically.
    pub fn collect_ancestor_interfaces<'idx>(
        index: &'idx Index,
        interface: &'idx InterfaceIndexEntry,
    ) -> Vec<&'idx str> {
        let mut ancestors: Vec<_> = interface
            .get_interface_hierarchy(index)
            .into_iter()
            .map(|entry| entry.get_name())
            .filter(|name| *name != interface.get_name())
            .collect();
        ancestors.sort();
        ancestors
    }

    /// Creates a `POINTER TO __VOID` variable for an upcast field in an itable struct definition.
    pub fn create_upcast_field(ancestor_name: &str, location: &SourceLocation) -> Variable {
        Variable {
            name: get_upcast_field_name(ancestor_name),
            data_type_declaration: DataTypeDeclaration::Definition {
                data_type: Box::new(DataType::PointerType {
                    name: None,
                    referenced_type: Box::new(DataTypeDeclaration::Reference {
                        referenced_type: VOID_INTERNAL_NAME.to_string(),
                        location: location.clone(),
                    }),
                    auto_deref: None,
                    type_safe: false,
                    is_function: false,
                }),
                location: location.clone(),
                scope: None,
            },
            initializer: None,
            address: None,
            location: location.clone(),
        }
    }

    pub fn create_function_pointer(referenced_type: String, location: SourceLocation) -> DataType {
        DataType::PointerType {
            name: None,
            referenced_type: Box::new(DataTypeDeclaration::Reference { referenced_type, location }),
            auto_deref: None,
            type_safe: false,
            is_function: true,
        }
    }

    pub fn collect_interfaces_for_pou<'idx>(
        index: &'idx Index,
        pou: &'idx PouIndexEntry,
    ) -> FxHashSet<&'idx str> {
        let mut result = FxHashSet::default();
        let mut visited = FxHashSet::default();
        let mut current = Some(pou);

        while let Some(pou) = current {
            if !visited.insert(pou.get_name()) {
                break;
            }

            // Collect directly declared IMPLEMENTS interfaces at this level
            for iface_name in pou.get_interfaces() {
                if let Some(iface) = index.find_interface(iface_name) {
                    // Expand to include all ancestor interfaces
                    for ancestor in iface.get_interface_hierarchy(index) {
                        result.insert(ancestor.get_name());
                    }
                }
            }

            current = pou.get_super_class().and_then(|sc| index.find_pou(sc));
        }

        result
    }
}
