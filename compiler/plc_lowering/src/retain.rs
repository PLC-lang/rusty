//! # Retain Variable Lowering
//!
//! This module handles the lowering of `RETAIN` variables as defined in IEC 61131-3.
//! Retain variables persist their values across power cycles by being placed in a
//! dedicated `.retain` linker section, which a PLC runtime maps to non-volatile memory.
//!
//! The lowering pass handles three cases:
//!
//! ## 1. PROGRAM retain variables
//! Variables declared as `VAR RETAIN` inside a `PROGRAM` are extracted into global
//! retain variables and replaced with auto-dereferenced pointers. For example:
//!
//! ```st
//! PROGRAM Main
//!     VAR RETAIN
//!         counter : INT := 0;
//!     END_VAR
//! END_PROGRAM
//! ```
//!
//! Is transformed into:
//! - A global variable `__Main_counter__retain : INT := 0` in a retain block
//! - The original `counter` becomes an auto-deref pointer to `__Main_counter__retain`
//!
//! This indirection ensures the PROGRAM's instance struct contains pointers to the
//! retain globals, while the actual values live in the `.retain` section.
//!
//! ## 2. Global variables with transitive retain
//! If a global variable's type transitively contains retain members (e.g. an FB with
//! `VAR RETAIN`), the variable is moved to a retain block even if it was not explicitly
//! declared in a `VAR_GLOBAL RETAIN` block.
//!
//! ## 3. FUNCTION_BLOCK retain variables
//! Retain variables inside FBs stay in-place within the FB's struct definition. The
//! entire FB instance receives the `.retain` section treatment when it is instantiated
//! at the global or program level, handled by the transitive `should_retain()` check
//! during code generation.

use plc_ast::{
    ast::{
        AccessModifier, AstFactory, AutoDerefType, CompilationUnit, DataType, DataTypeDeclaration,
        LinkageType, UserTypeDeclaration, Variable,
    },
    mut_visitor::{AstVisitorMut, WalkerMut},
    provider::IdProvider,
};
use plc_source::source_location::SourceLocation;

pub struct RetainParticipant {
    pub ids: IdProvider,
}

impl RetainParticipant {
    pub fn new(ids: IdProvider) -> Self {
        Self { ids }
    }

    pub fn lower_retain(&mut self, units: &mut [CompilationUnit], index: plc_index::index::Index) {
        let mut lowerer = RetainLowerer { ids: self.ids.clone(), index, context: Context::default() };
        for unit in units {
            lowerer.visit_compilation_unit(unit);
        }
    }
}

struct RetainLowerer {
    ids: IdProvider,
    index: plc_index::index::Index,
    context: Context,
}

#[derive(Debug, Default)]
struct Context {
    container_name: Option<String>,
    container_linkage: Option<LinkageType>,
    in_program: bool,
    retain_variables: Vec<(LinkageType, Variable)>,
    pointer_types: Vec<UserTypeDeclaration>,
}

impl AstVisitorMut for RetainLowerer {
    fn visit_compilation_unit(&mut self, unit: &mut CompilationUnit) {
        unit.walk(self);

        // Register the pointer types synthesized for extracted program retain variables.
        unit.user_types.append(&mut self.context.pointer_types);

        // After visiting the compilation unit, add each retain variable to a global retain block with
        // the linkage of the variable's origin, so that only the owning unit defines it
        for (linkage, variable) in self.context.retain_variables.drain(..) {
            match unit.global_vars.iter_mut().find(|block| block.retain && block.linkage == linkage) {
                Some(block) => block.variables.push(variable),
                None => unit.global_vars.push(plc_ast::ast::VariableBlock {
                    variables: vec![variable],
                    kind: plc_ast::ast::VariableBlockType::Global,
                    constant: false,
                    retain: true,
                    linkage,
                    location: SourceLocation::internal(),
                    access: AccessModifier::Public,
                }),
            }
        }
    }
    fn visit_pou(&mut self, pou: &mut plc_ast::ast::Pou) {
        self.context.in_program = matches!(pou.kind, plc_ast::ast::PouType::Program);
        self.context.container_name = Some(pou.name.clone());
        self.context.container_linkage = Some(pou.linkage);
        pou.walk(self);
        self.context.in_program = false;
        self.context.container_name = None;
        self.context.container_linkage = None;
    }

