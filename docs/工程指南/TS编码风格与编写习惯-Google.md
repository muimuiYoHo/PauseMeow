<!-- Google TypeScript 风格指南（Google TypeScript Style Guide）中文版 -->
<!-- 原文: https://google.github.io/styleguide/tsguide.html -->
<!-- 原文以 CC-BY 3.0 许可发布。本文件为中文翻译，版权归原文作者所有。 -->

# Google TypeScript 风格指南

### 目录

简介
术语说明
指南说明
源文件基础
文件编码：UTF-8
源文件结构
版权信息
@fileoverview JSDoc
import 语句
export 语句
import type 与 export type
语言特性
局部变量声明
数组字面量
对象字面量
类
函数
this
接口
原始类型字面量
控制结构
装饰器
被禁用的特性
命名
标识符
按标识符类型划分的规则
类型系统
类型推断
undefined 与 null
使用结构化类型
优先用接口而不是类型字面量别名
Array<T> 类型
可索引类型／索引签名（{[key: string]: T}）
映射类型与条件类型
any 类型
{} 类型
元组类型
包装类型
仅有返回值的泛型
工具链要求
TypeScript 编译器
一致性
注释与文档
JSDoc 的通用形式
Markdown
JSDoc 标签
换行
为模块的所有顶层导出写文档
类的注释
方法与函数的注释
参数属性的注释
JSDoc 类型标注
写真正能补充信息的注释
文档放在装饰器之前
策略
一致性
弃用
生成代码：基本豁免

本指南基于 Google 内部的 TypeScript 风格指南，但为移除 Google 内部章节做了小幅调整。Google 内部环境对 TypeScript 的约束与你在 Google 之外遇到的可能不同。这里的建议特别适用于那些打算把代码引入 Google 的人，在其他外部环境中未必适用。

本版本没有自动部署流程，由志愿者按需推送。

## 简介

### 术语说明

本风格指南在使用 must、must not、should、should not 和 may 这些措辞时遵循 RFC 2119 的术语约定。prefer 和 avoid 分别对应 should 和 should not。祈使句和陈述句属于规定性表述，对应 must。

### 指南说明

文中所有示例都是非规范性的，仅仅用于说明本风格指南的规范性语言。也就是说，虽然示例采用的是 Google 风格，但它们未必展示了唯一符合风格的写法。示例中可选的格式选择不得被当作规则强制执行。

## 源文件基础

### 文件编码：UTF-8

源文件使用 UTF-8 编码。

#### 空白字符

除行终止符序列之外，ASCII 水平空格字符（0x20）是源文件中唯一出现的空白字符。这意味着字符串字面量中其他所有空白字符都要转义。

#### 特殊转义序列

对于有特殊转义序列的字符（`\'`、`\"`、`\\`、`\b`、`\f`、`\n`、`\r`、`\t`、`\v`），使用该特殊序列，而不要使用对应的数字转义（例如 `\x0a`、`\u000a` 或 `\u{a}`）。绝不使用遗留的八进制转义。

#### 非 ASCII 字符

对于其余非 ASCII 字符，直接使用实际的 Unicode 字符（例如 ∞）。对于不可打印字符，可以使用等效的十六进制或 Unicode 转义（例如 `\u221e`），并配上解释性注释。

```
// 即使不写注释也一目了然。
const units = 'μs';

// 不可打印字符使用转义。
const output = '\ufeff' + content;  // byte order mark
```

```
// 难以阅读且容易出错，即使写了注释。
const units = '\u03bcs'; // Greek letter mu, 's'

// 读者完全不知道这是什么。
const output = '\ufeff' + content;
```

## 源文件结构

文件按以下顺序构成：

- 版权信息（如有）
- 带 `@fileoverview` 的 JSDoc（如有）
- import 语句（如有）
- 文件的实现

每个存在的部分之间恰好用一个空行分隔。

### 版权信息

如果文件中需要许可或版权信息，把它写在文件顶部的 JSDoc 里。

### @fileoverview JSDoc

文件可以有一个顶层的 `@fileoverview` JSDoc。如果存在，它可以描述文件内容、用途，或关于其依赖的信息。折行的行不加缩进。

示例：

```
/**
 * @fileoverview Description of file. Lorem ipsum dolor sit amet, consectetur
 * adipiscing elit, sed do eiusmod tempor incididunt.
 */
```

### import 语句

ES6 与 TypeScript 中的 import 语句有四种变体：

| 导入类型 | 示例 | 用途 |
| --- | --- | --- |
| module | `import * as foo from '...';` | TypeScript 导入 |
| named | `import {SomeThing} from '...';` | TypeScript 导入 |
| default | `import SomeThing from '...';` | 仅用于其他需要默认导入的外部代码 |
| side-effect | `import '...';` | 仅为加载时的副作用而导入库（例如自定义元素） |

```
// 好：在两种选项中按需选择（见下文）。
import * as ng from '@angular/core';
import {Foo} from './foo';

// 仅在需要时：默认导入。
import Button from 'Button';

// 有时需要为副作用而导入库：
import 'jasmine';
import '@polymer/paper-button';
```

#### import 路径

TypeScript 代码必须用路径来导入其他 TypeScript 代码。路径可以是相对路径（即以 `.` 或 `..` 开头），也可以以根目录为基准，例如 `root/path/to/file`。

引用同一（逻辑）项目内的文件时，代码应当使用相对导入（`./foo`）而不是绝对导入（`path/to/foo`），这样移动项目时不必改动这些 import。

考虑限制向上回溯的层级数量（`../../../`），因为这会让模块与路径结构变得难以理解。

```
import {Symbol1} from 'path/from/root';
import {Symbol2} from '../parent/file';
import {Symbol3} from './sibling';
```

#### 命名空间导入与具名导入

命名空间导入和具名导入都可以使用。

对于文件中频繁使用的符号，或者名称本身就清晰的符号，优先用具名导入，例如 Jasmine 的 `describe` 和 `it`。必要时可以用 `as` 把具名导入改成更清晰的别名。

从大型 API 中使用许多不同符号时，优先用命名空间导入。命名空间导入虽然用了 `*` 字符，但它与其他语言里的通配符导入不是一回事。命名空间导入给模块的所有导出起了一个名字，模块中每个导出的符号都成为该模块名上的一个属性。对于那些名称常见（如 `Model` 或 `Controller`）的导出符号，命名空间导入无需声明别名就能提升可读性。

```
// 差：不必要地加前缀，import 语句过长。
import {Item as TableviewItem, Header as TableviewHeader, Row as TableviewRow,
  Model as TableviewModel, Renderer as TableviewRenderer} from './tableview';

let item: TableviewItem|undefined;
```

```
// 较好：用模块来做命名空间。
import * as tableview from './tableview';

let item: tableview.Item|undefined;
```

```
import * as testing from './testing';

// 差：模块名并没有提升可读性。
testing.describe('foo', () => {
  testing.it('bar', () => {
    testing.expect(null).toBeNull();
    testing.expect(undefined).toBeUndefined();
  });
});
```

```
// 较好：给这些常用函数起局部名字。
import {describe, it, expect} from './testing';

describe('foo', () => {
  it('bar', () => {
    expect(null).toBeNull();
    expect(undefined).toBeUndefined();
  });
});
```

##### 特殊情况：Apps JSPB proto

Apps JSPB proto 必须使用具名导入，即使这会让 import 行很长。

这条规则是为了提升构建性能并消除无用代码，因为 `.proto` 文件常常包含许多并不需要一起使用的消息。借助解构式导入，构建系统可以对 Apps JSPB 消息建立更细粒度的依赖，同时保持基于路径的 import 的易用性。

```
// 好：从 proto 文件中精确导入你需要的符号。
import {Foo, Bar} from './foo.proto';

function copyFooBar(foo: Foo, bar: Bar) {...}
```

#### 重命名导入

代码应当通过命名空间导入或重命名导出来解决命名冲突。必要时，代码可以重命名导入（`import {SomeThing as SomeOtherThing}`）。

下面三种情况适合重命名：

- 需要避免与其他已导入的符号冲突时。
- 被导入的符号名是生成出来的时候。
- 导入的符号名本身含义不清时，重命名可以提升代码清晰度。例如使用 RxJS 时，把 `from` 函数重命名为 `observableFrom` 可能更易读。

### export 语句

所有代码都使用具名导出：

```
// 使用具名导出：
export class Foo { ... }
```

不要使用默认导出。这样能保证所有 import 遵循统一的模式。

```
// 不要使用默认导出：
export default class Foo { ... } // 糟糕！
```

为什么？

默认导出不提供规范名称，这让集中维护变得困难，而给代码所有者带来的好处却很少，还可能降低可读性：

```
import Foo from './bar';  // 合法。
import Bar from './bar';  // 同样合法。
```

具名导出的好处是：当 import 语句试图导入一个没有声明过的东西时会报错。在 foo.ts 中：

```
const foo = 'blah';
export default foo;
```

而在 bar.ts 中：

```
import {fizz} from './foo';
```

会得到错误 TS2614：模块 '"./foo"' 没有导出成员 'fizz'。而如果是 bar.ts：

```
import fizz from './foo';
```

结果是 `fizz === foo`，这大概出乎意料，也很难调试。

此外，默认导出会鼓励人们把所有东西塞进一个大对象里，用这个对象来做命名空间：

```
export default class Foo {
  static SOME_CONSTANT = ...
  static someHelpfulFunction() { ... }
  ...
}
```

按上面这种写法，我们有了文件作用域，它本来就能当命名空间用。我们却又多了一个或许并不需要的第二层作用域（类 `Foo`），它还能在其他文件里被含混地当作类型和值使用。

因此，优先用文件作用域做命名空间，并使用具名导出：

```
export const SOME_CONSTANT = ...
export function someHelpfulFunction()
export class Foo {
  // 这里只放类相关的东西
}
```

#### 导出的可见性

TypeScript 不支持限制导出符号的可见性。只导出在模块外部会被用到的符号。一般而言，应尽量缩小模块导出的 API 面。

#### 可变的导出

不管技术上是否可行，可变导出都会让代码难以理解和调试，尤其是跨多个模块的重导出。换一种说法，这条风格要求就是：不允许使用 `export let`。

```
export let foo = 3;
// 在纯 ES6 中，foo 是可变的，导入方会在一秒后观察到值的变化。
// 在 TS 中，如果 foo 被第二个文件重导出，导入方就看不到这个值的变化。
window.setTimeout(() => {
  foo = 4;
}, 1000 /* ms */);
```

如果需要支持外部可访问且可变的绑定，应当改用显式的 getter 函数。

```
let foo = 3;
window.setTimeout(() => {
  foo = 4;
}, 1000 /* ms */);
// 用显式的 getter 访问这个可变导出。
export function getFoo() { return foo; };
```

对于「在两个值之间按条件导出一个」这种常见写法，先做条件判断，再导出。要保证模块主体执行完毕后，所有导出都已经确定下来。

```
function pickApi() {
  if (useOtherApi()) return OtherApi;
  return RegularApi;
}
export const SomeApi = pickApi();
```

#### 容器类

不要为了命名空间而创建带静态方法或静态属性的容器类。

```
export class Container {
  static FOO = 1;
  static bar() { return 1; }
}
```

应当改为逐个导出常量和函数：

```
export const FOO = 1;
export function bar() { return 1; }
```

### import type 与 export type

#### import type

当你导入的符号只作为类型使用时，可以使用 `import type {...}`。值则使用普通 import：

```
import type {Foo} from './foo';
import {Bar} from './foo';

import {type Foo, Bar} from './foo';
```

为什么？

TypeScript 编译器会自动处理这种区分，不会为类型引用插入运行时加载。那为什么还要标注类型导入？

TypeScript 编译器可以运行在两种模式下：

- 开发模式下，我们通常想要快速的迭代循环。编译器在不具备完整类型信息的情况下把代码转译为 JavaScript。这样做快得多，但某些情况下需要 `import type`。
- 生产模式下，我们想要正确性。编译器会对所有东西做类型检查，并确保 `import type` 被正确使用。

