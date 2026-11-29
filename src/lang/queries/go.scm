; Tag query for Go. See src/lang/query.rs for the capture conventions.

(function_declaration
  name: (identifier) @name
  body: (block) @body) @def.function

(method_declaration
  receiver: (parameter_list
    (parameter_declaration type: (pointer_type (type_identifier) @scope)))
  name: (field_identifier) @name
  body: (block) @body) @def.method

(method_declaration
  receiver: (parameter_list
    (parameter_declaration type: (type_identifier) @scope))
  name: (field_identifier) @name
  body: (block) @body) @def.method

(method_declaration
  receiver: (parameter_list
    (parameter_declaration
      type: (pointer_type (generic_type type: (type_identifier) @scope))))
  name: (field_identifier) @name
  body: (block) @body) @def.method

(method_declaration
  name: (field_identifier) @name
  body: (block) @body) @def.method

(type_spec
  name: (type_identifier) @name
  type: (struct_type (field_declaration_list) @body)) @def.struct

(type_spec
  name: (type_identifier) @name
  type: (interface_type) @body) @def.interface

(type_spec
  name: (type_identifier) @name) @def.type

(type_alias
  name: (type_identifier) @name) @def.type

(method_elem
  name: (field_identifier) @name) @def.method

(const_spec
  name: (identifier) @name) @def.const

(call_expression function: (identifier) @ref.call)
(call_expression function: (selector_expression field: (field_identifier) @ref.call))
