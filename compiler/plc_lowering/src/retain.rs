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

    pub fn lower_retain(&mut self, units: &mut [CompilationUnit], index: plc::index::Index) {
        let mut lowerer = RetainLowerer { ids: self.ids.clone(), index, context: Context::default() };
        for unit in units {
            lowerer.visit_compilation_unit(unit);
        }
    }
}

struct RetainLowerer {
    ids: IdProvider,
    index: plc::index::Index,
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
            is_synthetic_return_ref: false,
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

#[cfg(test)]
mod tests {
    use plc_ast::ast::{CompilationUnit, DataTypeDeclaration, LinkageType, Variable, VariableBlock};
    use plc_driver::parse_and_annotate;
    use plc_source::SourceCode;

    /// Finds the first global variable block with `retain: true` in a compilation unit.
    fn find_retain_block(unit: &CompilationUnit) -> &VariableBlock {
        unit.global_vars.iter().find(|b| b.retain).expect("expected a global retain block")
    }

    /// Finds a variable by name in a given list of variable blocks.
    fn find_variable_in_blocks<'a>(blocks: &'a [VariableBlock], name: &str) -> &'a Variable {
        blocks
            .iter()
            .flat_map(|b| &b.variables)
            .find(|v| v.get_name() == name)
            .unwrap_or_else(|| panic!("expected variable '{name}' in blocks"))
    }

    /// Finds a POU by name in a compilation unit and returns a variable from it.
    fn find_pou_variable<'a>(unit: &'a CompilationUnit, pou_name: &str, var_name: &str) -> &'a Variable {
        let pou = unit
            .pous
            .iter()
            .find(|p| p.name == pou_name)
            .unwrap_or_else(|| panic!("POU '{pou_name}' not found"));
        find_variable_in_blocks(&pou.variable_blocks, var_name)
    }

    /// Returns the referenced type name from a DataTypeDeclaration, if it is a Reference variant.
    fn referenced_type_name(decl: &DataTypeDeclaration) -> &str {
        match decl {
            DataTypeDeclaration::Reference { referenced_type, .. } => referenced_type,
            other => panic!("expected DataTypeDeclaration::Reference, got {other:?}"),
        }
    }

    #[test]
    fn test_retain_lowering_on_program() {
        let source: SourceCode = r#"
        PROGRAM Test
        VAR RETAIN
            x: INT := 5;
        END_VAR
        END_PROGRAM
        "#
        .into();

        let (_, project) =
            parse_and_annotate("test", vec![source]).expect("Failed to parse compilation unit");
        let unit = project.units[0].get_unit();

        // A global retain block should exist with the extracted retain variable
        let retain_block = find_retain_block(unit);
        assert_eq!(retain_block.variables.len(), 1);
        let retain_var = &retain_block.variables[0];
        assert_eq!(retain_var.get_name(), "__Test_x__retain");
        assert_eq!(referenced_type_name(&retain_var.data_type_declaration), "INT");
        assert!(retain_var.initializer.is_some(), "retain variable should carry the original initializer");

        // The program's variable should be replaced with an auto-deref pointer
        let pou_var = find_pou_variable(unit, "Test", "x");
        // The type should now reference the generated pointer type, not INT directly
        assert_eq!(referenced_type_name(&pou_var.data_type_declaration), "__Test_x__retain_ptr");
        assert!(pou_var.initializer.is_some(), "program variable should have a reference initializer");

        // The program's variable block should no longer be marked retain
        let test_pou = unit.pous.iter().find(|p| p.name == "Test").unwrap();
        assert!(
            test_pou.variable_blocks.iter().all(|b| !b.retain),
            "program variable blocks should not be retain after lowering"
        );
    }

    #[test]
    fn test_retain_lowering_on_program_nested() {
        let source: SourceCode = r#"
        FUNCTION_BLOCK FB
        VAR RETAIN
            a: INT := 5;
        END_VAR
        END_FUNCTION_BLOCK
        PROGRAM Test
        VAR
            x: FB;
        END_VAR
        END_PROGRAM
        "#
        .into();

        let (_, project) =
            parse_and_annotate("test", vec![source]).expect("Failed to parse compilation unit");
        let unit = project.units[0].get_unit();

        // The FB instance should be extracted to a global retain variable
        let retain_block = find_retain_block(unit);
        assert_eq!(retain_block.variables.len(), 1);
        let retain_var = &retain_block.variables[0];
        assert_eq!(retain_var.get_name(), "__Test_x__retain");
        assert_eq!(referenced_type_name(&retain_var.data_type_declaration), "FB");

        // The FB's own retain block should remain intact (retain stays in-place for FBs)
        let fb_pou = unit.pous.iter().find(|p| p.name == "FB").unwrap();
        let fb_retain_block =
            fb_pou.variable_blocks.iter().find(|b| b.retain).expect("FB should still have a retain block");
        let fb_retain_blocks = [fb_retain_block.clone()];
        let fb_var = find_variable_in_blocks(&fb_retain_blocks, "a");
        assert_eq!(referenced_type_name(&fb_var.data_type_declaration), "INT");

        // The program's variable should be replaced with an auto-deref pointer to the retain global
        let pou_var = find_pou_variable(unit, "Test", "x");
        assert_eq!(referenced_type_name(&pou_var.data_type_declaration), "__Test_x__retain_ptr");
        assert!(pou_var.initializer.is_some(), "program variable should have a reference initializer");
    }

    #[test]
    fn test_retain_lowering_on_program_with_inline_types() {
        let source: SourceCode = r#"
        PROGRAM Test
        VAR RETAIN
            arr : ARRAY[0..2] OF DINT := [1, 2, 3];
            sub : DINT(0..100) := 50;
            str : STRING[20] := 'start';
            col : (RED, GREEN, BLUE) := GREEN;
            mat : ARRAY[0..1, 0..2] OF DINT;
            nst : ARRAY[0..1] OF ARRAY[0..2] OF DINT;
            rec : STRUCT a : DINT; b : DINT; END_STRUCT
        END_VAR
        END_PROGRAM
        "#
        .into();

        let (_, project) =
            parse_and_annotate("test", vec![source]).expect("Failed to parse compilation unit");
        let unit = project.units[0].get_unit();

        // The extracted inline types and the generated retain pointer types must not clash
        let mut type_names: Vec<&str> =
            unit.user_types.iter().filter_map(|it| it.data_type.get_name()).collect();
        type_names.sort_unstable();
        let duplicates: Vec<&str> =
            type_names.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| pair[0]).collect();
        assert!(duplicates.is_empty(), "duplicate user types after retain lowering: {duplicates:?}");

        // Every member is extracted into the global retain block
        let retain_block = find_retain_block(unit);
        let variable_names: Vec<&str> = retain_block.variables.iter().map(|v| v.get_name()).collect();
        assert_eq!(
            variable_names,
            vec![
                "__Test_arr__retain",
                "__Test_sub__retain",
                "__Test_str__retain",
                "__Test_col__retain",
                "__Test_mat__retain",
                "__Test_nst__retain",
                "__Test_rec__retain",
            ]
        );
    }

    #[test]
    fn test_retain_in_global_nested_should_move_to_retain_block() {
        let source: SourceCode = r#"
        FUNCTION_BLOCK FB
        VAR RETAIN
            a: INT := 5;
        END_VAR
        END_FUNCTION_BLOCK
        VAR_GLOBAL RETAIN
            explicit_retain: FB;
            y : INT;
        END_VAR
        VAR_GLOBAL
            implicit_retain: FB;
            x : INT;
        END_VAR
        "#
        .into();

        let (_, project) =
            parse_and_annotate("test", vec![source]).expect("Failed to parse compilation unit");
        let unit = project.units[0].get_unit();

        // The retain block should contain the explicitly retained variables AND the
        // implicitly retained one (implicit_retain is FB which transitively contains retain members)
        let retain_block = find_retain_block(unit);
        let retain_var_names: Vec<&str> = retain_block.variables.iter().map(|v| v.get_name()).collect();
        assert!(retain_var_names.contains(&"explicit_retain"), "explicit_retain should be in retain block");
        assert!(
            retain_var_names.contains(&"y"),
            "y should stay in retain block (declared in VAR_GLOBAL RETAIN)"
        );
        assert!(
            retain_var_names.contains(&"implicit_retain"),
            "implicit_retain should be moved to retain block (transitive retain)"
        );

        // The non-retain global block should only contain x (a plain INT with no retain)
        let non_retain_globals: Vec<&str> = unit
            .global_vars
            .iter()
            .filter(|b| !b.retain)
            .flat_map(|b| &b.variables)
            .filter(|v| !v.get_name().starts_with("__")) // exclude compiler-generated variables
            .map(|v| v.get_name())
            .collect();
        assert_eq!(non_retain_globals, vec!["x"], "only x should remain in the non-retain global block");
    }

    #[test]
    fn retain_variables_are_grouped_by_the_linkage_of_their_origin() {
        let source: SourceCode = r#"
        FUNCTION_BLOCK FbRetain
        VAR RETAIN
            r : INT;
        END_VAR
        END_FUNCTION_BLOCK

        {external}
        PROGRAM ExternalProgram
        VAR RETAIN
            x : INT;
        END_VAR
        END_PROGRAM

        PROGRAM InternalProgram
        VAR RETAIN
            y : INT;
        END_VAR
        END_PROGRAM

        {external}
        VAR_GLOBAL
            externalFb : FbRetain;
        END_VAR
        "#
        .into();

        let (_, project) =
            parse_and_annotate("test", vec![source]).expect("Failed to parse compilation unit");
        let unit = project.units[0].get_unit();

        let retain_blocks = unit
            .global_vars
            .iter()
            .filter(|block| block.retain)
            .map(|block| (block.linkage, block.variables.iter().map(Variable::get_name).collect::<Vec<_>>()))
            .collect::<Vec<_>>();
        assert_eq!(
            retain_blocks,
            vec![
                (LinkageType::External, vec!["externalFb", "__ExternalProgram_x__retain"]),
                (LinkageType::Internal, vec!["__InternalProgram_y__retain"]),
            ]
        );
    }
}
