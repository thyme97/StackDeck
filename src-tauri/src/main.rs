// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 内置 MCP Server 模式：stackdeck --mcp（stdio JSON-RPC，供 AI 客户端调用）
    if std::env::args().any(|a| a == "--mcp") {
        stackdeck_lib::mcp::run();
        return;
    }
    stackdeck_lib::run()
}
