<!-- Copyright (c) Microsoft Corporation. Licensed under the MIT license. -->

# FFI 指南

> 本节译自 Microsoft《Pragmatic Rust Guidelines》之 FFI Guidelines。

## 在 FFI 库之间隔离 DLL 状态（M-ISOLATE-DLL-STATE） { #M-ISOLATE-DLL-STATE }

<why>跨 DLL 边界的数据完整性与有定义的行为。</why>

当在一个应用中加载多个基于 Rust 的动态库（DLL）时，你只能在它们之间共享“可移植”（portable）的状态。同样，在编写这类库时，你也只能接受或提供来自外部 DLL 的“可移植”数据。

这里的“可移植”是指无论其来源如何，处理起来都安全且一致的数据。按定义，它是 FFI 安全类型的一个子集。一个类型是可移植的，当且仅当它是 `#[repr(C)]`（或类似的有明确定义）的，**并且**满足以下全部条件：

- 它不得与任何 `static` 或线程局部（thread local）变量发生任何交互。
- 它不得与任何 `TypeId` 发生任何交互。
- 它不得包含任何指向非可移植数据的值、指针或引用（指向非可移植数据内部的可移植数据是允许的，例如共享一个对 `Box` 中 ASCII 字符串的引用）。

“交互”指任何计算上的关系，因此也涉及该类型的使用方式。在 DLL 之间传递一个 `u128` 是没问题的，但用它来交换一个被 transmute 的 `TypeId` 就不行。

根本问题在于：Rust 编译器把每个 DLL 当作一份全新的编译产物，类似于一个独立应用。这意味着每个 DLL：

- 有自己的一套 `static` 和线程局部变量；
- 任何 `#[repr(Rust)]` 类型（默认）的类型布局在不同编译之间可能不同；
- 有自己的一套唯一类型 ID，与其他 DLL 都不同。

特别地，这会影响：

- ⚠️ 任何已分配（allocated）的实例，例如 `String`、`Vec<u8>`、`Box<Foo>` 等；
- ⚠️ 任何依赖其他静态变量的库，例如 `tokio`、`log`；
- ⚠️ 任何非 `#[repr(C)]` 的结构体；
- ⚠️ 任何依赖一致 `TypeId` 的数据结构。

在实践中，在库之间传递上述任何内容都会导致数据丢失、状态损坏，并且通常导致未定义行为（UB）。

请特别注意，这也可能适用于在 FFI 边界上不可见的类型和方法：

```rust,ignore
/// A method in DLL1 that wants to use a common service from DLL2
#[ffi_function]
fn use_common_service(common: &CommonService) {
    // This has at least two issues:
    // - `CommonService`, or ANY type nested deep within might have
    //   a different type layout in DLL2, leading to immediate
    //   undefined behavior (UB) ⚠️
    // - `do_work()` here looks like it will be invoked in DLL2, but
    //   the code executed will actually come from DLL1. This means that
    //   `do_work()` invoked here will see a data structure coming from
    //   DLL2, but will use statics from DLL1 ⚠️
    common.do_work();
}
```

## 业务逻辑属于核心 crate，FFI 只做翻译（M-FFI-TRANSLATES） { #M-FFI-TRANSLATES }

<why>最大化安全代码并保持清晰的关注点分离。</why>

当使用 Rust 创建 FFI 库时，核心**业务逻辑** crate `foo` 与胶水 crate `foo-ffi` 之间应当有清晰的关注点分离。

任何业务功能都属于核心 crate，并应当以地道的、安全的、可测试的 Rust 来表达。FFI crate 的存在只是为了在原生 Rust 构造与 C 构造之间做转换，核心 crate 绝不能沾染互操作方面的关注点，即使这意味着要重复并稍作调整类型和函数签名。例如，核心 crate `foo` 中有如下类型：

```rust,ignore
pub struct Message {
    destination: [u8; 8],
    data: Vec<u8>,
}

impl Message {
    pub fn new(destination: [u8; 8], data: Vec<u8>) -> Self { /* ... */ }
    pub fn transmit(&self) -> Result<(), TransmitError> { /* ... */ }
}
```

合理的关注点分离可能会把构造和传输合并成 `foo-ffi` 中的单个 FFI 入口点：

```rust,ignore
#[no_mangle]
pub unsafe extern "C" fn transmit_message(
    destination: *const [u8; 8],
    data: *const u8,
    data_len: usize,
) -> u8 {
    let data = std::slice::from_raw_parts(data, data_len).to_vec();
    match Message::new(*destination, data).transmit() {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
```

然而，把 FFI 的要求泄漏到 `foo` 本身则是不恰当的：所有权、数据模型和签名无法在这两个世界之间无缝转换。跳过干净拆分所**节省**的任何时间，都会在日后的重构中成倍地偿还。

```rust
#[repr(C)]
pub struct Message {
    pub destination: [u8; 8],
    pub data_ptr: *mut u8,
    pub data_len: usize,
    pub data_cap: usize,
}
```

## FFI crate 遵循既定的命名惯例（M-FFI-NAMING） { #M-FFI-NAMING }

<why>让各项目中的 crate 角色一看便知。</why>

用于 FFI 的 crate 应遵循既定的命名惯例：

- `-sys`：用于定义“调用已有（C 风格）库”的条目的 crate；
- `-ffi`：用于定义“供已有应用调用”的（C 风格）条目的 crate。

这一方案有一些细微变体（例如当先前的 `-sys` crate 被废弃后使用 `-sys2`，以及使用 `-` 还是 `_`），但总体而言，`-ffi` 明确表示“导出”库，而 `-sys` 表示“导入”库。
