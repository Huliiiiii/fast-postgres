use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Index, parse_macro_input, parse_quote};

#[cfg(test)]
mod tests;

/// Implements `DecodeRow` for a struct.
///
/// The decoder reads columns in query order and fills fields in declaration order.
#[proc_macro_derive(DecodeRow)]
pub fn derive_decode_row(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let postgres = match crate_name("fast-postgres") {
        Ok(FoundCrate::Itself) => quote!(crate),
        Ok(FoundCrate::Name(name)) => {
            let ident = format_ident!("{name}");
            quote!(::#ident)
        }
        Err(error) => {
            return Error::new_spanned(input.ident, error)
                .into_compile_error()
                .into();
        }
    };

    expand_decode_row(input, postgres).into()
}

fn expand_decode_row(mut input: DeriveInput, postgres: TokenStream2) -> TokenStream2 {
    let name = input.ident;
    let Data::Struct(data) = input.data else {
        return Error::new_spanned(name, "DecodeRow can only be derived for structs")
            .into_compile_error();
    };

    let types = data.fields.iter().map(|field| &field.ty);
    let columns = quote!((#(#types,)*));
    input
        .generics
        .make_where_clause()
        .predicates
        .push(parse_quote!(#columns: #postgres::RowTypes<Values = #columns>));
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let members = data.fields.members();
    let indices = (0..data.fields.len()).map(Index::from);

    quote! {
        impl #impl_generics #postgres::DecodeRow for #name #ty_generics #where_clause {
            type Columns = #columns;
            type Output = Self;

            #[inline]
            fn from_values(values: #columns) -> Self {
                Self { #(#members: values.#indices,)* }
            }
        }
    }
}