注意：如果你需要为副作用强制运行时加载，请使用 `import '...';`。

#### export type

重导出类型时使用 `export type`，例如：

```
export type {AnInterface} from './foo';
```

为什么？

`export type` 有助于在逐文件转译时允许类型重导出。参见 isolatedModules 文档。

`export type` 看起来也能避免为 API 导出值符号。然而它同样不提供保证：下游代码仍可能通过另一条路径导入该 API。要真正区分并保证 API 的类型用法与值用法，更好的做法是把符号实际拆开，例如分成 `UserService` 和 `AjaxUserService`。这样做更不容易出错，也更好地表达了意图。

#### 使用模块而不是命名空间

TypeScript 支持两种组织代码的方式：命名空间和模块，但命名空间是被禁用的。也就是说，你的代码必须用 `import {foo} from 'bar';` 这种形式的导入导出来引用其他文件中的代码。

你的代码不得使用 `namespace Foo { ... }` 这种结构。只有在必须与外部第三方代码对接时才可以使用命名空间。若要在语义上给代码划分命名空间，请使用独立的文件。

代码不得用 `require`（例如 `import x = require('...');`）来做导入。请使用 ES6 模块语法。

```
// 差：不要使用命名空间：
namespace Rocket {
  function launch() { ... }
}

// 差：不要使用 <reference>
/// <reference path="..."/>

// 差：不要使用 require()
import x = require('mydep');
```

注：TypeScript 的命名空间以前叫内部模块，以前使用 `module` 关键字，写成 `module Foo { ... }`。这个也不要使用。始终使用 ES6 导入。

## 语言特性

### 局部变量声明

#### 使用 const 和 let

声明变量时始终使用 `const` 或 `let`。默认使用 `const`，除非变量需要被重新赋值。绝不使用 `var`。

```
const foo = otherValue;  // 如果 "foo" 永不改变，用它。
let bar = someValue;     // 如果 "bar" 之后会被赋值，用它。
```

`const` 和 `let` 是块作用域的，和大多数其他语言里的变量一样。JavaScript 中的 `var` 是函数作用域的，会造成难以理解的 bug。不要使用它。

```
var foo = someValue;     // 不要使用 - var 的作用域规则复杂，容易引发 bug。
```

变量不得在声明之前使用。

#### 每个声明一个变量

每个局部变量声明只声明一个变量：像 `let a = 1, b = 2;` 这样的声明不被使用。

### 数组字面量

#### 不要使用 Array 构造函数

不要使用 `Array()` 构造函数，带不带 `new` 都不行。它的用法令人困惑且自相矛盾：

```
const a = new Array(2); // [undefined, undefined]
const b = new Array(2, 3); // [2, 3];
```

应当始终用方括号记法来初始化数组，或者用 `from` 来初始化指定长度的数组：

```
const a = [2];
const b = [2, 3];

// 等价于 Array(2)：
const c = [];
c.length = 2;

// [0, 0, 0, 0, 0]
Array.from<number>({length: 5}).fill(0);
```

#### 不要在数组上定义属性

不要在数组上定义或使用非数字属性（`length` 除外）。请改用 `Map`（或 `Object`）。

#### 使用展开语法

展开语法 `[...foo];` 是浅拷贝或拼接可迭代对象的便捷写法。

```
const foo = [
  1,
];

const foo2 = [
  ...foo,
  6,
  7,
];

const foo3 = [
  5,
  ...foo,
];

foo2[1] === 6;
foo3[1] === 1;
```

使用展开语法时，被展开的值必须与正在创建的对象类型匹配。创建数组时，只能展开可迭代对象。原始值（包括 `null` 和 `undefined`）不得被展开。

```
const foo = [7];
const bar = [5, ...(shouldUseFoo && foo)]; // 可能是 undefined

// 创建出 {0: 'a', 1: 'b', 2: 'c'}，但没有 length
const fooStrings = ['a', 'b', 'c'];
const ids = {...fooStrings};
```

```
const foo = shouldUseFoo ? [7] : [];
const bar = [5, ...foo];
const fooStrings = ['a', 'b', 'c'];
const ids = [...fooStrings, 'd', 'e'];
```

#### 数组解构

数组字面量可以用在赋值语句的左侧来执行解构（例如从单个数组或可迭代对象中拆出多个值）。可以包含末尾的剩余元素（`...` 与变量名之间不留空格）。用不到的元素应当跳过。

```
const [a, b, c, ...rest] = generateResults();
let [, b,, d] = someArray;
```

解构也可以用于函数参数。如果解构式数组参数是可选的，始终把 `[]` 指定为默认值，并把默认值写在左侧：

```
function destructured([a = 4, b = 2] = []) { … }
```

不允许的写法：

```
function badDestructuring([a, b] = [4, 2]) { … }
```

提示：在把多个值打包进函数参数或返回值（或从中拆开）时，尽量优先用对象解构而不是数组解构，因为它能给各个元素命名，并为每个元素指定不同的类型。

### 对象字面量

#### 不要使用 Object 构造函数

`Object` 构造函数被禁用。请改用对象字面量（`{}` 或 `{a: 0, b: 1, c: 2}`）。

#### 遍历对象

用 `for (... in ...)` 遍历对象容易出错，因为它会把原型链上的可枚举属性也包含进来。

不要使用未经过滤的 `for (... in ...)` 语句：

```
for (const x in someObj) {
  // x 可能来自某个父级原型！
}
```

要么用 `if` 语句显式过滤，要么使用 `for (... of Object.keys(...))`。

```
for (const x in someObj) {
  if (!someObj.hasOwnProperty(x)) continue;
  // 现在 x 确定定义在 someObj 上
}
for (const x of Object.keys(someObj)) { // 注意：是 for _of_！
  // 现在 x 确定定义在 someObj 上
}
for (const [key, value] of Object.entries(someObj)) { // 注意：是 for _of_！
  // 现在 key 确定定义在 someObj 上
}
```

#### 使用展开语法

展开语法 `{...bar}` 是创建对象浅拷贝的便捷写法。在对象初始化中使用展开语法时，后面的值会替换同一键上先前的值。

```
const foo = {
  num: 1,
};

const foo2 = {
  ...foo,
  num: 5,
};

const foo3 = {
  num: 5,
  ...foo,
}

foo2.num === 5;
foo3.num === 1;
```

使用展开语法时，被展开的值必须与正在创建的对象类型匹配。也就是说，创建对象时只能展开对象；数组和原始值（包括 `null` 和 `undefined`）不得被展开。避免展开原型不是 `Object` 原型的对象（例如类定义、类实例、函数），因为其行为不符合直觉（只会浅拷贝可枚举的非原型属性）。

```
const foo = {num: 7};
const bar = {num: 5, ...(shouldUseFoo && foo)}; // 可能是 undefined

// 创建出 {0: 'a', 1: 'b', 2: 'c'}，但没有 length
const fooStrings = ['a', 'b', 'c'];
const ids = {...fooStrings};
```

```
const foo = shouldUseFoo ? {num: 7} : {};
const bar = {num: 5, ...foo};
```

#### 计算属性名

计算属性名（例如 `{['key' + foo()]: 42}`）是允许的，并且被视为字典风格（带引号）的键（即不得与不带引号的键混用），除非该计算属性是 symbol（例如 `[Symbol.iterator]`）。

#### 对象解构

对象解构模式可以用在赋值语句左侧，从一个对象中解构并拆出多个值。

解构对象也可以用作函数参数，但应保持尽可能简单：只做单层的无引号简写属性。参数解构中不得使用更深层的嵌套和计算属性。把默认值写在解构参数的左侧（写成 `{str = 'some default'} = {}`，而不是 `{str} = {str: 'some default'}`），并且如果解构对象本身是可选的，它必须默认为 `{}`。

示例：

```
interface Options {
  /** The number of times to do something. */
  num?: number;

  /** A string to do stuff to. */
  str?: string;
}

function destructured({num, str = 'default'}: Options = {}) {}
```

不允许的写法：

```
function nestedTooDeeply({x: {num, str}}: {x: Options}) {}
function nontrivialDefault({num, str}: Options = {num: 42, str: 'default'}) {}
```

### 类

#### 类声明

类声明不得以分号结尾：

```
class Foo {
}
```

```
class Foo {
}; // 多余的分号
```

与之相对，包含类表达式的语句必须以分号结尾：

```
export const Baz = class extends Bar {
  method(): number {
    return this.x;
  }
}; // 这里有分号，因为这是语句而不是声明
```

```
exports const Baz = class extends Bar {
  method(): number {
    return this.x;
  }
}
```

类声明的大括号与其他类内容之间是否留空行，既不鼓励也不禁止：

```
// 大括号内外不留空行 —— 可以。
class Baz {
  method(): number {
    return this.x;
  }
}

// 两侧大括号内各留一个空行 —— 也可以。
class Foo {

  method(): number {
    return this.x;
  }

}
```

#### 类方法声明

类方法声明之间不得用分号分隔：

```
class Foo {
  doThing() {
    console.log("A");
  }
}
```

```
class Foo {
  doThing() {
    console.log("A");
  }; // <-- 多余
}
```

方法声明与其前后代码之间应留一个空行：

```
class Foo {
  doThing() {
    console.log("A");
  }

  getOtherThing(): number {
    return 4;
  }
}
```

```
class Foo {
  doThing() {
    console.log("A");
  }
  getOtherThing(): number {
    return 4;
  }
}
```

##### 重写 toString

`toString` 方法可以重写，但必须总是成功返回，且不得有可见的副作用。

提示：尤其要注意不要在 `toString` 中调用其他方法，因为异常情况可能导致死循环。

#### 静态方法

##### 避免使用私有静态方法

在不影响可读性的前提下，优先使用模块内的局部函数而不是私有静态方法。

##### 不要依赖动态派发

代码不应依赖静态方法的动态派发。静态方法只应在直接定义它的基类自身上调用。不得在「可能是构造函数，也可能是某个子类构造函数」的动态实例变量上调用静态方法（如果这样做，必须用 `@nocollapse` 标注），也不得直接在并未定义该方法的子类上调用。

不允许：

```
// 下面示例的上下文（这个类本身没问题）
class Base {
  /** @nocollapse */ static foo() {}
}
class Sub extends Base {}

// 不推荐：不要动态调用静态方法
function callFoo(cls: typeof Base) {
  cls.foo();
}

// 不允许：不要在未定义该方法的子类上调用静态方法
Sub.foo();

// 不允许：不要在静态方法中访问 this。
class MyClass {
  static foo() {
    return this.staticField;
  }
}
MyClass.staticField = 1;
```

##### 避免静态上下文中的 this 引用

代码不得在静态上下文中使用 `this`。

JavaScript 允许通过 `this` 访问静态字段。与其他语言不同，静态字段还是会被继承的。

```
class ShoeStore {
  static storage: Storage = ...;

  static isAvailable(s: Shoe) {
    // 差：不要在静态方法中使用 `this`。
    return this.storage.has(s.id);
  }
}

class EmptyShoeStore extends ShoeStore {
  static storage: Storage = EMPTY_STORE;  // 覆盖了 ShoeStore 的 storage
}
```

为什么？

这段代码通常令人意外：作者可能不会想到静态字段能通过 `this` 指针访问，也可能对它们能被覆盖感到惊讶——这个特性并不常用。

这种代码还会鼓励「大量静态状态」这一反模式，给可测试性带来问题。

#### 构造函数

调用构造函数时必须加括号，即使不传任何参数：

```
const x = new Foo;
```

```
const x = new Foo();
```

省略括号可能导致不易察觉的错误。下面两行并不等价：

```
new Foo().Bar();
new Foo.Bar();
```

没有必要提供空构造函数，也没有必要提供只是委托给父类的构造函数，因为 ES2015 在未指定构造函数时提供了默认的类构造函数。但如果构造函数带有参数属性、可见性修饰符或参数装饰器，即使函数体为空也不应省略。

