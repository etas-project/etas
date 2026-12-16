# Source Grammar

EBNF describes source syntax, not additional keywords. Linked chapters define semantics. Examples use four spaces.

## 1. Lexical Rules

- `//` comments end at the newline; `/* ... */` comments end at the first
  `*/` and do not nest. Comments have no semantic effect.
- Strings and characters support `\\u{...}` Unicode scalar escapes with one
  to six hexadecimal digits.
- Names such as `Result`, `Index`, `infer` and `join` are resolved standard
  contracts, not keywords. See [Library Boundaries](01-overview.md#4-language-and-library-boundaries).
- The `^` reflection extension is specified [separately](18-reflection-and-checked-code-generation.md).

## 2. Grammar

### 2.1 Modules And Items

```ebnf
Program       ::= ModuleDecl? ImportDecl* Item*

ModuleDecl    ::= "module" Path ";"
ImportDecl    ::= Visibility? "import" ImportTree ";"
ImportTree    ::= Path ImportTail?
ImportTail    ::= "as" Ident
                | ".*"
                | ".{" ImportTreeList "}"
ImportTreeList
              ::= ImportTreeEntry ("," ImportTreeEntry)* ","?
ImportTreeEntry
              ::= Ident ImportTail?

Item          ::= Annotation* Visibility? ExportableItemDecl
                | Annotation* ImplDecl

Annotation    ::= "@" Path AnnotationArgs?
AnnotationArgs
              ::= "(" AnnotationArgList? ")"
AnnotationArgList
              ::= AnnotationArg ("," AnnotationArg)* ","?
AnnotationArg ::= Expr
                | Ident "=" Expr

ExportableItemDecl
              ::= AliasDecl | TypeDecl | EnumDecl | SpecDecl | TopLevelLetDecl
                | EffectDecl | ToolDecl | AgentDecl | ProtocolDecl | FlowDecl
```

Imports, visibility, annotation placement and constant-argument checks follow [General Constructs](02-general-programming-constructs.md#10-modules-packages-and-imports).

### 2.2 Types

```ebnf
AliasDecl     ::= "alias" Ident TypeParams? "=" TypeExpr ";"

TypeDecl      ::= "type" Ident TypeParams? ";"  // exactly an empty nominal record: type T = {};
                | "type" Ident TypeParams? "=" TypeExpr ";"
                | "type" Ident TypeParams? "=" RecordType

EnumDecl      ::= "enum" Ident TypeParams? "{" EnumVariants? "}"
EnumVariants  ::= EnumVariant ("," EnumVariant)* ","?
EnumVariant   ::= Ident
                | Ident "(" VariantParams? ")"
                | Ident "{" VariantFields? "}"
VariantParams ::= VariantParam ("," VariantParam)* ","?
VariantParam  ::= (Ident ":")? TypeExpr
VariantFields ::= VariantField ("," VariantField)* ","?
VariantField  ::= Ident ":" TypeExpr

SpecDecl     ::= "spec" Ident TypeParams? SpecKindAnn? SpecDeclTail
SpecKindAnn  ::= ":" SpecKind
SpecKind     ::= "type" | "callable" | "trace"
SpecDeclTail ::= SpecEntailment? (";" | SpecBlock)
                | TypeExpr "=>" ArrowResult ";"
                | "=" SpecExpr ";"
SpecEntailment
              ::= "~" BoundList
SpecBlock    ::= "{" SpecItem* "}"
SpecItem     ::= Visibility? SpecFlowSig
SpecFlowSig  ::= "flow" Ident TypeParams? ParamList ReturnType EffectSuffix? ";"

SpecExpr     ::= SpecOr
SpecOr       ::= SpecAnd ("|" SpecAnd)*
SpecAnd      ::= SpecUnary ("&" SpecUnary)*
SpecUnary    ::= ("+" | "-") EffectPattern
                | SpecTemporal
SpecTemporal ::= SpecPrimary ((">>" | "<<") SpecPrimary)?
SpecPrimary  ::= SpecRef
                | EffectPattern
                | "(" SpecExpr ")"

ImplDecl      ::= TypeImplDecl | SpecImplDecl
TypeImplDecl  ::= "impl" TypeParams? ImplTarget "{" ImplItem* "}"
SpecImplDecl ::= "impl" TypeParams? (TypeExpr | ImplTarget) DeclarationConformance (";" | "{" SpecImplItem* "}")
ImplTarget    ::= Path ImplArgs?
ImplArgs      ::= "<" ImplArg ("," ImplArg)* ","? ">"
ImplArg       ::= TypeExpr | Ident "~" BoundList
ImplItem      ::= Annotation* Visibility? FlowDecl
                | Annotation* Visibility? ToolDecl
                | EffectActionDecl
SpecImplItem ::= Annotation* Visibility? (FlowDecl | ToolDecl)

TypeExpr      ::= PrimaryType | ArrowType
ArrowType     ::= (PrimaryType | "(" ")") "->" ArrowResult
ArrowResult   ::= ArrowType | PrimaryType EffectSuffix?
ReturnType    ::= "->" TypeExpr

HandlerType   ::= "!" "[" EffectList HandlerTail? "]"
HandlerTail   ::= HandlerProduced? HandlerResult?
HandlerProduced
              ::= "=>" HandlerOutput
HandlerOutput ::= EffectList | "[" "]"
HandlerResult ::= "for" TypeExpr

PrimaryType   ::= PrimitiveType | HandlerType
                | ExistentialType
                | Path TypeArgs?
                | RecordType
                | TupleType
                | "(" TypeExpr ")"

ExistentialType
              ::= "?" "~" BoundList

PrimitiveType ::= "bool" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize"
                | "u8" | "u16" | "u32" | "u64" | "u128" | "usize"
                | "f32" | "f64" | "char" | "string" | "bytes" | "unit" | "never"

RecordType    ::= "{" FieldDecl* "}"
FieldDecl     ::= Visibility? Ident ":" TypeExpr ("=" Expr)? ","?
                | InjectAnnotation Visibility? Ident ":" TypeExpr ","?
InjectAnnotation
              ::= "@" "inject" ("(" ActionRef ")")?
Visibility    ::= "private" | "public"

TupleType     ::= "(" TypeExpr "," TypeList? ")"
TypeList      ::= TypeExpr ("," TypeExpr)* ","?
TypeParams    ::= "<" TypeParam ("," TypeParam)* ","? ">"
TypeParam     ::= Ident TypeParamBound?
                | "effect" Ident TypeParamBound?
TypeParamBound::= "~" BoundList
BoundList     ::= Bound ("+" Bound)*
Bound         ::= SpecRef
TypeArgs      ::= "<" TypeList ">"

SpecSatisfaction
              ::= "~" SpecRef
SpecRef      ::= Path TypeArgs?
DeclarationConformance
              ::= "~" DeclarationConformanceRef
DeclarationConformanceRef
              ::= Path TypeArgs?
                | "(" SpecExpr ")"

EffectSuffix  ::= "!" EffectRow
EffectRow     ::= "[" EffectList? "]"
EffectList    ::= EffectRef ("," EffectRef)* ","?
Effect        ::= Path StaticEffectArgs?
EffectRef     ::= Effect | ActionRef
ActionRef     ::= Effect "::" Ident StaticEffectArgs?
StaticEffectArgs
              ::= "<" StaticEffectArgList? ">"
StaticEffectArgList
              ::= StaticEffectArg ("," StaticEffectArg)* ","?
StaticEffectArg
              ::= TypeExpr
                | Member
                | Literal
                | StableResourcePath
                | ConstPath
                | "_"
```

```ebnf
EffectDecl    ::= "effect" Ident TypeParams? ("extends" Effect)? (";" | EffectBlock)
EffectBlock   ::= "{" EffectActionDecl* "}"
EffectActionDecl
              ::= "action" Ident TypeParams? ParamList ReturnType EffectSuffix? ";"
```

[Types](05-type-system-and-errors.md) defines kinds. Only nominal record/agent fields admit [defaults](02-general-programming-constructs.md#7-composite-types) or [injection](02-general-programming-constructs.md#72-scoped-injection).

### 2.3 Top-Level Bindings

```ebnf
TopLevelLetDecl
              ::= "let" Ident TypeAnnot? "=" Expr ";"
TypeAnnot     ::= ":" TypeExpr
```

Immutable module bindings cannot run actions. See [Top-Level Bindings](02-general-programming-constructs.md#31-top-level-bindings).

### 2.4 Flows

```ebnf
FlowDecl      ::= "flow" Ident TypeParams? FlowSignature FlowClause* FlowBody FlowHandler?
FlowSignature ::= ParamList ("->" TypeExpr)? EffectSuffix?
FlowBody      ::= Block | "=" Expr ";"?
FlowHandler   ::= "with" HandlerArg

ParamList     ::= "(" ParamListInner? ")"
ParamListInner::= Param ("," Param)* ","?
                | ReceiverParam ("," Param)* ","?
Param         ::= Ident ":" TypeExpr DefaultArg?
                | InjectAnnotation Ident ":" TypeExpr
DefaultArg    ::= "=" Expr
ReceiverParam ::= "self" | "var" "self"

FlowClause    ::= DeclarationConformance
```

[Flows](02-general-programming-constructs.md#4-flows-as-the-ordinary-callable-unit) infer result and row independently. Arrows associate right; only the nearest arrow at each depth takes a row. Group a returned arrow to bound the outer flow.

### 2.5 Tools, Agents, Persistent Resources

```ebnf
ToolDecl      ::= "tool" Path ParamList ReturnType EffectSuffix? ToolClause* ToolBody
ToolBody      ::= Block | ";"
ToolClause    ::= DeclarationConformance

AgentDecl     ::= "agent" Ident TypeParams? "=" RecordType ";"?
```

Agent blocks contain private fields only; methods are explicit `impl` members. Bodyless tools require a resolved imported implementation. See [Agents And Tools](03-agents-tools-prompts-memory.md).

### 2.6 Trace Specs And Protocols

```ebnf
EffectPattern ::= Path EffectPatternArgs? ("::" Ident EffectPatternArgs?)?
EffectPatternArgs
              ::= "<" EffectPatternArgList? ">"
EffectPatternArgList
              ::= EffectPatternArg ("," EffectPatternArg)* ","?
EffectPatternArg
              ::= Ident "~" BoundList
                | StaticEffectArg

ProtocolDecl  ::= "protocol" Ident "{" ProtocolMsg* "}"
ProtocolMsg   ::= Path "->" Path ":" TypeExpr ";"
```

[Trace specs](05-type-system-and-errors.md#154-trace-specs) use static selectors, not runtime payloads. Protocols describe role/message exchange.

### 2.7 Statements

```ebnf
Block         ::= "{" Stmt* FinalExpr? "}"
FinalExpr     ::= Expr

Stmt          ::= LetStmt | VarStmt | AssignStmt | IfStmt | MatchStmt
                | ForStmt | WhileStmt | RetryStmt | ResumeStmt | FinishStmt
                | ReturnStmt | BreakStmt | ContinueStmt | BlockStmt | ExprStmt

LetStmt       ::= "let" Pattern TypeAnnot? "=" Expr ";"
VarStmt       ::= "var" Pattern TypeAnnot? "=" Expr ";"
AssignStmt    ::= Expr "=" Expr ";"

HeadExpr      ::= Expr  // record expressions require grouping at head delimiter depth
IfStmt        ::= "if" HeadExpr Block ("else" (IfStmt | Block))?
MatchStmt     ::= "match" HeadExpr "{" MatchArm* "}"
MatchArm      ::= Pattern "=>" (Expr | Block) ","?

LocalAnnotation
              ::= Annotation  // checked: only the recognized @limits contract
ForStmt       ::= LocalAnnotation* "for" Pattern "in" HeadExpr Block
WhileStmt     ::= LocalAnnotation* "while" HeadExpr Block
RetryStmt     ::= LocalAnnotation* "retry" Block
AnnotatedBlock
              ::= LocalAnnotation+ Block
BlockStmt     ::= Block | AnnotatedBlock

ResumeStmt    ::= "resume" Expr? ";"
FinishStmt    ::= "finish" Expr ";"

ReturnStmt    ::= "return" Expr? ";"
BreakStmt     ::= "break" ";"
ContinueStmt  ::= "continue" ";"
ExprStmt      ::= Expr ";"
```

`?` never replaces `;`. See [Handlers](06-effect-system-and-inference.md) and [limits](04-flows-human-gates-and-protocols.md#14-resource-contracts-and-budgeted-loops).

### 2.8 Expressions

```ebnf
Expr          ::= Literal | ItemName | RecordExpr | TupleExpr | GroupExpr
                | ArrayExpr | ListExpr | EmptySeq | EmptyBraces | MapExpr | SetExpr | RangeExpr
                | CallExpr | MethodCallExpr | SpecMethodCallExpr | FieldExpr
                | PerformExpr | HandleExpr | HandlerExpr | LambdaExpr
                | StageComposeExpr | PipelineExpr | IndexExpr | SliceExpr
                | TryExpr | UnaryExpr | BinaryExpr | IfExpr | MatchExpr
                | Block | AnnotatedBlock

CallExpr      ::= Expr TypeArgs? "(" ArgList? ")"
MethodCallExpr::= Expr "." Ident TypeArgs? "(" ArgList? ")"
SpecMethodCallExpr
              ::= Expr "::" SpecRef "::" Ident TypeArgs? "(" ArgList? ")"
ActionUse     ::= ActionRef | Ident StaticEffectArgs?
PerformExpr   ::= "perform" ActionUse "(" ArgList? ")"
HandleExpr    ::= "handle" Expr "with" HandlerArg
                | Expr "with" HandlerArg
HandlerArg    ::= HandlerBlock | Expr  // Handler value, not a bare block
HandlerExpr   ::= "handler" HandlerBlock
HandlerBlock  ::= "{" HandlerArm* Ident? "}"  // optional final dependency shorthand
HandlerArm    ::= ActionUse "(" PatternList? ")" ContinuationBinder? "=>" HandlerArmBody
                | InjectionHead "=>" Expr (";" | ",")
                | Ident (";" | ",")
InjectionHead ::= Ident | (Ident | "_") ":" TypeExpr
ContinuationBinder
              ::= "as" Ident
HandlerArmBody
              ::= ResumeStmt | FinishStmt | Block | Expr ";"
StageComposeExpr ::= Expr "|" Expr
PipelineExpr  ::= Expr "~>" Expr
LambdaExpr    ::= (Ident | "(" LambdaParams? ")") "=>" Expr
LambdaParams  ::= LambdaParam ("," LambdaParam)* ","?
LambdaParam   ::= Ident TypeAnnot?

ArgList       ::= Arg ("," Arg)* ","?
Arg           ::= Ident "=" Expr | Expr

RecordExpr    ::= ItemName "{" Fields? "}" | "{" AnonFields "}"
Fields        ::= FieldInit ("," FieldInit)* ","?
FieldInit     ::= Ident ("=" Expr)?
AnonFields    ::= Ident "=" Expr | FieldInit "," Fields?
EmptyBraces   ::= "{" "}"
GroupExpr     ::= "(" Expr ")"
TupleExpr     ::= "(" ")" | "(" Expr "," CommaExprList? ")"
EmptySeq      ::= "[" "]"
ArrayExpr     ::= "[" CommaExprList "]"
ListExpr      ::= "[" Expr ";" SemiExprList? "]" | Expr "::" Expr
MapExpr       ::= "{" MapEntry ("," MapEntry)* ","? "}"
MapEntry      ::= Expr "=>" Expr
SetExpr       ::= "#{" CommaExprList? "}"
RangeExpr     ::= "[" Expr "," Expr ")"
                | "(" Expr "," Expr "]"

CommaExprList ::= Expr ("," Expr)* ","?
SemiExprList  ::= Expr (";" Expr)* ";"?

FieldExpr     ::= Expr "." Ident
IndexExpr     ::= Expr "[" Expr "]"
SliceExpr     ::= Expr "[" Expr "," Expr ")"
                | Expr "(" Expr "," Expr "]"
TryExpr       ::= Expr "?"
UnaryExpr     ::= UnaryOp Expr
BinaryExpr    ::= Expr BinaryOp Expr
IfExpr        ::= "if" HeadExpr Block "else" Block
MatchExpr     ::= MatchStmt

UnaryOp       ::= "!" | "-" | "^"
BinaryOp      ::= "==" | "!=" | "<" | "<=" | ">" | ">="
                | "+" | "-" | "*" | "/" | "%" | "^"
                | "&&" | "||"
```

Only `perform` and action arms permit [short actions](06-effect-system-and-inference.md#action-name-resolution) such as `check(draft)` when unique. Rows, trace specs and `@inject(Auth::current_user)` require qualified actions; effect tags remain distinct.

In expression position, `{x}` is a block; `{x,}`, `{x,y}` and `{x = e}` are records. An entry `=>` selects a map (`{x => y}`); group a lambda (`{(x => y)}`). In block-only positions and as an empty lambda or arm body, `{}` is a block. Otherwise `{}` needs record/map context; `[]` needs Array/List context. Group [records](02-general-programming-constructs.md#7-composite-types) in control heads. Resolve `P {x}` as construction or update by head kind; updates are not patterns.

**Operator precedence and associativity** (tightest first)

| Operators | Association | Meaning |
|---|---|---|
| `::` (qualified), `.`, calls, indexing, slicing, `?` | Left | Selection, application, Error to Result |
| Prefix `!`, `-`, `^` | Right | Not, negate, [reflect](18-reflection-and-checked-code-generation.md) |
| `*`, `/`, `%` | Left | Multiplicative |
| `+`, `-` | Left | Arithmetic, concatenation, Handler merge |
| `^` | Left | XOR, same `std.math.Integer` type in and out |
| `<`, `<=`, `>`, `>=` | Left | Ordering |
| `==`, `!=` | Left | Equality |
| `&&` | Left | Short-circuit AND |
| `\|\|` | Left | Short-circuit OR |
| `\|` | Left | [Stage composition](04-flows-human-gates-and-protocols.md#12-stage-composition) |
| `::` (cons) | Right | List construction |
| `~>` | Left | Application or Handler nesting |
| `with` | Left | Handler installation |
| `=>` | Right | Lambda body |

`e with h?` means `e with (h?)`; `(e with h)?` and `e with { ... }?` capture errors of the handled expression. See [arms](06-effect-system-and-inference.md#22-handler-scope) and [composition](06-effect-system-and-inference.md#24-handler-composition).

Trace specs: unary `+`/`-` or non-chaining `>>`/`<<`, then `&`, then `|` (both left). `~` imposes a constraint. Outside expressions, `=>` separates arms, entries or callable spec input/output; `? ~ S` is existential.

### 2.9 Names And Patterns

```ebnf
Path          ::= Ident ("." Ident)*
Member        ::= (Path TypeArgs? | PrimitiveType) "::" Ident
ItemName      ::= Path | Member
PathList      ::= Path (";" Path)* ";"?

Pattern       ::= Ident | "_" | LiteralPattern | "(" Pattern ")"
                | TuplePattern | ListPattern | RecordPattern | VariantPattern
LiteralPattern::= "true" | "false" | IntegerLiteral | StringLiteral | CharLiteral
TuplePattern  ::= "(" Pattern "," PatternList? ")"
ListPattern   ::= "[" "]"
                | PatternAtom "::" Pattern
PatternAtom   ::= Ident | "_" | LiteralPattern | TuplePattern
                | RecordPattern | VariantPattern | "[" "]"
RecordPattern ::= Path? "{" PatternField* "}"
PatternField  ::= Ident (":" Pattern)? ","?
VariantPattern::= ItemName ("(" PatternList? ")" | "{" PatternField* "}")?
PatternList   ::= Pattern ("," Pattern)* ","?
```

`.` selects module items or instance fields/methods. Use `::` for actions, explicit spec dispatch (`x::S::m()`), associated functions, member identities and enum variants. In expressions and patterns, resolve qualification by owner kind before list cons (`h :: t`), independent of whitespace. Unknown members are errors, not cons.

[Pattern rules](05-type-system-and-errors.md#112-algebraic-data-types-and-recursion): literals match constants, fields occur once, no injection.
