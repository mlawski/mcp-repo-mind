; Tag query for Rust. See src/lang/query.rs for the capture conventions.

(function_item
  name: (identifier) @name
  body: (block) @body) @def.function

(function_signature_item
  name: (identifier) @name) @def.function

(struct_item
  name: (type_identifier) @name) @def.struct

(struct_item
  name: (type_identifier) @name
  body: (field_declaration_list) @body) @def.struct

(enum_item
  name: (type_identifier) @name
  body: (enum_variant_list) @body) @def.enum

(union_item
  name: (type_identifier) @name
  body: (field_declaration_list) @body) @def.union

(trait_item
  name: (type_identifier) @name
  body: (declaration_list) @body) @def.trait

(impl_item
  type: (type_identifier) @name
  body: (declaration_list) @body) @def.impl

(impl_item
  type: (generic_type type: (type_identifier) @name)
  body: (declaration_list) @body) @def.impl

(impl_item
  type: (scoped_type_identifier name: (type_identifier) @name)
  body: (declaration_list) @body) @def.impl

(mod_item
  name: (identifier) @name
  body: (declaration_list) @body) @def.module

(type_item
  name: (type_identifier) @name) @def.type

(const_item
  name: (identifier) @name) @def.const

(static_item
  name: (identifier) @name) @def.const

(macro_definition
  name: (identifier) @name) @def.macro

(call_expression function: (identifier) @ref.call)
(call_expression function: (field_expression field: (field_identifier) @ref.call))
(call_expression function: (scoped_identifier name: (identifier) @ref.call))
(generic_function function: (identifier) @ref.call)
(generic_function function: (field_expression field: (field_identifier) @ref.call))
(generic_function function: (scoped_identifier name: (identifier) @ref.call))
(macro_invocation macro: (identifier) @ref.call)
(macro_invocation macro: (scoped_identifier name: (identifier) @ref.call))
