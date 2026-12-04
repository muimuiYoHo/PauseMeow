<!-- Rust API 指南（Rust API Guidelines）中文版 -->
<!-- 原文: https://rust-lang.github.io/api-guidelines/ -->
<!-- 原文以 MIT / Apache-2.0 许可发布。本文件为中文翻译，版权归原文作者所有。 -->

# Rust API 指南

这是一套关于如何为 Rust 语言设计和呈现 API 的建议。它们主要由 Rust 库团队撰写，基于构建 Rust 标准库以及 Rust 生态中其他 crate 的经验。

这些只是指南，其中有些比另一些更明确。有些条目还是模糊的，仍在完善中。Rust crate 的作者应当把它们视为开发地道且可互操作的 Rust 库时的一组重要考量，并按自己认为合适的方式使用。这些指南绝不应被视为 crate 作者必须遵守的强制要求，不过作者们可能会发现，那些很好遵循这些指南的 crate，比不遵循的 crate 更能融入现有 crate 生态。

本书分为两部分：一是全部单条指南的精简检查清单，适合在 crate 评审时快速浏览；二是按主题划分的章节，包含对指南的详细解释。

如果你有兴趣为 API 指南做贡献，请查看 contributing.md 并加入我们的 Gitter 频道。

# Rust API 指南检查清单

- **命名**（crate 符合 Rust 命名约定）
  - 大小写风格符合 RFC 430（C-CASE）
  - 临时转换遵循 as_、to_、into_ 约定（C-CONV）
  - getter 命名遵循 Rust 约定（C-GETTER）
  - 集合上产生迭代器的方法遵循 iter、iter_mut、into_iter（C-ITER）
  - 迭代器类型名与其产生它的方法名匹配（C-ITER-TY）
  - 特性名不含占位词（C-FEATURE）
  - 名称使用一致的词序（C-WORD-ORDER）
- **互操作性**（crate 能与其他库功能良好协作）
  - 类型积极实现常见 trait（C-COMMON-TRAITS）：Copy、Clone、Eq、PartialEq、Ord、PartialOrd、Hash、Debug、Display、Default
  - 转换使用标准 trait From、AsRef、AsMut（C-CONV-TRAITS）
  - 集合实现 FromIterator 和 Extend（C-COLLECT）
  - 数据结构实现 Serde 的 Serialize、Deserialize（C-SERDE）
  - 类型尽可能实现 Send 和 Sync（C-SEND-SYNC）
  - 错误类型有意义且行为良好（C-GOOD-ERR）
  - 二进制数字类型提供十六进制、八进制、二进制格式化（C-NUM-FMT）
  - 泛型 reader／writer 函数按值接受 R: Read 和 W: Write（C-RW-VALUE）
- **宏**（crate 提供行为良好的宏）
  - 输入语法能唤起对输出的联想（C-EVOCATIVE）
  - 宏与属性配合良好（C-MACRO-ATTR）
  - 条目宏在所有允许出现条目的地方都能用（C-ANYWHERE）
  - 条目宏支持可见性修饰符（C-MACRO-VIS）
  - 类型片段灵活（C-MACRO-TY）
- **文档**（crate 有充分的文档）
  - crate 级文档详尽且包含示例（C-CRATE-DOC）
  - 所有条目都有 rustdoc 示例（C-EXAMPLE）
  - 示例使用 ?，而不是 try!，也不是 unwrap（C-QUESTION-MARK）
  - 函数文档包含错误、panic 和安全性方面的考量（C-FAILURE）
  - 正文包含指向相关内容的超链接（C-LINK）
  - Cargo.toml 包含所有常见元数据（C-METADATA）：authors、description、license、homepage、documentation、repository、keywords、categories
  - 发布说明记录所有重要变更（C-RELNOTES）
  - Rustdoc 不展示无用的实现细节（C-HIDDEN）
- **可预测性**（crate 让代码易读，行为与外观一致）
  - 智能指针不添加固有方法（C-SMART-PTR）
  - 转换定义在涉及的最具体类型上（C-CONV-SPECIFIC）
  - 有明确接收者的函数是方法（C-METHOD）
  - 函数不取输出参数（C-NO-OUT）
  - 运算符重载不出人意料（C-OVERLOAD）
  - 只有智能指针实现 Deref 和 DerefMut（C-DEREF）
  - 构造函数是静态的固有方法（C-CTOR）
- **灵活性**（crate 支持多样的真实用例）
  - 函数暴露中间结果以避免重复工作（C-INTERMEDIATE）
  - 由调用方决定在何处复制和放置数据（C-CALLER-CONTROL）
  - 函数通过使用泛型来最小化对参数的假设（C-GENERIC）
  - 若 trait 可能作为 trait object 使用，则它是对象安全的（C-OBJECT）
- **类型安全**（crate 有效利用类型系统）
  - newtype 提供静态区分（C-NEWTYPE）
  - 参数通过类型传达含义，而不是 bool 或 Option（C-CUSTOM-TYPE）
  - 一组标志的类型是 bitflags 而不是 enum（C-BITFLAG）
  - 构建器支持构造复杂值（C-BUILDER）
- **可靠性**（crate 不太可能做错事）
  - 函数校验其参数（C-VALIDATE）
  - 析构函数永不失败（C-DTOR-FAIL）
  - 可能阻塞的析构函数提供替代方案（C-DTOR-BLOCK）
- **可调试性**（crate 便于轻松调试）
  - 所有公开类型实现 Debug（C-DEBUG）
  - Debug 的表示从不为空（C-DEBUG-NONEMPTY）
- **面向未来**（crate 可以在不破坏用户代码的前提下改进）
  - sealed trait 防止下游实现（C-SEALED）
  - struct 使用私有字段（C-STRUCT-PRIVATE）
  - newtype 封装实现细节（C-NEWTYPE-HIDE）
  - 数据结构不重复派生 trait 约束（C-STRUCT-BOUNDS）
- **必要性**（对在意的人来说，它们真的很重要）
  - 稳定 crate 的公开依赖是稳定的（C-STABLE）
  - crate 及其依赖使用宽松许可（C-PERMISSIVE）

# 命名

## 大小写风格符合 RFC 430（C-CASE）

基本的 Rust 命名约定见 RFC 430。

总体而言，Rust 倾向对「类型层」的构造（类型和 trait）使用 UpperCamelCase，对「值层」的构造使用 snake_case。更具体地说：

| 条目 | 约定 |
| --- | --- |
| crate | 不明确 |
| 模块 | snake_case |
| 类型 | UpperCamelCase |
| trait | UpperCamelCase |
| 枚举变体 | UpperCamelCase |
| 函数 | snake_case |
| 方法 | snake_case |
| 一般构造函数 | new 或 with_more_details |
| 转换构造函数 | from_some_other_type |
| 宏 | snake_case! |
| 局部变量 | snake_case |
| 静态变量 | SCREAMING_SNAKE_CASE |
| 常量 | SCREAMING_SNAKE_CASE |
| 类型参数 | 简洁的 UpperCamelCase，通常是单个大写字母：T |
| 生命周期 | 简短小写，通常是单个字母：'a、'de、'src |
| 特性（feature） | 不明确，但见 C-FEATURE |

在 UpperCamelCase 中，缩略词和复合词的缩约形式都算作一个词：用 `Uuid` 而不是 `UUID`，用 `Usize` 而不是 `USize`，用 `Stdin` 而不是 `StdIn`。在 snake_case 中，缩略词和缩约形式转为小写：`is_xid_start`。

在 snake_case 或 SCREAMING_SNAKE_CASE 中，一个「词」绝不应只由单个字母构成，除非它是最后一个「词」。所以写作 `btree_map` 而不是 `b_tree_map`，但写作 `PI_2` 而不是 `PI2`。

crate 名不应使用 `-rs` 或 `-rust` 作为后缀或前缀。每个 crate 都是 Rust！不断提醒用户这一点毫无意义。

### 标准库中的示例

整个标准库都是。这条指南应该很容易做到！

## 临时转换遵循 as_、to_、into_ 约定（C-CONV）

转换应当以方法形式提供，名称前缀如下：

| 前缀 | 开销 | 所有权 |
| --- | --- | --- |
| `as_` | 无开销 | 借用 -> 借用 |
| `to_` | 有开销 | 借用 -> 借用；借用 -> 拥有（非 Copy 类型）；拥有 -> 拥有（Copy 类型） |
| `into_` | 可变 | 拥有 -> 拥有（非 Copy 类型） |

例如：