    fn visit_variable_block(&mut self, block: &mut plc_ast::ast::VariableBlock) {
        let variables = std::mem::take(&mut block.variables);
        //If the block is retain but we are in a program, mark the block as non-retain
        if block.retain && self.context.in_program {
            block.retain = false;
        }
        for variable in variables {
            let Some(variable_index) =
                self.index.find_variable(self.context.container_name.as_deref(), &[variable.get_name()])
            else {
                block.variables.push(variable);
                continue;
            };

            if !variable_index.should_retain(&self.index) {
                block.variables.push(variable);
                continue;
            }

            if self.context.in_program {
                let (old_variable, new_var) = self.replace_with_retain_variable(variable);
                let linkage = self.context.container_linkage.unwrap_or(LinkageType::Internal);
                self.context.retain_variables.push((linkage, new_var));
                block.variables.push(old_variable);
            } else if matches!(block.kind, plc_ast::ast::VariableBlockType::Global) && !block.retain {
                // Global variable in a non-retain block whose type transitively contains retain
                // members (e.g. an FB with VAR RETAIN). Move it to a retain block.
                self.context.retain_variables.push((block.linkage, variable));
            } else {
                // FB retain variables stay in-place within the FB's struct. The entire FB instance
                // gets placed in the .retain section when instantiated at the global/program level,
                // handled by the transitive should_retain() check during codegen.
                block.variables.push(variable);
            }
        }
    }
}

impl RetainLowerer {
    /// Replaces a retain variable in a program with a global retain variable and replaces the original variable with an auto reference to the global variable
    fn replace_with_retain_variable(&mut self, mut variable: Variable) -> (Variable, Variable) {
        let new_name = format!(
            "__{}_{}__retain",
            self.context.container_name.as_deref().unwrap_or_default(),
            variable.get_name()
        );
        // Create a global variable called __<pou_name>_<var_name>__retain and move the initializer and datatype to the global variable
        let new_var = Variable {
            name: new_name,
            data_type_declaration: variable.data_type_declaration.clone(),
            initializer: variable.initializer.take(),
            location: variable.location.clone(),
            address: None,
        };

        // Register the auto-deref pointer type under its own name. An inline definition would be
        // extracted by the pre-processor as `__<pou>_<var>`, which clashes with the type of the
        // same name the pre-processor already created when the variable's type was declared
        // inline (e.g. an array).
        let pointer_type_name = format!("{}_ptr", new_var.get_name());
        let location = variable.data_type_declaration.get_location();
        let referenced_type = std::mem::replace(
            &mut variable.data_type_declaration,
            DataTypeDeclaration::Reference {
                referenced_type: pointer_type_name.clone(),
                location: location.clone(),
            },
        );
        self.context.pointer_types.push(UserTypeDeclaration {
            data_type: DataType::PointerType {
                name: Some(pointer_type_name),
                referenced_type: Box::new(referenced_type),
                auto_deref: Some(AutoDerefType::Alias),
                type_safe: true,
                is_function: false,
            },
            initializer: None,
            location,
            scope: self.context.container_name.clone(),
            linkage: self.context.container_linkage.unwrap_or(LinkageType::Internal),
        });

        // Initialize the program variable with a reference to the global retain variable.
        variable.initializer = Some(AstFactory::create_member_reference(
            AstFactory::create_identifier(&new_var.name, variable.location.clone(), self.ids.next_id()),
            None,
            self.ids.next_id(),
        ));
        (variable, new_var)
    }
}
