use quote::quote;
use syn::{DeriveInput, parse_str};

use crate::expand_decode_row;

#[test]
fn generic_struct() {
    let input: DeriveInput = parse_str("struct User<T> { id: T, name: String }").unwrap();
    let actual = expand_decode_row(input, quote!(::fast_postgres));

    insta::assert_snapshot!(prettyplease::unparse(&syn::parse2(actual).unwrap()));
}
