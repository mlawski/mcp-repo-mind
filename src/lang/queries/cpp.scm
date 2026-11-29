; Tag query for C++. See src/lang/query.rs for the capture conventions.

(function_definition
  declarator: (function_declarator declarator: (_) @name)
  body: (compound_statement) @body) @def.function

(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator declarator: (_) @name))
  body: (compound_statement) @body) @def.function

(function_definition
  declarator: (reference_declarator
    (function_declarator declarator: (_) @name))
  body: (compound_statement) @body) @def.function

(declaration
  declarator: (function_declarator declarator: (_) @name)) @def.function

(declaration
  declarator: (pointer_declarator
    declarator: (function_declarator declarator: (_) @name))) @def.function

(declaration
  declarator: (reference_declarator
    (function_declarator declarator: (_) @name))) @def.function

(field_declaration
  declarator: (function_declarator declarator: (_) @name)) @def.function

(field_declaration
  declarator: (pointer_declarator
    declarator: (function_declarator declarator: (_) @name))) @def.function

(field_declaration
  declarator: (reference_declarator
    (function_declarator declarator: (_) @name))) @def.function

(class_specifier
  name: (_) @name
  body: (field_declaration_list) @body) @def.class

(struct_specifier
  name: (_) @name
  body: (field_declaration_list) @body) @def.struct

(union_specifier
  name: (_) @name
  body: (field_declaration_list) @body) @def.union

(enum_specifier
  name: (_) @name
  body: (enumerator_list) @body) @def.enum

(type_definition
  type: (struct_specifier body: (field_declaration_list) @body)
  declarator: (type_identifier) @name) @def.struct

(type_definition
  type: (enum_specifier body: (enumerator_list) @body)
  declarator: (type_identifier) @name) @def.enum

(type_definition
  declarator: (type_identifier) @name) @def.type

(alias_declaration
  name: (type_identifier) @name) @def.type

(namespace_definition
  name: (_) @name
  body: (declaration_list) @body) @def.module

(preproc_function_def
  name: (identifier) @name) @def.macro

(preproc_def
  name: (identifier) @name
  value: (preproc_arg)) @def.const

(call_expression function: (identifier) @ref.call)
(call_expression function: (field_expression field: (field_identifier) @ref.call))
(call_expression function: (qualified_identifier name: (identifier) @ref.call))
(call_expression function: (qualified_identifier
  name: (qualified_identifier name: (identifier) @ref.call)))
(call_expression function: (template_function name: (identifier) @ref.call))
(call_expression function: (qualified_identifier
  name: (template_function name: (identifier) @ref.call)))