- `str::as_bytes()` 把 `str` 视为 UTF-8 字节切片，无开销。输入是借用的 `&str`，输出是借用的 `&[u8]`。
- `Path::to_str` 对操作系统路径的字节执行一次有开销的 UTF-8 检查。输入和输出都是借用。把它叫作 `as_str` 是不正确的，因为该方法在运行时有不可忽视的开销。
- `str::to_lowercase()` 生成 `str` 的 Unicode 正确小写等价形式，这涉及遍历字符串字符，可能需要内存分配。输入是借用的 `&str`，输出是拥有的 `String`。
- `f64::to_radians()` 把浮点数量从角度转换为弧度。输入是 `f64`。传引用 `&f64` 没有必要，因为 `f64` 复制成本很低。把该函数叫作 `into_radians` 会有误导性，因为输入并未被消耗。
- `String::into_bytes()` 取出 `String` 底层的 `Vec<u8>`，无开销。它取得 `String` 的所有权并返回拥有的 `Vec<u8>`。
- `BufReader::into_inner()` 取得缓冲读取器的所有权并取出底层读取器，无开销。缓冲区中的数据被丢弃。
- `BufWriter::into_inner()` 取得缓冲写入器的所有权并取出底层写入器，这需要对任何已缓冲的数据执行一次可能昂贵的冲刷。

以 `as_` 和 `into_` 为前缀的转换通常会降低抽象层次，要么暴露底层表示的视图（`as`），要么把数据解构为其底层表示（`into`）。而以 `to_` 为前缀的转换通常停留在同一抽象层次，但会做一些工作来从一种表示转换为另一种。

当一个类型包裹单个值以便给它附加更高层语义时，对被包裹值的访问应当通过 `into_inner()` 方法提供。这适用于提供缓冲的包装器（如 `BufReader`）、编码或解码的包装器（如 `GzDecoder`）、原子访问的包装器（如 `AtomicBool`），或任何类似语义的包装器。

如果转换方法名中的 `mut` 限定符构成返回类型的一部分，它应当按其在类型中出现的样子出现。例如 `Vec::as_mut_slice` 返回 `mut` 切片；它名副其实。这个名字比 `as_slice_mut` 更可取。

```

// 返回类型是 mut 切片。
fn as_mut_slice(&mut self) -> &mut [T];
```

##### 标准库中的更多示例

- `Result::as_ref`
- `RefCell::as_ptr`
- `slice::to_vec`
- `Option::into_iter`

## getter 命名遵循 Rust 约定（C-GETTER）

除少数例外，Rust 代码中 getter 不使用 `get_` 前缀。

```

pub struct S {
    first: First,
    second: Second,
}

impl S {
    // 不是 get_first。
    pub fn first(&self) -> &First {
        &self.first
    }

    // 不是 get_first_mut、get_mut_first 或 mut_first。
    pub fn first_mut(&mut self) -> &mut First {
        &mut self.first
    }
}
```

只有在存在单一的、明显的、可合理由 getter 取得的东西时，才使用 `get` 命名。例如 `Cell::get` 访问 `Cell` 的内容。

对于做运行时校验（例如边界检查）的 getter，考虑添加不安全的 `_unchecked` 变体。它们通常具有以下签名。

```

fn get(&self, index: K) -> Option<&V>;
fn get_mut(&mut self, index: K) -> Option<&mut V>;
unsafe fn get_unchecked(&self, index: K) -> &V;
unsafe fn get_unchecked_mut(&mut self, index: K) -> &mut V;
```

getter 与转换（C-CONV）之间的差别可能很微妙，不总是界限分明。例如 `TempDir::path` 可以理解为取得临时目录文件系统路径的 getter，而 `TempDir::into_path` 是一个转换，它把删除临时目录的责任转移给调用方。由于 `path` 是 getter，把它叫作 `get_path` 或 `as_path` 是不正确的。

### 标准库中的示例

- `std::io::Cursor::get_mut`
- `std::pin::Pin::get_mut`
- `std::sync::PoisonError::get_mut`
- `std::sync::atomic::AtomicBool::get_mut`
- `std::collections::hash_map::OccupiedEntry::get_mut`
- `<[T]>::get_unchecked`

## 集合上产生迭代器的方法遵循 iter、iter_mut、into_iter（C-ITER）

参见 RFC 199。

对于元素类型为 U 的容器，迭代器方法应命名为：

```

fn iter(&self) -> Iter             // Iter 实现 Iterator<Item = &U>
fn iter_mut(&mut self) -> IterMut  // IterMut 实现 Iterator<Item = &mut U>
fn into_iter(self) -> IntoIter     // IntoIter 实现 Iterator<Item = U>
```

这条指南适用于概念上为同质集合的数据结构。反例：`str` 类型是保证为有效 UTF-8 的字节切片。它在概念上比同质集合更微妙，所以它没有提供 iter/iter_mut/into_iter 这一组迭代器方法，而是提供 `str::bytes` 按字节迭代和 `str::chars` 按字符迭代。

这条指南只适用于方法，不适用于函数。例如 url crate 中的 `percent_encode` 返回对百分号编码字符串片段的迭代器。用 iter/iter_mut/into_iter 的约定并不能带来清晰性。

### 标准库中的示例

- `Vec::iter`
- `Vec::iter_mut`
- `Vec::into_iter`
- `BTreeMap::iter`
- `BTreeMap::iter_mut`

## 迭代器类型名与产生它的方法名匹配（C-ITER-TY）

名为 `into_iter()` 的方法应返回名为 `IntoIter` 的类型，其他返回迭代器的方法同理。

这条指南主要适用于方法，但通常对函数也说得通。例如 url crate 的 `percent_encode` 函数返回名为 `PercentEncode` 的迭代器类型。

这些类型名在与它们所属的模块一起作为前缀时最合理，例如 `vec::IntoIter`。

### 标准库中的示例

- `Vec::iter` 返回 `Iter`
- `Vec::iter_mut` 返回 `IterMut`
- `Vec::into_iter` 返回 `IntoIter`
- `BTreeMap::keys` 返回 `Keys`
- `BTreeMap::values` 返回 `Values`

## 特性名不含占位词（C-FEATURE）

不要在 Cargo 特性的名称中包含毫无意义的词，例如 `use-abc` 或 `with-abc`。直接把特性命名为 `abc`。

这最常出现在对 Rust 标准库有可选依赖的 crate 上。正确的规范做法是：

```
# In Cargo.toml

[features]
default = ["std"]
std = []
```

```

// In lib.rs
#![no_std]

#[cfg(feature = "std")]
extern crate std;
```

不要把该特性叫作 `use-std` 或 `with-std`，也不要起任何不是 `std` 的别出心裁的名字。这条命名约定与 Cargo 为可选依赖推断出的隐式特性命名保持一致。考虑 crate `x`，它对 Serde 和 Rust 标准库都有可选依赖：

```
[package]
name = "x"
version = "0.1.0"

[features]
std = ["serde/std"]

[dependencies]
serde = { version = "1.0", optional = true }
```

当我们依赖 `x` 时，可以用 `features = ["serde"]` 启用可选的 Serde 依赖。同样可以用 `features = ["std"]` 启用可选的标准库依赖。Cargo 为可选依赖推断出的隐式特性叫作 `serde`，而不是 `use-serde` 或 `with-serde`，所以我们希望显式特性也表现得一样。

相关一点：Cargo 要求特性是可加的，所以像 `no-abc` 这样以否定形式命名的特性几乎从来都不正确。

## 名称使用一致的词序（C-WORD-ORDER）

下面是标准库中的一些错误类型：

- `JoinPathsError`
- `ParseBoolError`
- `ParseCharError`
- `ParseFloatError`
- `ParseIntError`
- `RecvTimeoutError`
- `StripPrefixError`

它们都使用「动词-对象-错误」的词序。如果要添加一个表示地址解析失败的错误，为保持一致，我们会希望按「动词-对象-错误」的词序命名为 `ParseAddrError`，而不是 `AddrParseError`。

具体选择哪种词序并不重要，但要注意 crate 内部的一致性，以及与标准库中类似功能的一致性。

# 互操作性

## 类型积极实现常见 trait（C-COMMON-TRAITS）

Rust 的 trait 系统不允许孤儿：粗略地说，每个 impl 必须位于定义该 trait 的 crate 或实现该 trait 的类型所在的 crate 中。因此，定义新类型的 crate 应当积极实现所有适用的常见 trait。

要理解为什么，考虑下面的情形：

- crate `std` 定义了 trait `Display`。
- crate `url` 定义了类型 `Url`，但没有实现 `Display`。
- crate `webapp` 同时导入了 `std` 和 `url`。

`webapp` 无法为 `Url` 添加 `Display`，因为它两者都没有定义。（注：newtype 模式可以提供一种高效但不方便的变通方式。）

应当从 `std` 实现的最重要的常见 trait 有：

- `Copy`
- `Clone`
- `Eq`
- `PartialEq`
- `Ord`
- `PartialOrd`
- `Hash`
- `Debug`
- `Display`
- `Default`

