//! Attribute macros for declaring Hugtak node and relation types.

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Fields, ItemStruct};

fn has_field(fields: &Fields, name: &str) -> bool {
    match fields {
        Fields::Named(named) => named
            .named
            .iter()
            .any(|field| field.ident.as_ref().is_some_and(|ident| ident == name)),
        _ => false,
    }
}

fn add_field(item: &mut ItemStruct, name: &str, ty: proc_macro2::TokenStream) -> syn::Result<()> {
    let already_present = has_field(&item.fields, name);
    match &mut item.fields {
        Fields::Named(fields) => {
            if !already_present {
                let ident = syn::Ident::new(name, proc_macro2::Span::call_site());
                fields.named.push(syn::parse_quote! { pub #ident: #ty });
            }
            Ok(())
        }
        _ => Err(syn::Error::new_spanned(
            &item,
            "Hugtak attributes currently require a struct with named fields",
        )),
    }
}

fn expand_node(mut item: ItemStruct) -> syn::Result<proc_macro2::TokenStream> {
    add_field(&mut item, "relations", quote!(::hugtak_core::RelationList))?;
    add_field(&mut item, "clients", quote!(::hugtak_core::NodeClients))?;
    let name = &item.ident;
    Ok(quote! {
        #item
        impl ::hugtak_core::Visitable for #name {
            fn accept(&self, visitor: &mut dyn ::hugtak_core::Visitor) -> ::std::ops::ControlFlow<()> {
                visitor.visit_node(self)
            }
        }
        impl ::hugtak_core::Node for #name {
            fn relations(&self) -> &::hugtak_core::RelationList { &self.relations }
            fn clients(&self) -> &::hugtak_core::NodeClients { &self.clients }
            fn as_any(&self) -> &dyn ::std::any::Any { self }
        }
    })
}

fn expand_structure(mut item: ItemStruct) -> syn::Result<proc_macro2::TokenStream> {
    add_field(
        &mut item,
        "parent",
        quote!(::std::sync::RwLock<Option<::hugtak_core::ParentRef>>),
    )?;
    add_field(&mut item, "children", quote!(::hugtak_core::RelationList))?;
    add_field(
        &mut item,
        "other",
        quote!(::std::sync::RwLock<::hugtak_core::NodeRef>),
    )?;
    add_field(
        &mut item,
        "clients",
        quote!(::hugtak_core::StructureClients),
    )?;
    let name = &item.ident;
    Ok(quote! {
        #item
        impl ::hugtak_core::Visitable for #name {
            fn accept(&self, visitor: &mut dyn ::hugtak_core::Visitor) -> ::std::ops::ControlFlow<()> {
                visitor.visit_structure(self)
            }
        }
        impl ::hugtak_core::Structure for #name {
            fn parent(&self) -> &::std::sync::RwLock<Option<::hugtak_core::ParentRef>> { &self.parent }
            fn children(&self) -> &::hugtak_core::RelationList { &self.children }
            fn other(&self) -> &::std::sync::RwLock<::hugtak_core::NodeRef> { &self.other }
            fn clients(&self) -> &::hugtak_core::StructureClients { &self.clients }
            fn as_any(&self) -> &dyn ::std::any::Any { self }
        }
    })
}

fn expand_behavior(mut item: ItemStruct) -> syn::Result<proc_macro2::TokenStream> {
    add_field(
        &mut item,
        "parent",
        quote!(::std::sync::RwLock<Option<::hugtak_core::ParentRef>>),
    )?;
    add_field(&mut item, "children", quote!(::hugtak_core::RelationList))?;
    add_field(
        &mut item,
        "other",
        quote!(::std::sync::RwLock<::hugtak_core::StructureRef>),
    )?;
    let name = &item.ident;
    Ok(quote! {
        #item
        impl ::hugtak_core::Visitable for #name {
            fn accept(&self, visitor: &mut dyn ::hugtak_core::Visitor) -> ::std::ops::ControlFlow<()> {
                visitor.visit_behavior(self)
            }
        }
        impl ::hugtak_core::Behavior for #name {
            fn parent(&self) -> &::std::sync::RwLock<Option<::hugtak_core::ParentRef>> { &self.parent }
            fn children(&self) -> &::hugtak_core::RelationList { &self.children }
            fn other(&self) -> &::std::sync::RwLock<::hugtak_core::StructureRef> { &self.other }
            fn as_any(&self) -> &dyn ::std::any::Any { self }
        }
    })
}

fn run(
    input: TokenStream,
    expand: fn(ItemStruct) -> syn::Result<proc_macro2::TokenStream>,
) -> TokenStream {
    let item = parse_macro_input!(input as ItemStruct);
    match expand(item) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Implements `Node` and injects `relations` and `clients` fields.
#[proc_macro_attribute]
pub fn node(_attr: TokenStream, input: TokenStream) -> TokenStream {
    run(input, expand_node)
}

/// Implements `Structure` and injects its parent, children, strongly owned target, and weak reverse clients.
#[proc_macro_attribute]
pub fn structure(_attr: TokenStream, input: TokenStream) -> TokenStream {
    run(input, expand_structure)
}

/// Implements `Behavior` and injects its parent, children, and strongly owned target.
#[proc_macro_attribute]
pub fn behavior(_attr: TokenStream, input: TokenStream) -> TokenStream {
    run(input, expand_behavior)
}
