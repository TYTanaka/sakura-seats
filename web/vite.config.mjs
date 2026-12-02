import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig(({ mode }) => {
  const publicInfo = mode === "public-info";
  const pages = publicInfo ? ["index.html"] : ["index.html", "tickets.html", "staff.html"];

  return {
    plugins: publicInfo ? [{
      name: "public-info",
      transformIndexHtml(html) {
        return html.replaceAll(/^[ \t]*<!-- ticket-app:start -->[\s\S]*?<!-- ticket-app:end -->\r?\n/gm, "");
      },
    }] : [],
    build: {
      outDir: publicInfo ? "dist-public" : "dist",
      rolldownOptions: {
        onLog(level, log, handler) {
          // Motion's server-component directives have no effect in this browser bundle.
          if (log.code === "MODULE_LEVEL_DIRECTIVE" && /framer-motion/.test(log.id ?? log.message)) return;
          handler(level, log);
        },
        input: pages.map((file) => resolve(import.meta.dirname, file)),
      },
    },
  };
});