注意，类型同时实现 `Default` 和空参数的 `new` 构造函数是常见且符合期望的。`new` 是 Rust 中的构造函数约定，用户期望它存在，所以如果基本构造函数不带参数是合理的，那它就应该不带参数，即使它与 `default` 在功能上完全相同。

## 转换使用标准 trait From、AsRef、AsMut（C-CONV-TRAITS）

在合理的地方应当实现以下转换 trait：

- `From`
- `TryFrom`
- `AsRef`
- `AsMut`

以下转换 trait 绝不应当实现：

- `Into`
- `TryInto`

这些 trait 基于 `From` 和 `TryFrom` 提供了 blanket impl。请改为实现那两个。

### 标准库中的示例

- `From<u16>` 为 `u32` 实现，因为较小的整数总能转换为较大的整数。
- `From<u32>` 没有为 `u16` 实现，因为如果整数太大，转换可能无法进行。
- `TryFrom<u32>` 为 `u16` 实现，当整数大到无法放入 `u16` 时返回错误。
- `From<Ipv6Addr>` 为 `IpAddr` 实现，后者是可表示 v4 和 v6 IP 地址的类型。

## 集合实现 FromIterator 和 Extend（C-COLLECT）

`FromIterator` 和 `Extend` 使集合可以方便地与以下迭代器方法配合使用：

- `Iterator::collect`
- `Iterator::partition`
- `Iterator::unzip`

`FromIterator` 用于创建包含迭代器元素的新集合，`Extend` 用于把迭代器中的元素添加到已有集合上。

### 标准库中的示例

- `Vec<T>` 同时实现 `FromIterator<T>` 和 `Extend<T>`。

## 数据结构实现 Serde 的 Serialize、Deserialize（C-SERDE）

扮演数据结构角色的类型应当实现 `Serialize` 和 `Deserialize`。

在「显然是数据结构」和「显然不是」之间存在一个连续谱，中间还有灰色地带。`LinkedHashMap` 和 `IpAddr` 是数据结构。有人想从 JSON 文件读取一个 `LinkedHashMap` 或 `IpAddr`，或通过 IPC 发送给另一个进程，这完全合理。`LittleEndian` 不是数据结构。它是 byteorder crate 用来在编译期为特定字节序做优化的标记，事实上 `LittleEndian` 的实例在运行时永远不可能存在。所以这些是界限清晰的例子；必要时，`#rust` 或 `#serde` IRC 频道可以帮助判断更含糊的情形。

如果一个 crate 出于其他原因本就不依赖 Serde，它可能希望把 Serde 的 impl 放在一个 Cargo cfg 之后。这样下游库只有在需要这些 impl 存在时才需付出编译 Serde 的代价。

为与其他基于 Serde 的库保持一致，该 Cargo cfg 的名称应简单地叫作 "serde"。不要为这个 cfg 使用 `serde_impls` 或 `serde_serialization` 之类的不同名称。

不使用 derive 时的规范实现如下：

```
[dependencies]
serde = { version = "1.0", optional = true }
```

```

pub struct T { /* ... */ }

#[cfg(feature = "serde")]
impl Serialize for T { /* ... */ }

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for T { /* ... */ }
```

使用 derive 时：

```
[dependencies]
serde = { version = "1.0", optional = true, features = ["derive"] }
```

```

#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct T { /* ... */ }
```

## 类型尽可能实现 Send 和 Sync（C-SEND-SYNC）

当编译器认定合适时，`Send` 和 `Sync` 会被自动实现。

在操作裸指针的类型中，要警惕你类型的 `Send` 和 `Sync` 状态准确反映了其线程安全特性。下面这样的测试有助于发现「该类型是否实现 `Send` 或 `Sync`」方面非故意的回退。

```

#[test]
fn test_send() {
    fn assert_send<T: Send>() {}
    assert_send::<MyStrangeType>();
}

#[test]
fn test_sync() {
    fn assert_sync<T: Sync>() {}
    assert_sync::<MyStrangeType>();
}
```

## 错误类型有意义且行为良好（C-GOOD-ERR）

错误类型是指你 crate 中任何公开函数返回的 `Result<T, E>` 里使用的任何类型 `E`。错误类型应始终实现 `std::error::Error` trait，这是 error-chain 之类的错误处理库对不同类型错误做抽象的机制，也使得该错误可以作为另一个错误的 `source()` 使用。

此外，错误类型应实现 `Send` 和 `Sync` trait。不实现 `Send` 的错误无法由 `thread::spawn` 运行的线程返回。不实现 `Sync` 的错误无法用 `Arc` 跨线程传递。这些都是多线程应用中基本错误处理的常见要求。

`Send` 和 `Sync` 对于能用 `std::io::Error::new` 把自定义错误打包成 IO 错误也很重要，因为它要求 `Error + Send + Sync` 的 trait 约束。

需要警惕这条指南的一个场合是返回 `Error` trait object 的函数，例如 `reqwest::Error::get_ref`。通常 `Error + Send + Sync + 'static` 对调用方最有用。加上 `'static` 使该 trait object 能与 `Error::downcast_ref` 一起使用。

绝不要用 `()` 作为错误类型，即使该错误没有有用的附加信息要携带。

- `()` 不实现 `Error`，因此无法与 error-chain 之类的错误处理库一起使用。
- `()` 不实现 `Display`，所以用户若想因该错误而失败，就得自己写错误消息。
- 对于决定 `unwrap()` 该错误的用户，`()` 的 `Debug` 表示毫无帮助。
- 下游库为他们的错误类型实现 `From<()>` 在语义上没有意义，所以 `()` 作为错误类型无法与 `?` 运算符一起使用。

应当改为定义一个对你 crate 或对单个函数有意义的错误类型。提供合适的 `Error` 和 `Display` impl。如果该错误没有有用信息要携带，可以把它实现为单元 struct。

```

use std::error::Error;
use std::fmt::Display;

// 不要这样……
fn do_the_thing() -> Result<Wow, ()>

// 而应这样……
fn do_the_thing() -> Result<Wow, DoError>

#[derive(Debug)]
struct DoError;

impl Display for DoError { /* ... */ }
impl Error for DoError { /* ... */ }
```

错误类型的 `Display` 表示给出的错误消息应当是小写的、结尾不带标点，并且通常简洁。

不应实现 `Error::description()`。它已被弃用，用户应始终使用 `Display` 而不是 `description()` 来打印错误。

### 标准库中的示例

- 从字符串解析 `bool` 失败时返回 `ParseBoolError`。

### 错误消息示例

- "unexpected end of file"
- "provided string was not `true` or `false`"
- "invalid IP address syntax"
- "second time provided was later than self"
- "invalid UTF-8 sequence of {} bytes from index {}"
- "environment variable was not valid unicode: {:?}"

## 二进制数字类型提供十六进制、八进制、二进制格式化（C-NUM-FMT）

- `std::fmt::UpperHex`
- `std::fmt::LowerHex`
- `std::fmt::Octal`
- `std::fmt::Binary`

这些 trait 控制类型在 `{:X}`、`{:x}`、`{:o}` 和 `{:b}` 格式说明符下的表示。

对于任何你考虑要做 `|` 或 `&` 之类按位操作的数值类型，都应实现这些 trait。这对 bitflag 类型尤其合适。像 `struct Nanoseconds(u64)` 这样的数量型类型大概不需要这些。

## 泛型 reader／writer 函数按值接受 R: Read 和 W: Write（C-RW-VALUE）

标准库包含这两个 impl：

```

impl<'a, R: Read + ?Sized> Read for &'a mut R { /* ... */ }

impl<'a, W: Write + ?Sized> Write for &'a mut W { /* ... */ }
```

这意味着任何按值接受 `R: Read` 或 `W: Write` 泛型参数的函数，必要时都可以用 mut 引用调用。

在这类函数的文档中，简要提醒用户可以传 mut 引用。Rust 新手常在这上面卡住。他们可能打开了一个文件，想从中读取多段数据，但读取一段数据的函数按值消耗了读取器，于是他们就卡住了。解决办法就是利用上述 impl 之一，传 `&mut f` 而不是 `f` 作为读取器参数。

### 示例

- `flate2::read::GzDecoder::new`
- `flate2::write::GzEncoder::new`
- `serde_json::from_reader`
- `serde_json::to_writer`

# 宏

## 输入语法能唤起对输出的联想（C-EVOCATIVE）

Rust 宏让你几乎可以随意设计想要的输入语法。目标是通过尽可能镜像已有的 Rust 语法，让输入语法与用户代码的其余部分保持熟悉与一致。注意关键字和标点的选择与位置。

一个好的准则是：使用与宏输出将要产生的东西相似的语法，尤其是关键字和标点。