```
class UnnecessaryConstructor {
  constructor() {}
}
```

```
class UnnecessaryConstructorOverride extends Base {
    constructor(value: number) {
      super(value);
    }
}
```

```
class DefaultConstructor {
}

class ParameterProperties {
  constructor(private myService) {}
}

class ParameterDecorators {
  constructor(@SideEffectDecorator myService) {}
}

class NoInstantiation {
  private constructor() {}
}
```

构造函数上方和下方都应与周围代码隔一个空行：

```
class Foo {
  myField = 10;

  constructor(private readonly ctorParam) {}

  doThing() {
    console.log(ctorParam.getThing() + myField);
  }
}
```

```
class Foo {
  myField = 10;
  constructor(private readonly ctorParam) {}
  doThing() {
    console.log(ctorParam.getThing() + myField);
  }
}
```

#### 类成员

##### 不使用 #private 字段

不要使用私有字段（也叫私有标识符）：

```
class Clazz {
  #ident = 1;
}
```

应当使用 TypeScript 的可见性标注：

```
class Clazz {
  private ident = 1;
}
```

为什么？

私有标识符在被 TypeScript 降级编译时会造成显著的产物体积和性能退化，而且在 ES2015 之前不被支持。它们最多只能降级到 ES2015，无法更低。同时，在用静态类型检查来强制可见性时，它们并不能带来实质好处。

##### 使用 readonly

对于在构造函数之外从不重新赋值的属性，用 `readonly` 修饰符标注（这些属性不必是深度不可变的）。

##### 参数属性

与其把显而易见的初始化代码一路搬运到类成员上，不如使用 TypeScript 的参数属性。

```
class Foo {
  private readonly barService: BarService;

  constructor(barService: BarService) {
    this.barService = barService;
  }
}
```

```
class Foo {
  constructor(private readonly barService: BarService) {}
}
```

如果参数属性需要文档说明，使用 `@param` JSDoc 标签。

##### 字段初始化器

如果类成员不是参数，就在声明处初始化，这样有时可以完全省掉构造函数。

```
class Foo {
  private readonly userList: string[];

  constructor() {
    this.userList = [];
  }
}
```

```
class Foo {
  private readonly userList: string[] = [];
}
```

提示：构造函数执行完毕后，绝不应再向实例添加或移除属性，因为这会显著妨碍虚拟机优化类的形状。那些可能稍后才填充的可选字段，应当显式初始化为 `undefined`，以避免之后形状变化。

##### 在类词法作用域之外使用的属性

如果属性会从其所在类的词法作用域之外被使用，例如 Angular 组件中被模板使用的属性，则不可以使用 private 可见性，因为它们是在包含它们的类的词法作用域之外被使用的。

根据属性的具体情况酌情使用 `protected` 或 `public`。Angular 与 AngularJS 的模板属性应使用 `protected`，而 Polymer 应使用 `public`。

TypeScript 代码不得用 `obj['foo']` 绕过属性的可见性限制。

为什么？

当一个属性是 private 时，你是在向自动化系统和人类同时声明：这些属性访问仅限于声明类的方法内，而他们会依赖这一点。例如，未使用代码检查会把一个看似未被使用的私有属性标记出来，即使有其他文件设法绕过了可见性限制。

虽然在 TypeScript 编译器看来 `obj['foo']` 似乎能绕过可见性，但这种写法可能因构建规则调整而失效，也违反优化兼容性。

##### getter 与 setter

类成员可以使用 getter 和 setter（也叫访问器）。getter 方法必须是纯函数（即结果一致且没有副作用：getter 不得改变可观察状态）。它们也可以用来限制内部或冗长实现细节的可见性（见下）。

```
class Foo {
  constructor(private readonly someService: SomeService) {}

  get someMember(): string {
    return this.someService.someVariable;
  }

  set someMember(newValue: string) {
    this.someService.someVariable = newValue;
  }
}
```

```
class Foo {
  nextId = 0;
  get next() {
    return this.nextId++; // 差：getter 改变了可观察状态
  }
}
```

如果用访问器来隐藏类属性，被隐藏的属性可以用任意完整单词作前缀或后缀，例如 `internal` 或 `wrapped`。使用这些私有属性时，尽可能通过访问器访问值。一个属性至少有一个访问器必须是非平凡的：不要仅仅为了隐藏属性而定义直通式访问器。这种情况下应把属性改为 public（或者考虑把它设为 `readonly`，而不是只定义一个没有 setter 的 getter）。

```
class Foo {
  private wrappedBar = '';
  get bar() {
    return this.wrappedBar || 'bar';
  }

  set bar(wrapped: string) {
    this.wrappedBar = wrapped.trim();
  }
}
```

```
class Bar {
  private barInternal = '';
  // 这两个访问器都没有任何逻辑，所以直接让 bar 为 public 即可。
  get bar() {
    return this.barInternal;
  }

  set bar(value: string) {
    this.barInternal = value;
  }
}
```

不得用 `Object.defineProperty` 定义 getter 和 setter，因为这会干扰属性重命名。

##### 计算属性

在类中，只有当属性是 symbol 时才可以使用计算属性。不允许字典风格的属性（即带引号或计算出的非 symbol 键）。对于逻辑上可迭代的类，应当定义 `[Symbol.iterator]` 方法。除此之外，`Symbol` 应当谨慎使用。

提示：小心使用其他内置 symbol（例如 `Symbol.isConcatSpreadable`），因为编译器不会为它们提供 polyfill，所以在旧浏览器中无法工作。

#### 可见性

限制属性、方法和整个类型的可见性有助于保持代码解耦。

- 尽可能限制符号的可见性。
- 考虑把私有方法改成同一文件内、任何类之外的非导出函数，并把私有属性移入一个独立的非导出类。
- TypeScript 的符号默认是 public 的。绝不使用 `public` 修饰符，除非在构造函数中声明非 readonly 的 public 参数属性。

```
class Foo {
  public bar = new Bar();  // 差：不需要 public 修饰符

  constructor(public readonly baz: Baz) {}  // 差：readonly 已隐含这是属性，默认就是 public
}
```

```
class Foo {
  bar = new Bar();  // 好：不需要 public 修饰符

  constructor(public baz: Baz) {}  // 允许使用 public 修饰符
}
```

另见「导出的可见性」。

#### 被禁用的类写法

##### 不要直接操作 prototype

与直接定义原型属性相比，`class` 关键字能写出更清晰、更易读的类定义。普通实现代码没有理由去操作这些对象。混入（mixin）以及修改内置对象的原型是明令禁止的。

例外：框架代码（例如 Polymer 或 Angular）可能需要使用原型，这类代码不应为了避开使用原型而采取更糟糕的变通做法。

### 函数

#### 术语

函数有很多不同类型，彼此之间有细微差别。本指南沿用 MDN 的以下术语：

- 函数声明（function declaration）：使用 `function` 关键字写的声明（即不是表达式）
- 函数表达式（function expression）：使用 `function` 关键字写的表达式，通常用在赋值或作为参数传递
- 箭头函数（arrow function）：使用 `=>` 语法的表达式
- 块体（block body）：箭头函数右侧带大括号的形式
- 简洁体（concise body）：箭头函数右侧不带大括号的形式

本节不涉及方法和类／构造函数。

#### 具名函数优先用函数声明

定义具名函数时，优先使用函数声明而不是箭头函数或函数表达式。

```
function foo() {
  return 42;
}
```

```
const foo = () => 42;
```

箭头函数可以用在需要显式类型标注等场合。

```
interface SearchFunction {
  (source: string, subString: string): boolean;
}

const fooSearch: SearchFunction = (source, subString) => { ... };
```

#### 嵌套函数

嵌套在其他方法或函数中的函数，可以视情况使用函数声明或箭头函数。特别是在方法体内，优先使用箭头函数，因为它们能访问外层的 `this`。

#### 不要使用函数表达式

不要使用函数表达式，改用箭头函数。

```
bar(() => { this.doSomething(); })
```

```
bar(function() { ... })
```

例外：只有在代码必须动态重新绑定 `this`（但不鼓励这样做），或者是生成器函数（没有箭头语法）时，才可以使用函数表达式。

#### 箭头函数的函数体

视情况使用简洁体（即表达式）或块体的箭头函数。

```
// 顶层函数使用函数声明。
function someFunction() {
  // 块体可以：
  const receipts = books.map((b: Book) => {
    const receipt = payMoney(b.price);
    recordTransaction(receipt);
    return receipt;
  });

  // 如果返回值会被用到，简洁体也可以：
  const longThings = myValues.filter(v => v.length > 1000).map(v => String(v));

  function payMoney(amount: number) {
    // 函数声明可以，但不得访问 `this`。
  }

  // 嵌套的箭头函数可以赋给 const。
  const computeTax = (amount: number) => amount * 0.12;
}
```

只有在函数返回值确实会被用到时，才使用简洁体。块体能确保此时返回类型是 `void`，并防止潜在的副作用。

```
// 差：如果函数返回值不会被使用，请使用块体。
myPromise.then(v => console.log(v));
// 差：这能通过类型检查，但返回值仍然泄露了出去。
let f: () => void;
f = () => 1;
```

```
// 好：返回值不会被使用，用块体。
myPromise.then(v => {
  console.log(v);
});
// 好：为了可读性，可以使用块体。
const transformed = [1, 2, 3].map(v => {
  const intermediate = someComplicatedExpr(v);
  const more = acrossManyLines(intermediate);
  return worthWrapping(more);
});
// 好：显式 `void` 确保不会泄露返回值
myPromise.then(v => void console.log(v));
```

提示：当结果不被使用时，可以用 `void` 运算符确保表达式体的箭头函数返回 `undefined`。

#### 重新绑定 this

除非函数存在的目的就是重新绑定 `this` 指针，否则函数表达式和函数声明不得使用 `this`。大多数情况下，重新绑定 `this` 可以通过箭头函数或显式参数来避免。

```
function clickHandler() {
  // 差：在这个上下文里 `this` 是什么？
  this.textContent = 'Hello';
}
// 差：`this` 指针引用被隐式设为 document.body。
document.body.onclick = clickHandler;
```

```
// 好：从箭头函数中显式引用对象。
document.body.onclick = () => { document.body.textContent = 'hello'; };
// 或者：接受一个显式参数
const setTextFn = (e: HTMLElement) => { e.textContent = 'hello'; };
document.body.onclick = setTextFn.bind(null, document.body);
```

在绑定 `this` 时，优先使用箭头函数，而不是 `f.bind(this)`、`goog.bind(f, this)` 或 `const self = this` 之类的做法。

#### 优先把箭头函数作为回调传递

回调可能被传入意料之外的参数，这些参数能通过类型检查，却仍会造成逻辑错误。

避免把具名回调直接传给高阶函数，除非你确信两个函数的调用签名都稳定不变。尤其要小心那些不常用的可选参数。

```
// 差：参数没有被显式传递，当可选的 `radix` 参数拿到数组下标 0、1、2 时，
// 就会产生非预期行为。
const numbers = ['11', '5', '10'].map(parseInt);
// > [11, NaN, 2];
```

应当优先传递一个显式转发参数的箭头函数来调用具名回调。

```
// 好：参数被显式传给回调
const numbers = ['11', '5', '3'].map((n) => parseInt(n));
// > [11, 5, 3]

// 好：函数在本地定义，且专为作为回调使用而设计
function dayFilter(element: string|null|undefined) {
  return element != null && element.endsWith('day');
}

const days = ['tuesday', undefined, 'juice', 'wednesday'].filter(dayFilter);
```

#### 箭头函数作为属性

