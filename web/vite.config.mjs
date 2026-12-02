import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig({
  build: {
    rolldownOptions: {
      onLog(level, log, handler) {
        // Motion's server-component directives have no effect in this browser bundle.
        if (log.code === "MODULE_LEVEL_DIRECTIVE" && /framer-motion/.test(log.id ?? log.message)) return;
        handler(level, log);
      },
      input: ["index.html", "tickets.html", "staff.html"].map((file) =>
        resolve(import.meta.dirname, file),
      ),
    },
  },
});