例如，如果你的宏声明一个名称由输入给出的 struct，就在该名称前加上关键字 `struct`，以向读者表明正在用给定名称声明一个 struct。

```

// 优先这样……
bitflags! {
    struct S: u32 { /* ... */ }
}

// ……而不是不加关键字……
bitflags! {
    S: u32 { /* ... */ }
}

// ……或某个临时凑的词。
bitflags! {
    flags S: u32 { /* ... */ }
}
```

另一个例子是分号与逗号。Rust 中的常量后面跟分号，所以如果你的宏声明一串常量，它们很可能也应跟分号，即使语法在别的方面与 Rust 略有不同。

```

// 普通常量使用分号。
const A: u32 = 0b000001;
const B: u32 = 0b000010;

// 所以优先这样……
bitflags! {
    struct S: u32 {
        const C = 0b000100;
        const D = 0b001000;
    }
}

// ……而不是这样。
bitflags! {
    struct S: u32 {
        const E = 0b010000,
        const F = 0b100000,
    }
}
```

宏千差万别，这些具体例子未必适用于你的情况，但要想一想如何把同样的原则应用到你的场景中。

## 条目宏与属性配合良好（C-MACRO-ATTR）

产生多个输出条目的宏应当支持给其中任何一个条目添加属性。一个常见用例是把各个条目置于 cfg 之后。

```

bitflags! {
    struct Flags: u8 {
        #[cfg(windows)]
        const ControlCenter = 0b001;
        #[cfg(unix)]
        const Terminal = 0b010;
    }
}
```

输出为 struct 或 enum 的宏应当支持属性，以便输出可以与 derive 一起使用。

```

bitflags! {
    #[derive(Default, Serialize)]
    struct Flags: u8 {
        const ControlCenter = 0b001;
        const Terminal = 0b010;
    }
}
```

## 条目宏在所有允许出现条目的地方都能用（C-ANYWHERE）

Rust 允许把条目放在模块层级，或放在函数这类更紧的作用域中。条目宏应当在这些地方都与普通条目一样好用。测试套件至少应包含在模块作用域和函数作用域中对宏的调用。

```

#[cfg(test)]
mod tests {
    test_your_macro_in_a!(module);

    #[test]
    fn anywhere() {
        test_your_macro_in_a!(function);
    }
}
```

一个关于可能出错之处的简单例子：下面这个宏在模块作用域中很好用，但在函数作用域中会失败。

```

macro_rules! broken {
    ($m:ident :: $t:ident) => {
        pub struct $t;
        pub mod $m {
            pub use super::$t;
        }
    }
}

broken!(m::T); // 可以，展开为 T 和 m::T

fn g() {
    broken!(m::U); // 编译失败，super::U 指向的是外层模块而不是 g
}
```

## 条目宏支持可见性修饰符（C-MACRO-VIS）

遵循 Rust 的语法来处理宏产生的条目的可见性。默认私有，若指定 `pub` 则公开。

```

bitflags! {
    struct PrivateFlags: u8 {
        const A = 0b0001;
        const B = 0b0010;
    }
}

bitflags! {
    pub struct PublicFlags: u8 {
        const C = 0b0100;
        const D = 0b1000;
    }
}
```

## 类型片段灵活（C-MACRO-TY）

如果你的宏在输入中接受 `$t:ty` 这样的类型片段，它应当能与以下全部形式一起使用：

- 原始类型：`u8`、`&str`
- 相对路径：`m::Data`
- 绝对路径：`::base::Data`
- 向上相对路径：`super::Data`
- 泛型：`Vec<String>`

一个关于可能出错之处的简单例子：下面这个宏在原始类型和绝对路径下都很好用，但遇到相对路径就失败。

```

macro_rules! broken {
    ($m:ident => $t:ty) => {
        pub mod $m {
            pub struct Wrapper($t);
        }
    }
}

broken!(a => u8); // 可以

broken!(b => ::std::marker::PhantomData<()>); // 可以

struct S;
broken!(c => S); // 编译失败
```

# 文档

## crate 级文档详尽且包含示例（C-CRATE-DOC）

参见 RFC 1687。

## 所有条目都有 rustdoc 示例（C-EXAMPLE）

每个公开的模块、trait、struct、enum、函数、方法、宏和类型定义都应当有一个演示该功能的示例。

这条指南应在合理范围内应用。

链接到另一个条目上适用的示例可能就足够了。例如，如果恰好只有一个函数使用某个特定类型，那么在该函数或该类型上写一个示例，并从另一个链接过去，可能是合适的。

示例的目的不总是展示如何使用该条目。读者可以被期望理解如何调用函数、对枚举做匹配以及其他基本任务。相反，示例常常意在展示「为什么有人会想用这个条目」。

```
// 这是一个拙劣的 clone() 使用示例。它机械地展示了*如何*调用 clone()，
// 但对*为什么*有人会想要这样做毫无说明。
fn main() {
    let hello = "hello";

    hello.clone();
}
```

## 示例使用 ?，而不是 try!，也不是 unwrap（C-QUESTION-MARK）

不管你喜欢与否，示例代码经常被用户原样复制。解包错误应当是用户需要自行做出的有意决定。

一种常见的可失败示例代码结构如下。以 `#` 开头的行在构建示例时会被 cargo test 编译，但不会出现在用户可见的 rustdoc 中。

```
/// ```rust
/// # use std::error::Error;
/// #
/// # fn main() -> Result<(), Box<dyn Error>> {
/// your;
/// example?;
/// code;
/// #
/// #     Ok(())
/// # }
/// ```
```

## 函数文档包含错误、panic 和安全性方面的考量（C-FAILURE）

错误条件应记录在「Errors」小节中。这也适用于 trait 方法——那些允许或期望实现返回错误的 trait 方法应记录一个「Errors」小节。

例如在标准库中，`std::io::Read::read` trait 方法的某些实现可能返回错误。

```
/// Pull some bytes from this source into the specified buffer, returning
/// how many bytes were read.
///
/// ... lots more info ...
///
/// # Errors
///
/// If this function encounters any form of I/O or other error, an error
/// variant will be returned. If an error is returned then it must be
/// guaranteed that no bytes were read.
```

panic 条件应记录在「Panics」小节中。这也适用于 trait 方法——那些允许或期望实现 panic 的 trait 方法应记录一个「Panics」小节。

在标准库中，`Vec::insert` 方法可能 panic。

```
/// Inserts an element at position `index` within the vector, shifting all
/// elements after it to the right.
///
/// # Panics
///
/// Panics if `index` is out of bounds.
```

不必记录所有能想象到的 panic 情形，尤其是当 panic 发生在调用方提供的逻辑中时。例如为下面代码记录 `Display` 可能 panic 显得过度了。但有疑问时，宁可多记录一些 panic 情形。

```

