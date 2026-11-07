// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// WIN-NOCONSOLE：GUI 进程里 spawn 的控制台子进程（powershell / schtasks / sc / tasklist / netstat…）
/// 会各自分配新的终端窗口——应用每 5 秒轮询服务状态，实测表现为无限弹出终端窗（2026-11-08 用户报告）。
/// 解法：启动时为自身分配一个隐藏控制台，子进程继承它就不再新建窗口——
/// 一处根除全部 150+ 处 spawn，无需逐点加 CREATE_NO_WINDOW。
/// 已有控制台（--mcp stdio / 终端直跑 debug）时 AllocConsole 失败，原样运行不受影响。
#[cfg(windows)]
unsafe fn hide_child_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AllocConsole() -> i32;
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn ShowWindow(hwnd: *mut core::ffi::c_void, ncmdshow: i32) -> i32;
    }
    const SW_HIDE: i32 = 0;
    if AllocConsole() != 0 {
        let hwnd = GetConsoleWindow();
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn main() {
    // 内置 MCP Server 模式：stackdeck --mcp（stdio JSON-RPC，供 AI 客户端调用）
    if std::env::args().any(|a| a == "--mcp") {
        stackdeck_lib::mcp::run();
        return;
    }
    #[cfg(windows)]
    unsafe {
        hide_child_console();
    }
    stackdeck_lib::run()
}
