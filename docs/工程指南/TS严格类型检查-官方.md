<!-- TSConfig 参考 (TSConfig Reference) -->
<!-- 来源: https://www.typescriptlang.org/zh/tsconfig/ -->
<!-- 内容抓取自该页面渲染后的正文，按原文顺序整理为 Markdown。 -->


# TSConfig Reference


## 


## TSConfig 前言

目录中的 TSConfig 文件表明该目录是 TypeScript 或 JavaScript 项目的根目录。 TSConfig 文件可以是 tsconfig.json 或 jsconfig.json，它们的配置项和行为相同。

此页涵盖了 TSConfig 文件中可用的所有不同选项。本页从每个选项的概述开始，到 JSON 文件的根属性，然后是compilerOptions（大部分选项），最后是 watchOptions。


## Compiler Options


### Top Level

- files,
- extends,
- include,
- exclude and
- references


### "compilerOptions"


#### Type Checking

- allowUnreachableCode,
- allowUnusedLabels,
- alwaysStrict,
- exactOptionalPropertyTypes,
- noFallthroughCasesInSwitch,
- noImplicitAny,
- noImplicitOverride,
- noImplicitReturns,
- noImplicitThis,
- noPropertyAccessFromIndexSignature,
- noUncheckedIndexedAccess,
- noUnusedLocals,
- noUnusedParameters,
- strict,
- strictBindCallApply,
- strictBuiltinIteratorReturn,
- strictFunctionTypes,
- strictNullChecks,
- strictPropertyInitialization and
- useUnknownInCatchVariables


#### Modules

- allowArbitraryExtensions,
- allowImportingTsExtensions,
- allowUmdGlobalAccess,
- baseUrl,
- customConditions,
- module,
- moduleResolution,
- moduleSuffixes,
- noResolve,
- noUncheckedSideEffectImports,
- paths,
- resolveJsonModule,
- resolvePackageJsonExports,
- resolvePackageJsonImports,
- rewriteRelativeImportExtensions,
- rootDir,
- rootDirs,
- typeRoots and
- types


#### Emit

- declaration,
- declarationDir,
- declarationMap,
- downlevelIteration,
- emitBOM,
- emitDeclarationOnly,
- importHelpers,
- inlineSourceMap,
- inlineSources,
- mapRoot,
- newLine,
- noEmit,
- noEmitHelpers,
- noEmitOnError,
- outDir,
- outFile,
- preserveConstEnums,
- removeComments,
- sourceMap,
- sourceRoot and
- stripInternal


#### JavaScript Support

- allowJs,
- checkJs and
- maxNodeModuleJsDepth


#### Editor Support

- disableSizeLimit and
- plugins


#### Interop Constraints

- allowSyntheticDefaultImports,
- erasableSyntaxOnly,
- esModuleInterop,
- forceConsistentCasingInFileNames,
- isolatedDeclarations,
- isolatedModules,
- preserveSymlinks and
- verbatimModuleSyntax


#### Backwards Compatibility

- charset,
- importsNotUsedAsValues,
- keyofStringsOnly,
- noImplicitUseStrict,
- noStrictGenericChecks,
- out,
- preserveValueImports,
- suppressExcessPropertyErrors and
- suppressImplicitAnyIndexErrors


#### Language and Environment

- emitDecoratorMetadata,
- experimentalDecorators,
- jsx,
- jsxFactory,
- jsxFragmentFactory,
- jsxImportSource,
- lib,
- libReplacement,
- moduleDetection,
- noLib,
- reactNamespace,
- target and
- useDefineForClassFields


#### Compiler Diagnostics

- diagnostics,
- explainFiles,
- extendedDiagnostics,
- generateCpuProfile,
- generateTrace,
- listEmittedFiles,
- listFiles,
- noCheck and
- traceResolution


#### Projects

- composite,
- disableReferencedProjectLoad,
- disableSolutionSearching,
- disableSourceOfProjectReferenceRedirect,
- incremental and
- tsBuildInfoFile


#### Output Formatting

- noErrorTruncation,
- preserveWatchOutput and
- pretty


#### Completeness

- skipDefaultLibCheck and
- skipLibCheck


#### 命令行参数



#### 监听选项

- assumeChangesOnlyAffectDirectDependencies


### "watchOptions"


#### watchOptions

- watchFile,
- watchDirectory,
- fallbackPolling,
- synchronousWatchDirectory,
- excludeDirectories and
- excludeFiles


### "typeAcquisition"


#### typeAcquisition

- enable,
- include,
- exclude and
- disableFilenameBasedTypeAcquisition


### Root Fields

Starting up are the root options in the TSConfig - these options relate to how your TypeScript or JavaScript project is set up.


### #  Files -  files

Specifies an allowlist of files to include in the program. An error occurs if any of the files can’t be found.

```
{
  "compilerOptions": {},
  "files": [
    "core.ts",
    "sys.ts",
    "types.ts",
    "scanner.ts",
    "parser.ts",
    "utilities.ts",
    "binder.ts",
    "checker.ts",
    "tsc.ts"
  ]
}
```

This is useful when you only have a small number of files and don’t need to use a glob to reference many files. If you need that then use include.

- Default:  false
- Related:  include  exclude
- Released:  1.5


### #  Extends -  extends

The value of extends is a string which contains a path to another configuration file to inherit from. The path may use Node.js style resolution.

The configuration from the base file are loaded first, then overridden by those in the inheriting config file. All relative paths found in the configuration file will be resolved relative to the configuration file they originated in.

It’s worth noting that files, include, and exclude from the inheriting config file overwrite those from the base config file, and that circularity between configuration files is not allowed.

Currently, the only top-level property that is excluded from inheritance is references.


#### Example

configs/base.json:

```
{
  "compilerOptions": {
    "noImplicitAny": true,
    "strictNullChecks": true
  }
}
```

tsconfig.json:

```
{
  "extends": "./configs/base",
  "files": ["main.ts", "supplemental.ts"]
}
```

tsconfig.nostrictnull.json:

```
{
  "extends": "./tsconfig",
  "compilerOptions": {
    "strictNullChecks": false
  }
}
```

Properties with relative paths found in the configuration file, which aren’t excluded from inheritance, will be resolved relative to the configuration file they originated in.

- Default:  false
- Released:  2.1


### #  Include -  include

Specifies an array of filenames or patterns to include in the program. These filenames are resolved relative to the directory containing the tsconfig.json file.

```
{
  "include": ["src/**/*", "tests/**/*"]
}
```

Which would include:

```
.
├── scripts                ⨯
│   ├── lint.ts            ⨯
│   ├── update_deps.ts     ⨯
│   └── utils.ts           ⨯
├── src                    ✓
│   ├── client             ✓
│   │    ├── index.ts      ✓
│   │    └── utils.ts      ✓
│   ├── server             ✓
│   │    └── index.ts      ✓
├── tests                  ✓
│   ├── app.test.ts        ✓
│   ├── utils.ts           ✓
│   └── tests.d.ts         ✓
├── package.json
├── tsconfig.json
└── yarn.lock
```

include and exclude support wildcard characters to make glob patterns:

- * matches zero or more characters (excluding directory separators)
- ? matches any one character (excluding directory separators)
- **/ matches any directory nested to any level

If the last path segment in a pattern does not contain a file extension or wildcard character, then it is treated as a directory, and files with supported extensions inside that directory are included (e.g. .ts, .tsx, and .d.ts by default, with .js and .jsx if allowJs is set to true).