/// # Panics
///
/// This function panics if `T`'s implementation of `Display` panics.
pub fn print<T: Display>(t: T) {
    println!("{}", t.to_string());
}
```

不安全函数应记录一个「Safety」小节，解释调用方为正确使用该函数而负责维护的所有不变量。

不安全的 `std::ptr::read` 对调用方有以下要求。

```
/// Reads the value from `src` without moving it. This leaves the
/// memory in `src` unchanged.
///
/// # Safety
///
/// Beyond accepting a raw pointer, this is unsafe because it semantically
/// moves the value out of `src` without preventing further usage of `src`.
/// If `T` is not `Copy`, then care must be taken to ensure that the value at
/// `src` is not used before the data is overwritten again (e.g. with `write`,
/// `zero_memory`, or `copy_memory`). Note that `*src = foo` counts as a use
/// because it will attempt to drop the value previously at `*src`.
///
/// The pointer must be aligned; use `read_unaligned` if that is not the case.
```

## 正文包含指向相关内容的超链接（C-LINK）

普通链接可以用常见的 markdown 语法 `[text](url)` 内联添加。指向其他类型的链接可以通过用 [`text`] 标记它们来添加，然后在文档字符串末尾的新行中加上链接目标，写作 [`text`]: <target>，其中 <target> 见下文说明。

指向同一类型内方法的链接目标通常像这样：

```
[`serialize_struct`]: #method.serialize_struct
```

指向其他类型的链接目标通常像这样：

```
[`Deserialize`]: trait.Deserialize.html
```

链接目标也可以指向父模块或子模块：

```
[`Value`]: ../enum.Value.html
[`DeserializeOwned`]: de/trait.DeserializeOwned.html
```

这条指南由 RFC 1574 在「Link all the things」标题下正式推荐。

## Cargo.toml 包含所有常见元数据（C-METADATA）

Cargo.toml 的 `[package]` 小节应包含以下值：

- `authors`
- `description`
- `license`
- `repository`
- `keywords`
- `categories`

此外还有两个可选元数据字段：

- `documentation`
- `homepage`

默认情况下，crates.io 会链接到该 crate 在 docs.rs 上的文档。只有在文档托管在 docs.rs 之外时，才需要设置 `documentation` 元数据，例如因为该 crate 链接到某个在 docs.rs 构建环境中不可用的共享库。

只有在除了源码仓库或 API 文档之外还有该 crate 专属网站时，才应设置 `homepage` 元数据。不要让 `homepage` 与 `documentation` 或 `repository` 的值重复。例如 serde 把 `homepage` 设为 https://serde.rs，一个专门的网站。

## 发布说明记录所有重要变更（C-RELNOTES）

crate 的用户可以阅读发布说明，找到该 crate 每个已发布版本变更内容的摘要。指向发布说明的链接、或者发布说明本身，应包含在 crate 级文档和／或 Cargo.toml 中链接的仓库里。

破坏性变更（按 RFC 1105 的定义）应在发布说明中清晰标明。

如果用 Git 跟踪 crate 的源码，那么每个发布到 crates.io 的版本都应有对应的 tag，标识被发布的那个 commit。对于非 Git 的版本控制系统也应采用类似流程。

```
# Tag the current commit
GIT_COMMITTER_DATE=$(git log -n1 --pretty=%aD) git tag -a -m "Release 0.3.0" 0.3.0
git push --tags
```

更推荐带注释的 tag，因为如果存在任何带注释的 tag，某些 Git 命令会忽略无注释的 tag。

### 示例

- Serde 1.0.0 release notes
- Serde 0.9.8 release notes
- Serde 0.9.0 release notes
- Diesel change log

## Rustdoc 不展示无用的实现细节（C-HIDDEN）

Rustdoc 应当包含用户完整使用该 crate 所需的一切，不多也不少。在正文中解释相关的实现细节是可以的，但它们不应作为真正的条目出现在文档里。

尤其要对 rustdoc 中可见的 impl 有所取舍——只保留用户完整使用该 crate 所需的那些，其余不要。在下面代码中，`PublicError` 的 rustdoc 默认会显示 `From<PrivateError>` 这个 impl。我们用 `#[doc(hidden)]` 把它隐藏起来，因为用户的代码中永远不可能出现 `PrivateError`，所以这个 impl 对他们永远不相关。

```

// 这个错误类型会返回给用户。
pub struct PublicError { /* ... */ }

// 这个错误类型由某些私有辅助函数返回。
struct PrivateError { /* ... */ }

// 启用 `?` 运算符。
#[doc(hidden)]
impl From<PrivateError> for PublicError {
    fn from(err: PrivateError) -> PublicError {
        /* ... */
    }
}
```

`pub(crate)` 是另一个移除公开 API 中实现细节的好工具。它允许条目在其自身模块之外、但同一 crate 之内被使用。

# 可预测性

## 智能指针不添加固有方法（C-SMART-PTR）

例如，这就是 `Box::into_raw` 函数之所以那样定义的原因。

```

impl<T> Box<T> where T: ?Sized {
    fn into_raw(b: Box<T>) -> *mut T { /* ... */ }
}

let boxed_str: Box<str> = /* ... */;
let ptr = Box::into_raw(boxed_str);
```

如果改为把它定义为固有方法，那么在调用处就会令人困惑：被调用的到底是 `Box<T>` 上的方法，还是 `T` 上的方法。

```

impl<T> Box<T> where T: ?Sized {
    // 不要这样做。
    fn into_raw(self) -> *mut T { /* ... */ }
}

let boxed_str: Box<str> = /* ... */;

// 这是通过智能指针的 Deref impl 访问到的 str 上的方法。
boxed_str.chars()

// 这是 Box<str> 上的方法……？
boxed_str.into_raw()
```

## 转换定义在涉及的最具体类型上（C-CONV-SPECIFIC）

有疑问时，优先用 `to_`／`as_`／`into_` 而不是 `from_`，因为它们用起来更顺手（而且能与其他方法链式组合）。

对于两种类型之间的许多转换，其中一种明显更「具体」：它提供了另一种类型所没有的某种不变量或解释。例如 `str` 比 `&[u8]` 更具体，因为它是 UTF-8 编码的字节序列。

转换应当定义在涉及的类型中更具体的那个上。因此 `str` 同时提供 `as_bytes` 方法和 `from_utf8` 构造函数，用于与 `&[u8]` 值互相转换。除了符合直觉，这一约定还避免用无尽的转换方法污染 `&[u8]` 这类具体类型。

## 有明确接收者的函数是方法（C-METHOD）

对于任何明显与某一特定类型相关联的操作，优先用

```

impl Foo {
    pub fn frob(&self, w: widget) { /* ... */ }
}
```

而不是

```

pub fn frob(foo: &Foo, w: widget) { /* ... */ }
```

方法相比函数有诸多优势：

- 使用它们无需导入或限定：你只需要一个合适类型的值。
- 调用时会执行自动借用（包括可变借用）。
- 它们让「我可以用类型 T 的值做什么」这个问题易于回答（尤其是在使用 rustdoc 时）。
- 它们提供 self 记法，更简洁，而且常常更清晰地传达所有权的区别。

## 函数不取输出参数（C-NO-OUT）

对于返回多个 `Bar` 值，优先用

```

fn foo() -> (Bar, Bar)
```

而不是

```

fn foo(output: &mut Bar) -> Bar
```

元组和 struct 这类复合返回类型的编译是高效的，不需要堆分配。如果函数需要返回多个值，应当通过这些类型来返回。

主要的例外：有时函数的本意是修改调用方已经拥有的数据，例如为了复用缓冲区：

```

fn read(&mut self, buf: &mut [u8]) -> io::Result<usize>
```

## 运算符重载不出人意料（C-OVERLOAD）

对于有内建语法的运算符（`*`、`|` 等），可以通过实现 `std::ops` 中的 trait 来为类型提供。这些运算符带有很强的预期：只为与乘法有某种相似性的操作实现 `Mul`（并且具备期望的性质，例如结合律），其他 trait 同理。

## 只有智能指针实现 Deref 和 DerefMut（C-DEREF）

`Deref` trait 在许多场合被编译器隐式使用，并与方法解析相互作用。相关规则是专门为适配智能指针而设计的，所以这些 trait 只应为该目的使用。

### 标准库中的示例

- `Box<T>`
- `String` 是指向 `str` 的智能指针
- `Rc<T>`
- `Arc<T>`
- `Cow<'a, T>`

## 构造函数是静态的固有方法（C-CTOR）

在 Rust 中，「构造函数」只是一种约定。围绕构造函数命名有多种约定，而且区别往往很微妙。

最基本形式的构造函数是一个不带参数的 `new` 方法。

```

impl<T> Example<T> {
    pub fn new() -> Example<T> { /* ... */ }
}
```

构造函数是其所构造类型的静态（无 self）固有方法。结合完整导入类型名的做法，这一约定带来信息充分而简洁的构造写法：

```

use example::Example;

// 构造一个新的 Example。
let ex = Example::new();
```

`new` 这个名字一般应用于实例化类型的主要方法。有时它不带参数，如上例所示。有时它确实带参数，例如 `Box::new` 传入要放入 `Box` 的值。

有些类型的构造函数——最显著的是 I/O 资源类型——对其构造函数使用不同的命名约定，例如 `File::open`、`Mmap::open`、`TcpStream::connect` 和 `UdpSocket::bind`。这些情况下，名称按该领域的习惯来选择。

通常构造一个类型有多种方式。这种情况下，次要构造函数常以 `_with_foo` 为后缀，例如 `Mmap::open_with_offset`。不过如果你的类型有大量构造选项，考虑改用构建器模式（C-BUILDER）。

有些构造函数是「转换构造函数」，即从另一种类型的既有值创建新类型的方法。它们通常以 `from_` 开头命名，例如 `std::io::Error::from_raw_os_error`。但也注意 `From` trait（C-CONV-TRAITS），两者颇为相似。以 `from_` 为前缀的转换构造函数与 `From<T>` impl 之间有三点区别。

- `from_` 构造函数可以是不安全的；`From` impl 不能。一个例子是 `Box::from_raw`。
- `from_` 构造函数可以接受额外参数，以消除源数据含义的歧义，例如 `u64::from_str_radix`。
- 只有当源数据类型足以确定输出数据类型的编码时，`From` impl 才是合适的。当输入只是一堆比特时（如 `u64::from_be` 或 `String::from_utf8`），转换构造函数名才能标识它们的含义。

注意，类型同时实现 `Default` 和 `new` 构造函数是常见且符合期望的。对于两者都有的类型，它们的行为应当一致。其中一个可以基于另一个来实现。

### 标准库中的示例