类通常不应包含初始化为箭头函数的属性。箭头函数属性要求调用方函数明白被调用者的 `this` 已经绑定好了，这会加剧对 `this` 究竟是什么的困惑，而且使用这类处理器的调用点和引用看起来像是坏的（即需要非本地的知识才能判断它们是正确的）。代码应当始终用箭头函数去调用实例方法（`const handler = (x) => { this.listener(x); };`），并且不应获取或传递实例方法的引用（`const handler = this.listener; handler(x);`）。

注：在某些特定场景下，例如在模板中绑定函数，箭头函数属性是有用的，而且能写出可读性高得多的代码。运用判断力来对待这条规则。另见下文的「事件处理器」一节。

```
class DelayHandler {
  constructor() {
    // 问题：回调中的 `this` 没有被保留。回调里的 `this`
    // 不会是 DelayHandler 的实例。
    setTimeout(this.patienceTracker, 5000);
  }
  private patienceTracker() {
    this.waitedPatiently = true;
  }
}
```

```
// 箭头函数通常不应作为属性。
class DelayHandler {
  constructor() {
    // 差：这段代码看起来像是忘了绑定 `this`。
    setTimeout(this.patienceTracker, 5000);
  }
  private patienceTracker = () => {
    this.waitedPatiently = true;
  }
}
```

```
// 在调用时显式管理 `this`。
class DelayHandler {
  constructor() {
    // 尽可能使用匿名函数。
    setTimeout(() => {
      this.patienceTracker();
    }, 5000);
  }
  private patienceTracker() {
    this.waitedPatiently = true;
  }
}
```

#### 事件处理器

当不需要卸载事件处理器时（例如事件由类自身发出），事件处理器可以使用箭头函数。如果处理器需要卸载，箭头函数属性才是正确的做法，因为它们会自动捕获 `this`，并提供可卸载的稳定引用。

```
// 事件处理器可以是匿名函数，也可以是箭头函数属性。
class Component {
  onAttached() {
    // 事件由这个类发出，不需要卸载。
    this.addEventListener('click', () => {
      this.listener();
    });
    // this.listener 是稳定引用，我们之后可以卸载它。
    window.addEventListener('onbeforeunload', this.listener);
  }
  onDetached() {
    // 事件由 window 发出。如果不卸载，this.listener 会因为绑定关系
    // 一直持有 `this` 的引用，造成内存泄漏。
    window.removeEventListener('onbeforeunload', this.listener);
  }
  // 存放在属性中的箭头函数会自动绑定到 `this`。
  private listener = () => {
    confirm('Do you want to exit the page?');
  }
}
```

不要在安装事件处理器的表达式中使用 `bind`，因为它会创建一个无法卸载的临时引用。

```
// 绑定监听器会创建临时引用，导致无法卸载。
class Component {
  onAttached() {
    // 这会创建一个我们之后无法卸载的临时引用
    window.addEventListener('onbeforeunload', this.listener.bind(this));
  }
  onDetached() {
    // 这次 bind 创建的是另一个引用，所以这行什么也没做。
    window.removeEventListener('onbeforeunload', this.listener.bind(this));
  }
  private listener() {
    confirm('Do you want to exit the page?');
  }
}
```

#### 参数默认值

可选函数参数可以给一个默认初始值，在省略该参数时使用。初始值不得有任何可观察的副作用。初始值应保持尽可能简单。

```
function process(name: string, extraContext: string[] = []) {}
function activate(index = 0) {}
```

```
// 差：有递增计数器这一副作用
let globalCounter = 0;
function newId(index = globalCounter++) {}

// 差：暴露了共享的可变状态，可能在函数调用之间引入意外的耦合
class Foo {
  private readonly defaultPaths: string[];
  frobnicate(paths = defaultPaths) {}
}
```

谨慎使用默认参数。当可选参数多于少数几个且没有天然顺序时，优先用解构来构造可读的 API。

#### 适当优先使用剩余参数与展开

使用剩余参数而不是访问 `arguments`。绝不把局部变量或参数命名为 `arguments`，那样会遮蔽内置名称，令人困惑。

```
function variadic(array: string[], ...numbers: number[]) {}
```

使用函数展开语法而不是 `Function.prototype.apply`。

#### 函数的格式

函数体开头或结尾不允许有空行。

函数体内可以少量使用单个空行，用来把语句按逻辑分组。

生成器应把 `*` 紧贴 `function` 和 `yield` 关键字，写成 `function* foo()` 和 `yield* iter`，而不是 `function *foo()` 或 `yield *iter`。

单参数箭头函数左侧的括号是推荐写法，但不是必需的。

剩余或展开语法中，`...` 之后不要加空格。

```
function myFunction(...elements: number[]) {}
myFunction(...array, ...iterable, ...generator());
```

### this

只应在类构造函数和方法中、声明了显式 `this` 类型的函数中（例如 `function func(this: ThisType, ...)`），或在允许使用 `this` 的作用域内定义的箭头函数中使用 `this`。

绝不要用 `this` 引用全局对象、`eval` 的上下文、事件的目标，或毫无必要地经过 `call()`／`apply()` 调用的函数。

```
this.alert('Hello');
```

### 接口

### 原始类型字面量

#### 字符串字面量

##### 使用单引号

普通字符串字面量用单引号（`'`）分界，而不是双引号（`"`）。

提示：如果字符串本身含有单引号字符，考虑使用模板字符串，以免对引号做转义。

##### 不使用行延续符

不要在普通字符串字面量或模板字符串字面量中使用行延续符（即在字符串字面量内部用反斜杠结束一行）。虽然 ES5 允许这样做，但如果斜杠后面跟着任何尾随空白，就会导致棘手的错误，而且对读者来说也不够直观。

不允许：

```
const LONG_STRING = 'This is a very very very very very very very long string. \
    It inadvertently contains long stretches of spaces due to how the \
    continued lines are indented.';
```

应当写成：

```
const LONG_STRING = 'This is a very very very very very very long string. ' +
    'It does not contain long stretches of spaces because it uses ' +
    'concatenated strings.';
const SINGLE_STRING =
    'http://it.is.also/acceptable_to_use_a_single_long_string_when_breaking_would_hinder_search_discoverability';
```

##### 模板字符串

对于复杂的字符串拼接，尤其是涉及多个字符串字面量时，使用模板字符串（用反引号分界）。模板字符串可以跨多行。

如果模板字符串跨多行，它不必遵循所在块的缩进，但如果额外的空白不影响结果，也可以遵循。

示例：

```
function arithmetic(a: number, b: number) {
  return `Here is a table of arithmetic operations:
${a} + ${b} = ${a + b}
${a} - ${b} = ${a - b}
${a} * ${b} = ${a * b}
${a} / ${b} = ${a / b}`;
}
```

#### 数字字面量

数字可以用十进制、十六进制、八进制或二进制表示。十六进制、八进制和二进制分别使用确切的小写前缀 `0x`、`0o` 和 `0b`。绝不要带前导零，除非紧接着是 `x`、`o` 或 `b`。

#### 类型转换

TypeScript 代码可以用 `String()` 和 `Boolean()` 函数（注意：不要加 `new`！）、字符串模板字面量或 `!!` 来做类型转换。

```
const bool = Boolean(false);
const str = String(aNumber);
const bool2 = !!str;
const str2 = `result: ${bool2}`;
```

枚举类型的值（包括枚举类型与其他类型的联合）不得用 `Boolean()` 或 `!!` 转成布尔值，而必须用比较运算符显式比较。

```
enum SupportLevel {
  NONE,
  BASIC,
  ADVANCED,
}

const level: SupportLevel = ...;
let enabled = Boolean(level);

const maybeLevel: SupportLevel|undefined = ...;
enabled = !!maybeLevel;
```

```
enum SupportLevel {
  NONE,
  BASIC,
  ADVANCED,
}

const level: SupportLevel = ...;
let enabled = level !== SupportLevel.NONE;

const maybeLevel: SupportLevel|undefined = ...;
enabled = level !== undefined && level !== SupportLevel.NONE;
```

为什么？

对大多数用途而言，枚举名在运行时映射到哪个数字或字符串值并不重要，因为源码中引用枚举类型的值时用的是名字。因此工程师们习惯于不去考虑这件事，于是那些「确实有影响」的场景就很不可取，因为它们会出人意料。把枚举转换成布尔值正是这种情况：特别是默认情况下，第一个声明的枚举值是假值（因为它是 0），而其余都是真值，这很可能出乎意料。读到使用枚举值的代码的人，甚至可能不知道它是不是第一个声明的值。

不鼓励用字符串拼接来转成字符串，因为我们会检查加号运算符的操作数类型是否匹配。

代码必须用 `Number()` 解析数值，并且必须显式检查返回值是否为 `NaN`，除非从上下文看解析失败是不可能的。

注意：`Number('')`、`Number(' ')` 和 `Number('\t')` 会返回 0 而不是 `NaN`。`Number('Infinity')` 和 `Number('-Infinity')` 分别返回 `Infinity` 和 `-Infinity`。此外，指数记法如 `Number('1e+309')` 和 `Number('-1e+309')` 可能溢出成 `Infinity`。这些情况可能需要特殊处理。

```
const aNumber = Number('123');
if (!isFinite(aNumber)) throw new Error(...);
```

代码不得用一元加号（`+`）把字符串转换成数字。数字解析可能失败，有令人意外的角落情形，而且可能是代码异味（在错误的层次做解析）。正因为如此，一元加号在代码评审中太容易被忽略。

```
const x = +y;
```

代码也不得用 `parseInt` 或 `parseFloat` 解析数字，非十进制字符串除外（见下）。这两个函数都会忽略字符串中尾随的字符，这可能掩盖错误情况（例如把 `12 dwarves` 解析成 12）。

```
const n = parseInt(someString, 10);  // 无论是否传入进制，都容易出错
const f = parseFloat(someString);
```

需要按某个进制解析的代码，在调用 `parseInt` 之前必须检查输入中只包含该进制允许的数字；

```
if (!/^[a-fA-F0-9]+$/.test(someString)) throw new Error(...);
// 解析十六进制时才需要。
// tslint:disable-next-line:ban
const n = parseInt(someString, 16);  // 仅允许 radix != 10 时使用
```

解析整数时，使用 `Number()` 然后接 `Math.floor` 或 `Math.trunc`（如果可用）：

```
let f = Number(someString);
if (isNaN(f)) handleError();
f = Math.floor(f);
```

##### 隐式转换

不要在本身就有隐式布尔转换的条件子句中再写显式的布尔转换。这类条件出现在 `if`、`for` 和 `while` 语句中。

```
const foo: MyInterface|null = ...;
if (!!foo) {...}
while (!!foo) {...}
```

```
const foo: MyInterface|null = ...;
if (foo) {...}
while (foo) {...}
```

与显式转换一样，枚举类型的值（包括枚举类型与其他类型的联合）不得被隐式转换为布尔值，而必须用比较运算符显式比较。

```
enum SupportLevel {
  NONE,
  BASIC,
  ADVANCED,
}

const level: SupportLevel = ...;
if (level) {...}

const maybeLevel: SupportLevel|undefined = ...;
if (level) {...}
```

```
enum SupportLevel {
  NONE,
  BASIC,
  ADVANCED,
}

const level: SupportLevel = ...;
if (level !== SupportLevel.NONE) {...}

const maybeLevel: SupportLevel|undefined = ...;
if (level !== undefined && level !== SupportLevel.NONE) {...}
```

其他类型的值既可以隐式转换为布尔值，也可以用比较运算符显式比较：

```
// 显式比较 > 0 可以：
if (arr.length > 0) {...}
// 依赖布尔转换也可以：
if (arr.length) {...}
```

### 控制结构

#### 控制流语句与块

控制流语句（`if`、`else`、`for`、`do`、`while` 等）始终用带大括号的块包裹其代码，即使块内只有一条语句。非空块的第一条语句必须另起一行。

```
for (let i = 0; i < x; i++) {
  doSomethingWith(i);
}

if (x) {
  doSomethingWithALongMethodNameThatForcesANewLine(x);
}
```

