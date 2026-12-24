import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
// the window's demo as one page for his judgement (an artifact takes at most 256 files a publish): no split chunks
export default defineConfig({ plugins: [react()], base: "./", build: { rollupOptions: { output: { codeSplitting: false } as object }, chunkSizeWarningLimit: 9000 } });