- `std::io::Error::new` 是 IO 错误常用的构造函数。
- `std::io::Error::from_raw_os_error` 是基于从操作系统收到的错误代码的转换构造函数。
- `Box::new` 创建一个新的容器类型，接受单个参数。
- `File::open` 打开一个文件资源。
- `Mmap::open_with_offset` 打开一个内存映射文件，带额外选项。

# 灵活性

## 函数暴露中间结果以避免重复工作（C-INTERMEDIATE）

许多回答某个问题的函数，同时也会算出与之相关的有趣数据。如果这些数据可能对调用方有价值，考虑在 API 中暴露它。

### 标准库中的示例

- `Vec::binary_search` 返回的既不是「是否找到」的 bool，也不是「可能找到处的下标」的 `Option<usize>`。它返回的是：若找到则给出下标信息，若未找到则同时给出该值需要插入的位置下标。
- `String::from_utf8` 在输入字节不是 UTF-8 时可能失败。在错误情形下，它返回一个中间结果：既暴露输入作为有效 UTF-8 的字节偏移上限，又把输入字节的所有权交还。
- `HashMap::insert` 返回一个 `Option<T>`，给出该键先前存在的值（若有）。对于想取回该值的用户，由 insert 操作直接返回它，能免去用户再做一次哈希表查找。

## 由调用方决定在何处复制和放置数据（C-CALLER-CONTROL）

如果函数需要某个参数的所有权，它就应当取得该参数的所有权，而不是借用该参数再克隆。

```

// 优先这样：
fn foo(b: Bar) {
    /* 直接把 b 当作拥有值使用 */
}

// 而不是这样：
fn foo(b: &Bar) {
    let b = b.clone();
    /* 克隆之后把 b 当作拥有值使用 */
}
```

如果函数不需要某个参数的所有权，它就应当取该参数的共享借用或独占借用，而不是取得所有权再丢弃。

```

// 优先这样：
fn foo(b: &Bar) {
    /* 把 b 当作借用值使用 */
}

// 而不是这样：
fn foo(b: Bar) {
    /* 把 b 当作借用值使用，它会在函数返回前被隐式丢弃 */
}
```

只有在绝对需要时，才应把 `Copy` trait 用作约束，而不应把它当作「复制很廉价」的信号。

## 函数通过使用泛型来最小化对参数的假设（C-GENERIC）

函数对其输入做的假设越少，它适用的范围就越广。

如果函数只需要遍历数据，优先用

```

fn foo<I: IntoIterator<Item = i64>>(iter: I) { /* ... */ }
```

而不是以下任何一种

```

fn foo(c: &[i64]) { /* ... */ }
fn foo(c: &Vec<i64>) { /* ... */ }
fn foo(c: &SomeOtherCollection<i64>) { /* ... */ }
```

更一般地说，考虑用泛型来精确表达函数需要对其参数做出的假设。

### 泛型的优势

- **可复用性**。泛型函数可以适用于开放的一组类型，同时为这些类型必须提供的能力给出清晰契约。
- **静态派发与优化**。泛型函数的每次使用都会针对实现 trait 约束的具体类型进行特化（「单态化」），这意味着：(1) trait 方法的调用是静态的、对实现的直接调用；(2) 编译器可以内联并进一步优化这些调用。
- **内联布局**。如果一个 struct 和 enum 类型对某个类型参数 `T` 是泛型的，那么 `T` 类型的值会以内联方式布局在 struct／enum 中，没有任何间接层。
- **推断**。由于泛型函数的类型参数通常可以被推断，泛型函数有助于在本来需要显式转换或其他方法调用的代码中减少冗长。
- **精确的类型**。由于泛型为「实现某个 trait 的具体类型」命了名，就有可能精确表达「要求或产生那个确切类型」的地方。例如 `fn binary<T: Trait>(x: T, y: T) -> T` 保证消耗并产生完全相同类型 `T` 的元素；它无法用两个都实现了 `Trait` 但类型不同的参数调用。

### 泛型的劣势

- **代码体积**。特化泛型函数意味着函数体会被重复。代码体积的增加必须与静态派发的性能收益相权衡。
- **同质类型**。「精确的类型」这枚硬币的另一面是：如果 `T` 是类型参数，它代表单一的实际类型。所以例如 `Vec<T>` 包含单一具体类型的元素（而且向量的表示确实特化为将它们内联布局）。有时异构集合是有用的；参见 trait object。
- **签名冗长**。大量使用泛型会让函数签名更难阅读和理解。

### 标准库中的示例

- `std::fs::File::open` 接受泛型类型 `AsRef<Path>` 的参数。这允许方便地从字符串字面量 `"f.txt"`、`Path`、`OsString` 以及其他几种类型打开文件。

## 若 trait 可能作为 trait object 使用，则它是对象安全的（C-OBJECT）

trait object 有一些重要限制：通过 trait object 调用的方法不能使用泛型，除接收者位置外也不能使用 `Self`。

设计 trait 时，要尽早决定该 trait 将作为 object 使用，还是作为泛型的约束使用。

如果 trait 意在作为 object 使用，其方法应接受并返回 trait object，而不是使用泛型。

可以用 `where Self: Sized` 子句把特定方法从 trait 的 object 中排除。下面的 trait 由于那个泛型方法而不是对象安全的。

```

trait MyTrait {
    fn object_safe(&self, i: i32);

    fn not_object_safe<T>(&self, t: T);
}
```

给该泛型方法加上 `Self: Sized` 的要求即可把它从 trait object 中排除，使该 trait 成为对象安全的。

```

trait MyTrait {
    fn object_safe(&self, i: i32);

    fn not_object_safe<T>(&self, t: T) where Self: Sized;
}
```

### trait object 的优势

- **异构性**。当你需要它时，你就真的需要它。
- **代码体积**。与泛型不同，trait object 不会生成特化（单态化）的代码版本，这可以大幅减少代码体积。

### trait object 的劣势

- **不能用泛型方法**。trait object 目前无法提供泛型方法。
- **动态派发与胖指针**。trait object 本质涉及间接层和 vtable 派发，会带来性能开销。
- **没有 Self**。除方法接收者参数外，trait object 上的方法不能使用 `Self` 类型。

### 标准库中的示例

- `io::Read` 和 `io::Write` trait 常作为 object 使用。
- `Iterator` trait 有几个泛型方法标注了 `where Self: Sized`，以保留把 `Iterator` 作为 object 使用的能力。

# 类型安全

## newtype 提供静态区分（C-NEWTYPE）

newtype 可以在静态层面区分底层类型的不同解释。

例如，`f64` 值既可以用来表示以英里为单位的量，也可以表示以千米为单位的量。借助 newtype，我们可以跟踪预期的解释：

```

struct Miles(pub f64);
struct Kilometers(pub f64);

impl Miles {
    fn to_kilometers(self) -> Kilometers { /* ... */ }
}
impl Kilometers {
    fn to_miles(self) -> Miles { /* ... */ }
}
```

一旦把这两个类型分开，我们就可以在静态层面确保不会把它们混淆。例如函数

```

fn are_we_there_yet(distance_travelled: Miles) -> bool { /* ... */ }
```

不可能被意外地用 `Kilometers` 值调用。编译器会提醒我们执行转换，从而避免某些灾难性的 bug。

## 参数通过类型传达含义，而不是 bool 或 Option（C-CUSTOM-TYPE）

优先用

```

let w = Widget::new(Small, Round)
```

而不是

```

let w = Widget::new(true, false)
```

像 `bool`、`u8` 和 `Option` 这样的核心类型有许多可能的解释。

使用有明确意图的类型（无论是 enum、struct 还是元组）来传达解释和不变量。在上例中，不看参数名就看不出 `true` 和 `false` 在传达什么，而 `Small` 和 `Round` 更具提示性。

使用自定义类型也使日后扩展选项更容易，例如添加一个 `ExtraLarge` 变体。

参见 newtype 模式（C-NEWTYPE），了解一种零成本地为既有类型包上可区分名称的做法。

## 一组标志的类型是 bitflags 而不是 enum（C-BITFLAG）

Rust 支持显式指定判别值的 enum 类型：

```

enum Color {
    Red = 0xff0000,
    Green = 0x00ff00,
    Blue = 0x0000ff,
}
```

当 enum 类型需要序列化为与某些其他系统／语言兼容的整数值时，自定义判别值很有用。它们支持「类型安全」的 API：函数接受 `Color` 而不是整数，就能保证拿到格式良好的输入，即使它之后把这些输入当作整数看待。

enum 允许 API 从众多选项中精确地要求某一个。而有时 API 的输入是「一组标志的存在或缺失」。在 C 代码中，这常通过让每个标志对应特定的位来实现，从而允许单个整数表示比如 32 或 64 个标志。Rust 的 bitflags crate 提供了这种模式的类型安全表示。

