; Tag query for JavaScript and JSX. See src/lang/query.rs for the capture conventions.

(function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @def.function

(generator_function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @def.function

(class_declaration
  name: (identifier) @name
  body: (class_body) @body) @def.class

(method_definition
  name: [(property_identifier) (private_property_identifier)] @name
  body: (statement_block) @body) @def.method

(field_definition
  property: [(property_identifier) (private_property_identifier)] @name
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

(call_expression function: (identifier) @ref.call)
(call_expression function: (member_expression property: (property_identifier) @ref.call))
(new_expression constructor: (identifier) @ref.call)