```
if (x)
  doSomethingWithALongMethodNameThatForcesANewLine(x);

for (let i = 0; i < x; i++) doSomethingWith(i);
```

例外：能在一行内写完的 `if` 语句可以省略块。

```
if (x) x.doFoo();
```

##### 控制语句中的赋值

尽量避免在控制语句内部给变量赋值。在控制语句里，赋值很容易被误认为相等判断。

```
if (x = someFunction()) {
  // 赋值容易被误认为相等判断
  // ...
}
```

```
x = someFunction();
if (x) {
  // ...
}
```

如果确实更适合在控制语句内部赋值，就把该赋值再用一层括号包起来，表示这是有意为之。

```
while ((x = someFunction())) {
  // 双层括号表示赋值是有意的
  // ...
}
```

##### 遍历容器

遍历数组时优先使用 `for (... of someArr)`。也允许使用 `Array.prototype.forEach` 和传统 `for` 循环：

```
for (const x of someArr) {
  // x 是 someArr 中的一个值。
}

for (let i = 0; i < someArr.length; i++) {
  // 需要下标时显式计数，否则用 for/of 形式。
  const x = someArr[i];
  // ...
}
for (const [i, x] of someArr.entries()) {
  // 上面写法的替代版本。
}
```

`for-in` 循环只能用于字典风格的对象（详见下文）。不要用 `for (... in ...)` 遍历数组，因为反直觉地，它会给出数组的下标（还是字符串形式的！），而不是值：

```
for (const x in someArray) {
  // x 是下标！
}
```

在 `for-in` 循环中应使用 `Object.prototype.hasOwnProperty` 来排除不需要的原型属性。可能的话，优先用 `for-of` 搭配 `Object.keys`、`Object.values` 或 `Object.entries`，而不是 `for-in`。

```
for (const key in obj) {
  if (!obj.hasOwnProperty(key)) continue;
  doWork(key, obj[key]);
}
for (const key of Object.keys(obj)) {
  doWork(key, obj[key]);
}
for (const value of Object.values(obj)) {
  doWorkValOnly(value);
}
for (const [key, value] of Object.entries(obj)) {
  doWork(key, value);
}
```

#### 分组括号

只有当作者和评审者都认同「不加括号也不会被合理误读，而且加了也不会更易读」时，才可以省略可选的分组括号。假设每位读者都记住了完整的运算符优先级表是不合理的。

不要在 `delete`、`typeof`、`void`、`return`、`throw`、`case`、`in`、`of` 或 `yield` 之后的整个表达式外面加不必要的括号。

#### 异常处理

异常是这门语言的重要组成部分，出现异常情况时应当使用异常。

自定义异常是从函数传递额外错误信息的好办法。当原生 `Error` 类型不够用时，应当定义并使用自定义异常。

优先抛出异常，而不是临时凑合的错误处理方式（例如传递一个错误容器引用类型，或返回带 error 属性的对象）。

##### 用 new 实例化错误

实例化异常时始终使用 `new Error()`，而不是只调用 `Error()`。两种形式都会创建新的 Error 实例，但用 `new` 与其他对象的实例化方式更一致。

```
throw new Error('Foo is not a valid bar.');
```

```
throw Error('Foo is not a valid bar.');
```

##### 只抛错误

JavaScript（因而 TypeScript）允许抛出或 reject 任意值。但如果抛出或 reject 的值不是 Error，就不会填充调用栈信息，使调试变得困难。这一处理同样适用于 Promise 的 reject 值，因为在 async 函数中 `Promise.reject(obj)` 等价于 `throw obj;`。

```
// 差：拿不到调用栈。
throw 'oh noes!';
// 对于 promise
new Promise((resolve, reject) => void reject('oh noes!'));
Promise.reject();
Promise.reject('oh noes!');
```

应当只抛出 `Error`（的子类）：

```
// 只抛 Error
throw new Error('oh noes!');
// ……或 Error 的子类型。
class MyError extends Error {}
throw new MyError('my oh noes!');
// 对于 promise
new Promise((resolve) => resolve()); // 不 reject 是可以的。
new Promise((resolve, reject) => void reject(new Error('oh noes!')));
Promise.reject(new Error('oh noes!'));
```

##### 捕获与重抛

捕获错误时，代码应当假定所有被抛出的错误都是 `Error` 的实例。

```
function assertIsError(e: unknown): asserts e is Error {
  if (!(e instanceof Error)) throw new Error("e is not an Error");
}

try {
  doSomething();
} catch (e: unknown) {
  // 所有被抛出的错误都必须是 Error 的子类型。除非你知道
  // 确实会抛出其他值，否则不要处理其他可能的值。
  assertIsError(e);
  displayError(e.message);
  // 或者重抛：
  throw e;
}
```

除非能确凿地知道被调用的 API 违反了上述规则、会抛出非 Error 的值，否则异常处理器不得对非 Error 类型做防御性处理。那种情况下也应加上注释，明确指出非 Error 值来自哪里。

```
try {
  badApiThrowingStrings();
} catch (e: unknown) {
  // 注意：这个糟糕的 API 抛的是字符串而不是错误。
  if (typeof e === 'string') { ... }
}
```

为什么？

避免过度防御式编程。为大多数代码中不会出现的问题反复添加同样的防御，只会产生无用的样板代码。

##### 空的 catch 块

在捕获异常后什么都不做，几乎从来都不是正确的做法。当确实适合在 catch 块里不做任何处理时，应在注释中说明这样处理的理由。

```
  try {
    return handleNumericResponse(response);
  } catch (e: unknown) {
    // 响应不是数字。继续按文本处理。
  }
  return handleTextResponse(response);
```

不允许：

```
  try {
    shouldFail();
    fail('expected an error');
  } catch (expected: unknown) {
  }
```

提示：与其他一些语言不同，上面这种写法根本不起作用，因为它会把 `fail` 抛出的错误也捕获掉。请改用 `assertThrows()`。

#### switch 语句

所有 switch 语句都必须包含一个 default 语句组，即使其中没有任何代码。default 语句组必须放在最后。

```
switch (x) {
  case Y:
    doSomethingElse();
    break;
  default:
    // 没有要做的事。
}
```

在 switch 块内，每个语句组要么以 `break`、`return` 语句或抛出异常突然终止。非空的语句组（`case ...`）不得贯穿（由编译器强制）：

```
switch (x) {
  case X:
    doSomething();
    // 贯穿 —— 不允许！
  case Y:
    // ...
}
```

空语句组允许贯穿：

```
switch (x) {
  case X:
  case Y:
    doSomething();
    break;
  default: // 没有要做的事。
}
```

#### 相等检查

始终使用三等号（`===`）和不等号（`!==`）。双等号运算符会造成容易出错的类型转换，既难以理解，对 JavaScript 虚拟机来说也更慢。

```
if (foo == 'bar' || baz != bam) {
  // 由于类型转换，行为难以理解。
}
```

```
if (foo === 'bar' || baz !== bam) {
  // 这样就没问题。
}
```

例外：与字面量 `null` 比较时可以用 `==` 和 `!=` 运算符，以同时覆盖 `null` 和 `undefined` 两种值。

```
if (foo == null) {
  // foo 为 null 或 undefined 时都会触发。
}
```

#### 类型断言与非空断言

类型断言（`x as SomeType`）和非空断言（`y!`）是不安全的。它们只是让 TypeScript 编译器闭嘴，并不会插入任何运行时检查来匹配这些断言，因此可能导致程序在运行时崩溃。

正因如此，除非有显而易见或明确的理由，否则不应使用类型和非空断言。

不要这样写：

```
(x as Foo).foo();

y!.bar();
```

当你想断言类型或非空时，最好的答案是显式写一个执行该检查的运行时检查。

```
// 假设 Foo 是一个类。
if (x instanceof Foo) {
  x.foo();
}

if (y) {
  y.bar();
}
```

有时由于代码的某些局部性质，你可以确定断言形式是安全的。这种情况下，应加上澄清说明，解释为什么可以接受这种不安全的行为：

```
// x 是 Foo，因为……
(x as Foo).foo();

// y 不可能是 null，因为……
y!.bar();
```

如果类型或非空断言背后的理由是显而易见的，注释可能就不必要了。例如生成的 proto 代码总是可空的，但在该代码的上下文中，某些字段总是由后端提供这一点可能是众所周知的。运用你的判断力。

##### 类型断言语法

类型断言必须使用 `as` 语法（而不是尖括号语法）。这强制在访问成员时给断言加上括号。

```
const x = (<Foo>z).length;
const y = <Foo>z.length;
```

```
// z 必须是 Foo，因为……
const x = (z as Foo).length;
```

##### 双重断言

按 TypeScript 手册的说法，TypeScript 只允许转换为更具体或更不具体的类型的断言。添加不满足这一条件的类型断言（`x as Foo`）会得到错误：Conversion of type 'X' to type 'Y' may be a mistake because neither type sufficiently overlaps with the other.

如果你确定某个断言是安全的，可以做双重断言。这需要借助 `unknown` 中转，因为它比所有类型都更不具体。

```
// 这里的 x 是 Foo，因为……
(x as unknown as Foo).fooMethod();
```

中间类型使用 `unknown`（而不是 `any` 或 `{}`）。

##### 类型断言与对象字面量

指定对象字面量的类型时，使用类型标注（`: Foo`）而不是类型断言（`as Foo`）。这样在接口字段随时间变化时能发现重构错误。

```
interface Foo {
  bar: number;
  baz?: string;  // 原来是 "bam"，后来改名为 "baz"。
}

const foo = {
  bar: 123,
  bam: 'abc',  // 不会报错！
} as Foo;

function func() {
  return {
    bar: 123,
    bam: 'abc',  // 不会报错！
  } as Foo;
}
```

```
interface Foo {
  bar: number;
  baz?: string;
}

const foo: Foo = {
  bar: 123,
  bam: 'abc',  // 会报错，说 Foo 上没有定义 "bam"。
};

function func(): Foo {
  return {
    bar: 123,
    bam: 'abc',   // 会报错，说 Foo 上没有定义 "bam"。
  };
}
```

#### 让 try 块保持聚焦

在不损害可读性的前提下，限制 try 块内的代码量。

```
try {
  const result = methodThatMayThrow();
  use(result);
} catch (error: unknown) {
  // ...
}
```

```
let result;
try {
  result = methodThatMayThrow();
} catch (error: unknown) {
  // ...
}
use(result);
```

把不会抛异常的代码行移出 try/catch 块，有助于读者了解是哪个方法在抛异常。有些不会抛异常的内联调用可以留在里面，因为为它们引入临时变量可能不值得增加复杂度。

例外：如果 try 块位于循环内部，可能会有性能问题。这时把 try 块扩大到覆盖整个循环是可以的。

### 装饰器

装饰器是带 `@` 前缀的语法，例如 `@MyDecorator`。

不要定义新的装饰器。只使用框架定义的装饰器：

- Angular（例如 `@Component`、`@NgModule` 等）
- Polymer（例如 `@property`）

为什么？

我们总体上希望避免使用装饰器，因为它们曾是实验性特性，后来偏离了 TC39 提案，并且存在不会被修复的已知 bug。

使用装饰器时，装饰器必须紧贴它所装饰的符号之前，中间不留空行：

```
/** JSDoc 注释放在装饰器之前 */
@Component({...})  // 注意：装饰器之后没有空行。
class MyComp {
  @Input() myField: string;  // 字段上的装饰器可以写在同一行……

  @Input()
  myOtherField: string;  // ……也可以换行。
}
```

### 被禁用的特性

#### 原始类型的包装对象

TypeScript 代码不得实例化原始类型 `String`、`Boolean` 和 `Number` 的包装类。包装类行为出乎意料，例如 `new Boolean(false)` 求值为 `true`。

```
const s = new String('hello');
const b = new Boolean(false);
const n = new Number(5);
```

包装对象可以作为函数调用，用于类型转换（这比使用 `+` 或拼接空字符串更可取）或创建 symbol。更多信息见类型转换一节。

