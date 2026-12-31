//! Attribute macros for declaring Hugtak node and relation types.
//!
//! Each attribute injects the private graph fields required by its trait,
//! implements `Visitable` and the trait itself, and (unless disabled with
//! `no_constructor`) generates a `new` constructor that keeps the graph
//! invariants intact.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{parse_macro_input, Fields, Ident, ItemStruct, Meta, Token, Type};

/// Name of the context parameter of generated structure and behavior constructors.
const CONTEXT_PARAMETER: &str = "hugtak_context";

/// Name of the target parameter of generated `new_with_other` constructors.
const OTHER_PARAMETER: &str = "hugtak_other";

#[derive(Clone, Copy)]
enum Kind {
    Node,
    Structure,
    Behavior,
}

impl Kind {
    fn attribute(self) -> &'static str {
        match self {
            Self::Node => "#[node]",
            Self::Structure => "#[structure]",
            Self::Behavior => "#[behavior]",
        }
    }

    /// Graph fields injected into the annotated struct, with their types.
    fn injected_fields(self) -> Vec<(&'static str, TokenStream2)> {
        let relation_list = quote!(::hugtak_core::RelationList);
        let parent = quote!(::std::sync::RwLock<::std::option::Option<::hugtak_core::ParentRef>>);
        match self {
            Self::Node => vec![
                ("relations", relation_list),
                ("clients", quote!(::hugtak_core::NodeClients)),
            ],
            Self::Structure => vec![
                ("parent", parent),
                ("children", relation_list),
                ("other", quote!(::std::sync::RwLock<::hugtak_core::NodeRef>)),
                ("clients", quote!(::hugtak_core::StructureClients)),
            ],
            Self::Behavior => vec![
                ("parent", parent),
                ("children", relation_list),
                (
                    "other",
                    quote!(::std::sync::RwLock<::hugtak_core::StructureRef>),
                ),
            ],
        }
    }
}

struct Options {
    constructor: bool,
}

fn parse_options(attr: TokenStream) -> syn::Result<Options> {
    let mut options = Options { constructor: true };
    let arguments = Punctuated::<Meta, Token![,]>::parse_terminated.parse(attr)?;
    for argument in arguments {
        match &argument {
            Meta::Path(path) if path.is_ident("no_constructor") => options.constructor = false,
            _ => {
                return Err(syn::Error::new_spanned(
                    argument,
                    "unsupported Hugtak attribute argument; expected `no_constructor`",
                ))
            }
        }
    }
    Ok(options)
}

