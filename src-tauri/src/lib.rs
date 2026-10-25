//! gui_shell 库喵 Tauri 壳与 cli 共用的 Rust 五层入口
//!
//! 分层与依赖方向见 docs/工程规范/建筑.md §1：
//! commands → application → domain；infrastructure/platform 在下位被调用。

#![allow(non_snake_case, non_upper_case_globals)]

pub mod application;
pub mod commands;
pub mod domain;
pub mod infrastructure;
pub mod platform;

/// Tauri 壳组合根（窗口、插件注册都在这里，业务进不来）。
///
/// - 插件只挂 dialog/notification 两个官方插件（安全.md §2；opener 按需后补）；
///   fs 插件**不挂**——前端不直读文件，读写走受控命令。
/// - 命令注册表只收 commands 层的薄壳函数；T0-06 已接 app.info/ping（wire 名经
///   #[tauri::command(rename)] 对齐迁移计划 §3.1，前端 contracts.ts 同名）；
///   T0-04 接 appearance.get/set（外观三轴，含 appearance.changed 事件）；
///   T0-07 接 plugin.list/plugin.setEnabled（插件宿主，仅内置）。
/// - 窗口在 tauri.conf 里 visible:false + transparent；外观三轴由前端 data-* 驱动
///   窗口材质由 Rust 在启动装配与 appearance.set 里落地（platform/window_frame.rs），
pub fn 运行() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(装配外观托管())
        .manage(装配插件托管())
        .invoke_handler(tauri::generate_handler![
            commands::查应用信息,
            commands::连通测试,
            commands::查外观设置,
            commands::设外观设置,
            commands::查插件清单,
            commands::设插件启用,
        ])
        .setup(|应用| {
            use tauri::Manager;
            if let Some(窗口) = 应用.get_webview_window("main") {
                // 「自绘标题栏 + 系统三个按钮」：压平非客户区让系统标题栏背景看不见，
                // 只留系统画的最小化/最大化/关闭（保住 Snap Layouts 与悬停动画，见 platform/window_frame.rs）。
                // 失败不阻塞启动：退回普通系统标题栏，记 Warn。
                if let Err(错误) = platform::标题栏::应用自绘标题栏(&窗口, false) {
                    domain::log_codes::记("Warn-UI-001", format!("应用自绘标题栏失败：{错误}"));
                }
                // 材质：透明窗口下 CSS 磨砂无效（背后内容不进 DOM 合成器），只能交给系统合成器。
                // 装配时外观已经从磁盘恢复，这里按持久化设置落一次材质（复用命令层同一套逻辑，
                // 保证「启动恢复」与「用户切换」走同一条路径，不会出现两套映射）。
                let 启动设置 = {
                    let 托管 = 应用.state::<commands::外观托管>();
                    托管.设置.lock().map(|s| *s).unwrap_or_else(|_| application::appearance::外观设置::默认)
                };
                commands::应用并广播外观(应用.handle(), &启动设置);
                // 「跟随系统」主题：轮询注册表把系统明暗变化同步到窗口与前端。
                // 为什么不挂 WM_SETTINGCHANGE：那要再挂一层窗口过程，与 tao 抢 WndProc 风险大；
                // 2 秒轮询只读一个 DWORD，主题切换慢两秒无感。线程随进程退出，无需手工回收。
                if 启动设置.跟随系统() {
                    let 应用句柄 = 应用.handle().clone();
                    std::thread::spawn(move || {
                        use tauri::Manager;
                        let mut 上次 = platform::系统主题::系统是深色();
                        loop {
                            std::thread::sleep(std::time::Duration::from_secs(2));
                            let 当前 = platform::系统主题::系统是深色();
                            if 当前 == 上次 {
                                continue;
                            }
                            上次 = 当前;
                            // 单语句取快照：State 的借用不能逃出语句范围
                            let 设置 = 应用句柄
                                .state::<commands::外观托管>()
                                .设置
                                .lock()
                                .map(|守卫| *守卫)
                                .unwrap_or_else(|_| application::appearance::外观设置::默认);
                            // 期间用户可能已改成手动主题：那就不再替用户跟着系统走
                            if !设置.跟随系统() {
                                continue;
                            }
                            commands::应用并广播外观(&应用句柄, &设置);
                        }
                    });
                }
                let _ = 窗口.show();
                let _ = 窗口.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Tauri 应用运行失败（窗口/WebView 初始化不可恢复）");
}

/// 外观托管装配喵 读 配置/外观.json 恢复三轴；缺文件 → 默认，损坏 → 记日志回退默认不阻塞启动
/// （外观.md §1 规则 4「启动恢复」；恢复不了的降级必须有日志，不静默）。
fn 装配外观托管() -> commands::外观托管 {
    let 存储 = application::appearance::外观存储::新(infrastructure::paths::配置目录());
    let 设置 = match 存储.读取() {
        Ok(设置) => 设置,
        Err(错误) => {
            domain::log_codes::记("Warn-Core-010", format!("{错误}"));
            application::appearance::外观设置::默认
        }
    };
    commands::外观托管 {
        设置: std::sync::Mutex::new(设置),
        存储,
    }
}

/// 插件托管装配喵 解析内置清单（编译期嵌入）+ 读 配置/插件.ini（T0-07）。
/// 清单被拒 / ini 读失败 → 逐条 Warn 日志，不阻塞启动（插件.md §4.3：失败禁用 + 日志，宿主继续）。
fn 装配插件托管() -> commands::插件托管 {
    let 结果 = application::plugin_host::插件宿主::装配(application::plugin_host::插件启用存储::新(
        infrastructure::paths::配置目录(),
    ));
    for (名字, 原因) in &结果.清单拒绝们 {
        domain::log_codes::记("Warn-Plugin-003", format!("{名字}：{原因}"));
    }
    if let Some(原因) = &结果.启用警告 {
        domain::log_codes::记("Warn-Plugin-004", 原因);
    }
    commands::插件托管 {
        宿主: std::sync::Mutex::new(结果.宿主),
    }
}