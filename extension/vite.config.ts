import { defineConfig } from "vite";
import { resolve } from "node:path";

// One build for Chrome and Edge. Fixed file names: the manifest refers to them.
export default defineConfig({
  build: {
    outDir: "dist/chrome",
    emptyOutDir: true,
    target: "chrome120",
    sourcemap: false,
    modulePreload: false,
    rollupOptions: {
      input: {
        background: resolve(__dirname, "src/background.ts"),
        popup: resolve(__dirname, "popup.html"),
        options: resolve(__dirname, "options.html"),
        links: resolve(__dirname, "links.html"),
      },
      output: {
        entryFileNames: "[name].js",
        chunkFileNames: "chunks/[name].js",
        assetFileNames: "assets/[name][extname]",
      },
    },
  },
  test: { environment: "node" },
});