```
use bitflags::bitflags;

bitflags! {
    struct Flags: u32 {
        const FLAG_A = 0b00000001;
        const FLAG_B = 0b00000010;
        const FLAG_C = 0b00000100;
    }
}

fn f(settings: Flags) {
    if settings.contains(Flags::FLAG_A) {
        println!("doing thing A");
    }
    if settings.contains(Flags::FLAG_B) {
        println!("doing thing B");
    }
    if settings.contains(Flags::FLAG_C) {
        println!("doing thing C");
    }
}

fn main() {
    f(Flags::FLAG_A | Flags::FLAG_C);
}
```

## 构建器支持构造复杂值（C-BUILDER）

有些数据结构构造起来很复杂，因为它们的构造需要：

- 大量输入
- 复合数据（例如切片）
- 可选的配置数据
- 在多种风格之间选择

这很容易导致出现大量各带许多参数的、彼此不同的构造函数。

如果 `T` 就是这样的数据结构，考虑引入一个 `T` 构建器：

- 引入一个独立的数据类型 `TBuilder`，用于逐步配置 `T` 值。可能的话选一个更好的名字：例如 `Command` 是子进程的构建器，`Url` 可以从一个 `ParseOptions` 创建。
- 构建器的构造函数应只把构造 `T` 所需的数据作为参数。
- 构建器应提供一套便捷的配置方法，包括逐步设置复合输入（如切片）。这些方法应返回 self 以支持链式调用。
- 构建器应提供一个或多个「终止」方法，用来真正构建出 `T`。

当构建 `T` 涉及副作用（例如生成一个任务或启动一个进程）时，构建器模式尤其合适。

在 Rust 中，构建器模式有两种变体，区别在于对所有权处理方式的不同，如下所述。

### 不消耗的构建器（首选）

某些情况下，构造最终的 `T` 并不需要消耗构建器本身。`std::process::Command` 上的下面这个变体就是一个例子：

```

// 注意：真正的 Command API 并不使用拥有的 String；
// 这是简化版本。

pub struct Command {
    program: String,
    args: Vec<String>,
    cwd: Option<String>,
    // 等等
}

impl Command {
    pub fn new(program: String) -> Command {
        Command {
            program: program,
            args: Vec::new(),
            cwd: None,
        }
    }

    /// 添加一个要传给程序的参数。
    pub fn arg(&mut self, arg: String) -> &mut Command {
        self.args.push(arg);
        self
    }

    /// 添加多个要传给程序的参数。
    pub fn args(&mut self, args: &[String]) -> &mut Command {
        self.args.extend_from_slice(args);
        self
    }

    /// 设置子进程的工作目录。
    pub fn current_dir(&mut self, dir: String) -> &mut Command {
        self.cwd = Some(dir);
        self
    }

    /// 把命令作为子进程执行，并返回该子进程。
    pub fn spawn(&self) -> io::Result<Child> {
        /* ... */
    }
}
```

注意 `spawn` 方法——它真正使用构建器配置来生成进程——按共享引用接受构建器。这是可能的，因为生成进程并不需要配置数据的所有权。

由于终止方法 `spawn` 只需要一个引用，各配置方法接受并返回 `self` 的可变借用。

#### 好处

通过全程使用借用，`Command` 既能方便地用于一行式构造，也能用于更复杂的构造：

```

// 一行式
Command::new("/bin/cat").arg("file.txt").spawn();

// 复杂配置
let mut cmd = Command::new("/bin/ls");
if size_sorted {
    cmd.arg("-S");
}
cmd.arg(".");
cmd.spawn();
```

### 消耗的构建器

有时构建器在构造最终类型 `T` 时必须转移所有权，这意味着终止方法必须接受 `self` 而不是 `&self`。

```

impl TaskBuilder {
    /// 给待创建的任务命名。
    pub fn named(mut self, name: String) -> TaskBuilder {
        self.name = Some(name);
        self
    }

    /// 重定向任务本地的 stdout。
    pub fn stdout(mut self, stdout: Box<io::Write + Send>) -> TaskBuilder {
        self.stdout = Some(stdout);
        self
    }

    /// 创建并执行一个新的子任务。
    pub fn spawn<F>(self, f: F) where F: FnOnce() + Send {
        /* ... */
    }
}
```

这里，`stdout` 配置涉及传递一个 `io::Write` 的所有权，它必须在构造时（在 `spawn` 中）转移给任务。

当构建器的终止方法需要所有权时，存在一个基本的权衡：

- 如果其他构建器方法接受／返回拥有的 self，一行式配置继续好用，但复杂配置就不那么方便了。

按照「让简单的事简单、让困难的事成为可能」这一原则，消耗式构建器的所有构建器方法都应接受并返回拥有的 self。这样客户端代码就如下所示：

```

// 一行式
TaskBuilder::new("my_task").spawn(|| { /* ... */ });

// 复杂配置
let mut task = TaskBuilder::new();
task = task.named("my_task_2"); // 必须重新赋值以保留所有权
if reroute {
    task = task.stdout(mywriter);
}
task.spawn(|| { /* ... */ });
```

一行式仍与之前一样好用，因为所有权在各构建器方法之间逐步传递，直到被 `spawn` 消耗。而复杂配置则更冗长：每一步都需要重新赋值构建器。

# 可靠性

## 函数校验其参数（C-VALIDATE）

Rust API 一般不遵循健壮性原则：「发送时保守，接收时宽容」。

相反，Rust 代码应在可行时强制保证输入的有效性。

强制性可通过以下机制实现（按偏好顺序排列）。

### 静态强制

选择一个能排除坏输入的参数类型。

例如优先用

```

fn foo(a: Ascii) { /* ... */ }
```

而不是

```

fn foo(a: u8) { /* ... */ }
```

其中 `Ascii` 是包裹 `u8` 的包装类型，保证最高位为零；关于创建类型安全包装类型的更多细节，参见 newtype 模式（C-NEWTYPE）。

静态强制通常只带来很少的运行时开销：它把开销推到了边界处（例如当 `u8` 首次被转换为 `Ascii` 时）。它还能在编译期早期捕获 bug，而不是靠运行时失败。

另一方面，有些性质很难或无法用类型表达。

### 动态强制

在处理输入时校验它（必要时也可以提前校验）。动态检查通常比静态检查更容易实现，但有若干缺点：

- 运行时开销（除非检查可以作为处理输入的一部分完成）。
- bug 检测被延迟。
- 引入失败情形，无论是通过 `panic!` 还是 `Result`／`Option` 类型，这些都需要客户端代码处理。

#### 用 debug_assert! 做动态强制

与动态强制相同，但可以轻松地为生产构建关闭开销大的检查。

#### 带选择性退出的动态强制

与动态强制相同，但额外提供退出检查的兄弟函数。

约定是用 `_unchecked` 之类后缀标记这些退出函数，或把它们放在 `raw` 子模块中。

在以下情形中可以审慎使用未检查的函数：(1) 性能要求避免检查；(2) 客户端在其他方面确信输入有效。

## 析构函数永不失败（C-DTOR-FAIL）

析构函数会在 panic 展开过程中执行，在这种上下文中，失败的析构函数会导致程序中止。

不要在析构函数中失败，而应提供一个单独的方法来检查能否干净地拆卸，例如返回 `Result` 以报告问题的 `close` 方法。如果没有调用该 `close` 方法，`Drop` 实现应执行拆卸，并忽略或记录／追踪它产生的任何错误。

## 可能阻塞的析构函数提供替代方案（C-DTOR-BLOCK）

同样地，析构函数不应调用阻塞操作，那会让调试变得困难得多。再次考虑：提供一个单独的方法来为「不会失败、不会阻塞的拆卸」做准备。

# 可调试性

## 所有公开类型实现 Debug（C-DEBUG）

如果有例外，那也是罕见的。

## Debug 的表示从不为空（C-DEBUG-NONEMPTY）

即使对概念上空的值，`Debug` 的表示也绝不应为空。

```

let empty_str = "";
assert_eq!(format!("{:?}", empty_str), "\"\"");

let empty_vec = Vec::<bool>::new();
assert_eq!(format!("{:?}", empty_vec), "[]");
```

# 面向未来

## sealed trait 防止下游实现（C-SEALED）

有些 trait 只意在定义它们的 crate 内部实现。这种情况下，我们可以通过 sealed trait 模式，保留以非破坏性方式修改该 trait 的能力。

```

/// 这个 trait 是 sealed 的，无法为当前 crate 之外的类型实现。
pub trait TheTrait: private::Sealed {
    // 允许用户调用的零个或多个方法。
    fn ...();

    // 零个或多个私有方法，不允许用户调用。
    #[doc(hidden)]
    fn ...();
}

// 为某些类型实现。
impl TheTrait for usize {
    /* ... */
}

mod private {
    pub trait Sealed {}

    // 为那些相同的类型实现，但不为其他类型实现。
    impl Sealed for usize {}
}
```