#### 自动分号插入

不要依赖自动分号插入（ASI）。显式地用分号结束所有语句。这能防止因分号插入错误而产生的 bug，并确保与对 ASI 支持有限的工具（例如 clang-format）兼容。

#### const 枚举

代码不得使用 `const enum`，请改用普通的 `enum`。

为什么？

TypeScript 的枚举本来就不能被修改；`const enum` 是与优化相关的一项独立语言特性，它使得该枚举对模块的 JavaScript 使用者不可见。

#### debugger 语句

生产代码中不得包含 `debugger` 语句。

```
function debugMe() {
  debugger;
}
```

#### with

不要使用 `with` 关键字。它会让代码更难理解，并且自 ES5 起已在严格模式中被禁用。

#### 动态代码求值

不要使用 `eval` 或 `Function(...string)` 构造函数（代码加载器除外）。这些特性有潜在危险，而且在采用严格内容安全策略的环境中根本不可用。

#### 非标准特性

不要使用非标准的 ECMAScript 或 Web 平台特性。

这包括：

- 已被标记为弃用或已从 ECMAScript／Web 平台完全移除的旧特性（参见 MDN）
- 尚未标准化的新 ECMAScript 特性：避免使用仍在 TC39 工作草案或提案流程中的特性，只使用当前 ECMA-262 规范定义的 ECMAScript 特性
- 已提出但尚未完成的 Web 标准：尚未完成提案流程的 WHATWG 提案
- 非标准的语言「扩展」（例如某些外部转译器提供的那些）

面向特定 JavaScript 运行时的项目，例如只面向最新版 Chrome、Chrome 扩展、Node.js、Electron 的项目，显然可以使用这些 API。在考虑某个只由部分浏览器实现的专有 API 面时要谨慎；考虑是否存在一个通用库能替你把这层 API 抽象掉。

#### 修改内置对象

绝不要修改内置类型，无论是给它们的构造函数还是原型添加方法。避免依赖做这种事的库。

除非绝对必要（例如第三方 API 的要求），不要向全局对象添加符号。

## 命名

### 标识符

标识符只能使用 ASCII 字母、数字、下划线（用于常量和结构化测试方法名），以及（很少使用的）`$` 符号。

#### 命名风格

TypeScript 用类型来表达信息，因此名称不应再附加上已经包含在类型里的信息。

这条规则的一些具体例子：

- 不要给私有属性或方法加前导或尾随下划线。
- 不要给可选参数加 `opt_` 前缀。访问器的情况见下文访问器规则。
- 不要对接口做特殊标记（`IMyInterface` 或 `MyFooInterface`），除非在其所处环境中这是惯用做法。为类引入接口时，给接口起一个能表达「这个接口为何存在」的名字（例如类 `TodoItem` 与接口 `TodoItemStorage`，如果该接口表达的是用于 JSON 存储／序列化的格式）。
- 给 Observable 加 `$` 后缀是一种常见的外部约定，有助于消除「observable 值 vs 具体值」的混淆。这个约定是否有用交由各团队自行判断，但项目内应保持一致。

#### 描述性名称

名称必须对新读者具有描述性且清晰。不要使用对你项目之外的读者而言含糊或陌生的缩写，也不要通过删除单词中间的字母来缩写。

- 例外：作用域不超过 10 行的变量（包括不属于导出 API 的参数）可以使用简短（例如单个字母）的变量名。

```
// 好的标识符：
errorCount          // 没有缩写。
dnsConnectionIndex  // 大多数人都知道 "DNS" 代表什么。
referrerUrl         // "URL" 同理。
customerId          // "Id" 既普遍又不太可能被误解。
```

```
// 不允许的标识符：
n                   // 毫无意义。
nErr                // 含糊的缩写。
nCompConns          // 含糊的缩写。
wgcConnections      // 只有你们组知道这代表什么。
pcReader            // 太多东西可以缩写成 "pc"。
cstmrId             // 删掉了词中间的字母。
kSecondsPerDay      // 不要使用匈牙利命名法。
customerID          // "ID" 的驼峰写法不正确。
```

#### 驼峰命名

把名称中的缩写当作完整单词来处理，即用 `loadHttpUrl` 而不是 `loadHTTPURL`，除非平台名称要求如此（例如 `XMLHttpRequest`）。

#### 美元符号

标识符一般不应使用 `$`，除非第三方框架的命名约定要求。关于在 Observable 值上使用 `$` 的更多说明见上文。

### 按标识符类型划分的规则

大多数标识符名称应按下表根据标识符类型决定大小写风格。

| 风格 | 类别 |
| --- | --- |
| UpperCamelCase | 类／接口／类型／枚举／装饰器／类型参数／TSX 中的组件函数／JSXElement 类型参数 |
| lowerCamelCase | 变量／参数／函数／方法／属性／模块别名 |
| CONSTANT_CASE | 全局常量值，包括枚举值。见下文「常量」。 |
| #ident | 私有标识符从不使用。 |

#### 类型参数

类型参数（如 `Array<T>` 中的）可以使用单个大写字母（`T`）或 UpperCamelCase。

#### 测试名称

xUnit 风格测试框架中的测试方法名可以用 `_` 分隔来组织结构，例如 `testX_whenY_doesZ()`。

#### _ 前缀／后缀

标识符不得使用 `_` 作为前缀或后缀。

这也意味着 `_` 不得单独作为标识符使用（例如用来表示某个参数未使用）。

提示：如果你只需要数组（或 TypeScript 元组）中的部分元素，可以在解构语句中插入额外的逗号来跳过中间的元素：

```
const [a, , b] = [1, 5, 10];  // a <- 1, b <- 10
```

#### 导入

模块命名空间导入使用 lowerCamelCase，而文件名使用 snake_case，这意味着导入在大小写风格上确实不会一致，例如：

```
import * as fooBar from './foo_bar';
```

有些库通常使用违反这套命名方案的命名空间导入前缀，但由于其开源使用极为普遍，这种违规风格反而更易读。目前属于这类例外的库只有：

- jquery，使用 `$` 前缀
- threejs，使用 `THREE` 前缀

#### 常量

不可变性：`CONSTANT_CASE` 表示某个值不打算被修改，也可以用于那些技术上可修改（即不是深度冻结）的值，以向使用者表明不得修改它们。

```
const UNIT_SUFFIXES = {
  'milliseconds': 'ms',
  'seconds': 's',
};
// 尽管按 JavaScript 的规则 UNIT_SUFFIXES 是可变的，
// 但大写形式提醒使用者不要修改它。
```

常量也可以是类的静态 readonly 属性。

```
class Foo {
  private static readonly MY_SPECIAL_NUMBER = 5;

  bar() {
    return 2 * Foo.MY_SPECIAL_NUMBER;
  }
}
```

全局性：只有声明在模块层级的符号、模块层级类的静态字段，以及模块层级枚举的值，可以使用 CONSTANT_CASE。如果一个值在程序生命周期内可能被实例化多次（例如函数内声明的局部变量，或嵌套在函数中的类的静态字段），则必须使用 lowerCamelCase。

如果一个值是实现了某个接口的箭头函数，则可以声明为 lowerCamelCase。

#### 别名

为现有符号创建局部作用域别名时，使用现有标识符的格式。局部别名必须与源的既有命名和格式一致。局部别名变量使用 `const`，类字段使用 `readonly` 属性。

注：如果你创建别名只是为了让它在所选框架的模板中可见，记得同时应用合适的访问修饰符。

```
const {BrewStateEnum} = SomeType;
const CAPACITY = 5;

class Teapot {
  readonly BrewStateEnum = BrewStateEnum;
  readonly CAPACITY = CAPACITY;
}
```

## 类型系统

### 类型推断

代码可以依赖 TypeScript 编译器实现的对所有类型表达式（变量、字段、返回类型等）的类型推断。

```
const x = 15;  // 类型被推断。
```

对于可以平凡推断出类型的场合，省略类型标注：初始化为字符串、数字、布尔值、RegExp 字面量或 `new` 表达式的变量或参数。

```
const x: boolean = true;  // 差：这里的 'boolean' 对可读性没有帮助
```

```
// 差：'Set' 可以从初始化式平凡推断出来
const x: Set<string> = new Set();
```

有时需要显式指定类型，以防止泛型类型参数被推断为 unknown。例如用无值的方式初始化泛型类型（例如空数组、空对象、空 Map 或空 Set）。

```
const x = new Set<string>();
```

对于更复杂的表达式，类型标注有助于提升程序可读性：

```
// 没有标注时，很难推断 'value' 的类型。
const value = await rpc.getSomeValue().transform();
```

```
// 一眼就能看出 'value' 的类型。
const value: string[] = await rpc.getSomeValue().transform();
```

是否需要标注由代码评审者决定。

#### 返回类型

是否为函数和方法添加返回类型标注取决于代码作者。评审者可以要求为准以理解的复杂返回类型添加标注。项目可以有要求始终标注返回类型的本地策略，但这不是 TypeScript 的通用风格要求。

显式写出函数和方法的隐式返回值有两个好处：

- 为代码读者提供更精确的文档。
- 将来若有改变函数返回类型的代码变更，能更快暴露潜在的类型错误。

### undefined 与 null

TypeScript 支持 `undefined` 和 `null` 类型。可空类型可以构造成联合类型（`string|null`）；`undefined` 同理。`undefined` 与 `null` 的联合没有特殊语法。

TypeScript 代码可以用 `undefined` 或 `null` 来表示「无值」，并没有要求优先使用哪一个的通用指引。许多 JavaScript API 使用 `undefined`（例如 `Map.get`），而许多 DOM 和 Google API 使用 `null`（例如 `Element.getAttribute`），所以合适的「空值」取决于上下文。

#### 可空／undefined 类型别名

类型别名不得在联合类型中包含 `|null` 或 `|undefined`。可空别名通常表明 null 值在应用中被传过了太多层次，这掩盖了导致 null 的原始问题来源。它们也让「类或接口上的某些具体值何时可能缺失」变得不清楚。

应当只在别名实际被使用之处添加 `|null` 或 `|undefined`。代码应当在 null 值产生的近处就处理它们，借助上述技巧。

```
// 差
type CoffeeResponse = Latte|Americano|undefined;

class CoffeeService {
  getLatte(): CoffeeResponse { ... };
}
```

```
// 较好
type CoffeeResponse = Latte|Americano;

class CoffeeService {
  getLatte(): CoffeeResponse|undefined { ... };
}
```

#### 优先用可选而不是 |undefined

此外，TypeScript 支持用 `?:` 表示可选参数和字段的特殊写法：

```
interface CoffeeOrder {
  sugarCubes: number;
  milk?: Whole|LowFat|HalfHalf;
}

function pourCoffee(volume?: Milliliter) { ... }
```

可选参数的类型隐含包含 `|undefined`。但它们的不同之处在于：构造值或调用方法时可以把它们省略。例如 `{sugarCubes: 1}` 是合法的 `CoffeeOrder`，因为 `milk` 是可选的。

（在接口或类上）使用可选字段和可选参数，而不是 `|undefined` 类型。

对于类，最好完全避免这种模式，尽可能多地初始化字段。

```
class MyClass {
  field = '';
}
```

### 使用结构化类型

TypeScript 的类型系统是结构化的，而不是名义化的。也就是说，只要一个值至少具备类型所要求的全部属性，且这些属性的类型递归匹配，它就算匹配该类型。

提供基于结构的实现时，在符号声明处显式写出类型（这能带来更精确的类型检查和错误报告）。

```
const foo: Foo = {
  a: 123,
  b: 'abc',
}
```

```
const badFoo = {
  a: 123,
  b: 'abc',
}
```

用接口来定义结构化类型，而不是用类。

```
interface Foo {
  a: number;
  b: string;
}

const foo: Foo = {
  a: 123,
  b: 'abc',
}
```

```
class Foo {
  readonly a: number;
  readonly b: number;
}

const foo: Foo = {
  a: 123,
  b: 'abc',
}
```

