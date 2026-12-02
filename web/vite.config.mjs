import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig(({ mode }) => {
  const publicInfo = mode === "public-info";
  const pages = publicInfo ? ["index.html"] : ["index.html", "tickets.html", "staff.html"];
  const hiddenSection = publicInfo ? "ticket-app" : "public-reservation";
  const hiddenSections = new RegExp(
    String.raw`^[ \t]*<!-- ${hiddenSection}:start -->[\s\S]*?<!-- ${hiddenSection}:end -->\r?\n`,
    "gm",
  );

  return {
    plugins: [{
      name: "ticket-site-variants",
      transformIndexHtml(html) {
        return html.replaceAll(hiddenSections, "");
      },
    }],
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