下游 crate 无法命名那个空的私有 `Sealed` 超 trait，因此我们得到保证：`Sealed`（因而 `TheTrait`）的实现只存在于当前 crate 中。我们可以自由地在非破坏性版本中给 `TheTrait` 添加方法，即使对未 sealed 的 trait 而言那通常会是破坏性变更。我们也可以自由地修改没有公开文档的方法签名。

注意，从 sealed trait 中移除公开方法或修改公开方法的签名仍然是破坏性变更。

为了避免用户徒劳地尝试实现该 trait，应在 rustdoc 中记录：该 trait 是 sealed 的，不意在当前 crate 之外实现。

### 示例

- `serde_json::value::Index`
- `byteorder::ByteOrder`

## struct 使用私有字段（C-STRUCT-PRIVATE）

把字段设为公开是一个很强的承诺：它固定了一种表示选择，并且使该类型无法对字段内容提供任何校验或维护任何不变量，因为客户端可以随意修改它。

公开字段最适合 C 风格的 struct 类型：复合的、被动的数据结构。否则，考虑提供 getter／setter 方法并隐藏字段。

## newtype 封装实现细节（C-NEWTYPE-HIDE）

newtype 可以用来隐藏表示细节，同时对客户端做出精确的承诺。

例如，考虑一个返回复合迭代器类型的函数 `my_transform`。

```

use std::iter::{Enumerate, Skip};

pub fn my_transform<I: Iterator>(input: I) -> Enumerate<Skip<I>> {
    input.skip(3).enumerate()
}
```

我们希望把该类型对客户端隐藏起来，让客户端看到的返回类型大致是 `Iterator<Item = (usize, T)>`。可以用 newtype 模式做到：

```

use std::iter::{Enumerate, Skip};

pub struct MyTransformResult<I>(Enumerate<Skip<I>>);

impl<I: Iterator> Iterator for MyTransformResult<I> {
    type Item = (usize, I::Item);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

pub fn my_transform<I: Iterator>(input: I) -> MyTransformResult<I> {
    MyTransformResult(input.skip(3).enumerate())
}
```

除简化签名之外，这种 newtype 用法还让我们对客户端承诺更少。客户端不知道结果迭代器是如何构造或表示的，这意味着将来可以在不破坏客户端代码的前提下改变表示。

Rust 1.26 还引入了 impl Trait 特性，它比 newtype 模式更简洁，但有一些额外权衡，即在 impl Trait 下你能表达的东西有限。例如，返回一个同时实现 `Debug` 或 `Clone`、或这些迭代器扩展 trait 某种组合的迭代器，可能会很麻烦。总之，作为返回类型的 impl Trait 对内部 API 大概很好，甚至可能适合公开 API，但大概并非所有情况都适用。详见 Edition Guide 中「impl Trait for returning complex types with ease」一节。

```

pub fn my_transform<I: Iterator>(input: I) -> impl Iterator<Item = (usize, I::Item)> {
    input.skip(3).enumerate()
}
```

## 数据结构不重复派生 trait 约束（C-STRUCT-BOUNDS）

泛型数据结构不应使用可以被派生出来的 trait 约束，也不应使用不增加语义价值的约束。`derive` 属性中的每个 trait 会展开成独立的 impl 块，只对实现了该 trait 的泛型参数适用。

```

// 优先这样：
#[derive(Clone, Debug, PartialEq)]
struct Good<T> { /* ... */ }

// 而不是这样：
#[derive(Clone, Debug, PartialEq)]
struct Bad<T: Clone + Debug + PartialEq> { /* ... */ }
```

把派生出的 trait 在 `Bad` 上再写成约束是多余的，而且是向后兼容性的隐患。为说明这一点，考虑在上例的结构上派生 `PartialOrd`：

```

// 非破坏性变更：
#[derive(Clone, Debug, PartialEq, PartialOrd)]
struct Good<T> { /* ... */ }

// 破坏性变更：
#[derive(Clone, Debug, PartialEq, PartialOrd)]
struct Bad<T: Clone + Debug + PartialEq + PartialOrd> { /* ... */ }
```

一般而言，给数据结构添加 trait 约束是破坏性变更，因为该结构的每一位使用者都需要开始满足这个额外约束。而用 `derive` 属性从标准库派生更多 trait 不是破坏性变更。

以下 trait 绝不应用作数据结构上的约束：

- `Clone`
- `PartialEq`
- `PartialOrd`
- `Debug`
- `Display`
- `Default`
- `Error`
- `Serialize`
- `Deserialize`
- `DeserializeOwned`

还有一些其他不可派生的 trait 约束处于灰色地带，它们并非结构定义严格要求，例如 `Read` 或 `Write`。它们在定义中可能更好地传达该类型的预期行为，但也会限制未来的可扩展性。在数据结构上包含语义上有用的 trait 约束，仍然比把可派生的 trait 作为约束问题更小。

### 例外

有三种例外，必须给结构加 trait 约束：

- 该数据结构引用了 trait 上的关联类型。
- 该约束是 `?Sized`。
- 该数据结构有一个需要 trait 约束的 `Drop` impl。Rust 目前要求 `Drop` impl 上的所有 trait 约束也出现在数据结构上。

### 标准库中的示例

- `std::borrow::Cow` 引用了 `Borrow` trait 上的关联类型。
- `std::boxed::Box` 退出隐式的 `Sized` 约束。
- `std::io::BufWriter` 在其 `Drop` impl 中要求一个 trait 约束。

# 必要性

## 稳定 crate 的公开依赖是稳定的（C-STABLE）

一个 crate 只有在它所有公开依赖都稳定的前提下才能是稳定的（>=1.0.0）。

公开依赖是指其类型被用于当前 crate 公开 API 的 crate。

```

pub fn do_my_thing(arg: other_crate::TheirThing) { /* ... */ }
```

包含这个函数的 crate 不可能稳定，除非 `other_crate` 也稳定。

要小心，因为公开依赖可能从意外的地方溜进来。

```

pub struct Error {
    private: ErrorImpl,
}

enum ErrorImpl {
    Io(io::Error),
    // 应该没问题，即使 other_crate 不稳定，
    // 因为 ErrorImpl 是私有的。
    Dep(other_crate::Error),
}

// 糟了！这把 other_crate 放进了当前 crate
// 的公开 API。
impl From<other_crate::Error> for Error {
    fn from(err: other_crate::Error) -> Self {
        Error { private: ErrorImpl::Dep(err) }
    }
}
```

## crate 及其依赖使用宽松许可（C-PERMISSIVE）

Rust 项目产出的软件采用双重许可，可选择 MIT 或 Apache 2.0 许可。对于只需要与 Rust 生态最大限度兼容的 crate，建议按本文所述方式同样处理。下文还介绍了其他选项。

这些 API 指南不提供 Rust 许可的详细说明，但 Rust FAQ 中有一点简要说明。这些指南关注的是与 Rust 的互操作性问题，并不全面覆盖许可选项。

要为你的项目应用 Rust 许可，在 Cargo.toml 中定义 `license` 字段：

```
[package]
name = "..."
version = "..."
authors = ["..."]
license = "MIT OR Apache-2.0"
```

然后在仓库根目录添加 LICENSE-APACHE 和 LICENSE-MIT 文件，包含许可文本（例如可以从 choosealicense.com 获取 Apache-2.0 和 MIT 的文本）。

并在 README.md 的末尾加上：

```
## License

Licensed under either of

 * Apache License, Version 2.0
   ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
 * MIT license
   ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
```

除了 MIT／Apache-2.0 双重许可，Rust crate 作者另一种常见的许可做法是采用单一的宽松许可，例如 MIT 或 BSD。这种许可方案也与 Rust 的完全兼容，因为它施加的是 Rust 的 MIT 许可那套最小限制。

希望与 Rust 在许可上完全兼容的 crate，不建议只选 Apache 许可。Apache 许可虽然是宽松许可，却施加了超出 MIT 和 BSD 许可的限制，可能在某些场景下阻碍或阻止它们被使用，所以仅用 Apache 的软件在某些情形下无法使用，而 Rust 运行时栈的大部分却可以。

crate 依赖的许可会影响该 crate 自身分发时的限制，所以宽松许可的 crate 一般应只依赖宽松许可的 crate。

# 外部链接

- RFC 199 - 所有权命名约定
- RFC 344 - 命名约定
- RFC 430 - 命名约定
- RFC 505 - 文档约定
- RFC 1574 - 文档约定
- RFC 1687 - crate 级文档
- Elegant Library APIs in Rust
- Rust Design Patterns