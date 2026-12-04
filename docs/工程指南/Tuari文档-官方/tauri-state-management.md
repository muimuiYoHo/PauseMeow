<!-- State Management / 状态管理 -->
<!-- 来源: https://v2.tauri.app/develop/state-management/ -->
<!-- 官方中文站尚未提供此页译文，本文件为补充译文。 -->

# 状态管理

在 Tauri 应用中，你经常需要跟踪应用的当前状态，或管理与状态相关联的对象的生命周期。Tauri 提供了用 Manager API 管理应用状态的简便方式，并在命令被调用时读取状态。

一个简单的例子：

```
use tauri::{Builder, Manager};

struct AppData {
  welcome_message: &'static str,
}

fn main() {
  Builder::default()
    .setup(|app| {
      app.manage(AppData {
        welcome_message: "Welcome to Tauri!",
      });
      Ok(())
    })
    .run(tauri::generate_context!())
    .unwrap();
}
```

之后你可以在任何实现了 Manager trait 的类型上访问状态，例如 App 实例：

```
let data = app.state::<AppData>();
```

更多信息（包括在命令中访问状态）见「访问状态」一节。

## 可变性

在 Rust 中，你不能直接修改在多线程之间共享的值，也不能直接修改所有权由共享指针（例如 Arc，或 Tauri 的 State）控制的值。这样做可能导致数据竞争（例如两次写入同时发生）。

为了绕开这个限制，可以使用「内部可变性」这一概念。例如，用标准库的 Mutex 包裹你的状态。这样你可以在需要修改时锁定该值，完成后再解锁。

```
use std::sync::Mutex;
use tauri::{Builder, Manager};

#[derive(Default)]
struct AppState {
  counter: u32,
}

fn main() {
  Builder::default()
    .setup(|app| {
      app.manage(Mutex::new(AppState::default()));
      Ok(())
    })
    .run(tauri::generate_context!())
    .unwrap();
}
```

现在通过锁定互斥锁即可修改状态：

```
let state = app.state::<Mutex<AppState>>();

// 锁定互斥锁以获得可变访问权限：
let mut state = state.lock().unwrap();

// 修改状态：
state.counter += 1;
```

在作用域结束时，也就是 MutexGuard 被丢弃时，互斥锁会自动解锁，应用的其他部分于是可以访问并修改其中的数据。

### 何时使用异步互斥锁

引用 Tokio 文档的说法，通常用标准库的 `Mutex` 而不是 Tokio 这类异步互斥锁是完全可以的：

> 与流行的看法相反，在异步代码中使用标准库的普通 `Mutex` 是可以的，而且往往更受青睐……异步互斥锁的主要用例是为 IO 资源（例如数据库连接）提供共享的可变访问。

建议完整阅读所链接的文档，理解两者之间的权衡。真正需要异步互斥锁的情形之一，是你需要跨 `await` 点持有 `MutexGuard`。

### 需要 Arc 吗？

在 Rust 中常见用 `Arc` 在多线程之间共享值的所有权（通常会与 `Mutex` 组合成 `Arc<Mutex<T>>`）。但对于存放在 `State` 中的内容，你不需要使用 `Arc`，因为 Tauri 会替你处理。

如果 `State` 的生命周期要求导致你无法把状态移入新线程，你可以改为把 `AppHandle` 移入该线程，然后按下文「用 Manager trait 访问状态」一节所示取出状态。`AppHandle` 的克隆开销被刻意设计得很低，正是为了这类用途。

## 访问状态

### 在命令中访问状态

```
#[tauri::command]
fn increase_counter(state: State<'_, Mutex<AppState>>) -> u32 {
  let mut state = state.lock().unwrap();
  state.counter += 1;
  state.counter
}
```

关于命令的更多信息，见「从前端调用 Rust」。

#### 异步命令

如果你使用异步命令并希望使用 Tokio 的异步 `Mutex`，可以同样设置，并按下面的方式访问状态：

```
#[tauri::command]
async fn increase_counter(state: State<'_, Mutex<AppState>>) -> Result<u32, ()> {
  let mut state = state.lock().await;
  state.counter += 1;
  Ok(state.counter)
}
```

注意这里的返回类型必须是 `Result`，因为这个异步命令接收了借用参数（`State<'_, T>`）。只有全部参数都拥有所有权的异步命令才能直接返回值。细节见「异步命令」一节。

### 用 Manager trait 访问状态

有时你可能需要在命令之外访问状态，例如在另一个线程中，或在 `on_window_event` 这类事件处理器里。这种情况下，可以使用实现了 `Manager` trait 的类型（例如 `AppHandle`）的 `state()` 方法获取状态：

```
use std::sync::Mutex;
use tauri::{Builder, Window, WindowEvent, Manager};

#[derive(Default)]
struct AppState {
  counter: u32,
}

// 在事件处理器中：
fn on_window_event(window: &Window, _event: &WindowEvent) {
    // 获取 app 句柄，以便访问全局状态。
    let app_handle = window.app_handle();
    let state = app_handle.state::<Mutex<AppState>>();

    // 锁定互斥锁，以可变方式访问状态。
    let mut state = state.lock().unwrap();
    state.counter += 1;
}

fn main() {
  Builder::default()
    .setup(|app| {
      app.manage(Mutex::new(AppState::default()));
      Ok(())
    })
    .on_window_event(on_window_event)
    .run(tauri::generate_context!())
    .unwrap();
}
```

当你无法依赖命令注入时，这个方法很有用。例如，需要把状态移入某个线程，而在那里使用 `AppHandle` 更方便；又或者你根本不在命令的上下文里。

## 类型不匹配

如果你愿意，可以用类型别名包裹状态，以避免这类错误：

```
use std::sync::Mutex;

#[derive(Default)]
struct AppStateInner {
  counter: u32,
}

type AppState = Mutex<AppStateInner>;
```

不过要确保按原样使用这个类型别名，不要再套一层 `Mutex`，否则又会遇到同样的问题。