为什么？

上面的 `badFoo` 依赖类型推断。可以给 `badFoo` 添加额外字段，而类型是根据对象本身推断出来的。

当把 `badFoo` 传给一个接受 `Foo` 的函数时，错误会出现在函数调用处，而不是对象声明处。在横跨大量代码库修改接口的对外形态时，这一点也很有用。

```
interface Animal {
  sound: string;
  name: string;
}

function makeSound(animal: Animal) {}

/**
 * 'cat' 的推断类型是 '{sound: string}'
 */
const cat = {
  sound: 'meow',
};

/**
 * 'cat' 不满足该函数要求的类型契约，因此 TypeScript 编译器在这里报错，
 * 而这里可能离 'cat' 的定义处非常远。
 */
makeSound(cat);

/**
 * Horse 有结构化类型，类型错误显示在这里而不是函数调用处。
 * 'horse' 不满足 'Animal' 的类型契约。
 */
const horse: Animal = {
  sound: 'niegh',
};

const dog: Animal = {
  sound: 'bark',
  name: 'MrPickles',
};

makeSound(dog);
makeSound(horse);
```

### 优先用接口而不是类型字面量别名

TypeScript 支持用类型别名为类型表达式命名。这可以用来给原始类型、联合类型、元组以及其他任何类型命名。

不过，在为对象声明类型时，请使用接口，而不是用类型别名指向对象字面量表达式。

```
interface User {
  firstName: string;
  lastName: string;
}
```

```
type User = {
  firstName: string,
  lastName: string,
}
```

为什么？

这些形式几乎等价，所以按照「两种形式里只选一种以防风格分歧」的原则，我们应当选一种。此外，偏好接口还有一些有意思的技术理由。那里引用了 TypeScript 团队负责人的话：老实说，我的看法是，凡是接口能建模的东西就真该用接口。当显示和性能方面存在这么多问题时，类型别名没什么好处。

### Array<T> 类型

对于简单类型（仅包含字母数字字符和点号），使用数组的语法糖 `T[]` 或 `readonly T[]`，而不是较长的 `Array<T>` 或 `ReadonlyArray<T>` 形式。

对于简单类型的多维非 readonly 数组，使用语法糖形式（`T[][]`、`T[][][]` 等），而不是较长形式。

对于更复杂的情况，使用较长形式 `Array<T>`。

这些规则在每一层嵌套上都适用，即嵌套在更复杂类型中的简单 `T[]` 仍应写成 `T[]`，使用语法糖。

```
let a: string[];
let b: readonly string[];
let c: ns.MyObj[];
let d: string[][];
let e: Array<{n: number, s: string}>;
let f: Array<string|number>;
let g: ReadonlyArray<string|number>;
let h: InjectionToken<string[]>;  // 嵌套类型使用语法糖。
let i: ReadonlyArray<string[]>;
let j: Array<readonly string[]>;
```

```
let a: Array<string>;  // 语法糖更短。
let b: ReadonlyArray<string>;
let c: Array<ns.MyObj>;
let d: Array<string[]>;
let e: {n: number, s: string}[];  // 大括号让它不易读。
let f: (string|number)[];         // 括号同理。
let g: readonly (string | number)[];
let h: InjectionToken<Array<string>>;
let i: readonly string[][];
let j: (readonly string[])[].
```

### 可索引类型／索引签名（{[key: string]: T}）

在 JavaScript 中，把对象当作关联数组（也叫 map、hash 或 dict）使用很常见。这类对象在 TypeScript 中可以用索引签名（`[k: string]: T`）来标注类型：

```
const fileSizes: {[fileName: string]: number} = {};
fileSizes['readme.txt'] = 541;
```

在 TypeScript 中，为键提供一个有意义的标签。（标签只为文档服务，其他情况下不会被使用。）

```
const users: {[key: string]: number} = ...;
```

```
const users: {[userName: string]: number} = ...;
```

与其使用这些写法，不如考虑改用 ES6 的 `Map` 和 `Set` 类型。JavaScript 对象有一些令人意外的不良行为，而 ES6 类型能更明确地表达你的意图。此外，`Map` 的键和 `Set` 的元素都可以是字符串之外的类型。

TypeScript 内置的 `Record<Keys, ValueType>` 类型允许构造具有一组已定义键的类型。这与关联数组的区别在于键是静态已知的。

### 映射类型与条件类型

TypeScript 的映射类型和条件类型允许基于其他类型来指定新类型。TypeScript 标准库内置了若干基于它们的类型运算符（`Record`、`Partial`、`Readonly` 等）。

这些类型系统特性可以简洁地指定类型，并构造强大而类型安全的抽象。但它们也有一系列缺点：

- 与显式指定属性和类型关系（例如使用接口和继承，示例见下）相比，类型运算符要求读者在脑中求值类型表达式。这会让程序的可读性显著下降，尤其是与类型推断、跨文件边界表达式结合时。
- 映射类型与条件类型的求值模型——特别是与类型推断结合时——规定得并不充分，并不总被很好地理解，而且常常随 TypeScript 编译器版本变化。代码可能意外地通过编译，或看起来给出了正确结果。这提高了使用类型运算符的代码的长期维护成本。
- 映射类型与条件类型在从复杂和／或推断出的类型派生类型时最为强大。反过来说，这也正是它们最容易产生难以理解和维护的程序的时候。
- 一些语言工具无法很好地支持这些类型系统特性。例如，IDE 的「查找引用」（进而「重命名属性」重构）找不到 `Pick<T, Keys>` 类型中的属性，代码搜索也不会为它们建立超链接。

风格建议是：

- 始终使用能表达你代码的最简单的类型构造。
- 一点点重复或冗长，往往比复杂类型表达式的长期成本便宜得多。
- 在这些考量之下，可以使用映射类型与条件类型。

例如，TypeScript 内置的 `Pick<T, Keys>` 类型允许通过对另一个类型 `T` 取子集来创建新类型，但简单的接口继承往往更容易理解。

```
interface User {
  shoeSize: number;
  favoriteIcecream: string;
  favoriteChocolate: string;
}

// FoodPreferences 有 favoriteIcecream 和 favoriteChocolate，但没有 shoeSize。
type FoodPreferences = Pick<User, 'favoriteIcecream'|'favoriteChocolate'>;
```

这等价于在 `FoodPreferences` 上逐个写出这些属性：

```
interface FoodPreferences {
  favoriteIcecream: string;
  favoriteChocolate: string;
}
```

为了减少重复，可以让 `User` 继承 `FoodPreferences`，或者（可能更好）把食物偏好嵌套成一个字段：

```
interface FoodPreferences { /* 同上 */ }
interface User extends FoodPreferences {
  shoeSize: number;
  // 同时也包含了那些偏好。
}
```

在这里使用接口能让属性的分组变得明确，改善 IDE 支持，允许更好的优化，而且可以说让代码更容易理解。

### any 类型

TypeScript 的 `any` 类型是所有其他类型的超类型和子类型，并允许解引用所有属性。因此 `any` 是危险的 —— 它能掩盖严重的编程错误，而且使用它会从根本上削弱「拥有静态类型」的价值。

考虑不要使用 `any`。在你想用 `any` 的场合，考虑以下之一：

- 提供一个更具体的类型
- 使用 `unknown`
- 压制 lint 警告并说明理由

#### 提供更具体的类型

使用接口、内联对象类型或类型别名：

```
// 用声明的接口来表示服务端 JSON。
declare interface MyUserJson {
  name: string;
  email: string;
}

// 对于写起来重复的类型，使用类型别名。
type MyType = number|string;

// 对于复杂的返回值，使用内联对象类型。
function getTwoThings(): {something: number, other: string} {
  // ...
  return {something, other};
}

// 使用泛型，否则库可能写成 `any` 来表示它不关心用户操作的是什么类型
// （但注意下文的「仅有返回值的泛型」）。
function nicestElement<T>(items: T[]): T {
  // 在 items 中找出最好的元素。
  // 代码也可以对 T 加约束，例如 <T extends HTMLElement>。
}
```

#### 用 unknown 取代 any

`any` 类型允许赋值给任何其他类型，也允许解引用其上的任何属性。通常这种行为既不必要也不可取，代码只需要表达「某个类型未知」。这种情况下使用内置类型 `unknown` —— 它表达了这一概念，而且安全得多，因为它不允许随意解引用属性。

```
// 可以把任何值（包括 null 或 undefined）赋给它，但不缩小类型或做断言
// 就无法使用它。
const val: unknown = value;
```

```
const danger: any = value /* 任意表达式的结果 */;
danger.whoops();  // 这个访问完全没有被检查！
```

要安全地使用 `unknown` 值，请用类型守卫缩小类型。

#### 压制 any 的 lint 警告

有时使用 `any` 是合理的，例如在测试中构造 mock 对象。这种情况下，加一条注释压制 lint 警告，并说明为什么合理。

```
// 这个测试只需要 BookService 的部分实现，如果我们漏掉了什么，
// 测试会以显而易见的方式失败。
// 这是有意为之的不安全部分 mock
// tslint:disable-next-line:no-any
const mockBookService = ({get() { return mockBook; }} as any) as BookService;
// 这个测试不使用购物车
// tslint:disable-next-line:no-any
const component = new MyComponent(mockBookService, /* unused ShoppingCart */ null as any);
```

### {} 类型

`{}` 类型，也叫空接口类型，表示一个没有任何属性的接口。空接口类型没有指定任何属性，因此任何非空值都可以赋值给它。

```
let player: {};

player = {
  health: 50,
}; // 允许。

console.log(player.health) // Property 'health' does not exist on type '{}'.
```

```
function takeAnything(obj:{}) {

}

takeAnything({});
takeAnything({ a: 1, b: 2 });
```

Google3 代码在大多数用例下不应使用 `{}`。`{}` 表示任何非空值的原始类型或对象类型，这很少是合适的。优先使用下列更具描述性的类型：

- `unknown` 可以容纳任何值，包括 `null` 或 `undefined`，对不透明值通常更合适。
- `Record<string, T>` 更适合类字典的对象，并且能通过明确所含值的类型 `T`（它本身也可以是 `unknown`）提供更好的类型安全。
- `object` 也排除原始类型，只留下非空值的函数和对象，但对可能存在哪些属性不做任何其他假设。

### 元组类型

如果你想创建一个 `Pair` 类型，改用元组类型：

```
interface Pair {
  first: string;
  second: string;
}
function splitInHalf(input: string): Pair {
  ...
  return {first: x, second: y};
}
```

```
function splitInHalf(input: string): [string, string] {
  ...
  return [x, y];
}

// 这样使用：
const [leftHalf, rightHalf] = splitInHalf('my string');
```

不过，为属性提供有意义的名称往往更清晰。

如果声明接口过于繁重，可以使用内联对象字面量类型：

```
function splitHostPort(address: string): {host: string, port: number} {
  ...
}

// 这样使用：
const address = splitHostPort(userAddress);
use(address.port);

// 也可以用解构获得类似元组的行为：
const {host, port} = splitHostPort(userAddress);
```

### 包装类型

有几个与 JavaScript 原始类型相关的类型绝不应使用：

- `String`、`Boolean` 和 `Number` 与对应的原始类型 `string`、`boolean` 和 `number` 含义略有不同。始终使用小写版本。
- `Object` 与 `{}` 和 `object` 都有相似之处，但更宽松。要表示「除 `null` 和 `undefined` 之外的一切」，用 `{}`；要进一步排除其他原始类型（上述三种，外加 `symbol` 和 `bigint`），用小写 `object`。

此外，绝不要把包装类型当作构造函数调用（用 `new`）。

### 仅有返回值的泛型

避免创建「泛型只出现在返回类型中」的 API。使用已有的这类 API 时，始终显式指定泛型参数。

## 工具链要求

Google 风格要求以特定方式使用若干工具，下面逐一说明。

### TypeScript 编译器

