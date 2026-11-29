; Tag query for Python. See src/lang/query.rs for the capture conventions.

(class_definition
  name: (identifier) @name
  body: (block) @body) @def.class

(function_definition
  name: (identifier) @name
  body: (block) @body) @def.function

(call function: (identifier) @ref.call)
(call function: (attribute attribute: (identifier) @ref.call))
