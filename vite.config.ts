import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// Tauri 期望前端 dev server 固定端口，且不清屏以便看到 Rust 侧日志。
export default defineConfig({
  plugins: [vue()],
  // 相对路径：Tauri 打包后从内置协议加载，同时便于 dist/index.html 离线预览
  base: "./",
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    sourcemap: false,
  },
});
