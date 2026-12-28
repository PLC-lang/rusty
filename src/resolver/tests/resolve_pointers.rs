use crate::{
    index::test_utils::index_with_ids, resolver::test_utils::annotate_with_ids,
    typesystem::DataTypeInformation,
};
use plc_ast::ast::AutoDerefType;
use plc_ast::provider::IdProvider;
use pretty_assertions::assert_eq;

#[test]
fn pointer_and_in_out_pointer_should_not_conflict_2() {
    // GIVEN an IN-OUT INT and a POINTER TO INT
    // AND a address-of INT operation

    // WHEN the program is indexed
    let id_provider = IdProvider::default();
    let (result, mut index) = index_with_ids(
        "
        PROGRAM main
        VAR_INPUT
            x : REF_TO INT;
        END_VAR
        VAR_IN_OUT
            y : INT;
        END_VAR

        &y; //this will add another pointer_to_int type to the index (autoderef = false)
        END_PROGRAM
        ",
        id_provider.clone(),
    );

    annotate_with_ids(&result, &mut index, id_provider);

    // THEN x should be a normal pointer
    // AND y should be an auto-deref pointer
    let x = index.find_member("main", "x").expect("main.x not found");
    let x_type = index.get_type(x.get_type_name()).unwrap().get_type_information();
    assert_eq!(
        x_type,
        &DataTypeInformation::Pointer {
            name: "__main_x".to_string(),
            inner_type_name: "INT".to_string(),
            auto_deref: None,
            type_safe: true,
            is_function: false,
        }
    );

    let y = index.find_member("main", "y").expect("main.y not found");
    let y_type = index.get_type(y.get_type_name()).unwrap().get_type_information();
    assert_eq!(
        y_type,
        &DataTypeInformation::Pointer {
            name: "__auto_pointer_to_INT".to_string(),
            inner_type_name: "INT".to_string(),
            auto_deref: Some(AutoDerefType::Default),
            type_safe: true,
            is_function: false,
        }
    );
}