- Default:  [] if files is specified; **/* otherwise.
- Related:  files  exclude
- Released:  2.0


### #  Exclude -  exclude

Specifies an array of filenames or patterns that should be skipped when resolving include.

Important: exclude only changes which files are included as a result of the include setting. A file specified by exclude can still become part of your codebase due to an import statement in your code, a types inclusion, a /// <reference directive, or being specified in the files list.

It is not a mechanism that prevents a file from being included in the codebase - it simply changes what the include setting finds.

- Default:  node_modules bower_components jspm_packages outDir
- Related:  include  files
- Released:  2.0


### #  References -  references

Project references are a way to structure your TypeScript programs into smaller pieces. Using Project References can greatly improve build and editor interaction times, enforce logical separation between components, and organize your code in new and improved ways.

You can read more about how references works in the Project References section of the handbook

- Default:  false
- Released:  3.0


### 编译选项

这些选项是 TypeScript 配置的主要部分，它涵盖了语言应该如何工作。

- Type Checking
- Modules
- Emit
- JavaScript Support
- Editor Support
- Interop Constraints
- Backwards Compatibility
- Language and Environment
- Compiler Diagnostics
- Projects
- Output Formatting
- Completeness
- 命令行参数
- 监听选项


## # Type Checking


### #  Allow Unreachable Code -  allowUnreachableCode

When:

- undefined (default) provide suggestions as warnings to editors
- true unreachable code is ignored
- false raises compiler errors about unreachable code

These warnings are only about code which is provably unreachable due to the use of JavaScript syntax, for example:

```
function fn(n: number) {
  if (n > 5) {
    return true;
  } else {
    return false;
  }
  return true;
}
```

With "allowUnreachableCode": false:

```
function fn(n: number) {
  if (n > 5) {
    return true;
  } else {
    return false;
  }
  return true;
Unreachable code detected.
Unreachable code detected.
}
Try
```

This does not affect errors on the basis of code which appears to be unreachable due to type analysis.

- Released:  1.8


### #  Allow Unused Labels -  allowUnusedLabels

When:

- undefined (default) provide suggestions as warnings to editors
- true unused labels are ignored
- false raises compiler errors about unused labels

Labels are very rare in JavaScript and typically indicate an attempt to write an object literal:

```
function verifyAge(age: number) {
  // Forgot 'return' statement
  if (age > 18) {
    verified: true;
Unused label.
Unused label.
  }
}
Try
```

- Released:  1.8


### #  Always Strict -  alwaysStrict

Ensures that your files are parsed in the ECMAScript strict mode, and emit “use strict” for each source file.

ECMAScript strict mode was introduced in ES5 and provides behavior tweaks to the runtime of the JavaScript engine to improve performance, and makes a set of errors throw instead of silently ignoring them.

- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  2.1


### #  Exact Optional Property Types -  exactOptionalPropertyTypes

With exactOptionalPropertyTypes enabled, TypeScript applies stricter rules around how it handles properties on type or interfaces which have a ? prefix.

For example, this interface declares that there is a property which can be one of two strings: ‘dark’ or ‘light’ or it should not be in the object.

```
interface UserDefaults {
  // The absence of a value represents 'system'
  colorThemeOverride?: "dark" | "light";
}
```

Without this flag enabled, there are three values which you can set colorThemeOverride to be: “dark”, “light” and undefined.

Setting the value to undefined will allow most JavaScript runtime checks for the existence to fail, which is effectively falsy. However, this isn’t quite accurate; colorThemeOverride: undefined is not the same as colorThemeOverride not being defined. For example, "colorThemeOverride" in settings would have different behavior with undefined as the key compared to not being defined.

exactOptionalPropertyTypes makes TypeScript truly enforce the definition provided as an optional property:

```
const settings = getUserSettings();
settings.colorThemeOverride = "dark";
settings.colorThemeOverride = "light";
 
// But not:
settings.colorThemeOverride = undefined;
Type 'undefined' is not assignable to type '"dark" | "light"' with 'exactOptionalPropertyTypes: true'. Consider adding 'undefined' to the type of the target.
Type 'undefined' is not assignable to type '"dark" | "light"' with 'exactOptionalPropertyTypes: true'. Consider adding 'undefined' to the type of the target.
Try
```

- Recommended
- Released:  4.4


### #  No Fallthrough Cases In Switch -  noFallthroughCasesInSwitch

Report errors for fallthrough cases in switch statements. Ensures that any non-empty case inside a switch statement includes either break, return, or throw. This means you won’t accidentally ship a case fallthrough bug.

```
const a: number = 6;
 
switch (a) {
  case 0:
Fallthrough case in switch.
Fallthrough case in switch.
    console.log("even");
  case 1:
    console.log("odd");
    break;
}
Try
```

- Released:  1.8


### #  No Implicit Any -  noImplicitAny

In some cases where no type annotations are present, TypeScript will fall back to a type of any for a variable when it cannot infer the type.

This can cause some errors to be missed, for example:

```
function fn(s) {
  // No error?
  console.log(s.subtr(3));
}
fn(42);
Try
```

Turning on noImplicitAny however TypeScript will issue an error whenever it would have inferred any:

```
function fn(s) {
Parameter 's' implicitly has an 'any' type.
Parameter 's' implicitly has an 'any' type.
  console.log(s.subtr(3));
}
Try
```

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  1.0


### #  No Implicit Override -  noImplicitOverride

When working with classes which use inheritance, it’s possible for a sub-class to get “out of sync” with the functions it overloads when they are renamed in the base class.

For example, imagine you are modeling a music album syncing system:

```
class Album {
  download() {
    // Default behavior
  }
}
 
class SharedAlbum extends Album {
  download() {
    // Override to get info from many sources
  }
}
Try
```

Then when you add support for machine-learning generated playlists, you refactor the Album class to have a ‘setup’ function instead:

```
class Album {
  setup() {
    // Default behavior
  }
}
 
class MLAlbum extends Album {
  setup() {
    // Override to get info from algorithm
  }
}
 
class SharedAlbum extends Album {
  download() {
    // Override to get info from many sources
  }
}
Try
```

In this case, TypeScript has provided no warning that download on SharedAlbum expected to override a function in the base class.

Using noImplicitOverride you can ensure that the sub-classes never go out of sync, by ensuring that functions which override include the keyword override.

The following example has noImplicitOverride enabled, and you can see the error received when override is missing:

```
class Album {
  setup() {}
}
 
class MLAlbum extends Album {
  override setup() {}
}
 
class SharedAlbum extends Album {
  setup() {}
This member must have an 'override' modifier because it overrides a member in the base class 'Album'.
This member must have an 'override' modifier because it overrides a member in the base class 'Album'.
}
Try
```

- Released:  4.3


### #  No Implicit Returns -  noImplicitReturns

When enabled, TypeScript will check all code paths in a function to ensure they return a value.

```
function lookupHeadphonesManufacturer(color: "blue" | "black"): string {
Function lacks ending return statement and return type does not include 'undefined'.
Function lacks ending return statement and return type does not include 'undefined'.
  if (color === "blue") {
    return "beats";
  } else {
    ("bose");
  }
}
Try
```

- Released:  1.8


### #  No Implicit This -  noImplicitThis

Raise error on ‘this’ expressions with an implied ‘any’ type.

For example, the class below returns a function which tries to access this.width and this.height – but the context for this inside the function inside getAreaFunction is not the instance of the Rectangle.

```
class Rectangle {
  width: number;
  height: number;
 
  constructor(width: number, height: number) {
    this.width = width;
    this.height = height;
  }
 
  getAreaFunction() {
    return function () {
      return this.width * this.height;
'this' implicitly has type 'any' because it does not have a type annotation.
'this' implicitly has type 'any' because it does not have a type annotation.
'this' implicitly has type 'any' because it does not have a type annotation.
'this' implicitly has type 'any' because it does not have a type annotation.
    };
  }
}
Try
```

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  2.0


### #  No Property Access From Index Signature -  noPropertyAccessFromIndexSignature

This setting ensures consistency between accessing a field via the “dot” (obj.key) syntax, and “indexed” (obj["key"]) and the way which the property is declared in the type.

Without this flag, TypeScript will allow you to use the dot syntax to access fields which are not defined:

```
interface GameSettings {
  // Known up-front properties
  speed: "fast" | "medium" | "slow";
  quality: "high" | "low";
 
  // Assume anything unknown to the interface
  // is a string.
  [key: string]: string;
}
 
const settings = getSettings();
settings.speed;
          
(property) GameSettings.speed: "fast" | "medium" | "slow"
settings.quality;
           
(property) GameSettings.quality: "high" | "low"
 
// Unknown key accessors are allowed on
// this object, and are `string`
settings.username;
            
(index) GameSettings[string]: string
Try
```

Turning the flag on will raise an error because the unknown field uses dot syntax instead of indexed syntax.

```
const settings = getSettings();
settings.speed;
settings.quality;
 
// This would need to be settings["username"];
settings.username;
Property 'username' comes from an index signature, so it must be accessed with ['username'].
Property 'username' comes from an index signature, so it must be accessed with ['username'].
            
(index) GameSettings[string]: string
Try
```

The goal of this flag is to signal intent in your calling syntax about how certain you are this property exists.

- Released:  4.2


### #  No Unchecked Indexed Access -  noUncheckedIndexedAccess

TypeScript has a way to describe objects which have unknown keys but known values on an object, via index signatures.

```
interface EnvironmentVars {
  NAME: string;
  OS: string;
 
  // Unknown properties are covered by this index signature.
  [propName: string]: string;
}
 
declare const env: EnvironmentVars;
 
// Declared as existing
const sysName = env.NAME;
const os = env.OS;
      
const os: string
 
// Not declared, but because of the index
// signature, then it is considered a string
const nodeEnv = env.NODE_ENV;
        
const nodeEnv: string
Try
```

Turning on noUncheckedIndexedAccess will add undefined to any un-declared field in the type.

```
declare const env: EnvironmentVars;
 
// Declared as existing
const sysName = env.NAME;
const os = env.OS;
      
const os: string
 
// Not declared, but because of the index
// signature, then it is considered a string
const nodeEnv = env.NODE_ENV;
        
const nodeEnv: string | undefined
Try
```

- Released:  4.1


### #  No Unused Locals -  noUnusedLocals

Report errors on unused local variables.

```
const createKeyboard = (modelID: number) => {
  const defaultModelID = 23;
'defaultModelID' is declared but its value is never read.
'defaultModelID' is declared but its value is never read.
  return { type: "keyboard", modelID };
};
Try
```

- Released:  2.0


### #  No Unused Parameters -  noUnusedParameters

Report errors on unused parameters in functions.

```
const createDefaultKeyboard = (modelID: number) => {
'modelID' is declared but its value is never read.
'modelID' is declared but its value is never read.
  const defaultModelID = 23;
  return { type: "keyboard", modelID: defaultModelID };
};
Try
```

Parameters declaration with names starting with an underscore (_) are exempt from the unused parameter checking. e.g.:

```
const createDefaultKeyboard = (_modelID: number) => {
  return { type: "keyboard" };
};
Try
```

- Released:  2.0


### #  Strict -  strict

The strict flag enables a wide range of type checking behavior that results in stronger guarantees of program correctness. Turning this on is equivalent to enabling all of the strict mode family options, which are outlined below. You can then turn off individual strict mode family checks as needed.

Future versions of TypeScript may introduce additional stricter checking under this flag, so upgrades of TypeScript might result in new type errors in your program. When appropriate and possible, a corresponding flag will be added to disable that behavior.

- Recommended
- Default:  true
- Related:  alwaysStrict  strictNullChecks  strictBindCallApply  strictBuiltinIteratorReturn  strictFunctionTypes  strictPropertyInitialization  noImplicitAny  noImplicitThis  useUnknownInCatchVariables
- Released:  2.3


### #  Strict Bind Call Apply -  strictBindCallApply

When set, TypeScript will check that the built-in methods of functions call, bind, and apply are invoked with correct argument for the underlying function:

```
// With strictBindCallApply on
function fn(x: string) {
  return parseInt(x);
}
 
const n1 = fn.call(undefined, "10");
 
const n2 = fn.call(undefined, false);
Argument of type 'boolean' is not assignable to parameter of type 'string'.
Argument of type 'boolean' is not assignable to parameter of type 'string'.
Try
```

Otherwise, these functions accept any arguments and will return any:

```
// With strictBindCallApply off
function fn(x: string) {
  return parseInt(x);
}
 
// Note: No error; return type is 'any'
const n = fn.call(undefined, false);
Try
```

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  3.2


### #  strictBuiltinIteratorReturn -  strictBuiltinIteratorReturn

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  5.6


### #  Strict Function Types -  strictFunctionTypes

When enabled, this flag causes functions parameters to be checked more correctly.

Here’s a basic example with strictFunctionTypes off:

```
function fn(x: string) {
  console.log("Hello, " + x.toLowerCase());
}
 
type StringOrNumberFunc = (ns: string | number) => void;
 
// Unsafe assignment
let func: StringOrNumberFunc = fn;
// Unsafe call - will crash
func(10);
Try
```

With strictFunctionTypes on, the error is correctly detected:

```
function fn(x: string) {
  console.log("Hello, " + x.toLowerCase());
}
 
type StringOrNumberFunc = (ns: string | number) => void;
 
// Unsafe assignment is prevented
let func: StringOrNumberFunc = fn;
Type '(x: string) => void' is not assignable to type 'StringOrNumberFunc'.
  Types of parameters 'x' and 'ns' are incompatible.
    Type 'string | number' is not assignable to type 'string'.
      Type 'number' is not assignable to type 'string'.
Type '(x: string) => void' is not assignable to type 'StringOrNumberFunc'.
  Types of parameters 'x' and 'ns' are incompatible.
    Type 'string | number' is not assignable to type 'string'.
      Type 'number' is not assignable to type 'string'.
Try
```

During development of this feature, we discovered a large number of inherently unsafe class hierarchies, including some in the DOM. Because of this, the setting only applies to functions written in function syntax, not to those in method syntax:

```
type Methodish = {
  func(x: string | number): void;
};
 
function fn(x: string) {
  console.log("Hello, " + x.toLowerCase());
}
 
// Ultimately an unsafe assignment, but not detected
const m: Methodish = {
  func: fn,
};
m.func(10);
Try
```

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  2.6


### #  Strict Null Checks -  strictNullChecks

When strictNullChecks is false, null and undefined are effectively ignored by the language. This can lead to unexpected errors at runtime.

When strictNullChecks is true, null and undefined have their own distinct types and you’ll get a type error if you try to use them where a concrete value is expected.

For example with this TypeScript code, users.find has no guarantee that it will actually find a user, but you can write code as though it will:

```
declare const loggedInUsername: string;
 
const users = [
  { name: "Oby", age: 12 },
  { name: "Heera", age: 32 },
];
 
const loggedInUser = users.find((u) => u.name === loggedInUsername);
console.log(loggedInUser.age);
Try
```

Setting strictNullChecks to true will raise an error that you have not made a guarantee that the loggedInUser exists before trying to use it.

```
declare const loggedInUsername: string;
 
const users = [
  { name: "Oby", age: 12 },
  { name: "Heera", age: 32 },
];
 
const loggedInUser = users.find((u) => u.name === loggedInUsername);
console.log(loggedInUser.age);
'loggedInUser' is possibly 'undefined'.
'loggedInUser' is possibly 'undefined'.
Try
```

The second example failed because the array’s find function looks a bit like this simplification:

```
// When strictNullChecks: true
type Array = {
  find(predicate: (value: any, index: number) => boolean): S | undefined;
};
// When strictNullChecks: false the undefined is removed from the type system,
// allowing you to write code which assumes it always found a result
type Array = {
  find(predicate: (value: any, index: number) => boolean): S;
};
```

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  2.0


### #  Strict Property Initialization -  strictPropertyInitialization

When set to true, TypeScript will raise an error when a class property was declared but not set in the constructor.

```
class UserAccount {
  name: string;
  accountType = "user";
 
  email: string;
Property 'email' has no initializer and is not definitely assigned in the constructor.
Property 'email' has no initializer and is not definitely assigned in the constructor.
  address: string | undefined;
 
  constructor(name: string) {
    this.name = name;
    // Note that this.email is not set
  }
}
Try
```

In the above case:

- this.name is set specifically.
- this.accountType is set by default.
- this.email is not set and raises an error.
- this.address is declared as potentially undefined which means it does not have to be set.

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  2.7


### #  Use Unknown In Catch Variables -  useUnknownInCatchVariables

In TypeScript 4.0, support was added to allow changing the type of the variable in a catch clause from any to unknown. Allowing for code like:

```
try {
  // ...
} catch (err: unknown) {
  // We have to verify err is an
  // error before using it as one.
  if (err instanceof Error) {
    console.log(err.message);
  }
}
Try
```

This pattern ensures that error handling code becomes more comprehensive because you cannot guarantee that the object being thrown is a Error subclass ahead of time. With the flag useUnknownInCatchVariables enabled, then you do not need the additional syntax (: unknown) nor a linter rule to try enforce this behavior.

- Recommended
- Default:  true if strict; false otherwise.
- Related:  strict
- Released:  4.4


## # Modules


### #  Allow Arbitrary Extensions -  allowArbitraryExtensions

In TypeScript 5.0, when an import path ends in an extension that isn’t a known JavaScript or TypeScript file extension, the compiler will look for a declaration file for that path in the form of {file basename}.d.{extension}.ts. For example, if you are using a CSS loader in a bundler project, you might want to write (or generate) declaration files for those stylesheets:

```
/* app.css */
.cookie-banner {
  display: none;
}
```

```
// app.d.css.ts
declare const css: {
  cookieBanner: string;
};
export default css;
```

```
// App.tsx
import styles from "./app.css";
styles.cookieBanner; // string
```

By default, this import will raise an error to let you know that TypeScript doesn’t understand this file type and your runtime might not support importing it. But if you’ve configured your runtime or bundler to handle it, you can suppress the error with the new --allowArbitraryExtensions compiler option.

Note that historically, a similar effect has often been achievable by adding a declaration file named app.css.d.ts instead of app.d.css.ts - however, this just worked through Node’s require resolution rules for CommonJS. Strictly speaking, the former is interpreted as a declaration file for a JavaScript file named app.css.js. Because relative files imports need to include extensions in Node’s ESM support, TypeScript would error on our example in an ESM file under --moduleResolution node16 or nodenext.

For more information, read up the proposal for this feature and its corresponding pull request.

- Released:  5.0


### #  Allow Importing TS Extensions -  allowImportingTsExtensions

--allowImportingTsExtensions allows TypeScript files to import each other with a TypeScript-specific extension like .ts, .mts, or .tsx.

This flag is only allowed when --noEmit or --emitDeclarationOnly is enabled, since these import paths would not be resolvable at runtime in JavaScript output files. The expectation here is that your resolver (e.g. your bundler, a runtime, or some other tool) is going to make these imports between .ts files work.

- Default:  true if rewriteRelativeImportExtensions; false otherwise.
- Released:  5.0


### #  允许 Umd 全局访问 -  allowUmdGlobalAccess

当 allowUmdGlobalAccess 设置为 true 时，将允许你在模块文件中以全局变量的形式访问 UMD 的导出。 模块文件是具有或同时导入、导出的文件。当未设置这个选项时，使用 UMD 模块的导出需要首先导入声明。

一个典型场景是：在一个 Web 项目中， 您知道特定的库（如 jQuery 或 Lodash ）在运行时总是可用的，但您无法通过导入来使用他们。

- Released:  3.5


### #  基准目录 -  baseUrl

可以让您设置解析非绝对路径模块名时的基准目录。

你可以定义一个根目录，以进行绝对路径文件解析。例如：

```
baseUrl
├── ex.ts
├── hello
│   └── world.ts
└── tsconfig.json
```

在这个项目中被配置为 "baseUrl": "./"，TypeScript 将会从首先寻找与 tsconfig.json 处于相同目录的文件。

```
import { helloWorld } from "hello/world";
console.log(helloWorld);
```

当你厌倦了导入文件时总是 "../" 或 "./"，或需要在移动文件时更改路径，这是一个很好的解决方法。

- Released:  2.0


### #  Custom Conditions -  customConditions

--customConditions takes a list of additional conditions that should succeed when TypeScript resolves from an exports or imports field of a package.json. These conditions are added to whatever existing conditions a resolver will use by default.

For example, when this field is set in a tsconfig.json as so:

```
{
  "compilerOptions": {
    "target": "es2022",
    "moduleResolution": "bundler",
    "customConditions": ["my-condition"]
  }
}
```

Any time an exports or imports field is referenced in package.json, TypeScript will consider conditions called my-condition.

So when importing from a package with the following package.json

```
{
  // ...
  "exports": {
    ".": {
      "my-condition": "./foo.mjs",
      "node": "./bar.mjs",
      "import": "./baz.mjs",
      "require": "./biz.mjs"
    }
  }
}
```

TypeScript will try to look for files corresponding to foo.mjs.

This field is only valid under the node16, nodenext, and bundler options for --moduleResolution.

- Related:  moduleResolution  resolvePackageJsonExports  resolvePackageJsonImports
- Released:  5.0


### #  模块 -  module

设置程序的模块系统。在 模块 参考页面获取更多信息。你很可能要用 "CommonJS"。

改变 module 可能会影响 moduleResolution，它也有 一个参考页。

下面是这个文件的一些输出例子：

```
// @filename: index.ts
import { valueOfPi } from "./constants";
 
export const twoPi = valueOfPi * 2;
Try
```


#### CommonJS

```
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.twoPi = void 0;
const constants_1 = require("./constants");
exports.twoPi = constants_1.valueOfPi * 2;
 
Try
```


#### UMD

```
(function (factory) {
    if (typeof module === "object" && typeof module.exports === "object") {
        var v = factory(require, exports);
        if (v !== undefined) module.exports = v;
    }
    else if (typeof define === "function" && define.amd) {
        define(["require", "exports", "./constants"], factory);
    }
})(function (require, exports) {
    "use strict";
    Object.defineProperty(exports, "__esModule", { value: true });
    exports.twoPi = void 0;
    const constants_1 = require("./constants");
    exports.twoPi = constants_1.valueOfPi * 2;
});
 
Try
```


#### AMD

```
define(["require", "exports", "./constants"], function (require, exports, constants_1) {
    "use strict";
    Object.defineProperty(exports, "__esModule", { value: true });
    exports.twoPi = void 0;
    exports.twoPi = constants_1.valueOfPi * 2;
});
 