fn expand(kind: Kind, options: Options, mut item: ItemStruct) -> syn::Result<TokenStream2> {
    // A unit struct (`struct Global;`) is accepted as an empty named struct.
    if matches!(item.fields, Fields::Unit) {
        item.fields = Fields::Named(syn::parse_quote!({}));
        item.semi_token = None;
    }
    if matches!(item.fields, Fields::Unnamed(_)) {
        return Err(syn::Error::new_spanned(
            &item.ident,
            format!(
                "{} requires a struct with named fields or a unit struct",
                kind.attribute()
            ),
        ));
    }

    let injected = kind.injected_fields();
    let Fields::Named(named) = &mut item.fields else {
        unreachable!("unit and tuple structs are handled above");
    };

    let mut user_fields: Vec<(Ident, Type)> = Vec::with_capacity(named.named.len());
    for field in &named.named {
        let ident = field.ident.clone().expect("named fields have identifiers");
        let reserved = injected.iter().any(|(name, _)| ident == name)
            || (!matches!(kind, Kind::Node)
                && (ident == CONTEXT_PARAMETER || ident == OTHER_PARAMETER));
        if reserved {
            return Err(syn::Error::new_spanned(
                &ident,
                format!(
                    "field `{ident}` is reserved by {}; Hugtak manages it automatically",
                    kind.attribute()
                ),
            ));
        }
        user_fields.push((ident, field.ty.clone()));
    }

    for (name, ty) in &injected {
        let ident = Ident::new(name, proc_macro2::Span::call_site());
        named.named.push(syn::parse_quote! { #ident: #ty });
    }

    let name = &item.ident;
    let vis = &item.vis;
    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
    let field_names: Vec<&Ident> = user_fields.iter().map(|(ident, _)| ident).collect();
    let field_types: Vec<&Type> = user_fields.iter().map(|(_, ty)| ty).collect();

    let trait_impls = match kind {
        Kind::Node => quote! {
            impl #impl_generics ::hugtak_core::Visitable for #name #ty_generics #where_clause {
                fn accept(&self, visitor: &mut dyn ::hugtak_core::Visitor) -> ::std::ops::ControlFlow<()> {
                    visitor.visit_node(self)
                }
            }
            impl #impl_generics ::hugtak_core::Node for #name #ty_generics #where_clause {
                fn relations(&self) -> &::hugtak_core::RelationList { &self.relations }
                fn clients(&self) -> &::hugtak_core::NodeClients { &self.clients }
                fn as_any(&self) -> &dyn ::std::any::Any { self }
            }
        },
        Kind::Structure => quote! {
            impl #impl_generics ::hugtak_core::Visitable for #name #ty_generics #where_clause {
                fn accept(&self, visitor: &mut dyn ::hugtak_core::Visitor) -> ::std::ops::ControlFlow<()> {
                    visitor.visit_structure(self)
                }
            }
            impl #impl_generics ::hugtak_core::Structure for #name #ty_generics #where_clause {
                fn parent(&self) -> &::std::sync::RwLock<::std::option::Option<::hugtak_core::ParentRef>> { &self.parent }
                fn children(&self) -> &::hugtak_core::RelationList { &self.children }
                fn other(&self) -> &::std::sync::RwLock<::hugtak_core::NodeRef> { &self.other }
                fn clients(&self) -> &::hugtak_core::StructureClients { &self.clients }
                fn as_any(&self) -> &dyn ::std::any::Any { self }
            }
        },
        Kind::Behavior => quote! {
            impl #impl_generics ::hugtak_core::Visitable for #name #ty_generics #where_clause {
                fn accept(&self, visitor: &mut dyn ::hugtak_core::Visitor) -> ::std::ops::ControlFlow<()> {
                    visitor.visit_behavior(self)
                }
            }
            impl #impl_generics ::hugtak_core::Behavior for #name #ty_generics #where_clause {
                fn parent(&self) -> &::std::sync::RwLock<::std::option::Option<::hugtak_core::ParentRef>> { &self.parent }
                fn children(&self) -> &::hugtak_core::RelationList { &self.children }
                fn other(&self) -> &::std::sync::RwLock<::hugtak_core::StructureRef> { &self.other }
                fn as_any(&self) -> &dyn ::std::any::Any { self }
            }
        },
    };

    let constructor = if options.constructor {
        let context = Ident::new(CONTEXT_PARAMETER, proc_macro2::Span::call_site());
        let other = Ident::new(OTHER_PARAMETER, proc_macro2::Span::call_site());
        match kind {
            Kind::Node => quote! {
                #[allow(dead_code)]
                impl #impl_generics #name #ty_generics #where_clause {
                    /// Creates a node with no relations and no clients.
                    #vis fn new(#(#field_names: #field_types),*) -> ::std::sync::Arc<Self> {
                        ::std::sync::Arc::new(Self {
                            #(#field_names,)*
                            relations: ::std::default::Default::default(),
                            clients: ::std::default::Default::default(),
                        })
                    }
                }
            },
            Kind::Structure => quote! {
                #[allow(dead_code)]
                impl #impl_generics #name #ty_generics #where_clause {
                    /// Creates a detached structure targeting `hugtak_other`.
                    ///
                    /// The structure is registered in the target's clients, so the
                    /// `other`/`clients` invariant holds from the start. Use
                    /// `hugtak_core::attach_structure` (or a sibling) to give it a
                    /// parent and `hugtak_core::set_structure_other` to retarget it.
                    #vis fn new_with_other(
                        #other: &::hugtak_core::NodeRef,
                        #(#field_names: #field_types),*
                    ) -> ::std::result::Result<::std::sync::Arc<Self>, ::hugtak_core::GraphError> {
                        let __hugtak_this = ::std::sync::Arc::new(Self {
                            #(#field_names,)*
                            parent: ::std::default::Default::default(),
                            children: ::std::default::Default::default(),
                            other: ::std::sync::RwLock::new(::std::sync::Arc::clone(#other)),
                            clients: ::std::default::Default::default(),
                        });
                        let __hugtak_ref: ::hugtak_core::StructureRef = __hugtak_this.clone();
                        ::hugtak_core::__private::register_new_structure(&__hugtak_ref)?;
                        ::std::result::Result::Ok(__hugtak_this)
                    }

                    /// Creates a detached structure targeting the context's `Undefined` node.
                    ///
                    /// Equivalent to `new_with_other(&context.undefined(), ...)`; prefer
                    /// `new_with_other` when the target is already known.
                    #vis fn new(
                        #context: &::hugtak_core::Context,
                        #(#field_names: #field_types),*
                    ) -> ::std::result::Result<::std::sync::Arc<Self>, ::hugtak_core::GraphError> {
                        Self::new_with_other(&#context.undefined(), #(#field_names),*)
                    }
                }
            },
            Kind::Behavior => quote! {
                #[allow(dead_code)]
                impl #impl_generics #name #ty_generics #where_clause {
                    /// Creates a detached behavior targeting `hugtak_other`.
                    ///
                    /// The behavior is registered in the target's clients, so the
                    /// `other`/`clients` invariant holds from the start. Use
                    /// `hugtak_core::attach_behavior` (or a sibling) to give it a
                    /// parent and `hugtak_core::set_behavior_other` to retarget it.
                    #vis fn new_with_other(
                        #other: &::hugtak_core::StructureRef,
                        #(#field_names: #field_types),*
                    ) -> ::std::result::Result<::std::sync::Arc<Self>, ::hugtak_core::GraphError> {
                        let __hugtak_this = ::std::sync::Arc::new(Self {
                            #(#field_names,)*
                            parent: ::std::default::Default::default(),
                            children: ::std::default::Default::default(),
                            other: ::std::sync::RwLock::new(::std::sync::Arc::clone(#other)),
                        });
                        let __hugtak_ref: ::hugtak_core::BehaviorRef = __hugtak_this.clone();
                        ::hugtak_core::__private::register_new_behavior(&__hugtak_ref)?;
                        ::std::result::Result::Ok(__hugtak_this)
                    }

                    /// Creates a detached behavior targeting the context's `Unbound` structure.
                    ///
                    /// Equivalent to `new_with_other(&context.unbound(), ...)`; prefer
                    /// `new_with_other` when the target is already known.
                    #vis fn new(
                        #context: &::hugtak_core::Context,
                        #(#field_names: #field_types),*
                    ) -> ::std::result::Result<::std::sync::Arc<Self>, ::hugtak_core::GraphError> {
                        Self::new_with_other(&#context.unbound(), #(#field_names),*)
                    }
                }
            },
        }
    } else {
        TokenStream2::new()
    };

    Ok(quote! {
        #item
        #trait_impls
        #constructor
    })
}

