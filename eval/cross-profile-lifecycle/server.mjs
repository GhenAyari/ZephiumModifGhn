import { createServer } from "node:http";
import { readFile } from "node:fs/promises";

const page = await readFile(new URL("./index.html", import.meta.url));
const port = Number(process.env.ZEPHIUM_LIFECYCLE_PORT ?? 8765);
createServer((request, response) => {
  if (request.url !== "/" && request.url !== "/index.html") {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, {
    "Content-Type": "text/html; charset=utf-8",
    "Cache-Control": "no-store",
  });
  response.end(page);
}).listen(port, "127.0.0.1", () => {
  process.stdout.write(`Lifecycle test page: http://127.0.0.1:${port}/\n`);
});