Try
```


#### System

```
System.register(["./constants"], function (exports_1, context_1) {
    "use strict";
    var constants_1, twoPi;
    var __moduleName = context_1 && context_1.id;
    return {
        setters: [
            function (constants_1_1) {
                constants_1 = constants_1_1;
            }
        ],
        execute: function () {
            exports_1("twoPi", twoPi = constants_1.valueOfPi * 2);
        }
    };
});
 
Try
```


#### ESNext

```
import { valueOfPi } from "./constants";
export const twoPi = valueOfPi * 2;
 
Try
```


#### ES2020

```
import { valueOfPi } from "./constants";
export const twoPi = valueOfPi * 2;
 
Try
```


### None

```
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.twoPi = void 0;
const constants_1 = require("./constants");
exports.twoPi = constants_1.valueOfPi * 2;
 
Try
```

- Default:  CommonJS if target is ES5; ES6/ES2015 otherwise.
- Allowed:  none  commonjs  amd  umd  system  es6/es2015  es2020  es2022  esnext  node16  node18  node20  nodenext  preserve
- Related:  moduleResolution  esModuleInterop  allowImportingTsExtensions  allowArbitraryExtensions  resolveJsonModule
- Released:  1.0


### #  模块解析 -  moduleResolution

指定模块解析策略：'node' （Node.js） 或 'classic' （在 TypeScript 1.6 版本之前使用）。 你可能不需要在新代码中使用 classic。

这里有一个关于模块解析的手册参考。

- Default:  Node10 if module is CommonJS; Node16 if module is Node16, Node18, or Node20; NodeNext if module is NodeNext; Bundler if module is Preserve; Classic otherwise.
- Allowed:  classic  node10/node  node16  nodenext  bundler
- Related:  module  paths  baseUrl  rootDirs  moduleSuffixes  customConditions  resolvePackageJsonExports  resolvePackageJsonImports
- Released:  1.6


### #  Module Suffixes -  moduleSuffixes

Provides a way to override the default list of file name suffixes to search when resolving a module.

```
{
  "compilerOptions": {
    "moduleSuffixes": [".ios", ".native", ""]
  }
}
```

Given the above configuration, an import like the following:

```
import * as foo from "./foo";
```

TypeScript will look for the relative files ./foo.ios.ts, ./foo.native.ts, and finally ./foo.ts.

Note the empty string "" in moduleSuffixes which is necessary for TypeScript to also look-up ./foo.ts.

This feature can be useful for React Native projects where each target platform can use a separate tsconfig.json with differing moduleSuffixes.

- Released:  4.7


### #  No Resolve -  noResolve

By default, TypeScript will examine the initial set of files for import and <reference directives and add these resolved files to your program.

If noResolve is set, this process doesn’t happen. However, import statements are still checked to see if they resolve to a valid module, so you’ll need to make sure this is satisfied by some other means.

- Released:  1.0


### #  noUncheckedSideEffectImports -  noUncheckedSideEffectImports

In JavaScript it’s possible to import a module without actually importing any values from it.

```
import "some-module";
```

These imports are often called side effect imports because the only useful behavior they can provide is by executing some side effect (like registering a global variable, or adding a polyfill to a prototype).

By default, TypeScript will not check these imports for validity. If the import resolves to a valid source file, TypeScript will load and check the file. If no source file is found, TypeScript will silently ignore the import.

This is surprising behavior, but it partially stems from modeling patterns in the JavaScript ecosystem. For example, this syntax has also been used with special loaders in bundlers to load CSS or other assets. Your bundler might be configured in such a way where you can include specific .css files by writing something like the following:

```
import "./button-component.css";
export function Button() {
  // ...
}
```

Still, this masks potential typos on side effect imports.

When --noUncheckedSideEffectImports is enabled, TypeScript will error if it can’t find a source file for a side effect import.

```
import "oops-this-module-does-not-exist";
//     ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// error: Cannot find module 'oops-this-module-does-not-exist' or its corresponding
//        type declarations.
```

When enabling this option, some working code may now receive an error, like in the CSS example above. To work around this, users who want to just write side effect imports for assets might be better served by writing what’s called an ambient module declaration with a wildcard specifier. It would go in a global file and look something like the following:

```
// ./src/globals.d.ts
// Recognize all CSS files as module imports.
declare module "*.css" {}
```

In fact, you might already have a file like this in your project! For example, running something like vite init might create a similar vite-env.d.ts.

- Default:  true
- Released:  5.6


### #  路径设置 -  paths

一些将模块导入重新映射到相对于 baseUrl 路径的配置。手册中有更多关于 paths 的内容。

paths 可以允许你声明 TypeScript 应该如何解析你的 require/import。

```
{
  "compilerOptions": {
    "baseUrl": ".", // this must be specified if "paths" is specified.
    "paths": {
      "jquery": ["node_modules/jquery/dist/jquery"] // this mapping is relative to "baseUrl"
    }
  }
}
```

这将使你可以写 import "jquery"，并且在本地获得所有正确的类型。

```
{
  "compilerOptions": {
    "baseUrl": "src",
    "paths": {
        "app/*": ["app/*"],
        "config/*": ["app/_config/*"],
        "environment/*": ["environments/*"],
        "shared/*": ["app/_shared/*"],
        "helpers/*": ["helpers/*"],
        "tests/*": ["tests/*"]
    },
}
```

这种情况下，你可以告诉 TypeScript 文件解析器支持一些自定义的前缀来寻找代码。 这种模式可以避免在你的代码中出现过长的相对路径。

- Released:  2.0


### #  Resolve JSON Module -  resolveJsonModule

Allows importing modules with a .json extension, which is a common practice in node projects. This includes generating a type for the import based on the static JSON shape.

TypeScript does not support resolving JSON files by default:

```
// @filename: settings.json
{
    "repo": "TypeScript",
    "dry": false,
    "debug": false
}
// @filename: index.ts
import settings from "./settings.json";
Cannot find module './settings.json' or its corresponding type declarations.
Cannot find module './settings.json' or its corresponding type declarations.
 
settings.debug === true;
settings.dry === 2;
Try
```

Enabling the option allows importing JSON, and validating the types in that JSON file.

```
// @filename: settings.json
{
    "repo": "TypeScript",
    "dry": false,
    "debug": false
}
// @filename: index.ts
import settings from "./settings.json";
 
settings.debug === true;
settings.dry === 2;
This comparison appears to be unintentional because the types 'boolean' and 'number' have no overlap.
This comparison appears to be unintentional because the types 'boolean' and 'number' have no overlap.
Try
```

- Released:  2.9


### #  Resolve package.json Exports -  resolvePackageJsonExports

--resolvePackageJsonExports forces TypeScript to consult the exports field of package.json files if it ever reads from a package in node_modules.

This option defaults to true under the node16, nodenext, and bundler options for --moduleResolution.

- Default:  true when moduleResolution is node16, nodenext, or bundler; otherwise false
- Related:  moduleResolution  customConditions  resolvePackageJsonImports
- Released:  5.0


### #  Resolve package.json Imports -  resolvePackageJsonImports

--resolvePackageJsonImports forces TypeScript to consult the imports field of package.json files when performing a lookup that starts with # from a file whose ancestor directory contains a package.json.

This option defaults to true under the node16, nodenext, and bundler options for --moduleResolution.

- Default:  true when moduleResolution is node16, nodenext, or bundler; otherwise false
- Related:  moduleResolution  customConditions  resolvePackageJsonExports
- Released:  5.0


### #  rewriteRelativeImportExtensions -  rewriteRelativeImportExtensions

Rewrite .ts, .tsx, .mts, and .cts file extensions in relative import paths to their JavaScript equivalent in output files.

For more information, see the TypeScript 5.7 release notes.

- Released:  5.7


### #  根目录 -  rootDir

默认: 所有输入的非声明文件中的最长公共路径。若 composite 被指定，则是包含 tsconfig.json 文件的目录。

当 TypeScript 编译文件时，它在输出目录中保持与输入目录中相同的目录结构。

例如，假设你有一些输入文件：

```
MyProj
├── tsconfig.json
├── core
│   ├── a.ts
│   ├── b.ts
│   ├── sub
│   │   ├── c.ts
├── types.d.ts
```

rootDir 推断的结构是所有非声明输入文件的最长公共路径，在例子中为 core/。

如果你的 outDir 是 dist，TypeScript 将会生成这样的文件树：

```
MyProj
├── dist
│   ├── a.ts
│   ├── b.ts
│   ├── sub
│   │   ├── c.ts
```

但你可能希望让 core 成为输出目录结构的一部分。 通过在 tsconfig.json 中指定 rootDir: "."，TypeScript 将会生成这样的文件树：

```
MyProj
├── dist
│   ├── core
│   │   ├── a.js
│   │   ├── b.js
│   │   ├── sub
│   │   │   ├── c.js
```

重要的是，rootDir 不会影响哪些文件被包含在编译中。 它与 tsconfig.json 中 include，exclude，or files 的选项没有关系。

请注意，TypeScript 永远不会将输出文件写入 outDir 之外的目录，也不会忽略生成某些文件。 处于这个原因，rootDir 页强制要求所有需要被生成的文件都在 rootDir 路径下。

例如，假设你有这样的文件树：

```
MyProj
├── tsconfig.json
├── core
│   ├── a.ts
│   ├── b.ts
├── helpers.ts
```

将 rootDir 指定为 core，并且 将 include 指定为 * 是错误的，因为它会创建一个文件（helpers.ts），这个文件会被生成在 outDir 之外 （即 ../helpers.js）。

- Default:  Computed from the list of input files.
- Released:  1.5


### #  根目录 -  rootDirs

通过 rootDirs，你可以告诉编译器有许多“虚拟”的目录作为一个根目录。这将会允许编译器在这些“虚拟”目录中解析相对应的模块导入，就像它们被合并到同一目录中一样。

例如：

```
 src
 └── views
     └── view1.ts (can import "./template1", "./view2`)
     └── view2.ts (can import "./template1", "./view1`)
 generated
 └── templates
         └── views
             └── template1.ts (can import "./view1", "./view2")
```

```
{
  "compilerOptions": {
    "rootDirs": ["src/views", "generated/templates/views"]
  }
}
```

这不会影响到 TypeScript 如何生成 JavaScript，而仅是模拟了假设它们在运行时能通过这些相对路径工作。

- Default:  Computed from the list of input files.
- Released:  2.0


### #  类型根路径 -  typeRoots

默认情况下，所有 可见 的 ”@types” 包都将包含在你的编译过程中。 在 node_modules/@types 中的任何包都被认为是 可见 的。 例如，这意味着包含 ./node_modules/@types/，../node_modules/@types/，../../node_modules/@types/ 中所有的包。

当 typeRoots 被指定，仅有 在 typeRoots 下的包会被包含。例如：

```
{
  "compilerOptions": {
    "typeRoots": ["./typings", "./vendor/types"]
  }
}
```

这个配置文件将包含 ./typings 和 ./vendor/types 下的所有包，而不包括 ./node_modules/@types 下的。其中所有的路径都是相对于 tsconfig.json。

- Related:  types
- Released:  2.0


### #  类型 -  types

默认情况下，所有 可见 的 ”@types” 包都将包含在你的编译过程中。 在 node_modules/@types 中的任何包都被认为是 可见 的。 例如，这意味着包含 ./node_modules/@types/，../node_modules/@types/，../../node_modules/@types/ 中所有的包。。

当 types 被指定，则只有列出的包才会被包含在全局范围内。例如：

```
{
  "compilerOptions": {
    "types": ["node", "jest", "express"]
  }
}
```

这个 tsconfig.json 文件将 只会 包含 ./node_modules/@types/node，./node_modules/@types/jest 和 ./node_modules/@types/express。 其他在 node_modules/@types/* 下的包将不会被包含。


### 这会影响什么？

此选项不会影响 @types/* 如何被包含在你的代码中，例如你在有上面例子里 compilerOptions 的环境中写了这样的代码：

```
import * as moment from "moment";
moment().format("MMMM Do YYYY, h:mm:ss a");
```

moment 导入会有完整的类型。

当你设置了这个选项，通过不在 types 数组中包含，它将：

- 不会再你的项目中添加全局声明（例如 node 中的 process 或 Jest 中的 expect）
- 导出不会出现再自动导入的建议中

此功能与 类型根路径 不同的是，它只指定你想要包含的具体类型，而 类型根路径 支持你想要特定的文件夹。

- Related:  typeRoots
- Released:  2.0


## # Emit


### #  声明 -  declaration

为你工程中的每个 TypeScript 或 JavaScript 文件生成 .d.ts 文件。 这些 .d.ts 文件是描述模块外部 API 的类型定义文件。 像 TypeScript 这样的哦你根据可以通过 .d.ts 文件为非类型化的代码提供 intellisense 和精确的类型。

当 declaration 设置为 true 时，用编译器执行下面的 TypeScript 代码：

```
export let helloWorld = "hi";
Try
```

将会生成如下这样的 index.js 文件：

```
export let helloWorld = "hi";
 
Try
```

以及一个相应的 helloWorld.d.ts：

```
export declare let helloWorld: string;
 
Try
```

当使用 .d.ts 文件处理 JavaScript 文件时，你可能需要使用 emitDeclarationOnly 或 outDir 来确保 JavaScript 文件不会被覆盖。

- Default:  true if composite; false otherwise.
- Related:  declarationDir  emitDeclarationOnly
- Released:  1.0


### #  Declaration Dir -  declarationDir

Offers a way to configure the root directory for where declaration files are emitted.

```
example
├── index.ts
├── package.json
└── tsconfig.json
```

with this tsconfig.json:

```
{
  "compilerOptions": {
    "declaration": true,
    "declarationDir": "./types"
  }
}
```

Would place the d.ts for the index.ts in a types folder:

```
example
├── index.js
├── index.ts
├── package.json
├── tsconfig.json
└── types
    └── index.d.ts
```

- Related:  declaration
- Released:  2.0


### #  Declaration Map -  declarationMap

Generates a source map for .d.ts files which map back to the original .ts source file. This will allow editors such as VS Code to go to the original .ts file when using features like Go to Definition.

You should strongly consider turning this on if you’re using project references.

- Released:  2.9


### #  迭代器降级 -  downlevelIteration

‘降级’ 是 TypeScript 的术语，指用于转换到旧版本的 JavaScript。 这个选项是为了在旧版 Javascript 运行时上更准确的实现现代 JavaScript 迭代器的概念。

ECMAScript 6 增加了几个新的迭代器原语：for / of 循环（for (el of arr)），数组展开（[a, ...b]），参数展开（fn(...args)）和 Symbol.iterator。

如果 Symbol.iterator 存在的话，--downlevelIteration 将允许在 ES5 环境更准确的使用这些迭代原语。


#### 例：for / of 的效果

对于 TypeScript 代码：

```
const str = "Hello!";
for (const s of str) {
  console.log(s);
}
Try
```

如果没有启用 downlevelIteration，for / of 循环将被降级为传统的 for 循环：

```
"use strict";
var str = "Hello!";
for (var _i = 0, str_1 = str; _i < str_1.length; _i++) {
    var s = str_1[_i];
    console.log(s);
}
 
Try
```

这通常是人们所期望的，但是它并不是 100% 符合 ECMAScript 迭代器协议。 某些字符串，例如 emoji （😜），其 .length 为 2（甚至更多），但在 for-of 循环中应只有一次迭代。 可以在 Jonathan New 的这篇文章中 找到更详细的解释。

当 downlevelIteration 启用时，TypeScript 将会使用辅助函数来检查 Symbol.iterator 的实现（无论是原生实现还是 polyfill）。 如果没有实现，则将会回退到基于索引的迭代。

```
"use strict";
var __values = (this && this.__values) || function(o) {
    var s = typeof Symbol === "function" && Symbol.iterator, m = s && o[s], i = 0;
    if (m) return m.call(o);
    if (o && typeof o.length === "number") return {
        next: function () {
            if (o && i >= o.length) o = void 0;
            return { value: o && o[i++], done: !o };
        }
    };
    throw new TypeError(s ? "Object is not iterable." : "Symbol.iterator is not defined.");
};
var e_1, _a;
var str = "Hello!";
try {
    for (var str_1 = __values(str), str_1_1 = str_1.next(); !str_1_1.done; str_1_1 = str_1.next()) {
        var s = str_1_1.value;
        console.log(s);
    }
}
catch (e_1_1) { e_1 = { error: e_1_1 }; }
finally {
    try {
        if (str_1_1 && !str_1_1.done && (_a = str_1.return)) _a.call(str_1);
    }
    finally { if (e_1) throw e_1.error; }
}
 
Try
```

你也可以通过 importHelpers 来使用 tslib 以减少被内联的 JavaScript 的数量：

```
"use strict";
var __values = (this && this.__values) || function(o) {
    var s = typeof Symbol === "function" && Symbol.iterator, m = s && o[s], i = 0;
    if (m) return m.call(o);
    if (o && typeof o.length === "number") return {
        next: function () {
            if (o && i >= o.length) o = void 0;
            return { value: o && o[i++], done: !o };
        }
    };
    throw new TypeError(s ? "Object is not iterable." : "Symbol.iterator is not defined.");
};
var e_1, _a;
var str = "Hello!";
try {
    for (var str_1 = __values(str), str_1_1 = str_1.next(); !str_1_1.done; str_1_1 = str_1.next()) {
        var s = str_1_1.value;
        console.log(s);
    }
}
catch (e_1_1) { e_1 = { error: e_1_1 }; }
finally {
    try {
        if (str_1_1 && !str_1_1.done && (_a = str_1.return)) _a.call(str_1);
    }
    finally { if (e_1) throw e_1.error; }
}
 
Try
```

注： 如果在运行时不存在 Symbol.iterator，启用 downlevelIteration 将不会提高合规性。


#### 例：数组展开的效果

这是一个数组展开：

```
// 构建一个新的数组，其元素首先为 1，然后是 arr2 的元素。
const arr = [1, ...arr2];
```

根据描述，听起来很容易降级到 ES5：

```
// The same, right?
const arr = [1].concat(arr2);
```

但是在某些罕见的情况下会明显不同。例如如果数组中有一个“洞”，缺失的索引在展开时将创建一个 自己的 属性，但若使用 concat 则不会：

```
// 构建一个元素 `1` 不存在的数组
let missing = [0, , 1];
let spreaded = [...missing];
let concated = [].concat(missing);
// true
"1" in spreaded;
// false
"1" in concated;
```

就像 for / of 一样，downlevelIteration 将使用 Symbol.iterator（如果存在的话）来更准确的模拟 ES6 的行为。

- Related:  importHelpers
- Released:  2.3


### #  Emit BOM -  emitBOM

Controls whether TypeScript will emit a byte order mark (BOM) when writing output files. Some runtime environments require a BOM to correctly interpret a JavaScript files; others require that it is not present. The default value of false is generally best unless you have a reason to change it.

- Released:  1.0


### #  Emit Declaration Only -  emitDeclarationOnly

Only emit .d.ts files; do not emit .js files.

This setting is useful in two cases:

- You are using a transpiler other than TypeScript to generate your JavaScript.
- You are using TypeScript to only generate d.ts files for your consumers.

- Related:  declaration
- Released:  2.8


### #  导入辅助 -  importHelpers

对于某些降级行为，TypeScript 使用一些辅助代码来进行操作。例如继承类，展开数组或对象，以及异步操作。 默认情况下，这些辅助代码被插入到使用它们的文件中。 如果在许多不同的模块中使用相同的辅助代码，则可能会导致代码重复。

如果启用了 importHelpers 选项，这些辅助函数将从 tslib 中被导入。 你需要确保 tslib 模块在运行时可以被导入。 这只影响模块，全局脚本文件不会尝试导入模块。

例如，对于如下 TypeScript 代码：

```
export function fn(arr: number[]) {
  const arr2 = [1, ...arr];
}
```

开启 downlevelIteration 并且 importHelpers 仍为 false：

```
var __read = (this && this.__read) || function (o, n) {
    var m = typeof Symbol === "function" && o[Symbol.iterator];
    if (!m) return o;
    var i = m.call(o), r, ar = [], e;
    try {
        while ((n === void 0 || n-- > 0) && !(r = i.next()).done) ar.push(r.value);
    }
    catch (error) { e = { error: error }; }
    finally {
        try {
            if (r && !r.done && (m = i["return"])) m.call(i);
        }
        finally { if (e) throw e.error; }
    }
    return ar;
};
var __spreadArray = (this && this.__spreadArray) || function (to, from, pack) {
    if (pack || arguments.length === 2) for (var i = 0, l = from.length, ar; i < l; i++) {
        if (ar || !(i in from)) {
            if (!ar) ar = Array.prototype.slice.call(from, 0, i);
            ar[i] = from[i];
        }
    }
    return to.concat(ar || Array.prototype.slice.call(from));
};
export function fn(arr) {
    var arr2 = __spreadArray([1], __read(arr), false);
}
 
Try
```

同时开始 downlevelIteration 和 importHelpers：

```
import { __read, __spreadArray } from "tslib";
export function fn(arr) {
    var arr2 = __spreadArray([1], __read(arr), false);
}
 
Try
```

当你提供了自行实现的这些函数时，你可以使用 noEmitHelpers。

- Related:  noEmitHelpers  downlevelIteration
- Released:  2.1


### #  Inline Source Map -  inlineSourceMap

When set, instead of writing out a .js.map file to provide source maps, TypeScript will embed the source map content in the .js files. Although this results in larger JS files, it can be convenient in some scenarios. For example, you might want to debug JS files on a webserver that doesn’t allow .map files to be served.

Mutually exclusive with sourceMap.

For example, with this TypeScript:

```
const helloWorld = "hi";
console.log(helloWorld);
```

Converts to this JavaScript:

```
"use strict";
const helloWorld = "hi";
console.log(helloWorld);
 
Try
```

Then enable building it with inlineSourceMap enabled there is a comment at the bottom of the file which includes a source-map for the file.

```
"use strict";
const helloWorld = "hi";
console.log(helloWorld);
//# sourceMappingURL=data:application/json;base64,eyJ2ZXJzaW9uIjozLCJmaWxlIjoiaW5kZXguanMiLCJzb3VyY2VSb290IjoiIiwic291cmNlcyI6WyJpbmRleC50cyJdLCJuYW1lcyI6W10sIm1hcHBpbmdzIjoiO0FBQUEsTUFBTSxVQUFVLEdBQUcsSUFBSSxDQUFDO0FBQ3hCLE9BQU8sQ0FBQyxHQUFHLENBQUMsVUFBVSxDQUFDLENBQUMifQ==
Try
```

- Released:  1.5


### #  Inline Sources -  inlineSources

When set, TypeScript will include the original content of the .ts file as an embedded string in the source map (using the source map’s sourcesContent property). This is often useful in the same cases as inlineSourceMap.

Requires either sourceMap or inlineSourceMap to be set.

For example, with this TypeScript:

```
const helloWorld = "hi";
console.log(helloWorld);
Try
```

By default converts to this JavaScript:

```
"use strict";
const helloWorld = "hi";
console.log(helloWorld);
 
Try
```

Then enable building it with inlineSources and inlineSourceMap enabled there is a comment at the bottom of the file which includes a source-map for the file. Note that the end is different from the example in inlineSourceMap because the source-map now contains the original source code also.

```
"use strict";
const helloWorld = "hi";
console.log(helloWorld);
//# sourceMappingURL=data:application/json;base64,eyJ2ZXJzaW9uIjozLCJmaWxlIjoiaW5kZXguanMiLCJzb3VyY2VSb290IjoiIiwic291cmNlcyI6WyJpbmRleC50cyJdLCJuYW1lcyI6W10sIm1hcHBpbmdzIjoiO0FBQUEsTUFBTSxVQUFVLEdBQUcsSUFBSSxDQUFDO0FBQ3hCLE9BQU8sQ0FBQyxHQUFHLENBQUMsVUFBVSxDQUFDLENBQUMiLCJzb3VyY2VzQ29udGVudCI6WyJjb25zdCBoZWxsb1dvcmxkID0gXCJoaVwiO1xuY29uc29sZS5sb2coaGVsbG9Xb3JsZCk7Il19
Try
```

- Released:  1.5


### #  Map Root -  mapRoot

Specify the location where debugger should locate map files instead of generated locations. This string is treated verbatim inside the source-map, for example:

```
{
  "compilerOptions": {
    "sourceMap": true,
    "mapRoot": "https://my-website.com/debug/sourcemaps/"
  }
}
```

Would declare that index.js will have sourcemaps at https://my-website.com/debug/sourcemaps/index.js.map.

- Released:  1.0


### #  New Line -  newLine

Specify the end of line sequence to be used when emitting files: ‘CRLF’ (dos) or ‘LF’ (unix).

- Default:  lf
- Allowed:  crlf  lf
- Released:  1.5


### #  禁止生成 -  noEmit

禁止编译器生成文件，例如 JavaScript 代码，source-map 或声明。

这为另一个工具提供了空间，例如用 Babel 或 swc 来处理将 TypeScript 转换为可以在 JavaScript 环境中运行的文件的过程。

然后你可以使用 TypeScript 作为提供编辑器集成的工具，或用来对源码进行类型检查。

- Released:  1.5


### #  No Emit Helpers -  noEmitHelpers

Instead of importing helpers with importHelpers, you can provide implementations in the global scope for the helpers you use and completely turn off emitting of helper functions.

For example, using this async function in ES5 requires a await-like function and generator-like function to run:

```
const getAPI = async (url: string) => {
  // Get API
  return {};
};
Try
```

Which creates quite a lot of JavaScript:

```
"use strict";
var __awaiter = (this && this.__awaiter) || function (thisArg, _arguments, P, generator) {
    function adopt(value) { return value instanceof P ? value : new P(function (resolve) { resolve(value); }); }
    return new (P || (P = Promise))(function (resolve, reject) {
        function fulfilled(value) { try { step(generator.next(value)); } catch (e) { reject(e); } }
        function rejected(value) { try { step(generator["throw"](value)); } catch (e) { reject(e); } }
        function step(result) { result.done ? resolve(result.value) : adopt(result.value).then(fulfilled, rejected); }
        step((generator = generator.apply(thisArg, _arguments || [])).next());
    });
};
var __generator = (this && this.__generator) || function (thisArg, body) {
    var _ = { label: 0, sent: function() { if (t[0] & 1) throw t[1]; return t[1]; }, trys: [], ops: [] }, f, y, t, g = Object.create((typeof Iterator === "function" ? Iterator : Object).prototype);
    return g.next = verb(0), g["throw"] = verb(1), g["return"] = verb(2), typeof Symbol === "function" && (g[Symbol.iterator] = function() { return this; }), g;
    function verb(n) { return function (v) { return step([n, v]); }; }
    function step(op) {
        if (f) throw new TypeError("Generator is already executing.");
        while (g && (g = 0, op[0] && (_ = 0)), _) try {
            if (f = 1, y && (t = op[0] & 2 ? y["return"] : op[0] ? y["throw"] || ((t = y["return"]) && t.call(y), 0) : y.next) && !(t = t.call(y, op[1])).done) return t;
            if (y = 0, t) op = [op[0] & 2, t.value];
            switch (op[0]) {
                case 0: case 1: t = op; break;
                case 4: _.label++; return { value: op[1], done: false };
                case 5: _.label++; y = op[1]; op = [0]; continue;
                case 7: op = _.ops.pop(); _.trys.pop(); continue;
                default:
                    if (!(t = _.trys, t = t.length > 0 && t[t.length - 1]) && (op[0] === 6 || op[0] === 2)) { _ = 0; continue; }
                    if (op[0] === 3 && (!t || (op[1] > t[0] && op[1] < t[3]))) { _.label = op[1]; break; }
                    if (op[0] === 6 && _.label < t[1]) { _.label = t[1]; t = op; break; }
                    if (t && _.label < t[2]) { _.label = t[2]; _.ops.push(op); break; }
                    if (t[2]) _.ops.pop();
                    _.trys.pop(); continue;
            }
            op = body.call(thisArg, _);
        } catch (e) { op = [6, e]; y = 0; } finally { f = t = 0; }
        if (op[0] & 5) throw op[1]; return { value: op[0] ? op[1] : void 0, done: true };
    }
};
var getAPI = function (url) { return __awaiter(void 0, void 0, void 0, function () {
    return __generator(this, function (_a) {
        // Get API
        return [2 /*return*/, {}];
    });
}); };
 
Try
```

Which can be switched out with your own globals via this flag:

```
"use strict";
var getAPI = function (url) { return __awaiter(void 0, void 0, void 0, function () {
    return __generator(this, function (_a) {
        // Get API
        return [2 /*return*/, {}];
    });
}); };
 
Try
```

- Related:  importHelpers
- Released:  1.5


### #  No Emit On Error -  noEmitOnError

Do not emit compiler output files like JavaScript source code, source-maps or declarations if any errors were reported.

This defaults to false, making it easier to work with TypeScript in a watch-like environment where you may want to see results of changes to your code in another environment before making sure all errors are resolved.

- Released:  1.4


### #  输出目录 -  outDir

如果被指定，.js （以及 .d.ts, .js.map 等）将会被生成到这个目录下。 原始源文件的目录将会被保留，如果计算出的根目录不是你想要的，可以查看 rootDir。

如果没有指定，.js 将被生成至于生成它们的 .ts 文件相同的目录中：

```
$ tsc
example
├── index.js
└── index.ts
```

使用类似这样的 tsconfig.json：

```
{
  "compilerOptions": {
    "outDir": "dist"
  }
}
```

使用这些配置运行 tsc 时，会将文件移动到指定的 dist 文件夹中：

```
$ tsc
example
├── dist
│   └── index.js
├── index.ts
└── tsconfig.json
```

- Related:  out  outFile
- Released:  1.0


### #  输出文件 -  outFile

如果被指定，所有 全局 （非模块） 文件将被合并到指定的单个输出文件中。

如果 module 为 system 或 amd，所有模块文件也将在所有全局内容之后被合并到这个文件中。

注：除非 module 是 None，System 或 AMD， 否则不能使用 outFile。 这个选项 不能 用来打包 CommonJS 或 ES6 模块。

- Related:  out  outDir
- Released:  1.6


### #  Preserve Const Enums -  preserveConstEnums

Do not erase const enum declarations in generated code. const enums provide a way to reduce the overall memory footprint of your application at runtime by emitting the enum value instead of a reference.

For example with this TypeScript:

```
const enum Album {
  JimmyEatWorldFutures = 1,
  TubRingZooHypothesis = 2,
  DogFashionDiscoAdultery = 3,
}
 
const selectedAlbum = Album.JimmyEatWorldFutures;
if (selectedAlbum === Album.JimmyEatWorldFutures) {
  console.log("That is a great choice.");
}
Try
```

The default const enum behavior is to convert any Album.Something to the corresponding number literal, and to remove a reference to the enum from the JavaScript completely.

```
"use strict";
const selectedAlbum = 1 /* Album.JimmyEatWorldFutures */;
if (selectedAlbum === 1 /* Album.JimmyEatWorldFutures */) {
    console.log("That is a great choice.");
}
 
Try
```

With preserveConstEnums set to true, the enum exists at runtime and the numbers are still emitted.

```
"use strict";
var Album;
(function (Album) {
    Album[Album["JimmyEatWorldFutures"] = 1] = "JimmyEatWorldFutures";
    Album[Album["TubRingZooHypothesis"] = 2] = "TubRingZooHypothesis";
    Album[Album["DogFashionDiscoAdultery"] = 3] = "DogFashionDiscoAdultery";
})(Album || (Album = {}));
const selectedAlbum = 1 /* Album.JimmyEatWorldFutures */;
if (selectedAlbum === 1 /* Album.JimmyEatWorldFutures */) {
    console.log("That is a great choice.");
}
 
Try
```

This essentially makes such const enums a source-code feature only, with no runtime traces.

- Default:  true if isolatedModules; false otherwise.
- Released:  1.4


### #  移除注释 -  removeComments

当转换为 JavaScript 时，忽略所有 TypeScript 文件中的注释。默认为 false。

例如，这是一个有 JSDoc 注释的 TypeScript 文件：

```
/** 'Hello world' 的葡萄牙语翻译 */
export const helloWorldPTBR = "Olá Mundo";
```

当然 removeComments 被设置为 true：

```
export const helloWorldPTBR = "Olá Mundo";
 
Try
```

未设置 removeComments 或被设置为 false：

```
/** 'Hello world' 的葡萄牙语翻译 */
export const helloWorldPTBR = "Olá Mundo";
 
Try
```

这意味着你的注释将呈现在 JavaScript 中。

- Released:  1.0


### #  Source Map -  sourceMap

启用生成 sourcemap files。 这些文件允许调试器和其他工具在使用实际生成的 JavaScript 文件时，显示原始的 TypeScript 代码。 Source map 文件以 .js.map （或 .jsx.map）文件的形式被生成到相应的 .js 文件输出旁。

.js 文件将会包含一个 sourcemap 注释，以向外部工具表明文件在哪里。例如：

```
// helloWorld.ts
export declare const helloWorld = "hi";
```

在将 sourceMap 设置为 true 的情况下编译，会生成如下 JavaScript 文件：

```
// helloWorld.js
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.helloWorld = "hi";
//# sourceMappingURL=// helloWorld.js.map
```

并且会生成这个 json 格式的 sourcemap

```
// helloWorld.js.map
{
  "version": 3,
  "file": "ex.js",
  "sourceRoot": "",
  "sources": ["../ex.ts"],
  "names": [],
  "mappings": ";;AAAa,QAAA,UAAU,GAAG,IAAI,CAAA"
}
```

- Released:  1.0


### #  Source Root -  sourceRoot

Specify the location where a debugger should locate TypeScript files instead of relative source locations. This string is treated verbatim inside the source-map where you can use a path or a URL:

```
{
  "compilerOptions": {
    "sourceMap": true,
    "sourceRoot": "https://my-website.com/debug/source/"
  }
}
```

Would declare that index.js will have a source file at https://my-website.com/debug/source/index.ts.

- Released:  1.0


### #  Strip Internal -  stripInternal

Do not emit declarations for code that has an @internal annotation in its JSDoc comment. This is an internal compiler option; use at your own risk, because the compiler does not check that the result is valid. If you are searching for a tool to handle additional levels of visibility within your d.ts files, look at api-extractor.

```
/**
 * Days available in a week
 * @internal
 */
export const daysInAWeek = 7;
 
/** Calculate how much someone earns in a week */
export function weeklySalary(dayRate: number) {
  return daysInAWeek * dayRate;
}
Try
```

With the flag set to false (default):

```
/**
 * Days available in a week
 * @internal
 */
export declare const daysInAWeek = 7;
/** Calculate how much someone earns in a week */
export declare function weeklySalary(dayRate: number): number;
 
Try
```

With stripInternal set to true the d.ts emitted will be redacted.

```
/** Calculate how much someone earns in a week */
export declare function weeklySalary(dayRate: number): number;
 
Try
```

The JavaScript output is still the same.

- Internal
- Released:  1.5


## # JavaScript Support


### #  允许 JS -  allowJs

允许 JavaScript 文件在你的工程中被引入，而不是仅仅允许 .ts 和 .tsx 文件。例如这个 JS 文件：

```
// @filename: card.js
export const defaultCardDeck = "Heart";
Try
```

当你引入到一个 TypeScript 文件时将会抛出一个错误：

```
// @filename: index.ts
import { defaultCardDeck } from "./card";
 
console.log(defaultCardDeck);
Try
```

当启用 allowJs 后它将被正常引入：

```
// @filename: index.ts
import { defaultCardDeck } from "./card";
 
console.log(defaultCardDeck);
Try
```

这个选项是一种可以允许 .ts 和 .tsx 与现有的 JavaScript 文件共存的方式。可以用于逐步将 TypeScript 文件逐步添加到 JS 工程中。

- Default:  false, unless checkJs is set
- Related:  checkJs  emitDeclarationOnly
- Released:  1.8


### #  检查 JS -  checkJs

与 allowJs 配合使用，当 checkJs 被启用时，JavaScript 文件中会报告错误。也就是相当于在项目中所有 JavaScript 文件顶部包含 // @ts-check。

例如，根据 TypeScript 自带的 parseFloat 类型定义，这是不正确的 JavaScript：

```
// parseFloat 仅接受一个字符串作为参数
module.exports.pi = parseFloat(3.124);
```

当引入到一个 TypeScript 模块：

```
// @filename: constants.js
module.exports.pi = parseFloat(3.124);
 
// @filename: index.ts
import { pi } from "./constants";
console.log(pi);
Try
```

你将不会得到任何错误。但是如果你开启了 checkJs 选项，那么你可以从 JavaScript 文件中得到错误信息。

```
// @filename: constants.js
module.exports.pi = parseFloat(3.124);
Argument of type 'number' is not assignable to parameter of type 'string'.
Argument of type 'number' is not assignable to parameter of type 'string'.
 
// @filename: index.ts
import { pi } from "./constants";
console.log(pi);
Try
```

- Related:  allowJs  emitDeclarationOnly
- Released:  2.3


### #  Max Node Module JS Depth -  maxNodeModuleJsDepth

The maximum dependency depth to search under node_modules and load JavaScript files.

This flag can only be used when allowJs is enabled, and is used if you want to have TypeScript infer types for all of the JavaScript inside your node_modules.

Ideally this should stay at 0 (the default), and d.ts files should be used to explicitly define the shape of modules. However, there are cases where you may want to turn this on at the expense of speed and potential accuracy.

- Released:  2.0


## # Editor Support


### #  Disable Size Limit -  disableSizeLimit

To avoid a possible memory bloat issues when working with very large JavaScript projects, there is an upper limit to the amount of memory TypeScript will allocate. Turning this flag on will remove the limit.

- Released:  2.0


### #  插件 -  plugins

可在编辑器内运行的语言服务插件列表。

语言服务插件是一种基于现有 TypeScript 文件向用户提供额外信息的方法。它们可以改进 TypeScript 和编辑器之间的现有信息，或提供自己的错误信息。

例如：

- ts-sql-plugin — 增加了用模板字符串做 SQL 构建器时的风格检查。
- typescript-styled-plugin — 在目标字符串中提供 CSS 风格检查。
- typescript-eslint-language-service — 在编译器的输出中提供 eslint 的错误信息和修复信息。
- ts-graphql-plugin — 在 GraphQL 查询目标字符串中提供验证和补全。

VS Code 可以让一个扩展 自动包含语言服务插件，所以你可以在编辑器中运行一些插件，而不需要在 tsconfig.json 中指定他们。

- Released:  2.2


## # Interop Constraints


### #  允许合成默认导入 -  allowSyntheticDefaultImports

当设置为 true， 并且模块没有显式指定默认导出时，allowSyntheticDefaultImports 可以让你这样写导入：

```
import React from "react";
```

而不是：

```
import * as React from "react";
```

例如：allowSyntheticDefaultImports 不为 true 时：

```
// @filename: utilFunctions.js
const getStringLength = (str) => str.length;
 
module.exports = {
  getStringLength,
};
 
// @filename: index.ts
import utils from "./utilFunctions";
 
const count = utils.getStringLength("Check JS");
Try
```

这段代码会引发一个错误，因为没有“default”对象可以导入，即使你认为应该有。 为了使用方便，Babel 这样的转译器会在没有默认导出时自动为其创建，使模块看起来更像：

```
// @filename: utilFunctions.js
const getStringLength = (str) => str.length;
const allFunctions = {
  getStringLength,
};
module.exports = allFunctions;
module.exports.default = allFunctions;
```

本选项不会影响 TypeScript 生成的 JavaScript，它仅对类型检查起作用。当你使用 Babel 生成额外的默认导出，从而使模块的默认导出更易用时，本选项可以让 TypeScript 的行为与 Babel 一致。

- Default:  true if esModuleInterop is enabled, module is system, or moduleResolution is bundler; false otherwise.
- Related:  esModuleInterop
- Released:  1.8


### #  Erasable Syntax Only -  erasableSyntaxOnly

Node.js supports running TypeScript files directly as of v23.6; however, only TypeScript-specific syntax that does not have runtime semantics are supported under this mode. In other words, it must be possible to easily erase any TypeScript-specific syntax from a file, leaving behind a valid JavaScript file.

That means the following constructs are not supported:

- enum declarations
- namespaces and modules with runtime code
- parameter properties in classes
- Non-ECMAScript import = and export = assignments
- <prefix>-style type assertions

```
// ❌ error: An `import ... = require(...)` alias
import foo = require("foo");
// ❌ error: A namespace with runtime code.
namespace container {
  foo.method();
  export type Bar = string;
}
// ❌ error: An `import =` alias
import Bar = container.Bar;
class Point {
  // ❌ error: Parameter properties
  constructor(public x: number, public y: number) {}
}
// ❌ error: An `export =` assignment.
export = Point;
// ❌ error: An enum declaration.
enum Direction {
  Up,
  Down,
  Left,
  Right,
}
// ❌ error: <prefix>-style type assertion.
const num = <number>1;
```

Similar tools like ts-blank-space or Amaro (the underlying library for type-stripping in Node.js) have the same limitations. These tools will provide helpful error messages if they encounter code that doesn’t meet these requirements, but you still won’t find out your code doesn’t work until you actually try to run it.

The --erasableSyntaxOnly flag will cause TypeScript to error on most TypeScript-specific constructs that have runtime behavior.

```
class C {
    constructor(public x: number) { }
    //          ~~~~~~~~~~~~~~~~
    // error! This syntax is not allowed when 'erasableSyntaxOnly' is enabled.
    }
}
```

Typically, you will want to combine this flag with the --verbatimModuleSyntax, which ensures that a module contains the appropriate import syntax, and that import elision does not take place.



### #  ES 模块互操作性 -  esModuleInterop

- 形如 import * as moment from "moment" 这样的命名空间导入等价于 const moment = require("moment")
- 形如 import moment from "moment" 这样的默认导入等价于 const moment = require("moment").default

这种错误的行为导致了这两个问题：

- ES6 模块规范规定，命名空间导入（import * as x）只能是一个对象。TypeScript 把它处理成 = require("x") 的行为允许把导入当作一个可调用的函数，这样不符合规范。
- 虽然 TypeScript 准确实现了 ES6 模块规范，但是大多数使用 CommonJS/AMD/UMD 模块的库并没有像 TypeScript 那样严格遵守。

开启 esModuleInterop 选项将会修复 TypeScript 转译中的这两个问题。第一个问题通过改变编译器的行为来修复，第二个问题则由两个新的工具函数来解决，它们提供了确保生成的 JavaScript 兼容性的适配层：

```
import * as fs from "fs";
import _ from "lodash";
fs.readFileSync("file.txt", "utf8");
_.chunk(["a", "b", "c", "d"], 2);
```

当 esModuleInterop 未启用：

```
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const fs = require("fs");
const lodash_1 = require("lodash");
fs.readFileSync("file.txt", "utf8");
lodash_1.default.chunk(["a", "b", "c", "d"], 2);
 
Try
```

当启用 esModuleInterop：

```
"use strict";
var __createBinding = (this && this.__createBinding) || (Object.create ? (function(o, m, k, k2) {
    if (k2 === undefined) k2 = k;
    var desc = Object.getOwnPropertyDescriptor(m, k);
    if (!desc || ("get" in desc ? !m.__esModule : desc.writable || desc.configurable)) {
      desc = { enumerable: true, get: function() { return m[k]; } };
    }
    Object.defineProperty(o, k2, desc);
}) : (function(o, m, k, k2) {
    if (k2 === undefined) k2 = k;
    o[k2] = m[k];
}));
var __setModuleDefault = (this && this.__setModuleDefault) || (Object.create ? (function(o, v) {
    Object.defineProperty(o, "default", { enumerable: true, value: v });
}) : function(o, v) {
    o["default"] = v;
});
var __importStar = (this && this.__importStar) || (function () {
    var ownKeys = function(o) {
        ownKeys = Object.getOwnPropertyNames || function (o) {
            var ar = [];
            for (var k in o) if (Object.prototype.hasOwnProperty.call(o, k)) ar[ar.length] = k;
            return ar;
        };
        return ownKeys(o);
    };
    return function (mod) {
        if (mod && mod.__esModule) return mod;
        var result = {};
        if (mod != null) for (var k = ownKeys(mod), i = 0; i < k.length; i++) if (k[i] !== "default") __createBinding(result, mod, k[i]);
        __setModuleDefault(result, mod);
        return result;
    };
})();
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
const fs = __importStar(require("fs"));
const lodash_1 = __importDefault(require("lodash"));
fs.readFileSync("file.txt", "utf8");
lodash_1.default.chunk(["a", "b", "c", "d"], 2);
 
Try
```

注：你可以通过启用 importHelpers 来让 JS 输出更紧凑：

```
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const tslib_1 = require("tslib");
const fs = tslib_1.__importStar(require("fs"));
const lodash_1 = tslib_1.__importDefault(require("lodash"));
fs.readFileSync("file.txt", "utf8");
lodash_1.default.chunk(["a", "b", "c", "d"], 2);
 
Try
```

当启用 esModuleInterop 时，将同时启用 allowSyntheticDefaultImports。

- Recommended
- Default:  true if module is node16, nodenext, or preserve; false otherwise.
- Related:  allowSyntheticDefaultImports
- Released:  2.7


### #  Force Consistent Casing In File Names -  forceConsistentCasingInFileNames

TypeScript follows the case sensitivity rules of the file system it’s running on. This can be problematic if some developers are working in a case-sensitive file system and others aren’t. If a file attempts to import fileManager.ts by specifying ./FileManager.ts the file will be found in a case-insensitive file system, but not on a case-sensitive file system.

When this option is set, TypeScript will issue an error if a program tries to include a file by a casing different from the casing on disk.

- Recommended
- Default:  true
- Released:  1.8


### #  isolatedDeclarations -  isolatedDeclarations

For more information, see the 5.5 release notes

- Released:  5.5


### #  孤立模块 -  isolatedModules

虽然你可以使用 TypeScript 来从 TypeScript 中生成 JavaScript 代码，但是使用其他转译器例如 Babel 也很常见。 但其他转译器一次只能在一个文件上操作，这意味着它们不能进行基于完全理解类型系统后的代码转译。 这个限制也同样适用于被一些构建工具使用的 TypeScript 的 ts.transpileModule 接口。

这些限制可能会导致一些 TypeScript 特性的运行时问题，例如 const enum 和 namespace。 设置 isolatedModules 选项后，TypeScript 将会在当你写的某些代码不能被单文件转译的过程正确处理时警告你。

它不会改变你代码的行为，也不会影响 TypeScript 的检查和代码生成过程。

一些当 isolatedModules 被启用时不工作的例子：


#### 导出非值标识符

在 TypeScript 中，你可以引入一个 类型，然后再将其导出：

```
import { someType, someFunction } from "someModule";
 
someFunction();
 
export { someType, someFunction };
Try
```

由于 someType 并没有值，所以生成的 export 将不会导出它（否则将导致 JavaScript 运行时的错误）：

```
export { someFunction };
```

单文件转译器并不知道 someType 是否会产生一个值，所以导出一个只指向类型的名称会是一个错误。


#### 非模块文件

如果设置了 isolatedModules，则所有的实现文件必须是 模块 （也就是它有某种形式的 import/export）。如果任意文件不是模块就会发生错误：

```
function fn() {}
Try
```

此限制不适用于 .d.ts 文件


#### 指向 const enum 成员

在 TypeScript 中，当你引用一个 const enum 的成员时，该引用在生成的 JavaScript 中将会被其实际值所代替。这会将这样的 TypeScript 代码：

```
declare const enum Numbers {
  Zero = 0,
  One = 1,
}
console.log(Numbers.Zero + Numbers.One);
Try
```

转换为这样的 JavaScript：

```
"use strict";
console.log(0 + 1);
 
Try
```

在不知道这些成员值的情况下，其他转译器不能替换对 Numbers 的引用。如果无视的话则会导致运行时错误（运行时没有 Numbers） 对象。 正因如此，当启用 isolatedModules 时，引用环境中的 const enum 成员将会是一个错误。

- Default:  true if verbatimModuleSyntax; false otherwise.
- Released:  1.5


### #  保留符号链接 -  preserveSymlinks

这是为了匹配 Node.js 中相同的选项，它不解析符号链接的真实路径。

这个选项也表现出与 Webpack 中 resolve.symlinks 选项相反的行为（即设置 TypeScript 的 preserveSymlinks 为 true, 与之对应的 Webpack 的 resolve.symlinks 为 false。反之亦然）

启用后，对于模块和包的引用（例如 import 和 /// <reference type="..." /> 指令都相对于符号链接所在的位置进行解析，而不是相对于符号链接解析后的路径。

- Released:  2.5


### #  Verbatim Module Syntax -  verbatimModuleSyntax

By default, TypeScript does something called import elision. Basically, if you write something like

```
import { Car } from "./car";
export function drive(car: Car) {
  // ...
}
```

TypeScript detects that you’re only using an import for types and drops the import entirely. Your output JavaScript might look something like this:

```
export function drive(car) {
  // ...
}
```

Most of the time this is good, because if Car isn’t a value that’s exported from ./car, we’ll get a runtime error.

But it does add a layer of complexity for certain edge cases. For example, notice there’s no statement like import "./car"; - the import was dropped entirely. That actually makes a difference for modules that have side-effects or not.

TypeScript’s emit strategy for JavaScript also has another few layers of complexity - import elision isn’t always just driven by how an import is used - it often consults how a value is declared as well. So it’s not always clear whether code like the following

```
export { Car } from "./car";
```

should be preserved or dropped. If Car is declared with something like a class, then it can be preserved in the resulting JavaScript file. But if Car is only declared as a type alias or interface, then the JavaScript file shouldn’t export Car at all.

While TypeScript might be able to make these emit decisions based on information from across files, not every compiler can.

The type modifier on imports and exports helps with these situations a bit. We can make it explicit whether an import or export is only being used for type analysis, and can be dropped entirely in JavaScript files by using the type modifier.

```
// This statement can be dropped entirely in JS output
import type * as car from "./car";
// The named import/export 'Car' can be dropped in JS output
import { type Car } from "./car";
export { type Car } from "./car";
```

type modifiers are not quite useful on their own - by default, module elision will still drop imports, and nothing forces you to make the distinction between type and plain imports and exports. So TypeScript has the flag --importsNotUsedAsValues to make sure you use the type modifier, --preserveValueImports to prevent some module elision behavior, and --isolatedModules to make sure that your TypeScript code works across different compilers. Unfortunately, understanding the fine details of those 3 flags is hard, and there are still some edge cases with unexpected behavior.

TypeScript 5.0 introduces a new option called --verbatimModuleSyntax to simplify the situation. The rules are much simpler - any imports or exports without a type modifier are left around. Anything that uses the type modifier is dropped entirely.

```
// Erased away entirely.
import type { A } from "a";
// Rewritten to 'import { b } from "bcd";'
import { b, type c, type d } from "bcd";
// Rewritten to 'import {} from "xyz";'
import { type xyz } from "xyz";
```

With this new option, what you see is what you get.

That does have some implications when it comes to module interop though. Under this flag, ECMAScript imports and exports won’t be rewritten to require calls when your settings or file extension implied a different module system. Instead, you’ll get an error. If you need to emit code that uses require and module.exports, you’ll have to use TypeScript’s module syntax that predates ES2015:

Input TypeScript	Output JavaScript

import foo = require("foo");
	
const foo = require("foo");


function foo() {}
function bar() {}
function baz() {}
export = {
  foo,
  bar,
  baz,
};
	
function foo() {}
function bar() {}
function baz() {}
module.exports = {
  foo,
  bar,
  baz,
};

While this is a limitation, it does help make some issues more obvious. For example, it’s very common to forget to set the type field in package.json under --module node16. As a result, developers would start writing CommonJS modules instead of ES modules without realizing it, giving surprising lookup rules and JavaScript output. This new flag ensures that you’re intentional about the file type you’re using because the syntax is intentionally different.

Because --verbatimModuleSyntax provides a more consistent story than --importsNotUsedAsValues and --preserveValueImports, those two existing flags are being deprecated in its favor.

For more details, read up on the original pull request and its proposal issue.

- Released:  5.0


## # Backwards Compatibility


### #  Charset -  charset

In prior versions of TypeScript, this controlled what encoding was used when reading text files from disk. Today, TypeScript assumes UTF-8 encoding, but will correctly detect UTF-16 (BE and LE) or UTF-8 BOMs.

- Deprecated
- Default:  utf8
- Released:  1.0


### #  Imports Not Used As Values -  importsNotUsedAsValues

Deprecated in favor of verbatimModuleSyntax.

This flag controls how import works, there are 3 different options:

- remove: The default behavior of dropping import statements which only reference types.
- preserve: Preserves all import statements whose values or types are never used. This can cause imports/side-effects to be preserved.
- error: This preserves all imports (the same as the preserve option), but will error when a value import is only used as a type. This might be useful if you want to ensure no values are being accidentally imported, but still make side-effect imports explicit.

This flag works because you can use import type to explicitly create an import statement which should never be emitted into JavaScript.

- Default:  remove
- Allowed:  remove  preserve  error
- Related:  preserveValueImports  verbatimModuleSyntax
- Released:  3.8


### #  Keyof Strings Only -  keyofStringsOnly

This flag changes the keyof type operator to return string instead of string | number when applied to a type with a string index signature.

This flag is used to help people keep this behavior from before TypeScript 2.9’s release.

- Deprecated
- Released:  2.9


### #  No Implicit Use Strict -  noImplicitUseStrict

You shouldn’t need this. By default, when emitting a module file to a non-ES6 target, TypeScript emits a "use strict"; prologue at the top of the file. This setting disables the prologue.

- Released:  1.8


### #  No Strict Generic Checks -  noStrictGenericChecks

TypeScript will unify type parameters when comparing two generic functions.

```
type A = <T, U>(x: T, y: U) => [T, U];
type B = <S>(x: S, y: S) => [S, S];
 
function f(a: A, b: B) {
  b = a; // Ok
  a = b; // Error
Type 'B' is not assignable to type 'A'.
  Types of parameters 'y' and 'y' are incompatible.
    Type 'U' is not assignable to type 'T'.
      'T' could be instantiated with an arbitrary type which could be unrelated to 'U'.
Type 'B' is not assignable to type 'A'.
  Types of parameters 'y' and 'y' are incompatible.
    Type 'U' is not assignable to type 'T'.
      'T' could be instantiated with an arbitrary type which could be unrelated to 'U'.
}
Try
```

This flag can be used to remove that check.

- Released:  2.5


### #  Out -  out

Use outFile instead.

The out option computes the final file location in a way that is not predictable or consistent. This option is retained for backward compatibility only and is deprecated.

- Deprecated
- Related:  outDir  outFile
- Released:  1.0


### #  Preserve Value Imports -  preserveValueImports

Deprecated in favor of verbatimModuleSyntax.

There are some cases where TypeScript can’t detect that you’re using an import. For example, take the following code:

```
import { Animal } from "./animal.js";
eval("console.log(new Animal().isDangerous())");
```

or code using ‘Compiles to HTML’ languages like Svelte or Vue. preserveValueImports will prevent TypeScript from removing the import, even if it appears unused.

When combined with isolatedModules: imported types must be marked as type-only because compilers that process single files at a time have no way of knowing whether imports are values that appear unused, or a type that must be removed in order to avoid a runtime crash.

- Related:  isolatedModules  importsNotUsedAsValues  verbatimModuleSyntax
- Released:  4.5


### #  Suppress Excess Property Errors -  suppressExcessPropertyErrors

This disables reporting of excess property errors, such as the one shown in the following example:

```
type Point = { x: number; y: number };
const p: Point = { x: 1, y: 3, m: 10 };
Object literal may only specify known properties, and 'm' does not exist in type 'Point'.
Object literal may only specify known properties, and 'm' does not exist in type 'Point'.
Try
```

This flag was added to help people migrate to the stricter checking of new object literals in TypeScript 1.6.

We don’t recommend using this flag in a modern codebase, you can suppress one-off cases where you need it using // @ts-ignore.

- Released:  1.6


### #  Suppress Implicit Any Index Errors -  suppressImplicitAnyIndexErrors

Turning suppressImplicitAnyIndexErrors on suppresses reporting the error about implicit anys when indexing into objects, as shown in the following example:

```
const obj = { x: 10 };
console.log(obj["foo"]);
Element implicitly has an 'any' type because expression of type '"foo"' can't be used to index type '{ x: number; }'.
  Property 'foo' does not exist on type '{ x: number; }'.
Element implicitly has an 'any' type because expression of type '"foo"' can't be used to index type '{ x: number; }'.
  Property 'foo' does not exist on type '{ x: number; }'.
Try
```

Using suppressImplicitAnyIndexErrors is quite a drastic approach. It is recommended to use a @ts-ignore comment instead:

```
const obj = { x: 10 };
// @ts-ignore
console.log(obj["foo"]);
Try
```

- Related:  noImplicitAny
- Released:  1.4


## # Language and Environment


### #  Emit Decorator Metadata -  emitDecoratorMetadata

Enables experimental support for emitting type metadata for decorators which works with the module reflect-metadata.

For example, here is the TypeScript

```
function LogMethod(
  target: any,
  propertyKey: string | symbol,
  descriptor: PropertyDescriptor
) {
  console.log(target);
  console.log(propertyKey);
  console.log(descriptor);
}
 
class Demo {
  @LogMethod
  public foo(bar: number) {
    // do nothing
  }
}
 
const demo = new Demo();
Try
```

With emitDecoratorMetadata not set to true (default) the emitted JavaScript is:

```
"use strict";
var __decorate = (this && this.__decorate) || function (decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for (var i = decorators.length - 1; i >= 0; i--) if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
};
function LogMethod(target, propertyKey, descriptor) {
    console.log(target);
    console.log(propertyKey);
    console.log(descriptor);
}
class Demo {
    foo(bar) {
        // do nothing
    }
}
__decorate([
    LogMethod
], Demo.prototype, "foo", null);
const demo = new Demo();
 
Try
```

With emitDecoratorMetadata set to true the emitted JavaScript is:

```
"use strict";
var __decorate = (this && this.__decorate) || function (decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for (var i = decorators.length - 1; i >= 0; i--) if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
};
var __metadata = (this && this.__metadata) || function (k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
};
function LogMethod(target, propertyKey, descriptor) {
    console.log(target);
    console.log(propertyKey);
    console.log(descriptor);
}
class Demo {
    foo(bar) {
        // do nothing
    }
}
__decorate([
    LogMethod,
    __metadata("design:type", Function),
    __metadata("design:paramtypes", [Number]),
    __metadata("design:returntype", void 0)
], Demo.prototype, "foo", null);
const demo = new Demo();
 
Try
```

- Related:  experimentalDecorators
- Released:  1.5


### #  Experimental Decorators -  experimentalDecorators

Enables experimental support for decorators, which is a version of decorators that predates the TC39 standardization process.

Decorators are a language feature which hasn’t yet been fully ratified into the JavaScript specification. This means that the implementation version in TypeScript may differ from the implementation in JavaScript when it is decided by TC39.

You can find out more about decorator support in TypeScript in the handbook.

- Related:  emitDecoratorMetadata
- Released:  1.5


### #  JSX -  jsx

控制 JSX 在 JavaScript 文件中的输出方式。 这只影响 .tsx 文件的 JS 文件输出。

- react: 将 JSX 改为等价的对 React.createElement 的调用并生成 .js 文件。
- react-jsx: 改为 __jsx 调用并生成 .js 文件。
- react-jsxdev: 改为 __jsx 调用并生成 .js 文件。
- preserve: 不对 JSX 进行改变并生成 .jsx 文件。
- react-native: 不对 JSX 进行改变并生成 .js 文件。


### 例

示例代码：

```
export const helloWorld = () => <h1>Hello world</h1>;
```

默认为： "react"

```
import React from 'react';
export const helloWorld = () => React.createElement("h1", null, "Hello world");
 
Try
```

保留: "preserve"

```
import React from 'react';
export const helloWorld = () => <h1>Hello world</h1>;
 
Try
```

React Native: "react-native"

```
import React from 'react';
export const helloWorld = () => <h1>Hello world</h1>;
 
Try
```

React 17 转换: "react-jsx"[1]

```
import { jsx as _jsx } from "react/jsx-runtime";
export const helloWorld = () => _jsx("h1", { children: "Hello world" });
 
Try
```

React 17 开发模式转换: "react-jsxdev"[1]

```
import { jsxDEV as _jsxDEV } from "react/jsx-dev-runtime";
const _jsxFileName = "/home/runner/work/TypeScript-Website/TypeScript-Website/packages/typescriptlang-org/index.tsx";
export const helloWorld = () => _jsxDEV("h1", { children: "Hello world" }, void 0, false, { fileName: _jsxFileName, lineNumber: 9, columnNumber: 33 }, this);
 
Try
```

- Allowed:  preserve  react  react-native  react-jsx  react-jsxdev
- Related:  jsxFactory  jsxFragmentFactory  jsxImportSource
- Released:  1.6


### #  JSX Factory -  jsxFactory

Changes the function called in .js files when compiling JSX Elements using the classic JSX runtime. The most common change is to use "h" or "preact.h" instead of the default "React.createElement" if using preact.

For example, this TSX file:

```
import { h } from "preact";
const HelloWorld = () => <div>Hello</div>;
```

With jsxFactory: "h" looks like:

```
const preact_1 = require("preact");
const HelloWorld = () => (0, preact_1.h)("div", null, "Hello");
 
Try
```

This option can be used on a per-file basis too similar to Babel’s /** @jsx h */ directive.

```
/** @jsx h */
import { h } from "preact";
Cannot find module 'preact' or its corresponding type declarations.
Cannot find module 'preact' or its corresponding type declarations.
 
const HelloWorld = () => <div>Hello</div>;
Try
```

The factory chosen will also affect where the JSX namespace is looked up (for type checking information) before falling back to the global one.

If the factory is defined as React.createElement (the default), the compiler will check for React.JSX before checking for a global JSX. If the factory is defined as h, it will check for h.JSX before a global JSX.

- Default:  React.createElement
- Allowed:  Any identifier or dotted identifier.
- Related:  jsx  jsxFragmentFactory  jsxImportSource
- Released:  2.2


### #  JSX Fragment Factory -  jsxFragmentFactory

Specify the JSX fragment factory function to use when targeting react JSX emit with jsxFactory compiler option is specified, e.g. Fragment.

For example with this TSConfig:

```
{
  "compilerOptions": {
    "target": "esnext",
    "module": "commonjs",
    "jsx": "react",
    "jsxFactory": "h",
    "jsxFragmentFactory": "Fragment"
  }
}
```

This TSX file:

```
import { h, Fragment } from "preact";
const HelloWorld = () => (
  <>
    <div>Hello</div>
  </>
);
```

Would look like:

```
const preact_1 = require("preact");
const HelloWorld = () => ((0, preact_1.h)(preact_1.Fragment, null,
    (0, preact_1.h)("div", null, "Hello")));
 
Try
```

This option can be used on a per-file basis too similar to Babel’s /* @jsxFrag h */ directive.

For example:

```
/** @jsx h */
/** @jsxFrag Fragment */
 
import { h, Fragment } from "preact";
Cannot find module 'preact' or its corresponding type declarations.
Cannot find module 'preact' or its corresponding type declarations.
 
const HelloWorld = () => (
  <>
    <div>Hello</div>
  </>
);
Try
```

- Default:  React.Fragment
- Related:  jsx  jsxFactory  jsxImportSource
- Released:  4.0


### #  JSX Import Source -  jsxImportSource

Declares the module specifier to be used for importing the jsx and jsxs factory functions when using jsx as "react-jsx" or "react-jsxdev" which were introduced in TypeScript 4.1.

With React 17 the library supports a new form of JSX transformation via a separate import.

For example with this code:

```
import React from "react";
function App() {
  return <h1>Hello World</h1>;
}
```

Using this TSConfig:

```
{
  "compilerOptions": {
    "target": "esnext",
    "module": "commonjs",
    "jsx": "react-jsx"
  }
}
```

The emitted JavaScript from TypeScript is:

```
"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const jsx_runtime_1 = require("react/jsx-runtime");
function App() {
    return (0, jsx_runtime_1.jsx)("h1", { children: "Hello World" });
}
 
Try
```

For example if you wanted to use "jsxImportSource": "preact", you need a tsconfig like:

```
{
  "compilerOptions": {
    "target": "esnext",
    "module": "commonjs",
    "jsx": "react-jsx",
    "jsxImportSource": "preact",
    "types": ["preact"]
  }
}
```

Which generates code like:

```
function App() {
    return (0, jsx_runtime_1.jsx)("h1", { children: "Hello World" });
}
 
Try
```

Alternatively, you can use a per-file pragma to set this option, for example:

```
/** @jsxImportSource preact */
export function App() {
  return <h1>Hello World</h1>;
}
```

Would add preact/jsx-runtime as an import for the _jsx factory.

Note: In order for this to work like you would expect, your tsx file must include an export or import so that it is considered a module.

- Default:  react
- Related:  jsx  jsxFactory
- Released:  4.1


### #  库 -  lib

TypeScript 包括一组默认的内建 JS 接口（例如 Math）的类型定义，以及在浏览器环境中存在的对象的类型定义（例如 document）。 TypeScript 还包括与你指定的 target 选项相匹配的较新的 JS 特性的 API。例如如果target 为 ES6 或更新的环境，那么 Map 的类型定义是可用的。

你可能出于某些原因改变这些：

- 你的程序不运行在浏览器中，因此你不想要 "dom" 类型定义。
- 你的运行时平台提供了某些 JavaScript API 对象（也许通过 polyfill），但还不支持某个 ECMAScript 版本的完整语法。
- 你有一些 （但不是全部）对于更高级别的 ECMAScript 版本的 polyfill 或本地实现。


### 高阶库

名称	内容
ES5	ES3 和 ES5 的核心功能定义
ES2015	ES2015 中额外提供的 API (又被称为 ES6) —— array.find， Promise，Proxy，Symbol，Map，Set，Reflect 等。
ES6	ES2015 的别名。
ES2016	ES2016 中额外提供的 API —— array.include 等。
ES7	ES2016 的别名。
ES2017	ES2017 中额外提供的 API —— Object.entries，Object.values，Atomics，SharedArrayBuffer，date.formatToParts，typed arrays 等。
ES2018	ES2018 中额外提供的 API —— async iterables，promise.finally，Intl.PluralRules，rexexp.groups 等。
ES2019	ES2019 中额外提供的 API —— array.flat，array.flatMap，Object.fromEntries，string.trimStart，string.trimEnd 等。
ES2020	ES2020 中额外提供的 API —— string.matchAll 等。
ESNext	ESNext 中额外提供的 API —— 随着 JavaScript 的发展，这些会发生变化。
DOM	DOM 定义 —— window，document 等。
WebWorker	WebWorker 上下文中存在的 API。
ScriptHost	Windows Script Hosting System 的 API。


### 库的各个组件

名称
DOM.Iterable
ES2015.Core
ES2015.Collection
ES2015.Generator
ES2015.Iterable
ES2015.Promise
ES2015.Proxy
ES2015.Reflect
ES2015.Symbol
ES2015.Symbol.WellKnown
ES2016.Array.Include
ES2017.object
ES2017.Intl
ES2017.SharedMemory
ES2017.String
ES2017.TypedArrays
ES2018.Intl
ES2018.Promise
ES2018.RegExp
ES2019.Array
ES2019.Full
ES2019.Object
ES2019.String
ES2019.Symbol
ES2020.Full
ES2020.String
ES2020.Symbol.wellknown
ESNext.AsyncIterable
ESNext.Array
ESNext.Intl
ESNext.Symbol

此列表有可能会过期，你可以在 TypeScript 源码中查看完整列表。

- Related:  noLib
- Released:  2.0


### #  Lib Replacement -  libReplacement

TypeScript 4.5 introduced the possibility of substituting the default lib files with custom ones. All built-in library files would first try to be resolved from packages named @typescript/lib-*. For example, you could lock your dom libraries onto a specific version of the @types/web package with the following package.json:

```
{
  "devDependencies": {
    "@typescript/lib-dom": "npm:@types/web@0.0.199"
  }
}
```

When installed, a package called @typescript/lib-dom should exist, and TypeScript would always look there when searching for lib.dom.d.ts.

The --libReplacement flag allows you to disable this behavior. If you’re not using any @typescript/lib-* packages, you can now disable those package lookups with --libReplacement false. In the future, --libReplacement false may become the default, so if you currently rely on the behavior you should consider explicitly enabling it with --libReplacement true.



### #  Module Detection -  moduleDetection

This setting controls how TypeScript determines whether a file is a script or a module.

There are three choices:

- "auto" (default) - TypeScript will not only look for import and export statements, but it will also check whether the "type" field in a package.json is set to "module" when running with module: nodenext or node16, and check whether the current file is a JSX file when running under jsx: react-jsx.
- "legacy" - The same behavior as 4.6 and prior, usings import and export statements to determine whether a file is a module.
- "force" - Ensures that every non-declaration file is treated as a module.

- Default:  "auto": Treat files with imports, exports, import.meta, jsx (with jsx: react-jsx), or esm format (with module: node16+) as modules.
- Allowed:  legacy  auto  force
- Released:  4.7


### #  No Lib -  noLib

Disables the automatic inclusion of any library files. If this option is set, lib is ignored.

TypeScript cannot compile anything without a set of interfaces for key primitives like: Array, Boolean, Function, IArguments, Number, Object, RegExp, and String. It is expected that if you use noLib you will be including your own type definitions for these.

- Related:  lib
- Released:  1.0


### #  React Namespace -  reactNamespace

Use jsxFactory instead. Specify the object invoked for createElement when targeting react for TSX files.

- Default:  React
- Released:  1.8


### #  编译目标 -  target

现代浏览器支持全部 ES6 的功能，所以 ES6 是一个不错的选择。 如果你的代码部署在旧的环境中，你可以选择设置一个更低的目标；如果你的代码保证会运行在新的环境中，你可以选择一个更高的目标。

target 的配置将会改变哪些 JS 特性会被降级，而哪些会被完整保留 例如，如果 target 是 ES5 或更低版本，箭头函数 () => this 会被转换为等价的 函数 表达式。

改变 target 也会改变 lib 选项的默认值。 你可以根据需要混搭 target 和 lib 的配置，你也可以为了方便只设置 target。

如果你只使用 Node.js，这里推荐基于 Node 版本的 target：

名称	支持的编译目标
Node 8	ES2017
Node 10	ES2018
Node 12	ES2019

这些基于 node.green 的支持数据库。

特殊的 ESNext 值代表你的 TypeScript 所支持的最高版本。这个配置应当被谨慎使用，因为它在不同的 TypeScript 版本之间的含义不同，并且会导致升级更难预测。

- Default:  es2023 if module is node20; esnext if module is nodenext; ES5 otherwise.
- Allowed:  es3  es5  es6/es2015  es2016  es2017  es2018  es2019  es2020  es2021  es2022  es2023  es2024  es2025  esnext
- Released:  1.0


### #  Use Define For Class Fields -  useDefineForClassFields

This flag is used as part of migrating to the upcoming standard version of class fields. TypeScript introduced class fields many years before it was ratified in TC39. The latest version of the upcoming specification has a different runtime behavior to TypeScript’s implementation but the same syntax.

This flag switches to the upcoming ECMA runtime behavior.

You can read more about the transition in the 3.7 release notes.

- Default:  true if target is ES2022 or higher, including ESNext; false otherwise.
- Released:  3.7


## # Compiler Diagnostics


### #  Diagnostics -  diagnostics

Used to output diagnostic information for debugging. This command is a subset of extendedDiagnostics which are more user-facing results, and easier to interpret.

If you have been asked by a TypeScript compiler engineer to give the results using this flag in a compile, in which there is no harm in using extendedDiagnostics instead.

- Deprecated
- Related:  extendedDiagnostics
- Released:  1.0


### #  Explain Files -  explainFiles

Print names of files which TypeScript sees as a part of your project and the reason they are part of the compilation.

For example, with this project of just a single index.ts file

```
example
├── index.ts
├── package.json
└── tsconfig.json
```

Using a tsconfig.json which has explainFiles set to true:

```
{
  "compilerOptions": {
    "target": "es5",
    "module": "commonjs",
    "explainFiles": true
  }
}
```

Running TypeScript against this folder would have output like this:

```
❯ tsc
node_modules/typescript/lib/lib.d.ts
  Default library for target 'es5'
node_modules/typescript/lib/lib.es5.d.ts
  Library referenced via 'es5' from file 'node_modules/typescript/lib/lib.d.ts'
node_modules/typescript/lib/lib.dom.d.ts
  Library referenced via 'dom' from file 'node_modules/typescript/lib/lib.d.ts'
node_modules/typescript/lib/lib.webworker.importscripts.d.ts
  Library referenced via 'webworker.importscripts' from
    file 'node_modules/typescript/lib/lib.d.ts'
node_modules/typescript/lib/lib.scripthost.d.ts
  Library referenced via 'scripthost'
    from file 'node_modules/typescript/lib/lib.d.ts'
index.ts
  Matched by include pattern '**/*' in 'tsconfig.json'
```

The output above show:

- The initial lib.d.ts lookup based on target, and the chain of .d.ts files which are referenced
- The index.ts file located via the default pattern of include

This option is intended for debugging how a file has become a part of your compile.

- Released:  4.2


### #  Extended Diagnostics -  extendedDiagnostics

You can use this flag to discover where TypeScript is spending its time when compiling. This is a tool used for understanding the performance characteristics of your codebase overall.

You can learn more about how to measure and understand the output in the performance section of the wiki.

- Related:  diagnostics
- Released:  2.0


### #  Generate CPU Profile -  generateCpuProfile

This option gives you the chance to have TypeScript emit a v8 CPU profile during the compiler run. The CPU profile can provide insight into why your builds may be slow.

This option can only be used from the CLI via: --generateCpuProfile tsc-output.cpuprofile.

```
npm run tsc --generateCpuProfile tsc-output.cpuprofile
```

This file can be opened in a chromium based browser like Chrome or Edge Developer in the CPU profiler section. You can learn more about understanding the compilers performance in the TypeScript wiki section on performance.

- Default:  profile.cpuprofile
- Released:  3.7


### #  generateTrace -  generateTrace

- Released:  4.1


### #  List Emitted Files -  listEmittedFiles

Print names of generated files part of the compilation to the terminal.

This flag is useful in two cases:

- You want to transpile TypeScript as a part of a build chain in the terminal where the filenames are processed in the next command.
- You are not sure that TypeScript has included a file you expected, as a part of debugging the file inclusion settings.

For example:

```
example
├── index.ts
├── package.json
└── tsconfig.json
```

With:

```
{
  "compilerOptions": {
    "declaration": true,
    "listEmittedFiles": true
  }
}
```

Would echo paths like:

```
$ npm run tsc
path/to/example/index.js
path/to/example/index.d.ts
```

Normally, TypeScript would return silently on success.

- Released:  2.0


### #  List Files -  listFiles

Print names of files part of the compilation. This is useful when you are not sure that TypeScript has included a file you expected.

For example:

```
example
├── index.ts
├── package.json
└── tsconfig.json
```

With:

```
{
  "compilerOptions": {
    "listFiles": true
  }
}
```

Would echo paths like:

```
$ npm run tsc
path/to/example/node_modules/typescript/lib/lib.d.ts
path/to/example/node_modules/typescript/lib/lib.es5.d.ts
path/to/example/node_modules/typescript/lib/lib.dom.d.ts
path/to/example/node_modules/typescript/lib/lib.webworker.importscripts.d.ts
path/to/example/node_modules/typescript/lib/lib.scripthost.d.ts
path/to/example/index.ts
```

Note if using TypeScript 4.2, prefer explainFiles which offers an explanation of why a file was added too.

- Related:  explainFiles
- Released:  1.5


### #  noCheck -  noCheck

- Released:  5.6


### #  Trace Resolution -  traceResolution

When you are trying to debug why a module isn’t being included. You can set traceResolution to true to have TypeScript print information about its resolution process for each processed file.

- Released:  2.0


## # Projects


### #  组合 -  composite

composite 选项会强制执行某些约束，使得构建工具（包括 在 --build 模式下的 TypeScript 本身）可以快速确定一个工程是否已经建立。

当此设置开启时：

- 如果没有明确指定 rootDir，则默认为包含 tsconfig.json 文件的目录。
- 所有实现的文件必须由 include 来匹配，或在 files 数组中指定。如果违反了这一约束，tsc 将告诉你哪些文件没有被指定。
- declaration 默认为 true。

你可以在手册中找到关于 TypeScript 工程的文档。

- Related:  incremental  tsBuildInfoFile
- Released:  3.0


### #  Disable Referenced Project Load -  disableReferencedProjectLoad

In multi-project TypeScript programs, TypeScript will load all of the available projects into memory in order to provide accurate results for editor responses which require a full knowledge graph like ‘Find All References’.

If your project is large, you can use the flag disableReferencedProjectLoad to disable the automatic loading of all projects. Instead, projects are loaded dynamically as you open files through your editor.

- Released:  4.0


### #  Disable Solution Searching -  disableSolutionSearching

When working with composite TypeScript projects, this option provides a way to declare that you do not want a project to be included when using features like find all references or jump to definition in an editor.

This flag is something you can use to increase responsiveness in large composite projects.

- Released:  3.8


### #  Disable Source Project Reference Redirect -  disableSourceOfProjectReferenceRedirect

When working with composite TypeScript projects, this option provides a way to go back to the pre-3.7 behavior where d.ts files were used to as the boundaries between modules. In 3.7 the source of truth is now your TypeScript files.

- Released:  3.7


### #  增量 -  incremental

使 TypeScript 将上次编译的工程图信息保存到磁盘上的文件中。这将会在您编译输出的同一文件夹中创建一系列 .tsbuildinfo 文件。 它们不会再运行时被您的 JavaScript 使用，并且可以被安全的删除。 你可以在 3.4 发布日志 中获取更多关于该选项的内容。

可以使用 tsBuildInfoFile 来控制 .tsbuildinfo 文件被编译到哪个文件夹。

- Default:  true if composite; false otherwise.
- Related:  composite  tsBuildInfoFile
- Released:  3.4


### #  TS 构建信息文件 -  tsBuildInfoFile

这个选项可以让您指定一个文件来存储增量编译信息，以作为复合工程的一部分，从而可以更快的构建更大的 TypeScript 代码库。你可以 在手册 阅读更多关于复合工程的内容。

这个选项提供了一种方法，可以配置 TypeScript 追踪它存储在磁盘上的文件的位置，用来指示项目的构建状态。—— 默认情况下，它们与你生成的 JavaScript 在同一个文件夹中。

- Default:  .tsbuildinfo
- Related:  incremental  composite
- Released:  3.4


## # Output Formatting


### #  No Error Truncation -  noErrorTruncation

Do not truncate error messages.

With false, the default.

```
var x: {
  propertyWithAnExceedinglyLongName1: string;
  propertyWithAnExceedinglyLongName2: string;
  propertyWithAnExceedinglyLongName3: string;
  propertyWithAnExceedinglyLongName4: string;
  propertyWithAnExceedinglyLongName5: string;
  propertyWithAnExceedinglyLongName6: string;
  propertyWithAnExceedinglyLongName7: string;
  propertyWithAnExceedinglyLongName8: string;
};
 
// String representation of type of 'x' should be truncated in error message
var s: string = x;
Type '{ propertyWithAnExceedinglyLongName1: string; propertyWithAnExceedinglyLongName2: string; propertyWithAnExceedinglyLongName3: string; propertyWithAnExceedinglyLongName4: string; propertyWithAnExceedinglyLongName5: string; propertyWithAnExceedinglyLongName6: string; propertyWithAnExceedinglyLongName7: string; propert...' is not assignable to type 'string'.
Variable 'x' is used before being assigned.
Type '{ propertyWithAnExceedinglyLongName1: string; propertyWithAnExceedinglyLongName2: string; propertyWithAnExceedinglyLongName3: string; propertyWithAnExceedinglyLongName4: string; propertyWithAnExceedinglyLongName5: string; propertyWithAnExceedinglyLongName6: string; propertyWithAnExceedinglyLongName7: string; propert...' is not assignable to type 'string'.
Variable 'x' is used before being assigned.
Try
```

With true

```
var x: {
  propertyWithAnExceedinglyLongName1: string;
  propertyWithAnExceedinglyLongName2: string;
  propertyWithAnExceedinglyLongName3: string;
  propertyWithAnExceedinglyLongName4: string;
  propertyWithAnExceedinglyLongName5: string;
  propertyWithAnExceedinglyLongName6: string;
  propertyWithAnExceedinglyLongName7: string;
  propertyWithAnExceedinglyLongName8: string;
};
 
// String representation of type of 'x' should be truncated in error message
var s: string = x;
Type '{ propertyWithAnExceedinglyLongName1: string; propertyWithAnExceedinglyLongName2: string; propertyWithAnExceedinglyLongName3: string; propertyWithAnExceedinglyLongName4: string; propertyWithAnExceedinglyLongName5: string; propertyWithAnExceedinglyLongName6: string; propertyWithAnExceedinglyLongName7: string; propertyWithAnExceedinglyLongName8: string; }' is not assignable to type 'string'.
Variable 'x' is used before being assigned.
Type '{ propertyWithAnExceedinglyLongName1: string; propertyWithAnExceedinglyLongName2: string; propertyWithAnExceedinglyLongName3: string; propertyWithAnExceedinglyLongName4: string; propertyWithAnExceedinglyLongName5: string; propertyWithAnExceedinglyLongName6: string; propertyWithAnExceedinglyLongName7: string; propertyWithAnExceedinglyLongName8: string; }' is not assignable to type 'string'.
Variable 'x' is used before being assigned.
Try
```

- Released:  1.0


### #  Preserve Watch Output -  preserveWatchOutput

Whether to keep outdated console output in watch mode instead of clearing the screen every time a change happened.

- Internal
- Released:  2.8


### #  Pretty -  pretty

Stylize errors and messages using color and context, this is on by default — offers you a chance to have less terse, single colored messages from the compiler.

- Default:  true
- Released:  1.8


## # Completeness


### #  Skip Default Lib Check -  skipDefaultLibCheck

Use skipLibCheck instead. Skip type checking of default library declaration files.

- Released:  1.6


### #  Skip Lib Check -  skipLibCheck

Skip type checking of declaration files.

This can save time during compilation at the expense of type-system accuracy. For example, two libraries could define two copies of the same type in an inconsistent way. Rather than doing a full check of all d.ts files, TypeScript will type check the code you specifically refer to in your app’s source code.

A common case where you might think to use skipLibCheck is when there are two copies of a library’s types in your node_modules. In these cases, you should consider using a feature like yarn’s resolutions to ensure there is only one copy of that dependency in your tree or investigate how to ensure there is only one copy by understanding the dependency resolution to fix the issue without additional tooling.

Another possibility is when you are migrating between TypeScript releases and the changes cause breakages in node_modules and the JS standard libraries which you do not want to deal with during the TypeScript update.

Note, that if these issues come from the TypeScript standard library you can replace the library using TypeScript 4.5’s lib replacement technique.

- Recommended
- Released:  2.0


## # 命令行参数


## # 监听选项

TypeScript 3.8 提供了一个监听目录的新策略，这对于有效地获取 node_modules 的更改至关重要。

在 Linux 这一类操作系统上，TypeScript 会在 node_modules 及其子目录上启动目录监听（而不是文件监听），以检测依赖关系的变化。这是因为 node_modules 中的文件数目巨大，经常超过系统允许的最大文件监听数量，而需要监听的目录却少得多。

由于不同项目的环境和需求等不同，这个新方法可能不适合你的工作流，因此 TypeScript 3.8 引入了一个新的 watchOptions 字段，允许用户告诉编译器或语言服务应该采用哪种策略来跟踪文件和目录更改。


### #  Assume Changes Only Affect Direct Dependencies -  assumeChangesOnlyAffectDirectDependencies

When this option is enabled, TypeScript will avoid rechecking/rebuilding all truly possibly-affected files, and only recheck/rebuild files that have changed as well as files that directly import them.

This can be considered a ‘fast & loose’ implementation of the watching algorithm, which can drastically reduce incremental rebuild times at the expense of having to run the full build occasionally to get all compiler error messages.

- Released:  3.8


## Watch Options

You can configure the how TypeScript --watch works. This section is mainly for handling case where fs.watch and fs.watchFile have additional constraints like on Linux. You can read more at Configuring Watch.


### #  Watch File -  watchFile

The strategy for how individual files are watched.

- fixedPollingInterval: Check every file for changes several times a second at a fixed interval.
- priorityPollingInterval: Check every file for changes several times a second, but use heuristics to check certain types of files less frequently than others.
- dynamicPriorityPolling: Use a dynamic queue where less-frequently modified files will be checked less often.
- useFsEvents (the default): Attempt to use the operating system/file system’s native events for file changes.
- useFsEventsOnParentDirectory: Attempt to use the operating system/file system’s native events to listen for changes on a file’s parent directory

- Allowed:  fixedpollinginterval  prioritypollinginterval  dynamicprioritypolling  fixedchunksizepolling  usefsevents  usefseventsonparentdirectory
- Released:  3.8


### #  Watch Directory -  watchDirectory

The strategy for how entire directory trees are watched under systems that lack recursive file-watching functionality.

- fixedPollingInterval: Check every directory for changes several times a second at a fixed interval.
- dynamicPriorityPolling: Use a dynamic queue where less-frequently modified directories will be checked less often.
- useFsEvents (the default): Attempt to use the operating system/file system’s native events for directory changes.

- Allowed:  usefsevents  fixedpollinginterval  dynamicprioritypolling  fixedchunksizepolling
- Released:  3.8


### #  Fallback Polling -  fallbackPolling

When using file system events, this option specifies the polling strategy that gets used when the system runs out of native file watchers and/or doesn’t support native file watchers.

- fixedPollingInterval: Check every file for changes several times a second at a fixed interval.
- priorityPollingInterval: Check every file for changes several times a second, but use heuristics to check certain types of files less frequently than others.
- dynamicPriorityPolling: Use a dynamic queue where less-frequently modified files will be checked less often.
- synchronousWatchDirectory: Disable deferred watching on directories. Deferred watching is useful when lots of file changes might occur at once (e.g. a change in node_modules from running npm install), but you might want to disable it with this flag for some less-common setups.

- Allowed:  fixedinterval  priorityinterval  dynamicpriority  fixedchunksize
- Released:  3.8


### #  Synchronous Watch Directory -  synchronousWatchDirectory

Synchronously call callbacks and update the state of directory watchers on platforms that don`t support recursive watching natively. Instead of giving a small timeout to allow for potentially multiple edits to occur on a file.

```
{
  "watchOptions": {
    "synchronousWatchDirectory": true
  }
}
```

- Released:  3.8


### #  Exclude Directories -  excludeDirectories

You can use excludeFiles to drastically reduce the number of files which are watched during --watch. This can be a useful way to reduce the number of open file which TypeScript tracks on Linux.

```
{
  "watchOptions": {
    "excludeDirectories": ["**/node_modules", "_build", "temp/*"]
  }
}
```

- Released:  4.2


### #  Exclude Files -  excludeFiles

You can use excludeFiles to remove a set of specific files from the files which are watched.

```
{
  "watchOptions": {
    "excludeFiles": ["temp/file.ts"]
  }
}
```

- Released:  4.2


## Type Acquisition

Type Acquisition is only important for JavaScript projects. In TypeScript projects you need to include the types in your projects explicitly. However, for JavaScript projects, the TypeScript tooling will download types for your modules in the background and outside of your node_modules folder.


### #  Enable -  enable

Disables automatic type acquisition in JavaScript projects:

```
{
  "typeAcquisition": {
    "enable": false
  }
}
```



### #  Include -  include

If you have a JavaScript project where TypeScript needs additional guidance to understand global dependencies, or have disabled the built-in inference via disableFilenameBasedTypeAcquisition.

You can use include to specify which types should be used from DefinitelyTyped:

```
{
  "typeAcquisition": {
    "include": ["jquery"]
  }
}
```


### #  Exclude -  exclude

Offers a config for disabling the type-acquisition for a certain module in JavaScript projects. This can be useful for projects which include other libraries in testing infrastructure which aren’t needed in the main application.

```
{
  "typeAcquisition": {
    "exclude": ["jest", "mocha"]
  }
}
```


### #  Disable Filename Based Type Acquisition -  disableFilenameBasedTypeAcquisition

TypeScript’s type acquisition can infer what types should be added based on filenames in a project. This means that having a file like jquery.js in your project would automatically download the types for JQuery from DefinitelyTyped.

You can disable this via disableFilenameBasedTypeAcquisition.

```
{
  "typeAcquisition": {
    "disableFilenameBasedTypeAcquisition": true
  }
}
```

- Released:  4.1