所有 TypeScript 文件都必须通过标准工具链的类型检查。

#### @ts-ignore

不要使用 `@ts-ignore`，也不要使用它的变体 `@ts-expect-error` 或 `@ts-nocheck`。

为什么？

它们表面上像是修复编译器错误的便捷方式，但实际上，一个具体的编译器错误往往由更大的问题引起，而那个问题可以更直接地修复。

例如，如果你用 `@ts-ignore` 压制一个类型错误，就很难预测周围代码最终会看到什么类型。对许多类型错误来说，上文关于「如何最好地使用 `any`」的建议是有用的。

你可以在单元测试中使用 `@ts-expect-error`，不过一般不应这样做。`@ts-expect-error` 会压制所有错误，很容易意外地过度匹配，把更严重的错误也一起压掉。可以考虑：

- 在测试需要在运行时处理未受检值的 API 时，把值断言为期望的类型或 `any`，并加上解释性注释。这把错误压制限制在单个表达式内。
- 压制 lint 警告并说明理由，类似上文「压制 any 的 lint 警告」。

### 一致性检查

Google TypeScript 包含若干一致性框架，tsetse 和 tsec。

这些规则通常用于强制执行关键限制（例如定义全局变量，这可能破坏代码库）和安全模式（例如使用 `eval` 或给 `innerHTML` 赋值），或者更宽松地用于提升代码质量。

Google 风格的 TypeScript 必须遵守任何适用的全局或框架本地的一致性规则。

## 注释与文档

#### JSDoc 与普通注释

注释有两种类型：JSDoc（`/** ... */`）和非 JSDoc 的普通注释（`// ...` 或 `/* ... */`）。

- 用 `/** JSDoc */` 注释写文档，即代码使用者应该阅读的注释。
- 用 `//` 行注释写实现注释，即只涉及代码自身实现的注释。

JSDoc 注释能被工具（例如编辑器和文档生成器）理解，而普通注释只面向其他人类。

#### 多行注释

多行注释与周围代码缩进在同一层级。它们必须使用多个单行注释（`//` 风格），而不是块注释风格（`/* */`）。

```
// 这样
// 可以
```

```
/*
 * 这里应该
 * 使用多个
 * 单行注释
 */

/* 这里应该用 // */
```

注释不要用星号或其他字符画出的框来包围。

### JSDoc 的通用形式

JSDoc 注释的基本格式如下例所示：

```
/**
 * 这里写多行 JSDoc 文本，
 * 正常折行。
 * @param arg A number to do something to.
 */
function doSomething(arg: number) { … }
```

或者单行示例：

```
/** This short jsdoc describes the function. */
function doSomething(arg: number) { … }
```

如果单行注释溢出成多行，必须使用多行形式，`/**` 和 `*/` 各自独占一行。

许多工具会从 JSDoc 注释中提取元数据来做代码校验和优化。因此这些注释必须格式良好。

### Markdown

JSDoc 用 Markdown 书写，必要时也可以包含 HTML。

这意味着解析 JSDoc 的工具会忽略纯文本排版，所以如果你这样写：

```
/**
 * Computes weight based on three factors:
 *   items sent
 *   items received
 *   last timestamp
 */
```

它会被渲染成这样：

```
Computes weight based on three factors: items sent items received last timestamp
```

应当改为写一个 Markdown 列表：

```
/**
 * Computes weight based on three factors:
 *
 * - items sent
 * - items received
 * - last timestamp
 */
```

### JSDoc 标签

Google 风格允许 JSDoc 标签的一个子集。大多数标签必须独占一行，标签位于行首。

```
/**
 * The "param" tag must occupy its own line and may not be combined.
 * @param left A description of the left param.
 * @param right A description of the right param.
 */
function add(left: number, right: number) { ... }
```

```
/**
 * The "param" tag must occupy its own line and may not be combined.
 * @param left @param right
 */
function add(left: number, right: number) { ... }
```

### 换行

折行的块级标签缩进四个空格。折行的描述文本可以与前面几行的描述对齐，但不鼓励这种水平对齐。

```
/**
 * Illustrates line wrapping for long param/return descriptions.
 * @param foo This is a param with a particularly long description that just
 *     doesn't fit on one line.
 * @return This returns something that has a lengthy description too long to fit
 *     in one line.
 */
exports.method = function(foo) {
  return 5;
};
```

折行 `@desc` 或 `@fileoverview` 描述时不要加缩进。

### 为模块的所有顶层导出写文档

用 `/** JSDoc */` 注释向代码使用者传达信息。避免只是重复属性名或参数名。对于导出／公开的（以及非导出的）属性和方法，凡是其用途无法从名称一眼看出（由评审者判断）的，也应当写文档。

例外：仅为工具消费而导出的符号（例如 `@NgModule` 类）不需要注释。

### 类的注释

类的 JSDoc 注释应当为读者提供足够信息，以便知道如何以及何时使用该类，以及正确使用该类所需的任何额外注意事项。构造函数上的文字描述可以省略。

### 方法与函数的注释

如果从方法 JSDoc 的其他部分、或者从方法名和类型签名来看已经足够明显，方法、参数和返回值的描述可以省略。

方法描述以描述该方法做什么的动词短语开头。这个短语不是祈使句，而是用第三人称书写，就好像前面隐含了「This method ...」。

### 参数属性的注释

参数属性是带 `private`、`protected`、`public` 或 `readonly` 前缀的构造函数参数。参数属性同时声明一个参数和一个实例属性，并隐式地给它赋值。例如 `constructor(private readonly foo: Foo)` 声明构造函数接受参数 `foo`，同时也声明了一个私有 readonly 属性 `foo`，并在执行构造函数剩余部分之前把该参数赋入该属性。

要为这些字段写文档，使用 JSDoc 的 `@param` 标注。编辑器会在构造函数调用和属性访问处显示该描述。

```
/** This class demonstrates how parameter properties are documented. */
class ParamProps {
  /**
   * @param percolator The percolator used for brewing.
   * @param beans The beans to brew.
   */
  constructor(
    private readonly percolator: Percolator,
    private readonly beans: CoffeeBean[]) {}
}
```

```
/** This class demonstrates how ordinary fields are documented. */
class OrdinaryClass {
  /** The bean that will be used in the next call to brew(). */
  nextBean: CoffeeBean;

  constructor(initialBean: CoffeeBean) {
    this.nextBean = initialBean;
  }
}
```

### JSDoc 类型标注

在 TypeScript 源码中，JSDoc 类型标注是多余的。不要在 `@param` 或 `@return` 块中声明类型，也不要在已经使用了 `implements`、`enum`、`private`、`override` 等关键字的代码上写 `@implements`、`@enum`、`@private`、`@override` 等。

### 写真正能补充信息的注释

对于非导出的符号，有时函数或参数的名字和类型就已经够了。不过，代码通常还是能从比变量名更多的文档中获益！

- 避免只是重复参数名和类型的注释，例如 `/** @param fooBarService The Bar service for the Foo application. */`
- 由于这条规则，`@param` 和 `@return` 只在确实补充信息时才需要，否则可以省略。

```
/**
 * POSTs the request to start coffee brewing.
 * @param amountLitres The amount to brew. Must fit the pot size!
 */
brew(amountLitres: number, logger: Logger) {
  // ...
}
```

#### 调用函数时的注释

当方法名和参数值无法充分传达参数含义时，应当使用「参数名」注释。

添加这类注释之前，先考虑重构该方法，改为接受一个接口并解构它，从而大幅提升调用处的可读性。

参数名注释写在参数值之前，包含参数名并带 `=` 后缀：

```
someFunction(obviousParam, /* shouldRender= */ true, /* name= */ 'hello');
```

现有代码可能使用遗留的参数名注释风格，即把注释写在参数值之后并省略 `=`。为保持一致，在同一文件内继续使用这种风格是可以接受的。

```
someFunction(obviousParam, true /* shouldRender */, 'hello' /* name */);
```

### 文档放在装饰器之前

当类、方法或属性同时有 `@Component` 这类装饰器和 JSDoc 时，请确保把 JSDoc 写在装饰器之前。

- 不要在装饰器和被装饰的语句之间写 JSDoc。

```
@Component({
  selector: 'foo',
  template: 'bar',
})
/** Component that prints "bar". */
export class FooComponent {}
```

- 把 JSDoc 块写在装饰器之前。

```
/** Component that prints "bar". */
@Component({
  selector: 'foo',
  template: 'bar',
})
export class FooComponent {}
```

## 策略

### 一致性

对于本规范没有明确规定的任何风格问题，就按同一文件中其他代码已有的做法来（保持一致）。如果这仍无法解决问题，就考虑仿效同一目录下的其他文件。

全新文件必须使用 Google 风格，无论同一包中其他文件采用什么风格。当在不属于 Google 风格的文件中添加新代码时，建议先按下面的建议重格式化现有代码。如果没有做这种重格式化，那么新代码应尽可能与同一文件中的现有代码保持一致，但不得违反本风格指南。

#### 重格式化现有代码

你偶尔会遇到代码库中不符合 Google 风格的文件。它们可能来自收购，可能写于 Google 风格对某个问题表态之前，也可能出于其他任何原因而非 Google 风格。

更新现有代码风格时，遵循以下指引。

- 不要求把所有现有代码都改成符合当前风格指南。重格式化现有代码是在代码改动量与一致性之间做权衡。风格规则随时间演进，为了合规做这类微调会产生不必要的改动量。不过，如果对某个文件做了重大改动，则期望该文件符合 Google 风格。
- 注意不要让顺手做的风格修正搅乱一次改动的重点。如果你发现自己做了大量与本次改动核心目标无关的风格修改，请把这些修改提成另一次改动。

### 弃用

用 `@deprecated` JSDoc 标注来标记已弃用的方法、类或接口。弃用注释必须包含简单清晰的指引，告诉人们如何修正他们的调用点。

### 生成代码：基本豁免

构建过程生成的源码不要求符合 Google 风格。不过，任何会被手写源码引用的生成标识符都必须遵守命名要求。作为特殊例外，这类标识符允许包含下划线，这有助于避免与手写标识符冲突。

#### 风格指南的目标

总体而言，工程师通常最清楚自己的代码需要什么，所以如果有多个选项且选择取决于具体情境，我们应当让决策在本地做出。因此默认答案应当是「不做规定」。

以下几点是例外，也是我们设置一些全局规则的原因。对照下面几点来评估你的风格指南提案：

- 代码应避免已知会引起问题的模式，尤其是对刚接触这门语言的使用者。
- 跨项目的代码应当在无关紧要的差异上保持一致。当两个选项在表面上等价时，我们应当考虑选定其中一个，以免毫无理由地各自演化，并避免代码评审中无意义的争论。例如：名称的大小写风格；`x as T` 语法与等价的 `<T>x` 语法（后者被禁用）；`Array<[number, number]>` 与 `[number, number][]`。
- 代码应当能在长期维护。代码的寿命通常比最初作者的参与时间更长，而 TypeScript 团队必须让整个 Google 在未来持续运转。例如：我们用软件来自动化修改代码，所以代码会被自动格式化，以便软件易于满足空白字符规则；我们要求使用单一的编译选项集，这样某个 TS 库可以假定一组特定选项来编写，而用户总能安全地使用共享库；代码必须导入它所使用的库（严格依赖），这样依赖中的重构不会改变其用户的依赖；我们要求用户写测试。没有测试，我们就无法确信对语言所做的改动不会破坏用户。
- 代码评审者应专注于提升代码质量，而不是执行武断的规则。如果你的规则能够实现为自动化检查，这通常是个好迹象。这也支持第 3 条原则。如果某件事真的没那么重要——如果它只是语言的偏僻角落，或者只是避免一个不太可能发生的 bug——那大概不值得写进规则。

---

- 命名空间导入常被称为「module imports」↩
- 具名导入有时被称为「destructuring imports」，因为它们使用的语法与解构赋值相似。↩