fn run(kind: Kind, attr: TokenStream, input: TokenStream) -> TokenStream {
    let item = parse_macro_input!(input as ItemStruct);
    match parse_options(attr).and_then(|options| expand(kind, options, item)) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Implements `Node`, injects private `relations` and `clients` fields, and
/// generates `fn new(<fields>) -> Arc<Self>`.
///
/// Pass `no_constructor` (`#[node(no_constructor)]`) to skip the constructor.
#[proc_macro_attribute]
pub fn node(attr: TokenStream, input: TokenStream) -> TokenStream {
    run(Kind::Node, attr, input)
}

/// Implements `Structure`, injects its private parent, children, target and
/// reverse-client fields, and generates two constructors:
///
/// - `fn new_with_other(&NodeRef, <fields>) -> Result<Arc<Self>, GraphError>`
/// - `fn new(&Context, <fields>) -> Result<Arc<Self>, GraphError>`, targeting
///   `Undefined`.
///
/// Pass `no_constructor` (`#[structure(no_constructor)]`) to skip both.
#[proc_macro_attribute]
pub fn structure(attr: TokenStream, input: TokenStream) -> TokenStream {
    run(Kind::Structure, attr, input)
}

/// Implements `Behavior`, injects its private parent, children and target
/// fields, and generates two constructors:
///
/// - `fn new_with_other(&StructureRef, <fields>) -> Result<Arc<Self>, GraphError>`
/// - `fn new(&Context, <fields>) -> Result<Arc<Self>, GraphError>`, targeting
///   `Unbound`.
///
/// Pass `no_constructor` (`#[behavior(no_constructor)]`) to skip both.
#[proc_macro_attribute]
pub fn behavior(attr: TokenStream, input: TokenStream) -> TokenStream {
    run(Kind::Behavior, attr, input)
}
