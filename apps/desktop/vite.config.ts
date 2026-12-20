import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    rollupOptions: {
      output: {
        // The body editor's libraries (TipTap, ProseMirror) ship as their own
        // chunk, so the app's own code stays one small bundle beside them.
        manualChunks(id) {
          if (/[\\/]node_modules[\\/](\.pnpm[\\/])?(@tiptap|prosemirror-|orderedmap|rope-sequence|w3c-keyname|linkifyjs)/.test(id)) {
            return "editor";
          }
          return undefined;
        },
      },
    },
  },
});
