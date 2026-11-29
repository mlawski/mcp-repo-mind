; Tag query for TypeScript and TSX. See src/lang/query.rs for the capture conventions.

(function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @def.function

(generator_function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @def.function

(function_signature
  name: (identifier) @name) @def.function

(class_declaration
  name: (type_identifier) @name
  body: (class_body) @body) @def.class

(abstract_class_declaration
  name: (type_identifier) @name
  body: (class_body) @body) @def.class

(method_definition
  name: [(property_identifier) (private_property_identifier)] @name
  body: (statement_block) @body) @def.method

(method_signature
  name: [(property_identifier) (private_property_identifier)] @name) @def.method

(abstract_method_signature
  name: [(property_identifier) (private_property_identifier)] @name) @def.method

(public_field_definition
  name: [(property_identifier) (private_property_identifier)] @name
  value: (arrow_function body: (_) @body)) @def.function

(variable_declarator
  name: (identifier) @name
  value: (arrow_function body: (_) @body)) @def.function

(variable_declarator
  name: (identifier) @name
  value: (function_expression body: (statement_block) @body)) @def.function

(variable_declarator
  name: (identifier) @name
  value: (generator_function body: (statement_block) @body)) @def.function

(interface_declaration
  name: (type_identifier) @name
  body: (interface_body) @body) @def.interface

(type_alias_declaration
  name: (type_identifier) @name) @def.type

(enum_declaration
  name: (identifier) @name
  body: (enum_body) @body) @def.enum

(internal_module
  name: (_) @name
  body: (statement_block) @body) @def.module

(call_expression function: (identifier) @ref.call)
(call_expression function: (member_expression property: (property_identifier) @ref.call))
(new_expression constructor: (identifier) @ref.call)
