use super::{make_domain, project};

fn imports_of_the_domain(name: &str, file: &str) -> String {
    let project = project();
    assert_eq!(make_domain(&project, &[name]).0, 0);

    project
        .read(file)
        .lines()
        .filter(|line| line.starts_with("use App"))
        .collect()
}

#[test]
fn a_name_after_the_ones_of_orbel_keeps_the_imports_in_order() {
    assert_eq!(
        imports_of_the_domain("Supplier", "src/Suppliers/Application/CreateSupplier.php"),
        "use App\\Suppliers\\Domain\\OwnerId;\
         use App\\Suppliers\\Domain\\Supplier;\
         use App\\Suppliers\\Domain\\SupplierId;\
         use App\\Suppliers\\Domain\\SupplierRepository;"
    );
}

#[test]
fn a_name_before_the_ones_of_orbel_keeps_the_imports_in_order() {
    assert_eq!(
        imports_of_the_domain("Address", "src/Addresses/EntryPoints/AddressRoutes.php"),
        "use App\\Addresses\\Application\\AddressQueries;\
         use App\\Addresses\\Application\\CreateAddress;"
    );
}
